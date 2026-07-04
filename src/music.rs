//! Audio: emulates the PC speaker by synthesizing square waves and streaming the
//! raw samples straight to the sound device via rodio/cpal (cross-platform).
//!
//! The intro tune's MML is transcribed verbatim from the `PLAY` statements in
//! CASTLE.EXE (DS:0x291e..0x2990). The wall-bump beep matches `SOUND 50` at
//! @0x3d8b.

use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Source};

const SAMPLE_RATE: u32 = 22_050;

/// Exact intro-tune MML from the binary, in play order.
const INTRO_MML: &[&str] = &[
    "MF MS T200 P1",
    "MF MS T200 O2 L12 D D D G2 P4",
    "L12 D D D G2 P4",
    "L12 D D D L8 G D G B A G A B O3 C2 P3",
    "O2 L12 D D D L8 G D G B A G O3 C O2 A G2",
];

/// Holds the audio output alive for the program's lifetime. All playback is
/// best-effort: if no device is available, every method is a silent no-op.
pub struct Audio {
    stream: Option<(OutputStream, OutputStreamHandle)>,
}

impl Audio {
    pub fn new() -> Audio {
        Audio { stream: OutputStream::try_default().ok() }
    }

    /// Stream synthesized samples to the device (fire-and-forget; sounds mix).
    fn play(&self, samples: Vec<i16>) {
        if let Some((_, handle)) = &self.stream {
            let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples);
            let _ = handle.play_raw(buf.convert_samples());
        }
    }

    /// The title-screen tune (exact MML from the binary).
    pub fn intro(&self) {
        self.play(synth(&parse_mml(INTRO_MML)));
    }

    /// Authentic wall-bump beep — CASTLE.EXE does `SOUND 50` on a blocked move.
    pub fn thud(&self) {
        self.play(synth(&[(50.0, 0.10)]));
    }

    /// A soft footstep click on a successful move (an enhancement; the original
    /// is silent when you move).
    pub fn footstep(&self) {
        self.play(synth(&[(140.0, 0.02)]));
    }
}

// ---- synthesis -------------------------------------------------------------

/// Render a list of (frequency Hz, duration seconds) tones (freq 0 = rest) into
/// signed-16 mono samples: square waves, like a PC speaker.
fn synth(notes: &[(f32, f32)]) -> Vec<i16> {
    let mut pcm = Vec::new();
    for &(freq, dur) in notes {
        let samples = (dur * SAMPLE_RATE as f32) as usize;
        for n in 0..samples {
            let s = if freq <= 0.0 {
                0
            } else {
                let phase = (n as f32 * freq / SAMPLE_RATE as f32).fract();
                let amp = if phase < 0.5 { 8000 } else { -8000 };
                // short attack/release fade to avoid clicks
                let fade = (n.min(samples.saturating_sub(n)) as f32 / 128.0).min(1.0);
                (amp as f32 * fade) as i16
            };
            pcm.push(s);
        }
    }
    pcm
}

// ---- GW-BASIC MML parser (PLAY strings) ------------------------------------

fn parse_mml(parts: &[&str]) -> Vec<(f32, f32)> {
    let mut notes = Vec::new();
    let mut octave: i32 = 4;
    let mut default_len: u32 = 4;
    let mut tempo: u32 = 120;
    let mut staccato = 1.0f32;

    let semitone = |c: char| match c {
        'C' => 0, 'D' => 2, 'E' => 4, 'F' => 5, 'G' => 7, 'A' => 9, 'B' => 11, _ => 0,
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
                    if i < up.len() && (up[i] == '#' || up[i] == '+') {
                        semi += 1;
                        i += 1;
                    } else if i < up.len() && up[i] == '-' {
                        semi -= 1;
                        i += 1;
                    }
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
