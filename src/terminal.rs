//! Minimal terminal driver using raw ANSI/xterm escape sequences.
//! Raw mode is toggled via `stty`; no external crates.

use std::io::{self, Read, Write};
use std::process::Command;

pub struct Terminal {
    out: io::Stdout,
    saved_stty: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    // Diagonals (numeric-keypad corners = the original's movement keys).
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
    Enter,
    Backspace,
    Esc,
    Char(char),
}

impl Terminal {
    pub fn new() -> io::Result<Terminal> {
        // Save current tty settings so we can restore them on exit.
        let saved = Command::new("stty")
            .arg("-g")
            .stdin(std::process::Stdio::inherit())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

        // Raw mode, no echo.
        let _ = Command::new("stty")
            .args(["raw", "-echo"])
            .stdin(std::process::Stdio::inherit())
            .status();

        let mut t = Terminal {
            out: io::stdout(),
            saved_stty: saved,
        };
        // Alternate screen, hide cursor, resize to the original's 40x25, clear.
        t.write("\x1b[?1049h\x1b[?25l\x1b[8;25;40t\x1b[2J");
        t.flush();
        Ok(t)
    }

    pub fn write(&mut self, s: &str) {
        let _ = self.out.write_all(s.as_bytes());
    }

    pub fn flush(&mut self) {
        let _ = self.out.flush();
    }

    /// Move cursor to 1-based (row, col).
    pub fn goto(&mut self, row: usize, col: usize) {
        let _ = write!(self.out, "\x1b[{};{}H", row, col);
    }

    pub fn clear(&mut self) {
        self.write("\x1b[2J");
    }

    /// Read a single logical key (blocking), decoding arrow escape sequences.
    /// Takes no `self` so it can be driven from a dedicated input thread.
    pub fn read_key() -> io::Result<Key> {
        let mut buf = [0u8; 1];
        let mut stdin = io::stdin();
        stdin.read_exact(&mut buf)?;
        match buf[0] {
            b'\r' | b'\n' => Ok(Key::Enter),
            0x7f | 0x08 => Ok(Key::Backspace),
            0x1b => {
                // Lone Esc or a CSI/SS3 sequence. Read the introducer.
                let mut b0 = [0u8; 1];
                if stdin.read(&mut b0).unwrap_or(0) == 0 {
                    return Ok(Key::Esc);
                }
                if b0[0] != b'[' && b0[0] != b'O' {
                    return Ok(Key::Esc);
                }
                // Read the rest until a final byte (letter or '~').
                let mut params = Vec::new();
                let mut fin = 0u8;
                for _ in 0..8 {
                    let mut b = [0u8; 1];
                    if stdin.read(&mut b).unwrap_or(0) == 0 {
                        break;
                    }
                    if b[0].is_ascii_digit() || b[0] == b';' {
                        params.push(b[0]);
                    } else {
                        fin = b[0];
                        break;
                    }
                }
                let p = String::from_utf8_lossy(&params);
                Ok(match (fin, p.as_ref()) {
                    (b'A', _) => Key::Up,
                    (b'B', _) => Key::Down,
                    (b'C', _) => Key::Right,
                    (b'D', _) => Key::Left,
                    (b'H', _) | (b'~', "1") | (b'~', "7") => Key::UpLeft, // Home
                    (b'F', _) | (b'~', "4") | (b'~', "8") => Key::DownLeft, // End
                    (b'~', "5") => Key::UpRight,   // PgUp
                    (b'~', "6") => Key::DownRight, // PgDn
                    _ => Key::Esc,
                })
            }
            b => Ok(Key::Char(b as char)),
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // Show cursor, leave alternate screen.
        self.write("\x1b[?25h\x1b[?1049l");
        self.flush();
        if let Some(g) = self.saved_stty.clone() {
            let _ = Command::new("stty").arg(g).stdin(std::process::Stdio::inherit()).status();
        } else {
            let _ = Command::new("stty").arg("sane").stdin(std::process::Stdio::inherit()).status();
        }
    }
}
