//! Audio: emulates the PC speaker by synthesizing square waves and streaming the
//! raw samples straight to the sound device via rodio/cpal (cross-platform).
//!
//! Music (MML) is transcribed verbatim from the `PLAY` statements in CASTLE.EXE:
//! the 5-phrase intro tune (DS:0x291e..0x2990), the Harp's "Beautiful Music"
//! jingle (DS:0x2002, played on PLAY HARP @0x744f), and the two-phrase victory
//! fanfare on escape (DS:0x2690+0x26be @0x94d4). The wall-bump beep matches
//! `SOUND 50` (@0x3d8b). Pickup gets a short rising blip (the original only
//! beeps on the generic "Done." / SOUND 500).

use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Source};

const SAMPLE_RATE: u32 = 22_050;

/// Exact intro-tune MML from the binary, in play order (DS:0x291e..0x2990).
const INTRO_MML: &[&str] = &[
    "MF MS T200 P1",
    "MF MS T200 O2 L12 D D D G2 P4",
    "L12 D D D G2 P4",
    "L12 D D D L8 G D G B A G A B O3 C2 P3",
    "O2 L12 D D D L8 G D G B A G O3 C O2 A G2",
];

/// The Harp's "Beautiful Music" jingle — PLAY on PLAY HARP (DS:0x2002, @0x744f).
const HARP_MML: &[&str] = &["MB O3 L24 C D E F# G# A# O4 C O3 A# G# F# E D C6"];

/// Victory fanfare on escaping — the two-phrase endgame tune (DS:0x2690 + 0x26be,
/// loaded @0x94d4/0x94df and played on the win screen).
const VICTORY_MML: &[&str] = &[
    "MF T200 O2 L12 D G B O3 D4 O2 B4 G4 G A B O3 C O2 B A G A B O3 C4",
    "MF T200 O2 L12 D F# A O3 C4 O2 A4 D4 F# G A B A G F# A F# G4",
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

    /// The Harp's "Beautiful Music" jingle (PLAY HARP).
    pub fn harp(&self) {
        self.play(synth(&parse_mml(HARP_MML)));
    }

    /// The victory fanfare played when you escape the castle.
    pub fn victory(&self) {
        self.play(synth(&parse_mml(VICTORY_MML)));
    }

    /// A short rising blip when an item is picked up. The original beeps on the
    /// generic "Done." (SOUND 500) — this gives pickups a little three-note lift.
    pub fn pickup(&self) {
        self.play(synth(&[(659.25, 0.05), (783.99, 0.05), (1046.5, 0.09)]));
    }

    /// "It's too dark to go that way!" — SOUND 100 (@0x3f8b).
    pub fn dark(&self) {
        self.play(synth(&[(100.0, 0.12)]));
    }

    /// A monster strikes the player — the three descending tones the original
    /// plays on "Struck/Killed you!" (SOUND 150,90,40 @0x4c04-0x4c17).
    pub fn hurt(&self) {
        self.play(synth(&[(150.0, 0.08), (90.0, 0.08), (40.0, 0.12)]));
    }

    /// You land a blow on a monster — SOUND 500 (@0x4748).
    pub fn hit(&self) {
        self.play(synth(&[(500.0, 0.08)]));
    }

    /// A command succeeded — the "Done." beep, SOUND 500 (@0x6da7).
    pub fn done(&self) {
        self.play(synth(&[(500.0, 0.06)]));
    }

    /// Play the cue a game action produced (drained from `Game::sfx`).
    pub fn cue(&self, s: crate::game::Sfx) {
        use crate::game::Sfx;
        match s {
            Sfx::Bump => self.thud(),
            Sfx::Step => self.footstep(),
            Sfx::Pickup => self.pickup(),
            Sfx::Harp => self.harp(),
            Sfx::Victory => self.victory(),
            Sfx::Dark => self.dark(),
            Sfx::Hurt => self.hurt(),
            Sfx::Hit => self.hit(),
            Sfx::Done => self.done(),
        }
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
