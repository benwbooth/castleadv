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
        // Alternate screen buffer, hide cursor, clear.
        t.write("\x1b[?1049h\x1b[?25l\x1b[2J");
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
    pub fn read_key(&mut self) -> io::Result<Key> {
        let mut buf = [0u8; 1];
        let mut stdin = io::stdin();
        stdin.read_exact(&mut buf)?;
        match buf[0] {
            b'\r' | b'\n' => Ok(Key::Enter),
            0x7f | 0x08 => Ok(Key::Backspace),
            0x1b => {
                // Could be a lone Esc or a CSI sequence. Peek two more bytes.
                let mut seq = [0u8; 2];
                if stdin.read(&mut seq).unwrap_or(0) >= 2 && seq[0] == b'[' {
                    match seq[1] {
                        b'A' => Ok(Key::Up),
                        b'B' => Ok(Key::Down),
                        b'C' => Ok(Key::Right),
                        b'D' => Ok(Key::Left),
                        _ => Ok(Key::Esc),
                    }
                } else {
                    Ok(Key::Esc)
                }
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
