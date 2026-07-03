//! Core game state and rules, reconstructed from the CASTLE.EXE disassembly
//! (see REVERSE.md). Movement is 8-directional; items/monsters come from the
//! authentic DATA tables in `data.rs`. Combat/score numerics are approximated
//! to the decoded constants (perfect score 1550).

use crate::data::{ITEMS, MONSTERS};
use crate::rooms::{Dir, Room, ROOM_H, ROOM_W, WALL_BYTE};

pub const PLAYER_GLYPH: char = '☺'; // CP437 0x01, the "little guy"
pub const PERFECT_SCORE: i32 = 1550;
pub const PLAYER_MAX_HP: i32 = 100;

/// Where an item currently is.
#[derive(Clone, Copy, PartialEq)]
pub enum Loc {
    Room(usize), // 0-based room index
    Carried,
    Gone,
}

pub struct ItemState {
    pub loc: Loc,
    /// Concealed-on-furniture items are invisible until searched.
    pub found: bool,
}

pub struct MonsterState {
    pub alive: bool,
    pub hp: i32,
    pub room: usize, // 0-based; usize::MAX = not placed (FAIRY, dynamic)
    pub row: usize,
    pub col: usize,
}

pub struct Game {
    pub rooms: Vec<Room>,
    pub current: usize,
    pub prow: usize,
    pub pcol: usize,
    pub hp: i32,
    pub score: i32,
    pub treasure_pts: i32, // points per treasure (tuned so perfect = 1550)
    pub items: Vec<ItemState>,
    pub monsters: Vec<MonsterState>,
    pub message: String,
    pub over: Option<bool>, // Some(true)=escaped, Some(false)=quit/dead
    rng_state: u32,
}

impl Game {
    pub fn new(rooms: Vec<Room>) -> Game {
        // Item states from the DATA table (rooms are 1-based there).
        let items = ITEMS
            .iter()
            .map(|d| ItemState {
                loc: Loc::Room(d.room - 1),
                found: !d.concealed,
            })
            .collect();
        let monsters = MONSTERS
            .iter()
            .map(|d| MonsterState {
                alive: true,
                hp: d.strength.max(1),
                room: if d.room == 0 { usize::MAX } else { d.room - 1 },
                row: d.row.min(ROOM_H - 1),
                col: d.col.min(ROOM_W - 1),
            })
            .collect();

        // Points per treasure so that all treasures + all monster kills = 1550.
        let mon_total: i32 = MONSTERS.iter().filter(|m| !m.blocker).map(|m| m.strength).sum();
        let n_tr = ITEMS.iter().filter(|i| i.treasure).count() as i32;
        let treasure_pts = if n_tr > 0 { (PERFECT_SCORE - mon_total) / n_tr } else { 0 };

        let mut g = Game {
            rooms,
            current: 0, // Courtyard
            prow: ROOM_H / 2,
            pcol: ROOM_W / 2,
            hp: PLAYER_MAX_HP,
            score: 0,
            treasure_pts,
            items,
            monsters,
            message: String::from("You are trapped in the castle. Find a way to escape!"),
            over: None,
            rng_state: 0x2545_F491,
        };
        if let Some((r, c)) = g.nearest_floor(ROOM_H - 3, ROOM_W / 2) {
            g.prow = r;
            g.pcol = c;
        }
        g
    }

    #[inline]
    pub fn room(&self) -> &Room {
        &self.rooms[self.current]
    }

    // ---- inventory helpers -------------------------------------------------
    pub fn has(&self, name: &str) -> bool {
        ITEMS
            .iter()
            .zip(&self.items)
            .any(|(d, s)| d.name == name && s.loc == Loc::Carried)
    }

    pub fn inventory(&self) -> Vec<&'static str> {
        ITEMS
            .iter()
            .zip(&self.items)
            .filter(|(_, s)| s.loc == Loc::Carried)
            .map(|(d, _)| d.name)
            .collect()
    }

    // ---- geometry ----------------------------------------------------------
    fn wall_at(&self, r: usize, c: usize) -> bool {
        self.rooms[self.current].cell2(r, c) == WALL_BYTE
    }

    fn nearest_floor(&self, tr: usize, tc: usize) -> Option<(usize, usize)> {
        for rad in 0..ROOM_W.max(ROOM_H) {
            for dr in -(rad as isize)..=(rad as isize) {
                for dc in -(rad as isize)..=(rad as isize) {
                    let r = tr as isize + dr;
                    let c = tc as isize + dc;
                    if r >= 0 && c >= 0 && (r as usize) < ROOM_H && (c as usize) < ROOM_W {
                        let (r, c) = (r as usize, c as usize);
                        if !self.wall_at(r, c) {
                            return Some((r, c));
                        }
                    }
                }
            }
        }
        None
    }

    fn door_on_edge(&self, room: usize, edge: Dir) -> Option<usize> {
        let rm = &self.rooms[room];
        let mut gaps = Vec::new();
        match edge {
            Dir::North | Dir::South => {
                let r = if edge == Dir::North { 0 } else { ROOM_H - 1 };
                for c in 0..ROOM_W {
                    if rm.cell2(r, c) != WALL_BYTE {
                        gaps.push(c);
                    }
                }
            }
            Dir::East | Dir::West => {
                let c = if edge == Dir::West { 0 } else { ROOM_W - 1 };
                for r in 0..ROOM_H {
                    if rm.cell2(r, c) != WALL_BYTE {
                        gaps.push(r);
                    }
                }
            }
        }
        (!gaps.is_empty()).then(|| gaps[gaps.len() / 2])
    }

    // ---- movement ----------------------------------------------------------
    /// Step by (drow, dcol) each in {-1,0,1}. Handles walls, item pickup,
    /// combat, and room transitions.
    pub fn step(&mut self, drow: isize, dcol: isize) {
        if self.over.is_some() {
            return;
        }
        let nr = self.prow as isize + drow;
        let nc = self.pcol as isize + dcol;

        // Leaving the room bounds -> take the matching exit.
        if nr < 0 || nr >= ROOM_H as isize || nc < 0 || nc >= ROOM_W as isize {
            let dir = if nr < 0 {
                Dir::North
            } else if nr >= ROOM_H as isize {
                Dir::South
            } else if nc < 0 {
                Dir::West
            } else {
                Dir::East
            };
            self.try_exit(dir);
            return;
        }
        let (nr, nc) = (nr as usize, nc as usize);

        // Monster in the way?
        if let Some(mi) = self.monster_at(nr, nc) {
            self.attack(mi);
            return;
        }
        // Item to pick up on contact?
        if let Some(ii) = self.visible_item_at(nr, nc) {
            self.pickup(ii);
            self.prow = nr;
            self.pcol = nc;
            return;
        }
        if self.wall_at(nr, nc) {
            return; // blocked
        }
        self.prow = nr;
        self.pcol = nc;

        // Stepping onto an open edge cell continues through a door.
        let edge = if self.prow == 0 {
            Some(Dir::North)
        } else if self.prow == ROOM_H - 1 {
            Some(Dir::South)
        } else if self.pcol == 0 {
            Some(Dir::West)
        } else if self.pcol == ROOM_W - 1 {
            Some(Dir::East)
        } else {
            None
        };
        if let Some(d) = edge {
            if self.room().exit(d).is_some() {
                self.try_exit(d);
            }
        }
    }

    fn try_exit(&mut self, dir: Dir) {
        match self.room().exit(dir) {
            Some(dest) => {
                let arrival = match dir {
                    Dir::North => Dir::South,
                    Dir::South => Dir::North,
                    Dir::East => Dir::West,
                    Dir::West => Dir::East,
                };
                self.current = dest;
                self.place_at_arrival(arrival);
                self.message = self.room().description.clone();
            }
            None => self.message = String::from("You can't go that way."),
        }
    }

    fn place_at_arrival(&mut self, arrival: Dir) {
        let dest = self.current;
        let (tr, tc) = match arrival {
            Dir::North => (1, self.door_on_edge(dest, Dir::North).unwrap_or(ROOM_W / 2)),
            Dir::South => (ROOM_H - 2, self.door_on_edge(dest, Dir::South).unwrap_or(ROOM_W / 2)),
            Dir::West => (self.door_on_edge(dest, Dir::West).unwrap_or(ROOM_H / 2), 1),
            Dir::East => (self.door_on_edge(dest, Dir::East).unwrap_or(ROOM_H / 2), ROOM_W - 2),
        };
        let (r, c) = self.nearest_floor(tr, tc).unwrap_or((ROOM_H / 2, ROOM_W / 2));
        self.prow = r;
        self.pcol = c;
    }

    // ---- typed commands ----------------------------------------------------
    /// Handle a two-word command (verb + optional noun). Approximate subset of
    /// the original vocabulary; expanded in later milestones.
    pub fn command(&mut self, line: &str) {
        if self.over.is_some() {
            return;
        }
        let up = line.trim().to_uppercase();
        let mut words = up.split_whitespace();
        let verb = words.next().unwrap_or("");
        let noun = words.next().unwrap_or("");
        match verb {
            "" => {}
            "QUIT" => {
                self.over = Some(false);
                self.message = String::from("You've ended the game!");
            }
            "INVENTORY" | "INV" | "I" => {
                let inv = self.inventory();
                self.message = if inv.is_empty() {
                    "- Inventory -  Nothing.".to_string()
                } else {
                    format!("- Inventory -  {}", inv.join(", "))
                };
            }
            "GET" | "TAKE" => self.cmd_get(noun),
            "DROP" | "THROW" => self.cmd_drop(noun),
            "LOOK" | "SEARCH" | "EXAMINE" => self.cmd_look(noun),
            _ => self.message = String::from("What???"),
        }
    }

    fn find_item_in_room(&self, name: &str) -> Option<usize> {
        ITEMS.iter().enumerate().find_map(|(i, d)| {
            (self.items[i].loc == Loc::Room(self.current) && d.name.starts_with(name))
                .then_some(i)
        })
    }

    fn cmd_get(&mut self, noun: &str) {
        if noun.is_empty() {
            self.message = String::from("Get what?");
            return;
        }
        if let Some(i) = self.find_item_in_room(noun) {
            // Concealed items are revealed and taken.
            self.items[i].found = true;
            self.pickup(i);
        } else if ITEMS.iter().zip(&self.items).any(|(d, s)| d.name.starts_with(noun) && s.loc == Loc::Carried) {
            self.message = String::from("You already have it!");
        } else {
            self.message = format!("I don't see a {} here.", noun);
        }
    }

    fn cmd_drop(&mut self, noun: &str) {
        let found = ITEMS.iter().enumerate().find(|(i, d)| {
            d.name.starts_with(noun) && self.items[*i].loc == Loc::Carried
        });
        if let Some((i, _)) = found {
            self.items[i].loc = Loc::Room(self.current);
            self.message = format!("You dropped the {}.", ITEMS[i].name);
        } else {
            self.message = String::from("You don't have it!");
        }
    }

    fn cmd_look(&mut self, noun: &str) {
        // Searching furniture reveals a concealed item hidden in this room.
        if let Some(i) = ITEMS.iter().enumerate().find_map(|(i, d)| {
            (d.concealed && !self.items[i].found && self.items[i].loc == Loc::Room(self.current))
                .then_some(i)
        }) {
            self.items[i].found = true;
            self.message = format!("You found a {}!", ITEMS[i].name);
            return;
        }
        if noun.is_empty() {
            self.message = self.room().description.clone();
        } else {
            self.message = format!("You see nothing special about the {}.", noun);
        }
    }

    // ---- items -------------------------------------------------------------
    pub fn visible_item_at(&self, r: usize, c: usize) -> Option<usize> {
        ITEMS.iter().enumerate().find_map(|(i, d)| {
            let s = &self.items[i];
            (s.loc == Loc::Room(self.current) && s.found && d.row == r && d.col == c).then_some(i)
        })
    }

    fn pickup(&mut self, i: usize) {
        let d = &ITEMS[i];
        self.items[i].loc = Loc::Carried;
        if d.treasure {
            self.score += self.treasure_pts;
            self.message = format!("You found the {}! (treasure)", d.name);
        } else {
            self.message = format!("You picked up the {}.", d.name);
        }
    }

    // ---- monsters / combat -------------------------------------------------
    pub fn monster_at(&self, r: usize, c: usize) -> Option<usize> {
        MONSTERS.iter().enumerate().find_map(|(i, _)| {
            let m = &self.monsters[i];
            (m.alive && m.room == self.current && m.row == r && m.col == c).then_some(i)
        })
    }

    fn attack(&mut self, mi: usize) {
        let d = &MONSTERS[mi];
        if d.blocker {
            self.message = format!("The {} is blocking your way. It can't be hurt that way!", d.name);
            return;
        }
        if !self.has("SWORD") {
            self.message = format!("You have no Weapon! The {} strikes you!", d.name);
            self.take_hit(30);
            return;
        }
        // Player strikes: damage ~ random 1..=100 (RND*100 scale from disasm).
        let dmg = 1 + (self.rng() % 100) as i32;
        self.monsters[mi].hp -= dmg;
        if self.monsters[mi].hp <= 0 {
            self.monsters[mi].alive = false;
            self.score += d.strength;
            self.message = format!("You Killed the {}! It falls dead.", d.name);
        } else {
            // Monster strikes back; helmet protects.
            if self.has("HELMET") {
                self.message = format!("You struck the {}! (The Helmet protects you.)", d.name);
            } else {
                self.message = format!("You struck the {}! It strikes back!", d.name);
                self.take_hit(20);
            }
        }
    }

    fn take_hit(&mut self, dmg: i32) {
        self.hp -= dmg;
        if self.hp <= 0 {
            self.hp = 0;
            self.over = Some(false);
            self.message = String::from("You have been killed! Game over.");
        }
    }

    /// Cheap xorshift RNG (the original uses a BASIC LCG; combat is approximate).
    fn rng(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rooms;

    fn game() -> Game {
        Game::new(rooms::parse(include_bytes!("../assets/CASTLE.RAN")))
    }

    #[test]
    fn perfect_score_reachable() {
        let g = game();
        // 12 treasures * treasure_pts + sum(monster strengths) == 1550.
        let mon: i32 = MONSTERS.iter().filter(|m| !m.blocker).map(|m| m.strength).sum();
        let n_tr = ITEMS.iter().filter(|i| i.treasure).count() as i32;
        assert_eq!(g.treasure_pts * n_tr + mon, PERFECT_SCORE);
    }

    #[test]
    fn starts_in_courtyard_full_hp() {
        let g = game();
        assert_eq!(g.current, 0);
        assert_eq!(g.hp, PLAYER_MAX_HP);
        assert_eq!(g.score, 0);
        assert!(!g.wall_at(g.prow, g.pcol), "player must start on floor");
    }

    #[test]
    fn walk_north_leaves_courtyard() {
        let mut g = game();
        for _ in 0..40 {
            let before = g.current;
            g.step(-1, 0);
            if g.current != before {
                assert_eq!(g.current, 1);
                return;
            }
        }
        panic!("never left courtyard heading north");
    }

    #[test]
    fn get_and_drop_and_inventory() {
        let mut g = game();
        // SWORD is in room 12 (index 11). Teleport there and GET it.
        g.current = 11;
        g.command("GET SWORD");
        assert!(g.has("SWORD"), "should be carrying sword: {}", g.message);
        g.command("INVENTORY");
        assert!(g.message.contains("SWORD"));
        g.command("DROP SWORD");
        assert!(!g.has("SWORD"));
    }

    #[test]
    fn concealed_item_needs_search() {
        let mut g = game();
        // KEY concealed in room 56 (index 55).
        g.current = 55;
        // Not visible until searched.
        assert!(g.visible_item_at(0, 0).is_none());
        g.command("LOOK DESK");
        assert!(g.message.to_uppercase().contains("KEY"), "search should reveal key: {}", g.message);
    }

    #[test]
    fn combat_needs_weapon_and_can_kill() {
        let mut g = game();
        // BAT is in room 68 (index 67), strength 10 (weak).
        let bi = MONSTERS.iter().position(|m| m.name == "BAT").unwrap();
        g.current = g.monsters[bi].room;
        // Without a sword, attacking just takes a hit.
        let hp0 = g.hp;
        g.attack(bi);
        assert!(g.hp < hp0 && g.monsters[bi].alive);
        // With a sword, ram until dead.
        let sword = ITEMS.iter().position(|i| i.name == "SWORD").unwrap();
        g.items[sword].loc = Loc::Carried;
        for _ in 0..100 {
            if !g.monsters[bi].alive { break; }
            g.attack(bi);
        }
        assert!(!g.monsters[bi].alive, "bat should die");
        assert!(g.score >= 10, "kill should award strength points");
    }
}
