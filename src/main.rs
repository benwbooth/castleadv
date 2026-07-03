mod cp437;
mod data;
mod game;
mod rooms;
mod terminal;

use game::{Game, PLAYER_GLYPH, PLAYER_MAX_HP, PERFECT_SCORE};
use rooms::{Dir, ROOM_H, ROOM_W};
use terminal::{Key, Terminal};
use data::{ITEMS, MONSTERS};
use game::Loc;

/// The original room database, embedded so the map is byte-for-byte authentic.
static CASTLE_RAN: &[u8] = include_bytes!("../assets/CASTLE.RAN");

const ORIGIN_ROW: usize = 2; // 1-based screen row of the room's top edge
const ORIGIN_COL: usize = 3; // 1-based screen col of the room's left edge

fn render(term: &mut Terminal, game: &Game, cmd: &str, cmd_mode: bool) {
    term.clear();
    term.goto(1, ORIGIN_COL);
    term.write("\x1b[1;33m═══ CASTLE ADVENTURE ═══\x1b[0m");

    // Compose the room grid, overlaying items, monsters, then the player.
    let room = game.room();
    let mut grid: Vec<char> = (0..ROOM_H * ROOM_W).map(|k| cp437::glyph(room.cells[k])).collect();
    for (i, d) in ITEMS.iter().enumerate() {
        let s = &game.items[i];
        if s.loc == Loc::Room(game.current) && s.found {
            grid[d.row * ROOM_W + d.col] = cp437::glyph(d.glyph);
        }
    }
    for (i, d) in MONSTERS.iter().enumerate() {
        let m = &game.monsters[i];
        if m.alive && m.room == game.current {
            grid[m.row * ROOM_W + m.col] = cp437::glyph(d.glyph);
        }
    }
    grid[game.prow * ROOM_W + game.pcol] = PLAYER_GLYPH;

    let mut frame = String::new();
    for y in 0..ROOM_H {
        frame.push_str(&format!("\x1b[{};{}H", ORIGIN_ROW + y, ORIGIN_COL));
        for x in 0..ROOM_W {
            frame.push(grid[y * ROOM_W + x]);
        }
    }
    term.write(&frame);

    // Side panel: room #, HP/score, description, inventory.
    let pc = ORIGIN_COL + ROOM_W + 3;
    term.goto(ORIGIN_ROW, pc);
    term.write(&format!("\x1b[1mRoom {}\x1b[0m", game.current + 1));
    term.goto(ORIGIN_ROW + 1, pc);
    term.write(&format!("HP {:>3}/{}   Score {}", game.hp, PLAYER_MAX_HP, game.score));
    let mut row = ORIGIN_ROW + 3;
    for line in wrap(&room.description, 34) {
        term.goto(row, pc);
        term.write(&line);
        row += 1;
    }
    row += 1;
    term.goto(row, pc);
    let inv = game.inventory();
    term.write(&format!("\x1b[2mCarrying: {}\x1b[0m",
        if inv.is_empty() { "nothing".to_string() } else { inv.join(", ") }));

    // Message + command line at the bottom.
    let bottom = ORIGIN_ROW + ROOM_H + 1;
    term.goto(bottom, ORIGIN_COL);
    term.write(&format!("\x1b[36m{}\x1b[0m\x1b[K", game.message));
    term.goto(bottom + 1, ORIGIN_COL);
    if cmd_mode {
        term.write(&format!("> {}\x1b[K", cmd));
    } else {
        term.write("\x1b[2mMove: arrows + Home/End/PgUp/PgDn (diagonals) · type a command · Ctrl-C quit\x1b[0m\x1b[K");
    }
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

    let mut cmd = String::new();
    let mut cmd_mode = false;
    render(&mut term, &game, &cmd, cmd_mode);
    loop {
        let key = term.read_key()?;
        if cmd_mode {
            match key {
                Key::Enter => {
                    game.command(&cmd);
                    cmd.clear();
                    cmd_mode = false;
                }
                Key::Backspace => {
                    cmd.pop();
                }
                Key::Esc => {
                    cmd.clear();
                    cmd_mode = false;
                }
                Key::Char(c) if !c.is_control() => cmd.push(c),
                _ => {}
            }
        } else {
            match key {
                Key::Up => game.step(-1, 0),
                Key::Down => game.step(1, 0),
                Key::Left => game.step(0, -1),
                Key::Right => game.step(0, 1),
                Key::UpLeft => game.step(-1, -1),
                Key::UpRight => game.step(-1, 1),
                Key::DownLeft => game.step(1, -1),
                Key::DownRight => game.step(1, 1),
                Key::Char(c) if c.is_ascii_alphabetic() => {
                    cmd_mode = true;
                    cmd.push(c.to_ascii_uppercase());
                }
                _ => {}
            }
        }
        if game.over.is_some() {
            render(&mut term, &game, &cmd, cmd_mode);
            break;
        }
        render(&mut term, &game, &cmd, cmd_mode);
    }

    // Leave the alternate screen and print a parting line.
    drop(term);
    match game.over {
        Some(true) => println!("You escaped the castle!  Final score: {} / {}", game.score, PERFECT_SCORE),
        _ => println!("{}\nFinal score: {} / {}", game.message, game.score, PERFECT_SCORE),
    }
    Ok(())
}
