mod cp437;
mod data;
mod game;
mod rooms;
mod terminal;

use game::{Game, PLAYER_GLYPH};
use rooms::{Dir, ROOM_H, ROOM_W};
use terminal::{Key, Terminal};

/// The original room database, embedded so the map is byte-for-byte authentic.
static CASTLE_RAN: &[u8] = include_bytes!("../assets/CASTLE.RAN");

const ORIGIN_ROW: usize = 2; // 1-based screen row of the room's top edge
const ORIGIN_COL: usize = 3; // 1-based screen col of the room's left edge

fn render(term: &mut Terminal, game: &Game) {
    term.clear();

    // Title bar.
    term.goto(1, ORIGIN_COL);
    term.write("\x1b[1;33m== CASTLE ADVENTURE ==\x1b[0m");

    // Room graphic.
    let room = game.room();
    let mut frame = String::new();
    for y in 0..ROOM_H {
        frame.push_str(&format!("\x1b[{};{}H", ORIGIN_ROW + y, ORIGIN_COL));
        for x in 0..ROOM_W {
            let ch = if x == game.px && y == game.py {
                PLAYER_GLYPH
            } else {
                cp437::glyph(room.cell(x, y))
            };
            frame.push(ch);
        }
    }
    term.write(&frame);

    // Side panel: room number + description.
    let panel_col = ORIGIN_COL + ROOM_W + 3;
    term.goto(ORIGIN_ROW, panel_col);
    term.write(&format!("\x1b[1mRoom {}\x1b[0m", game.current + 1));
    // Wrap the description into the panel.
    let mut row = ORIGIN_ROW + 2;
    for line in wrap(&room.description, 32) {
        term.goto(row, panel_col);
        term.write(&line);
        row += 1;
    }

    // Message + controls at the bottom.
    let bottom = ORIGIN_ROW + ROOM_H + 1;
    term.goto(bottom, ORIGIN_COL);
    term.write("\x1b[36m");
    term.write(&game.message);
    term.write("\x1b[0m");
    term.goto(bottom + 1, ORIGIN_COL);
    term.write("\x1b[2mArrows: move   q: quit\x1b[0m");

    term.flush();
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if cur.len() + word.len() + 1 > width && !cur.is_empty() {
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

/// Render a room's graphic to stdout with a Unicode border (non-interactive
/// debug aid): `castle_adventure --dump <room>`.
fn dump_room(n: usize) {
    let rooms = rooms::parse(CASTLE_RAN);
    let room = &rooms[n.min(rooms::NUM_ROOMS - 1)];
    println!("Room {} — {}", n + 1, room.description);
    println!("+{}+", "-".repeat(ROOM_W));
    for y in 0..ROOM_H {
        let line: String = (0..ROOM_W).map(|x| cp437::glyph(room.cell(x, y))).collect();
        println!("|{}|", line);
    }
    println!("+{}+", "-".repeat(ROOM_W));
    let ex: Vec<String> = [Dir::North, Dir::South, Dir::East, Dir::West]
        .iter()
        .filter_map(|&d| room.exit(d).map(|r| format!("{:?}->room {}", d, r + 1)))
        .collect();
    println!("exits: {}", ex.join(", "));
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--dump") {
        let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
        dump_room(n.saturating_sub(1));
        return Ok(());
    }

    let rooms = rooms::parse(CASTLE_RAN);
    let mut game = Game::new(rooms);
    let mut term = Terminal::new()?;

    render(&mut term, &game);
    loop {
        match term.read_key()? {
            Key::Up => game.step(Dir::North),
            Key::Down => game.step(Dir::South),
            Key::Left => game.step(Dir::West),
            Key::Right => game.step(Dir::East),
            Key::Char('q') | Key::Esc => break,
            _ => continue,
        }
        render(&mut term, &game);
    }
    Ok(())
}
