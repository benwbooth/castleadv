//! Graphical "DOS view": an SDL2 window that renders the shared 40×25 screen
//! buffer with the authentic IBM VGA 8x16 bitmap font (16×16 cells → 640×400,
//! the original 40-column text mode), scaled up. Blits the .bin glyphs directly
//! — no SDL_ttf. Font © VileR / int10h.org, CC BY-SA 4.0 (see assets/FONT_LICENSE).

use crate::cp437;
use crate::game::Game;
use crate::music::Audio;
use crate::screen::{self, Screen, COLS, ROWS};

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::PixelFormatEnum;
use std::time::{Duration, Instant};

const CELL_W: usize = 16;
const CELL_H: usize = 16;
const SCREEN_W: usize = COLS * CELL_W; // 640
const SCREEN_H: usize = ROWS * CELL_H; // 400
const SCALE: u32 = 2; // 1280×800 window

/// The bitmap font, generated from the int10h .FON by tools/gen_font.py.
static FONT_BIN: &[u8] = include_bytes!("../assets/font.bin");

/// CGA 16-colour palette (r, g, b).
const PALETTE: [(u8, u8, u8); 16] = [
    (0, 0, 0), (0, 0, 170), (0, 170, 0), (0, 170, 170),
    (170, 0, 0), (170, 0, 170), (170, 85, 0), (170, 170, 170),
    (85, 85, 85), (85, 85, 255), (85, 255, 85), (85, 255, 255),
    (255, 85, 85), (255, 85, 255), (255, 255, 85), (255, 255, 255),
];

struct Font {
    h: usize,
    bpr: usize,
    data: &'static [u8],
}
impl Font {
    fn load() -> Font {
        let w = FONT_BIN[0] as usize;
        let h = FONT_BIN[1] as usize;
        Font { h, bpr: w.div_ceil(8), data: &FONT_BIN[2..] }
    }
    #[inline]
    fn on(&self, idx: u8, row: usize, col: usize) -> bool {
        let o = idx as usize * self.h * self.bpr + row * self.bpr + col / 8;
        self.data[o] & (0x80 >> (col % 8)) != 0
    }
}

/// Blit a 40×25 screen into an RGB24 pixel buffer.
fn blit(px: &mut [u8], pitch: usize, scr: &Screen, font: &Font) {
    for r in 0..ROWS {
        for c in 0..COLS {
            let cell = scr.at(r, c);
            let idx = cp437::to_index(cell.ch);
            let (fr, fg, fb) = PALETTE[(cell.fg & 15) as usize];
            for gy in 0..CELL_H {
                let py = r * CELL_H + gy;
                for gx in 0..CELL_W {
                    let px_x = c * CELL_W + gx;
                    let o = py * pitch + px_x * 3;
                    let (rr, gg, bb) = if font.on(idx, gy, gx) { (fr, fg, fb) } else { (0, 0, 0) };
                    px[o] = rr;
                    px[o + 1] = gg;
                    px[o + 2] = bb;
                }
            }
        }
    }
}

#[derive(PartialEq)]
enum State {
    Title,
    Instructions,
    Play,
    End,
}

/// Run the game in the SDL window. Returns Ok when the window closes.
pub fn run(mut game: Game, audio: &Audio) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video
        .window("Castle Adventure", SCREEN_W as u32 * SCALE, SCREEN_H as u32 * SCALE)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
    let creator = canvas.texture_creator();
    let mut tex = creator
        .create_texture_streaming(PixelFormatEnum::RGB24, SCREEN_W as u32, SCREEN_H as u32)
        .map_err(|e| e.to_string())?;
    let font = Font::load();
    let mut pump = sdl.event_pump()?;

    let mut present = |canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
                       tex: &mut sdl2::render::Texture,
                       scr: &Screen|
     -> Result<(), String> {
        tex.with_lock(None, |px, pitch| blit(px, pitch, scr, &font))?;
        canvas.clear();
        canvas.copy(tex, None, None)?;
        canvas.present();
        Ok(())
    };

    let mut state = State::Title;
    let mut cmd = String::new();
    let mut high = 0i32;
    let mut new_high = false;
    audio.intro();
    let mut last_tick = Instant::now();
    const TICK: Duration = Duration::from_millis(450);

    'main: loop {
        // Draw the current state's screen.
        let scr = match state {
            State::Title => screen::compose_title(),
            State::Instructions => screen::compose_instructions(),
            State::Play => screen::compose(&game, &cmd, !cmd.is_empty()),
            State::End => screen::compose_endgame(&game, high, new_high),
        };
        present(&mut canvas, &mut tex, &scr)?;

        // Input (wait briefly so idle monster ticks still happen in Play).
        if let Some(ev) = pump.wait_event_timeout(60) {
            match ev {
                Event::Quit { .. } => break 'main,
                Event::KeyDown { keycode: Some(k), .. } => match state {
                    State::Title => match k {
                        Keycode::P | Keycode::Return => state = State::Play,
                        Keycode::I => state = State::Instructions,
                        Keycode::Q | Keycode::Escape => break 'main,
                        _ => {}
                    },
                    State::Instructions => state = State::Title,
                    State::Play => {
                        handle_play_key(&mut game, &mut cmd, k, audio);
                        if game.over.is_some() {
                            let prev = crate::read_highscore();
                            new_high = game.score > prev;
                            high = if new_high {
                                crate::write_highscore(game.score);
                                game.score
                            } else {
                                prev
                            };
                            state = State::End;
                        }
                    }
                    State::End => break 'main,
                },
                _ => {}
            }
        }

        // Real-time monster movement while playing.
        if state == State::Play && last_tick.elapsed() >= TICK {
            game.tick();
            if let Some(s) = game.sfx.take() {
                audio.cue(s); // monster-strike / hurt cues during idle chasing
            }
            last_tick = Instant::now();
            if game.over.is_some() {
                let prev = crate::read_highscore();
                new_high = game.score > prev;
                high = if new_high { crate::write_highscore(game.score); game.score } else { prev };
                state = State::End;
            }
        }
    }
    Ok(())
}

fn handle_play_key(game: &mut Game, cmd: &mut String, k: Keycode, audio: &Audio) {
    if !cmd.is_empty() {
        // Command-entry mode.
        match k {
            Keycode::Return => {
                let line = std::mem::take(cmd);
                game.command(&line);
            }
            Keycode::Backspace => {
                cmd.pop();
                if cmd.is_empty() {
                    cmd.push(' '); // keep a space so we stay in entry mode until Esc
                }
            }
            Keycode::Escape => cmd.clear(),
            _ => {
                if let Some(ch) = key_char(k) {
                    cmd.push(ch.to_ascii_uppercase());
                }
            }
        }
        if let Some(s) = game.sfx.take() {
            audio.cue(s); // command cues (GET pickup, PLAY HARP, victory)
        }
        return;
    }
    match k {
        Keycode::Up => { game.step(-1, 0); }
        Keycode::Down => { game.step(1, 0); }
        Keycode::Left => { game.step(0, -1); }
        Keycode::Right => { game.step(0, 1); }
        Keycode::Home => { game.step(-1, -1); }
        Keycode::PageUp => { game.step(-1, 1); }
        Keycode::End => { game.step(1, -1); }
        Keycode::PageDown => { game.step(1, 1); }
        _ => {
            if let Some(ch) = key_char(k) {
                if ch.is_ascii_alphabetic() {
                    cmd.push(ch.to_ascii_uppercase());
                }
            }
        }
    }
    if let Some(s) = game.sfx.take() {
        audio.cue(s);
    }
}

fn key_char(k: Keycode) -> Option<char> {
    if k == Keycode::Space {
        return Some(' ');
    }
    // Keycode::name() is "A".."Z" for letter keys, "0".."9" for digits, etc.
    let name = k.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}
