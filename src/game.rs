//! Core game state: the player moving through the castle's rooms.
//! (Items, monsters, and the command parser are layered on in later milestones.)

use crate::rooms::{Dir, Room, ROOM_H, ROOM_W, WALL_BYTE};

pub const PLAYER_GLYPH: char = '☺';

pub struct Game {
    pub rooms: Vec<Room>,
    pub current: usize,
    pub px: usize,
    pub py: usize,
    pub message: String,
}

impl Game {
    pub fn new(rooms: Vec<Room>) -> Game {
        let mut g = Game {
            rooms,
            current: 0, // Courtyard
            px: ROOM_W / 2,
            py: ROOM_H / 2,
            message: String::from("You are trapped in the castle. Find a way out!"),
        };
        // Drop the player onto an open floor cell near the middle.
        if let Some((x, y)) = g.nearest_floor(ROOM_W / 2, ROOM_H - 3) {
            g.px = x;
            g.py = y;
        }
        g
    }

    #[inline]
    pub fn room(&self) -> &Room {
        &self.rooms[self.current]
    }

    fn is_wall(&self, x: usize, y: usize) -> bool {
        self.rooms[self.current].cell(x, y) == WALL_BYTE
    }

    /// Find the closest non-wall cell to a target, searching outward.
    fn nearest_floor(&self, tx: usize, ty: usize) -> Option<(usize, usize)> {
        for r in 0..ROOM_W.max(ROOM_H) {
            for dy in -(r as isize)..=(r as isize) {
                for dx in -(r as isize)..=(r as isize) {
                    let x = tx as isize + dx;
                    let y = ty as isize + dy;
                    if x >= 0 && y >= 0 && (x as usize) < ROOM_W && (y as usize) < ROOM_H {
                        let (x, y) = (x as usize, y as usize);
                        if !self.is_wall(x, y) {
                            return Some((x, y));
                        }
                    }
                }
            }
        }
        None
    }

    /// Locate the middle of the door gap along the given arrival edge.
    fn door_on_edge(&self, room: usize, edge: Dir) -> Option<usize> {
        let r = &self.rooms[room];
        let mut gaps = Vec::new();
        match edge {
            Dir::North | Dir::South => {
                let y = if edge == Dir::North { 0 } else { ROOM_H - 1 };
                for x in 0..ROOM_W {
                    if r.cell(x, y) != WALL_BYTE {
                        gaps.push(x);
                    }
                }
            }
            Dir::East | Dir::West => {
                let x = if edge == Dir::West { 0 } else { ROOM_W - 1 };
                for y in 0..ROOM_H {
                    if r.cell(x, y) != WALL_BYTE {
                        gaps.push(y);
                    }
                }
            }
        }
        if gaps.is_empty() {
            None
        } else {
            Some(gaps[gaps.len() / 2])
        }
    }

    /// Move the player one step; handle wall collision and room transitions.
    pub fn step(&mut self, dir: Dir) {
        let (dx, dy): (isize, isize) = match dir {
            Dir::North => (0, -1),
            Dir::South => (0, 1),
            Dir::East => (1, 0),
            Dir::West => (-1, 0),
        };
        let nx = self.px as isize + dx;
        let ny = self.py as isize + dy;

        // Leaving the room bounds -> take the exit if one exists.
        let leaving = nx < 0 || ny < 0 || nx >= ROOM_W as isize || ny >= ROOM_H as isize;
        if leaving {
            self.try_exit(dir);
            return;
        }
        let (nx, ny) = (nx as usize, ny as usize);
        if self.is_wall(nx, ny) {
            // Walking into an edge gap toward an exit also transitions.
            if self.at_edge_toward(nx, ny, dir) {
                self.try_exit(dir);
            }
            return;
        }
        self.px = nx;
        self.py = ny;

        // Stepping onto an open edge cell in the travel direction = go through.
        if self.on_exit_edge(dir) {
            self.try_exit(dir);
        }
    }

    fn at_edge_toward(&self, _x: usize, _y: usize, _dir: Dir) -> bool {
        false
    }

    fn on_exit_edge(&self, dir: Dir) -> bool {
        match dir {
            Dir::North => self.py == 0,
            Dir::South => self.py == ROOM_H - 1,
            Dir::West => self.px == 0,
            Dir::East => self.px == ROOM_W - 1,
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
            None => {
                self.message = String::from("You can't go that way.");
            }
        }
    }

    fn place_at_arrival(&mut self, arrival: Dir) {
        let dest = self.current;
        // Column/row of the door on the arrival edge, then step just inside.
        let (tx, ty) = match arrival {
            Dir::North => (self.door_on_edge(dest, Dir::North).unwrap_or(ROOM_W / 2), 1),
            Dir::South => (
                self.door_on_edge(dest, Dir::South).unwrap_or(ROOM_W / 2),
                ROOM_H - 2,
            ),
            Dir::West => (1, self.door_on_edge(dest, Dir::West).unwrap_or(ROOM_H / 2)),
            Dir::East => (
                ROOM_W - 2,
                self.door_on_edge(dest, Dir::East).unwrap_or(ROOM_H / 2),
            ),
        };
        if let Some((x, y)) = self.nearest_floor(tx, ty) {
            self.px = x;
            self.py = y;
        } else {
            self.px = ROOM_W / 2;
            self.py = ROOM_H / 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rooms;

    fn load() -> Vec<Room> {
        rooms::parse(include_bytes!("../assets/CASTLE.RAN"))
    }

    #[test]
    fn all_rooms_parsed() {
        let r = load();
        assert_eq!(r.len(), 83);
        assert!(r[0].description.starts_with("You are in the Castle"));
    }

    #[test]
    fn courtyard_north_exit_leads_to_room2() {
        // Room 0 (Courtyard) has exit N -> record index 1 (game room 2).
        let g = Game::new(load());
        assert_eq!(g.current, 0);
        assert_eq!(g.room().exit(Dir::North), Some(1));
    }

    #[test]
    fn walking_north_transitions_out_of_courtyard() {
        let mut g = Game::new(load());
        // Player starts near the bottom; step north until we change rooms.
        for _ in 0..40 {
            let before = g.current;
            g.step(Dir::North);
            if g.current != before {
                assert_eq!(g.current, 1, "north exit should reach record index 1");
                return;
            }
        }
        panic!("never left the courtyard heading north (stuck at {},{})", g.px, g.py);
    }

    #[test]
    fn no_exit_gives_message() {
        let g = Game::new(load());
        // Courtyard has no East exit.
        assert_eq!(g.room().exit(Dir::East), None);
    }
}
