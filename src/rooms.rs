//! Room model + parser for `assets/maps.txt` (the editable, moddable room data
//! generated from CASTLE.RAN by tools/gen_assets.py). The game loads rooms from
//! this text file, not the binary.
//!
//! File format, per room:
//!   ROOM <n> | <description>
//!   +------------------------+
//!   |<24 chars>|   x18 rows
//!   +------------------------+
//!   EXITS N<room> S<room> E<room> W<room>

pub const ROOM_W: usize = 24;
pub const ROOM_H: usize = 18;
pub const NUM_ROOMS: usize = 83;

/// The wall glyph (CP437 0xB2 ▓). Blocks movement.
pub const WALL: char = '▓';

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    North,
    South,
    East,
    West,
}

impl Dir {
    fn from_letter(c: u8) -> Option<Dir> {
        match c {
            b'N' => Some(Dir::North),
            b'S' => Some(Dir::South),
            b'E' => Some(Dir::East),
            b'W' => Some(Dir::West),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Room {
    /// ROOM_W * ROOM_H display chars.
    pub cells: Vec<char>,
    pub description: String,
    /// Destination room index (0-based) per direction.
    pub exits: [Option<usize>; 4],
}

impl Room {
    #[inline]
    pub fn cell2(&self, row: usize, col: usize) -> char {
        self.cells[row * ROOM_W + col]
    }

    #[inline]
    pub fn is_wall(&self, row: usize, col: usize) -> bool {
        self.cell2(row, col) == WALL
    }

    #[inline]
    pub fn exit(&self, d: Dir) -> Option<usize> {
        self.exits[d as usize]
    }
}

/// Parse `assets/maps.txt` into rooms.
pub fn parse_maps(text: &str) -> Vec<Room> {
    let mut rooms = Vec::with_capacity(NUM_ROOMS);
    let mut lines = text.lines().peekable();

    while let Some(line) = lines.next() {
        let line = line.trim_end_matches('\r');
        let rest = match line.strip_prefix("ROOM ") {
            Some(r) => r,
            None => continue,
        };
        // "<n> | <description>"
        let description = rest
            .split_once('|')
            .map(|(_, d)| d.trim().to_string())
            .unwrap_or_default();

        // Read 18 map rows (skip +---+ borders); pad/truncate each to 24 chars.
        let mut cells: Vec<char> = Vec::with_capacity(ROOM_W * ROOM_H);
        let mut got = 0;
        while got < ROOM_H {
            let l = match lines.next() {
                Some(l) => l.trim_end_matches('\r'),
                None => break,
            };
            if l.starts_with('+') {
                continue;
            }
            let inner = l.strip_prefix('|').unwrap_or(l);
            let inner = inner.strip_suffix('|').unwrap_or(inner);
            let mut row: Vec<char> = inner.chars().collect();
            row.resize(ROOM_W, ' ');
            row.truncate(ROOM_W);
            cells.extend(row);
            got += 1;
        }

        // Find the EXITS line (skip trailing border).
        let mut exits: [Option<usize>; 4] = [None; 4];
        for l in lines.by_ref() {
            let l = l.trim();
            if l.starts_with('+') {
                continue;
            }
            if let Some(ex) = l.strip_prefix("EXITS") {
                parse_exits(ex, &mut exits);
                break;
            }
            if l.is_empty() {
                break;
            }
        }
        rooms.push(Room { cells, description, exits });
    }
    rooms
}

fn parse_exits(s: &str, exits: &mut [Option<usize>; 4]) {
    for tok in s.split_whitespace() {
        let b = tok.as_bytes();
        if let Some(dir) = Dir::from_letter(b[0]) {
            if let Ok(n) = tok[1..].parse::<usize>() {
                if (1..=NUM_ROOMS).contains(&n) {
                    exits[dir as usize] = Some(n - 1);
                }
            }
        }
    }
}
