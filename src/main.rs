mod cp437;
mod data;
mod dos;
mod game;
mod music;
mod rooms;
mod screen;
mod terminal;

use game::{Game, PERFECT_SCORE};
use rooms::{Dir, ROOM_H, ROOM_W};
use terminal::{Key, Terminal};

// Editable game data. Embedded as defaults; an external file under ./assets
// (or $CASTLE_DATA) overrides it so the game can be modded without rebuilding.
const MAPS_TXT: &str = include_str!("../assets/maps.txt");
const ITEMS_TXT: &str = include_str!("../assets/items.txt");
const MONSTERS_TXT: &str = include_str!("../assets/monsters.txt");

fn load_text(name: &str, embedded: &'static str) -> String {
    let base = std::env::var("CASTLE_DATA").unwrap_or_else(|_| "assets".into());
    let path = std::path::Path::new(&base).join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|_| embedded.to_string())
}

fn load_world() -> (Vec<rooms::Room>, Vec<data::ItemDef>, Vec<data::MonsterDef>) {
    (
        rooms::parse_maps(&load_text("maps.txt", MAPS_TXT)),
        data::load_items(&load_text("items.txt", ITEMS_TXT)),
        data::load_monsters(&load_text("monsters.txt", MONSTERS_TXT)),
    )
}

/// CGA colour index (0..15) -> ANSI SGR foreground code.
fn cga(fg: u8) -> &'static str {
    match fg {
        0 => "30", 1 => "34", 2 => "32", 3 => "36", 4 => "31", 5 => "35", 6 => "33", 7 => "37",
        8 => "90", 9 => "94", 10 => "92", 11 => "96", 12 => "91", 13 => "95", 14 => "93", _ => "97",
    }
}

/// Render the shared 40×25 screen buffer to the terminal.
fn render(term: &mut Terminal, game: &Game, cmd: &str, cmd_mode: bool) {
    let scr = screen::compose(game, cmd, cmd_mode);
    let mut out = String::new();
    for r in 0..screen::ROWS {
        out.push_str(&format!("\x1b[{};1H", r + 1));
        let mut cur_fg = 255u8;
        for c in 0..screen::COLS {
            let cell = scr.at(r, c);
            if cell.fg != cur_fg {
                out.push_str("\x1b[");
                out.push_str(cga(cell.fg));
                out.push('m');
                cur_fg = cell.fg;
            }
            out.push(cell.ch);
        }
        out.push_str("\x1b[K");
    }
    out.push_str("\x1b[0m");
    term.write(&out);
    term.flush();
}

/// Render a room's graphic to stdout with a Unicode border (non-interactive
/// debug aid): `castle_adventure --dump <room>`.
fn dump_room(n: usize) {
    let rooms = rooms::parse_maps(&load_text("maps.txt", MAPS_TXT));
    let room = &rooms[n.min(rooms::NUM_ROOMS - 1)];
    println!("Room {} — {}", n + 1, room.description);
    println!("+{}+", "-".repeat(ROOM_W));
    for y in 0..ROOM_H {
        let line: String = (0..ROOM_W).map(|x| room.cell2(y, x)).collect();
        println!("|{}|", line);
    }
    println!("+{}+", "-".repeat(ROOM_W));
    let ex: Vec<String> = [Dir::North, Dir::South, Dir::East, Dir::West]
        .iter()
        .filter_map(|&d| room.exit(d).map(|r| format!("{:?}->room {}", d, r + 1)))
        .collect();
    println!("exits: {}", ex.join(", "));
}

// ---- high-score persistence (original keeps it in CASTLE.RAN) -------------
fn highscore_path() -> std::path::PathBuf {
    let dir = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&dir).join(".castle_highscore")
}
pub fn read_highscore() -> i32 {
    std::fs::read_to_string(highscore_path())
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}
pub fn write_highscore(v: i32) {
    let _ = std::fs::write(highscore_path(), v.to_string());
}

/// The title-screen castle, transcribed exactly from the draw sequence in
/// CASTLE.EXE's title routine (~0x9793): the routine prints these row strings
/// (DS:0x27c4..) via PLAY-line routine 0x2d8d, repeating the wall rows to build
/// the body — full wall ×3, narrow wall ×6, gate ×4. Unicode ≡ original CP437:
/// ▓=0xB2 walls, █=0xDB gate arch, ▄=0xDC crenellations, ┼=0xC5 portcullis.
const CASTLE_ART: [&str; 19] = [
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

/// The instructions text, verbatim from CASTLE.EXE (~0x106f5).
const INSTRUCTIONS: &[&str] = &[
    "You are trapped in a deserted Castle",
    "and you must escape. It is rumored that",
    "the  castle is  full of treasures.  Can",
    "you find them all?",
    "",
    "Use the cursor keypad to move your man",
    "around the rooms.  To pick up a visible",
    "item,  just run into it.  To pick up an",
    "item not displayed  on  the screen, use",
    "the command  GET.  To  attack  monsters",
    "just  run  into  them,  but only if you",
    "have a weapon. The computer accepts most",
    "two word commands. There are 83 rooms &",
    "13 treasures.  To  see the High Score ,",
    "look at the wall in the courtyard.",
    " one hint: Look at everything carefully!",
    "",
    " To save a game type   SAVE filename",
    " To load a game type   LOAD filename",
];

/// Title screen with the authentic castle + intro tune. Returns false to quit.
fn intro_screen(term: &mut Terminal, audio: &music::Audio) -> std::io::Result<bool> {
    audio.intro();
    loop {
        term.clear();
        // "Castle Adventure" title, then the castle (as the original draws it).
        term.goto(1, 13);
        term.write("\x1b[1;33mCastle Adventure\x1b[0m");
        for (i, row) in CASTLE_ART.iter().enumerate() {
            term.goto(2 + i, 1);
            term.write(&format!("\x1b[1;37m{}\x1b[0m", row));
        }
        term.goto(23, 5);
        term.write("\x1b[1mP\x1b[0m=Play  \x1b[1mI\x1b[0m=Instructions  \x1b[1mQ\x1b[0m=Quit");
        term.flush();
        match Terminal::read_key()? {
            Key::Char('p') | Key::Char('P') | Key::Enter => return Ok(true),
            Key::Char('q') | Key::Char('Q') | Key::Esc => return Ok(false),
            Key::Char('i') | Key::Char('I') => {
                term.clear();
                term.goto(1, 3);
                term.write("\x1b[1;33m═══ CASTLE ═══\x1b[0m");
                for (i, line) in INSTRUCTIONS.iter().enumerate() {
                    term.goto(3 + i, 3);
                    term.write(line);
                }
                term.goto(3 + INSTRUCTIONS.len() + 1, 3);
                term.write("\x1b[2m- Press any key to continue -\x1b[0m");
                term.flush();
                let _ = Terminal::read_key()?;
            }
            _ => {}
        }
    }
}

/// Endgame report: escaped/failed, treasures, monsters, score, PERFECT check.
fn endgame_screen(term: &mut Terminal, game: &Game, high: i32, new_high: bool,
                  keys: &std::sync::mpsc::Receiver<Key>) -> std::io::Result<()> {
    term.clear();
    let won = game.over == Some(true);
    term.goto(2, 2);
    if won {
        term.write("\x1b[1;32mYou've Escaped the Castle!\x1b[0m");
    } else {
        term.write("\x1b[1;31mYou have failed to Escape!\x1b[0m");
    }
    let tr = game.collected_treasures();
    let mo = game.killed_monsters();
    term.goto(4, 2);
    term.write("You collected these Treasures:");
    term.goto(5, 4);
    term.write(if tr.is_empty() { "NONE".into() } else { tr.join(", ") }.as_str());
    term.goto(7, 2);
    term.write("You killed these Monsters:");
    term.goto(8, 4);
    term.write(if mo.is_empty() { "NONE".into() } else { mo.join(", ") }.as_str());
    term.goto(10, 2);
    term.write(&format!("\x1b[1mYour Score: {}\x1b[0m  (1550 perfect)", game.score));
    if game.score >= PERFECT_SCORE {
        term.goto(11, 2);
        term.write("\x1b[1;33m   PERFECT!\x1b[0m");
    }
    term.goto(13, 2);
    if new_high {
        term.write(&format!("\x1b[1;36mNew High Score! ({})\x1b[0m", high));
    } else {
        term.write(&format!("High Score: {}", high));
    }
    term.goto(15, 2);
    term.write("\x1b[2m- Press any key -\x1b[0m");
    term.flush();
    // Read from the shared input channel (the reader thread still owns stdin).
    let _ = keys.recv();
    Ok(())
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--audiotest") {
        let audio = music::Audio::new();
        let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n));
        eprintln!("thud (bump)...");        audio.thud();    ms(500);
        eprintln!("footstep...");           audio.footstep(); ms(400);
        eprintln!("dark...");               audio.dark();    ms(500);
        eprintln!("hit a monster...");      audio.hit();     ms(500);
        eprintln!("hurt (struck!)...");     audio.hurt();    ms(700);
        eprintln!("done (command ok)...");  audio.done();    ms(500);
        eprintln!("pickup jingle...");      audio.pickup();  ms(800);
        eprintln!("harp jingle...");        audio.harp();    ms(2500);
        eprintln!("victory fanfare...");    audio.victory(); ms(4000);
        eprintln!("intro tune...");         audio.intro();   ms(5000);
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("--dump") {
        let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
        dump_room(n.saturating_sub(1));
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("--dos") {
        // Graphical DOS view (SDL2 window with the bitmap font).
        let (rooms, item_defs, monster_defs) = load_world();
        let game = Game::new(rooms, item_defs, monster_defs);
        let audio = music::Audio::new();
        return dos::run(game, &audio)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
    }
    if args.get(1).map(String::as_str) == Some("--screen") {
        // Print the composed 40x25 screen as plain text (layout check).
        let (rooms, item_defs, monster_defs) = load_world();
        let g = Game::new(rooms, item_defs, monster_defs);
        let scr = screen::compose(&g, "", false);
        println!("+{}+", "-".repeat(screen::COLS));
        for r in 0..screen::ROWS {
            let line: String = (0..screen::COLS).map(|c| scr.at(r, c).ch).collect();
            println!("|{}|", line);
        }
        println!("+{}+", "-".repeat(screen::COLS));
        return Ok(());
    }

    let (rooms, item_defs, monster_defs) = load_world();
    let mut game = Game::new(rooms, item_defs, monster_defs);
    let audio = music::Audio::new();
    let mut term = Terminal::new()?;

    if !intro_screen(&mut term, &audio)? {
        return Ok(());
    }

    // Read keys on a background thread so the main loop can tick monsters in
    // real time (the original moves them on a timer, @0x48b8).
    let (tx, rx) = std::sync::mpsc::channel::<Key>();
    std::thread::spawn(move || {
        while let Ok(k) = Terminal::read_key() {
            if tx.send(k).is_err() {
                break;
            }
        }
    });
    // How often monsters advance while you idle (the original ticks on a fast
    // real-time counter; this is a playable approximation).
    const TICK: std::time::Duration = std::time::Duration::from_millis(450);

    let mut cmd = String::new();
    let mut cmd_mode = false;
    render(&mut term, &game, &cmd, cmd_mode);
    loop {
        let key = match rx.recv_timeout(TICK) {
            Ok(k) => Some(k),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(_) => break, // input thread gone
        };
        let key = match key {
            Some(k) => k,
            None => {
                // Idle tick: monsters chase (and may strike the player).
                game.tick();
                if let Some(s) = game.sfx.take() {
                    audio.cue(s);
                }
                if game.over.is_some() {
                    break;
                }
                render(&mut term, &game, &cmd, cmd_mode);
                continue;
            }
        };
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
                Key::Up => { game.step(-1, 0); }
                Key::Down => { game.step(1, 0); }
                Key::Left => { game.step(0, -1); }
                Key::Right => { game.step(0, 1); }
                Key::UpLeft => { game.step(-1, -1); }
                Key::UpRight => { game.step(-1, 1); }
                Key::DownLeft => { game.step(1, -1); }
                Key::DownRight => { game.step(1, 1); }
                Key::Char(c) if c.is_ascii_alphabetic() => {
                    cmd_mode = true;
                    cmd.push(c.to_ascii_uppercase());
                }
                _ => {}
            }
            // Monsters also advance a step whenever the player acts.
            game.tick();
        }
        // Play whatever cue the action produced (bump, footstep, pickup, harp,
        // victory) — set on game.sfx by step()/command().
        if let Some(s) = game.sfx.take() {
            audio.cue(s);
        }
        if game.over.is_some() {
            break;
        }
        render(&mut term, &game, &cmd, cmd_mode);
    }

    // High score, then the endgame report.
    let prev_high = read_highscore();
    let new_high = game.score > prev_high;
    let high = if new_high {
        write_highscore(game.score);
        game.score
    } else {
        prev_high
    };
    endgame_screen(&mut term, &game, high, new_high, &rx)?;

    drop(term);
    match game.over {
        Some(true) => println!("You escaped the castle!  Final score: {} / {}", game.score, PERFECT_SCORE),
        _ => println!("Final score: {} / {}", game.score, PERFECT_SCORE),
    }
    Ok(())
}
