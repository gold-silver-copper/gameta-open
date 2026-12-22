//! What the string samples share: the round of chords and the tune both
//! are written on, a hall, and the way a finished song is rendered, saved
//! and played.

pub mod bach;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use synth::fx::desk::Space;
use synth::song::{Beat, Song, SongFrame, Tempo, TempoMap};

pub const RATE: u32 = dsp::SR as u32;
/// Sixteenths a bar.
pub const GRID: usize = 16;
/// Seconds left after the last bar for the strings and the hall to ring out.
const TAIL_S: f64 = 5.0;

/// A bar's harmony: the cello's and the bass's root, the third over the
/// root (3 minor, 4 major), and the two notes the inner voices hold.
#[derive(Clone, Copy)]
pub struct Chord {
    pub cello: f32,
    pub bass: f32,
    pub third: f32,
    pub second: f32,
    pub viola: f32,
}

const fn chord(cello: f32, bass: f32, third: f32, second: f32, viola: f32) -> Chord {
    Chord {
        cello,
        bass,
        third,
        second,
        viola,
    }
}

/// Dm Bb F C Gm Dm Bb A.
pub const ROUND: [Chord; 8] = [
    chord(38.0, 38.0, 3.0, 65.0, 57.0),
    chord(46.0, 34.0, 4.0, 62.0, 53.0),
    chord(41.0, 29.0, 4.0, 60.0, 53.0),
    chord(36.0, 36.0, 4.0, 60.0, 55.0),
    chord(43.0, 31.0, 3.0, 58.0, 50.0),
    chord(38.0, 38.0, 3.0, 62.0, 53.0),
    chord(46.0, 34.0, 4.0, 58.0, 50.0),
    chord(45.0, 33.0, 4.0, 57.0, 49.0),
];

/// A note of a line: the sixteenth of its bar it starts on, its length in
/// sixteenths, its pitch (MIDI).
pub type Step = (usize, usize, f32);

/// The tune over the round, a bar a row (C#4 to D5).
pub const TUNE: [&[Step]; 8] = [
    &[(0, 8, 69.0), (8, 4, 74.0), (12, 4, 72.0)],
    &[(0, 12, 70.0), (12, 2, 69.0), (14, 2, 67.0)],
    &[(0, 8, 69.0), (8, 4, 65.0), (12, 4, 67.0)],
    &[(0, 12, 67.0), (12, 4, 64.0)],
    &[(0, 4, 62.0), (4, 4, 67.0), (8, 6, 70.0), (14, 2, 69.0)],
    &[(0, 12, 69.0), (12, 4, 65.0)],
    &[(0, 8, 65.0), (8, 4, 62.0), (12, 4, 64.0)],
    &[(0, 10, 64.0), (10, 2, 62.0), (12, 4, 61.0)],
];

/// The tune's answer, an octave up and moving more (C5 to Bb5).
pub const ANSWER: [&[Step]; 8] = [
    &[(0, 4, 74.0), (4, 4, 77.0), (8, 6, 81.0), (14, 2, 79.0)],
    &[(0, 8, 77.0), (8, 4, 74.0), (12, 4, 77.0)],
    &[(0, 6, 81.0), (6, 2, 79.0), (8, 4, 77.0), (12, 4, 72.0)],
    &[(0, 8, 76.0), (8, 4, 79.0), (12, 4, 76.0)],
    &[(0, 4, 74.0), (4, 4, 79.0), (8, 8, 82.0)],
    &[(0, 8, 81.0), (8, 4, 77.0), (12, 4, 74.0)],
    &[(0, 8, 74.0), (8, 4, 77.0), (12, 4, 79.0)],
    &[(0, 8, 81.0), (8, 4, 79.0), (12, 4, 76.0)],
];

/// Sixteenth `n` from the song's start, or `n` sixteenths as a length.
pub const fn sixteenths(n: usize) -> Beat {
    Beat::parts::<4>(n as i64)
}

/// A phrase's swell over eight bars: quiet at its ends, full in the middle.
pub fn swell(bar: usize, step: usize) -> f32 {
    let through = (bar as f32 + step as f32 / GRID as f32) / 8.0;
    0.8 + 0.2 * (through * std::f32::consts::PI).sin()
}

/// A chord broken from the cello's root: root, fifth, octave, third, fifth
/// and back, an eighth each.
pub fn broken(c: Chord) -> [f32; 8] {
    let up = [0.0, 7.0, 12.0, 12.0 + c.third, 19.0];
    let turn = [0usize, 1, 2, 3, 4, 3, 2, 1];
    turn.map(|i| c.cello + up.get(i).copied().unwrap_or(0.0))
}

/// A tempo map holding `mbpm` (thousandths of a beat a minute) from beat 0.
pub fn tempo(mbpm: u32) -> Result<TempoMap, String> {
    let held = Tempo::hold(mbpm).map_err(|e| format!("{e:?}"))?;
    TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, held)])
        .map_err(|e| format!("{e:?}"))
}

/// Seconds `bars` bars of four beats take at `mbpm`.
pub fn seconds(bars: usize, mbpm: u32) -> f64 {
    bars as f64 * 4.0 * 60_000.0 / f64::from(mbpm)
}

/// A hall: three seconds of tail, a little larger and darker than a room.
pub const HALL: Space = Space {
    decay: 3.2,
    size: 1.4,
    damp: 0.5,
    predelay: 0.02,
    ..Space::PLAIN
};

/// The output path and whether to play, from `[OUT.wav] [--play]`.
pub fn asked(default: &str) -> (PathBuf, bool) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let listen = args.iter().any(|a| a == "--play");
    let out = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map_or_else(|| PathBuf::from(default), PathBuf::from);
    (out, listen)
}

/// The rendered song on the audio callback: its samples added to the output
/// until they run out.
struct Playback {
    samples: Arc<[f32]>,
    at: usize,
}

impl synth::play::Source for Playback {
    fn add(&mut self, out: &mut [f32]) {
        let rest = self.samples.get(self.at..).unwrap_or(&[]);
        for (o, s) in out.iter_mut().zip(rest) {
            *o += *s;
        }
        self.at = self.at.saturating_add(out.len());
    }
}

/// Renders `length` seconds of `song` and its ring after, saves it at
/// `out` (over what is there), and plays it if `listen`.
pub fn finish(song: &Song, length: f64, out: &Path, listen: bool) -> Result<(), String> {
    let whole = length + TAIL_S;
    let frames = (whole * f64::from(RATE)) as usize;
    let samples = synth::mixer::render(song, frames, 2).map_err(|e| format!("{e:?}"))?;
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    synth::play::wav::write(out, &samples).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: {whole:.1} s, peak {peak:.3}", out.display());
    if listen {
        let speakers = synth::play::Out::start();
        let sound = speakers.add_music(Playback {
            samples: samples.into(),
            at: 0,
        });
        if !sound.sounding() {
            return Err("no audio output to play it on".to_string());
        }
        std::thread::sleep(Duration::from_secs_f64(whole + 0.5));
    }
    Ok(())
}
