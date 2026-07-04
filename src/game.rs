//! Core game state and rules, reconstructed from the CASTLE.EXE disassembly
//! (see REVERSE.md). Movement is 8-directional; items/monsters come from the
//! authentic DATA tables in `data.rs`.
//!
//! Score model (confirmed from the endgame disassembly, @0x9161-0x94c4):
//! start at BASE_SCORE=100 (var[0x1048]); monster kills award nothing; collected
//! items add up to the rest, hitting 1550 on a full clear. The original assigns
//! +100/+50 per item via MBF float adds; we spread it evenly over the treasures.
//! Combat damage per ram = INT(RND*100)+1 (1..100), matching the disassembly.

use crate::data::{ItemDef, MonsterDef};
use crate::rooms::{Dir, Room, ROOM_H, ROOM_W, WALL};

pub const PLAYER_GLYPH: char = '☺'; // CP437 0x01, the "little guy"
pub const PERFECT_SCORE: i32 = 1550;
pub const PLAYER_MAX_HP: i32 = 100;
/// Starting score — the base `var[0x1048]=100.0` copied into the score var at
/// the win (CASTLE.EXE @0x9161). Confirmed from the disassembly. Monsters add
/// nothing (the endgame monster loop lists but never adds to the score var);
/// only collected items score, via +50/+100 float adds, summing to 1550.
pub const BASE_SCORE: i32 = 100;

// Puzzle geography (0-based room indices), from the map topology in REVERSE.md.
const COURTYARD: usize = 0;
/// The dungeon/winding-passage cluster (rooms 75-83). Entry is a locked, dark,
/// trap-protected door — needs KEY + LAMP + NECKLACE (per Castle.tip.txt).
const DUNGEON_LO: usize = 74;
const DUNGEON_HI: usize = 82;
/// Secret passage: room 77 (idx 76) → King's Secret room 83 (idx 82), revealed
/// only after WAVE WAND.
const SECRET_ROOM: usize = 76;
const SCEPTER_ROOM: usize = 82;
/// Dark rooms needing the LAMP (kitchen + the secret winding passage).
const DARK_ROOMS: &[usize] = &[8, 76];

/// Where an item currently is.
#[derive(Clone, Copy, PartialEq)]
pub enum Loc {
    Room(usize), // 0-based room index
    Carried,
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
    pub item_defs: Vec<ItemDef>,
    pub monster_defs: Vec<MonsterDef>,
    pub current: usize,
    pub prow: usize,
    pub pcol: usize,
    pub hp: i32,
    pub score: i32,
    pub treasure_pts: i32, // points per treasure (tuned so perfect = 1550)
    treasure_bonus: i32,   // one-time remainder so a full clear is exactly 1550
    pub items: Vec<ItemState>,
    pub monsters: Vec<MonsterState>,
    pub message: String,
    pub over: Option<bool>, // Some(true)=escaped, Some(false)=quit/dead
    pub necklace_worn: bool,
    pub wand_waved: bool,
    rng_state: u32,
}

impl Game {
    pub fn new(rooms: Vec<Room>, item_defs: Vec<ItemDef>, monster_defs: Vec<MonsterDef>) -> Game {
        // Per-instance item/monster state from the (1-based) definitions.
        let items = item_defs
            .iter()
            .map(|d| ItemState {
                loc: Loc::Room(d.room.saturating_sub(1)),
                found: !d.concealed,
            })
            .collect();
        let monsters = monster_defs
            .iter()
            .map(|d| MonsterState {
                alive: true,
                hp: d.strength.max(1),
                room: if d.room == 0 { usize::MAX } else { d.room - 1 },
                row: d.row.min(ROOM_H - 1),
                col: d.col.min(ROOM_W - 1),
            })
            .collect();

        // Score model (confirmed @0x91xx-0x94xx): start at BASE_SCORE (100),
        // monsters award nothing, collected items add up to the remaining 1450.
        // The original splits this as +100/+50 per item; here it's spread evenly
        // over the treasures so a full clear lands exactly on PERFECT_SCORE.
        let n_tr = item_defs.iter().filter(|i| i.treasure).count() as i32;
        let scoreable = PERFECT_SCORE - BASE_SCORE;
        let treasure_pts = if n_tr > 0 { scoreable / n_tr } else { 0 };
        let treasure_bonus = if n_tr > 0 { scoreable % n_tr } else { 0 };

        let mut g = Game {
            rooms,
            item_defs,
            monster_defs,
            current: 0, // Courtyard
            prow: ROOM_H / 2,
            pcol: ROOM_W / 2,
            hp: PLAYER_MAX_HP,
            score: BASE_SCORE,
            treasure_pts,
            treasure_bonus,
            items,
            monsters,
            message: String::from("You are trapped in the castle. Find a way to escape!"),
            over: None,
            necklace_worn: false,
            wand_waved: false,
            rng_state: 0x2545_F491,
        };
        // The FAIRY has no fixed room (room 0 = dynamic); it guards the DIAMOND
        // (room 57). Place it on the diamond's cell so the treasure is literally
        // "behind the fairy" until PLAY HARP removes it.
        if let Some(fi) = g.monster_defs.iter().position(|m| m.name == "FAIRY") {
            if let Some(di) = g.item_defs.iter().position(|i| i.name == "DIAMOND") {
                g.monsters[fi].room = g.item_defs[di].room - 1;
                g.monsters[fi].row = g.item_defs[di].row;
                g.monsters[fi].col = g.item_defs[di].col;
            }
        }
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
        self.item_defs
            .iter()
            .zip(&self.items)
            .any(|(d, s)| d.name == name && s.loc == Loc::Carried)
    }

    pub fn inventory(&self) -> Vec<&str> {
        self.item_defs
            .iter()
            .zip(&self.items)
            .filter(|(_, s)| s.loc == Loc::Carried)
            .map(|(d, _)| d.name.as_str())
            .collect()
    }

    // ---- geometry ----------------------------------------------------------
    fn wall_at(&self, r: usize, c: usize) -> bool {
        self.rooms[self.current].is_wall(r, c)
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
                    if rm.cell2(r, c) != WALL {
                        gaps.push(c);
                    }
                }
            }
            Dir::East | Dir::West => {
                let c = if edge == Dir::West { 0 } else { ROOM_W - 1 };
                for r in 0..ROOM_H {
                    if rm.cell2(r, c) != WALL {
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
        let dest = match self.room().exit(dir) {
            Some(d) => d,
            None => {
                self.message = String::from("You can't go that way.");
                return;
            }
        };
        if let Err(msg) = self.gate(dest) {
            self.message = msg;
            return;
        }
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

    /// Can the player enter `dest` from the current room? Returns the blocking
    /// message if not (locked door, darkness, unrevealed secret passage).
    fn gate(&self, dest: usize) -> Result<(), String> {
        let in_dungeon = |r: usize| (DUNGEON_LO..=DUNGEON_HI).contains(&r);

        // Locked, trap-protected dungeon door (entering the cluster from outside).
        if in_dungeon(dest) && !in_dungeon(self.current) {
            if !self.has("KEY") {
                return Err("The dungeon door is locked. You need a Key.".into());
            }
            if !self.has("NECKLACE") {
                return Err("Deadly traps guard the way. You need protection first!".into());
            }
        }
        // The secret passage to the King's Secret room, revealed by WAVE WAND.
        if self.current == SECRET_ROOM && dest == SCEPTER_ROOM && !self.wand_waved {
            return Err("A solid stone wall blocks the way.".into());
        }
        // Dark rooms need the lamp.
        if DARK_ROOMS.contains(&dest) && !self.has("LAMP") {
            return Err("It's too dark to go that way!".into());
        }
        Ok(())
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
            "WAVE" => self.cmd_wave(noun),
            "SHOW" => self.cmd_show(noun),
            "PLAY" => self.cmd_play(noun),
            "READ" => self.cmd_read(noun),
            "WEAR" => self.cmd_wear(noun),
            "OPEN" | "UNLOCK" => self.cmd_open(noun),
            "JUMP" => self.cmd_jump(),
            "SAVE" => self.cmd_save(noun),
            "LOAD" => self.cmd_load(noun),
            _ => self.message = String::from("What???"),
        }
    }

    fn save_path(noun: &str) -> String {
        let name = if noun.is_empty() { "castle" } else { noun };
        format!("{}.sav", name.to_lowercase())
    }

    fn cmd_save(&mut self, noun: &str) {
        let path = Self::save_path(noun);
        match std::fs::write(&path, self.serialize()) {
            Ok(_) => self.message = format!("Game Saved to {}", path),
            Err(e) => self.message = format!("Could not save: {}", e),
        }
    }

    fn cmd_load(&mut self, noun: &str) {
        let path = Self::save_path(noun);
        match std::fs::read_to_string(&path) {
            Ok(s) => match self.deserialize(&s) {
                Ok(()) => self.message = format!("Loaded {}. {}", path, self.room().description.clone()),
                Err(e) => self.message = format!("Bad save file: {}", e),
            },
            Err(_) => self.message = format!("There is no file named {}", path),
        }
    }

    /// Serialize the full game state as plain text (no external deps).
    pub fn serialize(&self) -> String {
        let mut s = String::from("CASTLEADV1\n");
        s += &format!(
            "{} {} {} {} {} {} {}\n",
            self.current, self.prow, self.pcol, self.hp, self.score,
            self.necklace_worn as u8, self.wand_waved as u8
        );
        for it in &self.items {
            let loc = match it.loc {
                Loc::Room(r) => r as isize,
                Loc::Carried => -1,
            };
            s += &format!("{} {}\n", loc, it.found as u8);
        }
        for m in &self.monsters {
            let room = if m.room == usize::MAX { -1 } else { m.room as isize };
            s += &format!("{} {} {} {} {}\n", m.alive as u8, m.hp, room, m.row, m.col);
        }
        s
    }

    fn deserialize(&mut self, s: &str) -> Result<(), String> {
        let mut lines = s.lines();
        if lines.next() != Some("CASTLEADV1") {
            return Err("not a Castle save".into());
        }
        let hdr: Vec<i64> = lines
            .next()
            .ok_or("truncated")?
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        if hdr.len() < 7 {
            return Err("truncated header".into());
        }
        self.current = hdr[0] as usize;
        self.prow = hdr[1] as usize;
        self.pcol = hdr[2] as usize;
        self.hp = hdr[3] as i32;
        self.score = hdr[4] as i32;
        self.necklace_worn = hdr[5] != 0;
        self.wand_waved = hdr[6] != 0;
        for it in self.items.iter_mut() {
            let v: Vec<i64> = lines.next().ok_or("truncated items")?
                .split_whitespace().filter_map(|t| t.parse().ok()).collect();
            it.loc = if v[0] < 0 { Loc::Carried } else { Loc::Room(v[0] as usize) };
            it.found = v.get(1).copied().unwrap_or(1) != 0;
        }
        for m in self.monsters.iter_mut() {
            let v: Vec<i64> = lines.next().ok_or("truncated monsters")?
                .split_whitespace().filter_map(|t| t.parse().ok()).collect();
            m.alive = v[0] != 0;
            m.hp = v[1] as i32;
            m.room = if v[2] < 0 { usize::MAX } else { v[2] as usize };
            m.row = v[3] as usize;
            m.col = v[4] as usize;
        }
        self.over = None;
        Ok(())
    }

    // ---- endgame report helpers -------------------------------------------
    pub fn collected_treasures(&self) -> Vec<&str> {
        self.item_defs.iter().zip(&self.items)
            .filter(|(d, s)| d.treasure && s.loc == Loc::Carried)
            .map(|(d, _)| d.name.as_str()).collect()
    }

    pub fn killed_monsters(&self) -> Vec<&str> {
        self.monster_defs.iter().zip(&self.monsters)
            .filter(|(d, s)| !d.blocker && !s.alive)
            .map(|(d, _)| d.name.as_str()).collect()
    }

    /// Index of a live blocker/monster of the given name in the current room.
    fn monster_here(&self, name: &str) -> Option<usize> {
        self.monster_defs.iter().enumerate().find_map(|(i, d)| {
            (d.name == name && self.monsters[i].alive && self.monsters[i].room == self.current)
                .then_some(i)
        })
    }

    fn cmd_wave(&mut self, noun: &str) {
        if noun.starts_with("SCEPTER") {
            if !self.has("SCEPTER") {
                self.message = "You don't have it!".into();
            } else if self.current == COURTYARD {
                self.over = Some(true);
                self.message = "The Gate opens by itself! You've Escaped the Castle!".into();
            } else {
                self.message = "As you wave the scepter... Nothing Happens!".into();
            }
        } else if noun.starts_with("WAND") {
            if !self.has("MAGIC WAND") {
                self.message = "You don't have it!".into();
            } else if self.current == SECRET_ROOM {
                self.wand_waved = true;
                self.message = "*Puff* of smoke! A Secret passage is revealed to the south!".into();
            } else {
                self.message = "As you wave the wand... Nothing Happens!".into();
            }
        } else {
            self.message = "You look awful Silly waving that!".into();
        }
    }

    fn cmd_show(&mut self, noun: &str) {
        if !noun.starts_with("CROSS") {
            self.message = "There's not anyone to show it to!".into();
            return;
        }
        if !self.has("HOLY CROSS") {
            self.message = "You don't have it!".into();
        } else if let Some(mi) = self.monster_here("VAMPIRE") {
            self.monsters[mi].alive = false;
            self.message = "The vampire sees the holy cross and disappears!".into();
        } else {
            self.message = "There's no one to show it to!".into();
        }
    }

    fn cmd_play(&mut self, noun: &str) {
        if !noun.starts_with("HARP") {
            self.message = "You can't play that!".into();
            return;
        }
        if !self.has("HARP") {
            self.message = "You don't have it!".into();
        } else if let Some(mi) = self.monster_here("FAIRY") {
            self.monsters[mi].alive = false;
            self.message = "The fairy likes the music and leaves!".into();
        } else {
            self.message = "The Harp makes Beautiful Music!".into();
        }
    }

    fn cmd_read(&mut self, noun: &str) {
        if !noun.is_empty() && !noun.starts_with("BOOK") {
            self.message = "You can't read That!".into();
            return;
        }
        if !self.has("BOOK") {
            self.message = "You don't have a book!".into();
        } else if !self.has("EYE GLASSES") {
            self.message = "You can't see well enough. It's all Blurry.".into();
        } else {
            self.message = "The book reads:  `Wave Scepter'".into();
        }
    }

    fn cmd_wear(&mut self, noun: &str) {
        if noun.starts_with("NECKLACE") && self.has("NECKLACE") {
            self.necklace_worn = true;
            self.message = "You put on the necklace. On the back it says: Protection from Traps.".into();
        } else if noun.starts_with("HELMET") && self.has("HELMET") {
            self.message = "You put on the helmet.".into();
        } else {
            self.message = "You don't have it!".into();
        }
    }

    fn cmd_open(&mut self, noun: &str) {
        if noun.starts_with("DOOR") || noun.starts_with("GATE") {
            self.message = if self.has("KEY") {
                "You unlock it with the Key.".into()
            } else {
                "It's locked Magically.".into()
            };
        } else {
            self.message = "You can't open that.".into();
        }
    }

    fn cmd_jump(&mut self) {
        if self.has("NECKLACE") {
            self.message = "I don't think it's safe to Jump here!".into();
        } else {
            self.over = Some(false);
            self.message = "You have sprung a Trap!! The room fills with water and you drowned!".into();
        }
    }

    fn find_item_in_room(&self, name: &str) -> Option<usize> {
        self.item_defs.iter().enumerate().find_map(|(i, d)| {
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
        } else if self.item_defs.iter().zip(&self.items).any(|(d, s)| d.name.starts_with(noun) && s.loc == Loc::Carried) {
            self.message = String::from("You already have it!");
        } else {
            self.message = format!("I don't see a {} here.", noun);
        }
    }

    fn cmd_drop(&mut self, noun: &str) {
        let found = self.item_defs.iter().enumerate().find(|(i, d)| {
            d.name.starts_with(noun) && self.items[*i].loc == Loc::Carried
        });
        if let Some((i, _)) = found {
            self.items[i].loc = Loc::Room(self.current);
            self.message = format!("You dropped the {}.", self.item_defs[i].name);
        } else {
            self.message = String::from("You don't have it!");
        }
    }

    fn cmd_look(&mut self, noun: &str) {
        // LOOK BALL (crystal ball) hints at the scepter's location.
        if noun.starts_with("BALL") && self.has("CRYSTAL BALL") {
            self.message =
                "In the Crystal Ball.... you see a man in a winding passage with a Wand.".into();
            return;
        }
        // Searching furniture/scenery reveals a concealed item hidden here.
        if !noun.is_empty() {
            if let Some(i) = self.item_defs.iter().enumerate().find_map(|(i, d)| {
                (d.concealed && !self.items[i].found && self.items[i].loc == Loc::Room(self.current))
                    .then_some(i)
            }) {
                self.items[i].found = true;
                self.message = format!("You found a {}!", self.item_defs[i].name);
                return;
            }
        }
        if noun.is_empty() {
            self.message = self.room().description.clone();
        } else {
            self.message = format!("You see nothing special about the {}.", noun);
        }
    }

    // ---- items -------------------------------------------------------------
    pub fn visible_item_at(&self, r: usize, c: usize) -> Option<usize> {
        self.item_defs.iter().enumerate().find_map(|(i, d)| {
            let s = &self.items[i];
            (s.loc == Loc::Room(self.current) && s.found && d.row == r && d.col == c).then_some(i)
        })
    }

    fn pickup(&mut self, i: usize) {
        let d = &self.item_defs[i];
        self.items[i].loc = Loc::Carried;
        if d.treasure {
            self.score += self.treasure_pts + std::mem::take(&mut self.treasure_bonus);
            self.message = format!("You found the {}! (treasure)", d.name);
        } else {
            self.message = format!("You picked up the {}.", d.name);
        }
    }

    // ---- monsters / combat -------------------------------------------------
    pub fn monster_at(&self, r: usize, c: usize) -> Option<usize> {
        self.monster_defs.iter().enumerate().find_map(|(i, _)| {
            let m = &self.monsters[i];
            (m.alive && m.room == self.current && m.row == r && m.col == c).then_some(i)
        })
    }

    fn attack(&mut self, mi: usize) {
        // Copy the def fields we need so we can freely call &mut self methods.
        let name = self.monster_defs[mi].name.clone();
        let blocker = self.monster_defs[mi].blocker;
        if blocker {
            self.message = format!("The {} is blocking your way. It can't be hurt that way!", name);
            return;
        }
        if !self.has("SWORD") {
            self.message = format!("You have no Weapon! The {} strikes you!", name);
            self.take_hit(30);
            return;
        }
        // Player strikes: damage ~ random 1..=100 (RND*100 scale from disasm).
        let dmg = 1 + (self.rng() % 100) as i32;
        self.monsters[mi].hp -= dmg;
        if self.monsters[mi].hp <= 0 {
            self.monsters[mi].alive = false;
            // Kills are listed at the end but award no score (confirmed @0x9447).
            self.message = format!("You Killed the {}! It falls dead.", name);
        } else if self.has("HELMET") {
            self.message = format!("You struck the {}! (The Helmet protects you.)", name);
        } else {
            self.message = format!("You struck the {}! It strikes back!", name);
            self.take_hit(20);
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
        Game::new(
            rooms::parse_maps(include_str!("../assets/maps.txt")),
            crate::data::load_items(include_str!("../assets/items.txt")),
            crate::data::load_monsters(include_str!("../assets/monsters.txt")),
        )
    }

    #[test]
    fn perfect_score_reachable() {
        // Base 100 + all treasures collected (incl. the one-time remainder) = 1550.
        let n_tr = { let g = game(); g.item_defs.iter().filter(|i| i.treasure).count() as i32 };
        let mut g = game();
        assert_eq!(g.score, BASE_SCORE);
        for i in 0..g.item_defs.len() {
            if g.item_defs[i].treasure {
                g.items[i].found = true;
                g.pickup(i);
            }
        }
        let _ = n_tr;
        assert_eq!(g.score, PERFECT_SCORE, "full treasure clear should hit 1550");
    }

    #[test]
    fn starts_in_courtyard_full_hp() {
        let g = game();
        assert_eq!(g.current, 0);
        assert_eq!(g.hp, PLAYER_MAX_HP);
        assert_eq!(g.score, BASE_SCORE);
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
        let bi = g.monster_defs.iter().position(|m| m.name == "BAT").unwrap();
        g.current = g.monsters[bi].room;
        // Without a sword, attacking just takes a hit.
        let hp0 = g.hp;
        g.attack(bi);
        assert!(g.hp < hp0 && g.monsters[bi].alive);
        // With a sword, ram until dead.
        let sword = g.item_defs.iter().position(|i| i.name == "SWORD").unwrap();
        g.items[sword].loc = Loc::Carried;
        for _ in 0..100 {
            if !g.monsters[bi].alive { break; }
            g.attack(bi);
        }
        assert!(!g.monsters[bi].alive, "bat should die");
        // Kills award no score (confirmed from the disassembly) — still at base.
        assert_eq!(g.score, BASE_SCORE);
    }
}

#[cfg(test)]
mod stage_b_tests {
    use super::*;
    use crate::rooms;

    fn game() -> Game {
        Game::new(
            rooms::parse_maps(include_str!("../assets/maps.txt")),
            crate::data::load_items(include_str!("../assets/items.txt")),
            crate::data::load_monsters(include_str!("../assets/monsters.txt")),
        )
    }
    fn give(g: &mut Game, name: &str) {
        let i = g.item_defs.iter().position(|d| d.name == name).unwrap();
        g.items[i].loc = Loc::Carried;
        g.items[i].found = true;
    }

    #[test]
    fn wave_scepter_in_courtyard_wins() {
        let mut g = game();
        give(&mut g, "SCEPTER");
        g.current = COURTYARD;
        g.command("WAVE SCEPTER");
        assert_eq!(g.over, Some(true), "{}", g.message);
    }

    #[test]
    fn scepter_only_works_at_the_gate() {
        let mut g = game();
        give(&mut g, "SCEPTER");
        g.current = 5; // not the courtyard
        g.command("WAVE SCEPTER");
        assert_eq!(g.over, None);
        assert!(g.message.contains("Nothing"));
    }

    #[test]
    fn dungeon_door_needs_key_and_necklace() {
        let g0 = game();
        // A transition from outside into the dungeon cluster.
        assert!(g0.gate(DUNGEON_LO).is_err(), "no key -> locked");

        let mut g = game();
        give(&mut g, "KEY");
        assert!(g.gate(DUNGEON_LO).is_err(), "key but no necklace -> traps");
        give(&mut g, "NECKLACE");
        assert!(g.gate(DUNGEON_LO).is_ok(), "key+necklace -> open");
    }

    #[test]
    fn secret_passage_needs_wand() {
        let mut g = game();
        g.current = SECRET_ROOM;
        assert!(g.gate(SCEPTER_ROOM).is_err(), "wall blocks before waving");
        give(&mut g, "MAGIC WAND");
        g.command("WAVE WAND");
        assert!(g.wand_waved);
        assert!(g.gate(SCEPTER_ROOM).is_ok(), "passage open after WAVE WAND");
    }

    #[test]
    fn cross_banishes_vampire() {
        let mut g = game();
        let vi = g.monster_defs.iter().position(|m| m.name == "VAMPIRE").unwrap();
        g.current = g.monsters[vi].room;
        give(&mut g, "HOLY CROSS");
        assert!(g.monsters[vi].alive);
        g.command("SHOW CROSS");
        assert!(!g.monsters[vi].alive, "{}", g.message);
    }

    #[test]
    fn harp_removes_fairy_revealing_diamond() {
        let mut g = game();
        let fi = g.monster_defs.iter().position(|m| m.name == "FAIRY").unwrap();
        g.current = g.monsters[fi].room; // diamond's room
        give(&mut g, "HARP");
        g.command("PLAY HARP");
        assert!(!g.monsters[fi].alive);
        // Diamond now reachable in this room.
        assert!(g.item_defs.iter().zip(&g.items).any(|(d, s)|
            d.name == "DIAMOND" && s.loc == Loc::Room(g.current)));
    }

    #[test]
    fn read_book_requires_glasses() {
        let mut g = game();
        give(&mut g, "BOOK");
        g.command("READ BOOK");
        assert!(g.message.contains("Blurry"));
        give(&mut g, "EYE GLASSES");
        g.command("READ BOOK");
        assert!(g.message.contains("Wave Scepter"));
    }

    #[test]
    fn save_load_roundtrip() {
        let mut g = game();
        give(&mut g, "SWORD");
        give(&mut g, "KEY");
        g.current = 40;
        g.score = 240;
        g.hp = 55;
        g.necklace_worn = true;
        g.wand_waved = true;
        let blob = g.serialize();
        let mut g2 = game();
        g2.deserialize(&blob).unwrap();
        assert_eq!(g2.current, 40);
        assert_eq!(g2.score, 240);
        assert_eq!(g2.hp, 55);
        assert!(g2.has("SWORD") && g2.has("KEY"));
        assert!(g2.necklace_worn && g2.wand_waved);
    }

    #[test]
    fn jump_trap_kills_without_necklace() {
        let mut g = game();
        g.command("JUMP");
        assert_eq!(g.over, Some(false));

        let mut g2 = game();
        give(&mut g2, "NECKLACE");
        g2.command("JUMP");
        assert_eq!(g2.over, None);
    }
}
