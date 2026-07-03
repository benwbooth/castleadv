//! Parser for CASTLE.RAN — the original random-access room database.
//!
//! 83 records of 575 bytes each:
//!   [0..432)   room graphic, 24 cols x 18 rows of CP437 bytes
//!   [432..575) description text (space-padded) followed by exit codes
//!
//! Exit codes are `<dir><room>` pairs, e.g. `N7S2E5W4`, where `<room>` is a
//! 1-based game room number (record index + 1).

pub const ROOM_W: usize = 24;
pub const ROOM_H: usize = 18;
pub const GRAPH_LEN: usize = ROOM_W * ROOM_H; // 432
pub const REC_LEN: usize = 575;
pub const NUM_ROOMS: usize = 83;

/// A wall/floor cell classification used for movement.
pub const WALL_BYTE: u8 = 0xB2; // ▓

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
    /// 24x18 CP437 bytes.
    pub cells: [u8; GRAPH_LEN],
    /// Free-text description (trimmed of trailing pad + exit codes).
    pub description: String,
    /// Destination *record index* (0-based) per direction, if an exit exists.
    pub exits: [Option<usize>; 4], // indexed by Dir as usize
}

impl Room {
    #[inline]
    pub fn cell(&self, x: usize, y: usize) -> u8 {
        self.cells[y * ROOM_W + x]
    }

    /// Row/column accessor (row 0..18, col 0..24).
    #[inline]
    pub fn cell2(&self, row: usize, col: usize) -> u8 {
        self.cells[row * ROOM_W + col]
    }

    #[inline]
    pub fn exit(&self, d: Dir) -> Option<usize> {
        self.exits[d as usize]
    }
}

/// Parse the embedded CASTLE.RAN bytes into 83 rooms.
pub fn parse(data: &[u8]) -> Vec<Room> {
    let mut rooms = Vec::with_capacity(NUM_ROOMS);
    for i in 0..NUM_ROOMS {
        let rec = &data[i * REC_LEN..(i + 1) * REC_LEN];
        let mut cells = [b' '; GRAPH_LEN];
        cells.copy_from_slice(&rec[..GRAPH_LEN]);

        let tail = &rec[GRAPH_LEN..]; // 143 bytes: text + exits
        let (description, exits) = parse_tail(tail);
        rooms.push(Room {
            cells,
            description,
            exits,
        });
    }
    rooms
}

/// The tail holds description text then a run of `<dir><digits>` exit codes.
fn parse_tail(tail: &[u8]) -> (String, [Option<usize>; 4]) {
    let mut exits: [Option<usize>; 4] = [None; 4];

    // Scan the whole tail for exit-code pairs. Exit codes are the only place a
    // capital N/S/E/W is immediately followed by a digit, so this is safe even
    // though the codes are embedded amid trailing spaces.
    let mut i = 0;
    let mut first_exit: Option<usize> = None;
    while i < tail.len() {
        if let Some(dir) = Dir::from_letter(tail[i]) {
            if i + 1 < tail.len() && tail[i + 1].is_ascii_digit() {
                // read the number
                let mut j = i + 1;
                let mut n = 0usize;
                while j < tail.len() && tail[j].is_ascii_digit() {
                    n = n * 10 + (tail[j] - b'0') as usize;
                    j += 1;
                }
                if (1..=NUM_ROOMS).contains(&n) {
                    exits[dir as usize] = Some(n - 1); // 1-based -> record index
                    if first_exit.is_none() {
                        first_exit = Some(i);
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }

    // Description = everything before the first exit code, collapsed.
    let text_end = first_exit.unwrap_or(tail.len());
    let raw: String = tail[..text_end].iter().map(|&b| crate::cp437::glyph(b)).collect();
    let description = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (description, exits)
}
