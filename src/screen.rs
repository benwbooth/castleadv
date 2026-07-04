//! Shared 40×25 screen buffer — the original ran in DOS 40×25 text mode (the
//! 640×400 title screenshot is 16×16 char cells). Both frontends render this
//! same grid: the terminal writes it with ANSI, the SDL "DOS view" draws each
//! cell with the CP437 font. Keeping one buffer keeps the two views identical.

use crate::game::{Game, Loc, PLAYER_GLYPH};
use crate::rooms::{ROOM_H, ROOM_W};

pub const COLS: usize = 40;
pub const ROWS: usize = 25;

/// Where the 24×18 room grid sits on the 40×25 screen (centered horizontally).
const ROOM_ORIGIN_ROW: usize = 1;
const ROOM_ORIGIN_COL: usize = (COLS - ROOM_W) / 2; // 8

/// A CGA-ish attribute per cell (0..15 foreground). Default light-grey (7).
#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: char,
    pub fg: u8,
}

pub struct Screen {
    pub cells: [Cell; COLS * ROWS],
}

impl Screen {
    fn blank() -> Screen {
        Screen { cells: [Cell { ch: ' ', fg: 7 }; COLS * ROWS] }
    }

    #[inline]
    pub fn at(&self, row: usize, col: usize) -> Cell {
        self.cells[row * COLS + col]
    }

    fn put(&mut self, row: usize, col: usize, ch: char, fg: u8) {
        if row < ROWS && col < COLS {
            self.cells[row * COLS + col] = Cell { ch, fg };
        }
    }

    fn text(&mut self, row: usize, col: usize, s: &str, fg: u8) {
        for (i, ch) in s.chars().enumerate() {
            self.put(row, col + i, ch, fg);
        }
    }

    fn center(&mut self, row: usize, s: &str, fg: u8) {
        let w = s.chars().count();
        let col = COLS.saturating_sub(w) / 2;
        self.text(row, col, s, fg);
    }
}

/// The title-screen castle, from CASTLE.EXE's title routine (see main.rs notes).
pub const CASTLE_ART: [&str; 19] = [
    "    █ █ █ █                 █ █ █ █",
    "    ▓▓▓▓▓▓▓                 ▓▓▓▓▓▓▓",
    "     ▓▓▓▓▓                   ▓▓▓▓▓",
    "     ▓▓▓▓▓ ▄▄ ▄▄ ▄▄ ▄▄ ▄▄ ▄▄ ▓▓▓▓▓",
    "     ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "     ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "     ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓█████▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓█┼┼┼█▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓█┼┼┼█▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓█┼┼┼█▓▓▓▓▓▓▓▓▓▓",
    "       ▓▓▓▓▓▓▓▓▓▓█┼┼┼█▓▓▓▓▓▓▓▓▓▓",
    "_______________________________________",
];

/// Instructions text, verbatim from CASTLE.EXE (~0x106f5).
pub const INSTRUCTIONS: &[&str] = &[
    "You are trapped in a deserted Castle",
    "and must escape. It is rumored that the",
    "castle is full of treasures. Can you",
    "find them all?",
    "",
    "Use the arrow keys to move your man",
    "around the rooms. Run into a visible",
    "item to pick it up; for a hidden item",
    "use GET. Attack monsters by running",
    "into them, but only with a weapon.",
    "",
    "Most two-word commands work: LOOK, GET,",
    "DROP, OPEN, WAVE, SHOW, PLAY, READ,",
    "WEAR, SAVE, LOAD, QUIT ...",
    "83 rooms & 13 treasures. Look at",
    "everything carefully!",
];

/// Instructions screen.
pub fn compose_instructions() -> Screen {
    let mut s = Screen::blank();
    s.center(0, "CASTLE ADVENTURE", 14);
    for (i, line) in INSTRUCTIONS.iter().enumerate() {
        s.text(2 + i, 1, line, 7);
    }
    s.center(24, "- press any key -", 8);
    s
}

/// Title screen: castle + prompt.
pub fn compose_title() -> Screen {
    let mut s = Screen::blank();
    s.center(0, "Castle Adventure", 14);
    for (i, row) in CASTLE_ART.iter().enumerate() {
        s.text(1 + i, 0, row, 15);
    }
    s.center(22, "P=Play   I=Instructions   Q=Quit", 11);
    s
}

/// Endgame report screen.
pub fn compose_endgame(game: &Game, high: i32, new_high: bool) -> Screen {
    use crate::game::PERFECT_SCORE;
    let mut s = Screen::blank();
    if game.over == Some(true) {
        s.text(2, 2, "You've Escaped the Castle!", 10);
    } else {
        s.text(2, 2, "You have failed to Escape!", 12);
    }
    let tr = game.collected_treasures();
    let mo = game.killed_monsters();
    s.text(4, 2, "Treasures collected:", 14);
    s.text(5, 4, if tr.is_empty() { "NONE" } else { "" }, 7);
    let tj = tr.join(", ");
    if !tr.is_empty() { s.text(5, 4, &tj[..tj.len().min(36)], 7); }
    s.text(7, 2, "Monsters killed:", 14);
    let mj = mo.join(", ");
    s.text(8, 4, if mo.is_empty() { "NONE" } else { &mj[..mj.len().min(36)] }, 7);
    s.text(10, 2, &format!("Your Score: {}  (1550 perfect)", game.score), 15);
    if game.score >= PERFECT_SCORE {
        s.text(11, 2, "   PERFECT!", 14);
    }
    if new_high {
        s.text(13, 2, &format!("New High Score! ({})", high), 11);
    } else {
        s.text(13, 2, &format!("High Score: {}", high), 7);
    }
    s.center(24, "- press any key -", 8);
    s
}

/// Build the full 40×25 screen for the current game state.
pub fn compose(game: &Game, cmd: &str, cmd_mode: bool) -> Screen {
    let mut s = Screen::blank();

    // Title bar.
    s.center(0, "CASTLE ADVENTURE", 14); // yellow

    // Room grid with items, monsters, then the player overlaid.
    let room = game.room();
    let mut grid: Vec<char> = room.cells.clone();
    for (i, d) in game.item_defs.iter().enumerate() {
        let st = &game.items[i];
        if st.loc == Loc::Room(game.current) && st.found {
            grid[d.row * ROOM_W + d.col] = d.glyph;
        }
    }
    for (i, d) in game.monster_defs.iter().enumerate() {
        let m = &game.monsters[i];
        if m.alive && m.room == game.current {
            grid[m.row * ROOM_W + m.col] = d.glyph;
        }
    }
    grid[game.prow * ROOM_W + game.pcol] = PLAYER_GLYPH;
    for r in 0..ROOM_H {
        for c in 0..ROOM_W {
            let ch = grid[r * ROOM_W + c];
            let fg = if r == game.prow && c == game.pcol { 15 } else { 7 };
            s.put(ROOM_ORIGIN_ROW + r, ROOM_ORIGIN_COL + c, ch, fg);
        }
    }

    // Status line + description + message + input, below the room (rows 20-24).
    s.text(20, 0, &format!("Room {:<3} HP {:>3} Score {}", game.current + 1, game.hp, game.score), 11);

    // Wrap the message across the bottom text rows (21-23).
    let mut r = 21;
    for line in wrap(&game.message, COLS) {
        if r > 23 { break; }
        s.text(r, 0, &line, 10); // green-ish
        r += 1;
    }

    // Bottom line: command entry, or a hint.
    if cmd_mode {
        s.text(24, 0, &format!("> {}", cmd), 15);
    } else {
        s.text(24, 0, "arrows=move  type a command  Ctrl-C=quit", 8);
    }
    s
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.chars().count() + word.len() + 1 > width && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
