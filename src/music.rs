//! Intro tune playback. The MML strings are transcribed verbatim from the
//! `PLAY` statements in CASTLE.EXE (DS:0x291e..0x2990, played in that order on
//! the title screen — see REVERSE.md). We parse GW-BASIC MML into notes,
//! synthesize a square-wave WAV, and hand it to a system audio player. If no
//! player is available the tune is silently skipped (no Cargo dependencies).

use std::io::Write;
use std::process::{Command, Stdio};

/// Exact intro-tune MML from the binary, in play order.
const INTRO_MML: &[&str] = &[
    "MF MS T200 P1",
    "MF MS T200 O2 L12 D D D G2 P4",
    "L12 D D D G2 P4",
    "L12 D D D L8 G D G B A G A B O3 C2 P3",
    "O2 L12 D D D L8 G D G B A G O3 C O2 A G2",
];

const SAMPLE_RATE: u32 = 22_050;

/// (frequency Hz, duration seconds); frequency 0.0 = rest.
fn parse_mml(parts: &[&str]) -> Vec<(f32, f32)> {
    let mut notes = Vec::new();
    let mut octave: i32 = 4;
    let mut default_len: u32 = 4;
    let mut tempo: u32 = 120;
    let mut staccato = 1.0f32; // MS shortens the sounded portion

    // semitone offset within an octave for C..B
    let semitone = |c: char| match c {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => 0,
    };
    let note_dur = |len: u32, tempo: u32| (4.0 / len as f32) * (60.0 / tempo as f32);

    for part in parts {
        let up: Vec<char> = part.to_uppercase().chars().collect();
        let mut i = 0;
        while i < up.len() {
            let c = up[i];
            i += 1;
            match c {
                ' ' => {}
                'M' => {
                    // MF/MB/MN/ML/MS articulation; only MS/ML affect us mildly.
                    if i < up.len() {
                        staccato = match up[i] {
                            'S' => 0.6,
                            'L' => 1.0,
                            _ => staccato,
                        };
                        i += 1;
                    }
                }
                'T' | 'O' | 'L' => {
                    let mut n = 0u32;
                    let mut any = false;
                    while i < up.len() && up[i].is_ascii_digit() {
                        n = n * 10 + up[i].to_digit(10).unwrap();
                        i += 1;
                        any = true;
                    }
                    if any {
                        match c {
                            'T' => tempo = n.max(32),
                            'O' => octave = n as i32,
                            'L' => default_len = n.max(1),
                            _ => {}
                        }
                    }
                }
                '>' => octave += 1,
                '<' => octave -= 1,
                'P' | 'R' => {
                    let mut n = default_len;
                    let mut got = 0u32;
                    let mut any = false;
                    while i < up.len() && up[i].is_ascii_digit() {
                        got = got * 10 + up[i].to_digit(10).unwrap();
                        i += 1;
                        any = true;
                    }
                    if any {
                        n = got.max(1);
                    }
                    notes.push((0.0, note_dur(n, tempo)));
                }
                'A'..='G' => {
                    let mut semi = semitone(c);
                    // accidental
                    if i < up.len() && (up[i] == '#' || up[i] == '+') {
                        semi += 1;
                        i += 1;
                    } else if i < up.len() && up[i] == '-' {
                        semi -= 1;
                        i += 1;
                    }
                    // optional length
                    let mut len = default_len;
                    let mut got = 0u32;
                    let mut any = false;
                    while i < up.len() && up[i].is_ascii_digit() {
                        got = got * 10 + up[i].to_digit(10).unwrap();
                        i += 1;
                        any = true;
                    }
                    if any {
                        len = got.max(1);
                    }
                    let mut dur = note_dur(len, tempo);
                    while i < up.len() && up[i] == '.' {
                        dur *= 1.5;
                        i += 1;
                    }
                    // GW-BASIC: octave 2 sits around middle C.
                    let freq = 261.63 * 2f32.powf((octave - 2) as f32 + semi as f32 / 12.0);
                    notes.push((freq, dur * staccato));
                    if staccato < 1.0 {
                        notes.push((0.0, dur * (1.0 - staccato)));
                    }
                }
                _ => {}
            }
        }
    }
    notes
}

fn synth_wav(notes: &[(f32, f32)]) -> Vec<u8> {
    let mut pcm: Vec<i16> = Vec::new();
    for &(freq, dur) in notes {
        let samples = (dur * SAMPLE_RATE as f32) as usize;
        for n in 0..samples {
            let s = if freq <= 0.0 {
                0
            } else {
                let phase = (n as f32 * freq / SAMPLE_RATE as f32).fract();
                // Square wave with a short fade to avoid clicks.
                let amp = if phase < 0.5 { 9000 } else { -9000 };
                let fade = (n.min(samples - n) as f32 / 200.0).min(1.0);
                (amp as f32 * fade) as i16
            };
            pcm.push(s);
        }
    }
    let data_bytes = pcm.len() * 2;
    let mut w = Vec::with_capacity(44 + data_bytes);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&((36 + data_bytes) as u32).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    w.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    for s in pcm {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// Play the intro tune in the background (best-effort). Never blocks the game.
pub fn play_intro() {
    let wav = synth_wav(&parse_mml(INTRO_MML));
    // Prefer players that read a WAV from stdin.
    let players: &[(&str, &[&str])] = &[
        ("paplay", &[]),
        ("aplay", &["-q"]),
        ("play", &["-q", "-t", "wav", "-"]),
        ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet", "-"]),
    ];
    for (bin, args) in players {
        let mut cmd = Command::new(bin);
        cmd.args(*args);
        // players that don't take an explicit "-" read the file; give them stdin.
        if !args.contains(&"-") {
            cmd.arg("/dev/stdin");
        }
        match cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                if let Some(mut sin) = child.stdin.take() {
                    let _ = sin.write_all(&wav);
                }
                // Detach: don't wait, let it play alongside the title screen.
                return;
            }
            Err(_) => continue,
        }
    }
}
