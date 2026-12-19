//! A short piece for string quintet in D minor, written as data and played
//! on the bowed-string models (`instruments::node::Strings`: two violins, a
//! viola, a cello and a double bass), each through a strip of one desk into
//! a hall and a master.
//!
//! ```text
//! bowed-song [OUT.wav] [--play]
//! ```
//!
//! Twenty-four bars at 72 bpm over Dm Bb F C Gm Dm Bb A:
//!
//! - bars 1 to 4: the accompaniment alone (plucked cello, plucked bass,
//!   the inner voices over the fingerboard);
//! - bars 5 to 12: the first violin's tune over it, the bass now bowed;
//! - bars 13 to 20: the tune an octave up, the second violin under it, the
//!   viola's tremolo, the cello's short strokes;
//! - bars 21 to 24: Gm, A, and a D major chord left to ring.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use dsp::{Bowing, MasterSettings};
use fx::desk::{Desk, Space, Track};
use instruments::node::{Bow, Strings, bowed};
use song::{Beat, NodeRef, Note, Song, SongBuilder, SongFrame, Tempo, TempoMap};

const RATE: u32 = dsp::SR as u32;
/// Thousandths of a beat a minute.
const MBPM: u32 = 72_000;
/// Sixteenths a bar.
const GRID: usize = 16;
const BARS: usize = 24;
/// Seconds left after the last bar for the strings and the hall to ring out.
const TAIL_S: f64 = 5.0;

/// A bar's harmony: the cello's and the bass's root, the third over the
/// root (3 minor, 4 major), and the notes the second violin and the viola
/// hold.
#[derive(Clone, Copy)]
struct Chord {
    cello: f32,
    bass: f32,
    third: f32,
    second: f32,
    viola: f32,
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
const ROUND: [Chord; 8] = [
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
type Step = (usize, usize, f32);

/// The tune, a bar a row.
const TUNE: [&[Step]; 8] = [
    &[(0, 8, 69.0), (8, 4, 74.0), (12, 4, 72.0)],
    &[(0, 12, 70.0), (12, 2, 69.0), (14, 2, 67.0)],
    &[(0, 8, 69.0), (8, 4, 65.0), (12, 4, 67.0)],
    &[(0, 12, 67.0), (12, 4, 64.0)],
    &[(0, 4, 62.0), (4, 4, 67.0), (8, 6, 70.0), (14, 2, 69.0)],
    &[(0, 12, 69.0), (12, 4, 65.0)],
    &[(0, 8, 65.0), (8, 4, 62.0), (12, 4, 64.0)],
    &[(0, 10, 64.0), (10, 2, 62.0), (12, 4, 61.0)],
];

/// The tune's answer, an octave up and moving more.
const ANSWER: [&[Step]; 8] = [
    &[(0, 4, 74.0), (4, 4, 77.0), (8, 6, 81.0), (14, 2, 79.0)],
    &[(0, 8, 77.0), (8, 4, 74.0), (12, 4, 77.0)],
    &[(0, 6, 81.0), (6, 2, 79.0), (8, 4, 77.0), (12, 4, 72.0)],
    &[(0, 8, 76.0), (8, 4, 79.0), (12, 4, 76.0)],
    &[(0, 4, 74.0), (4, 4, 79.0), (8, 8, 82.0)],
    &[(0, 8, 81.0), (8, 4, 77.0), (12, 4, 74.0)],
    &[(0, 8, 74.0), (8, 4, 77.0), (12, 4, 79.0)],
    &[(0, 8, 81.0), (8, 4, 79.0), (12, 4, 76.0)],
];

/// The second violin under the answer: two half notes a bar.
const UNDER: [[f32; 2]; 8] = [
    [69.0, 65.0],
    [65.0, 62.0],
    [72.0, 69.0],
    [67.0, 64.0],
    [67.0, 70.0],
    [69.0, 65.0],
    [65.0, 70.0],
    [69.0, 73.0],
];

/// The viola's tremolo under the answer, a note a bar.
const SHIMMER: [f32; 8] = [57.0, 58.0, 57.0, 55.0, 58.0, 57.0, 53.0, 57.0];

/// The five players.
struct Quintet {
    first: NodeRef<Strings>,
    second: NodeRef<Strings>,
    viola: NodeRef<Strings>,
    cello: NodeRef<Strings>,
    bass: NodeRef<Strings>,
}

/// Sixteenth `s` of bar `bar`, or `n` sixteenths as a length.
const fn sixteenths(n: usize) -> Beat {
    Beat::parts::<4>(n as i64)
}

/// A phrase's swell over eight bars: quiet at its ends, full in the middle.
fn swell(bar: usize, step: usize) -> f32 {
    let through = (bar as f32 + step as f32 / GRID as f32) / 8.0;
    0.8 + 0.2 * (through * std::f32::consts::PI).sin()
}

/// One note of `who`, at sixteenth `step` of `bar`.
fn bow(
    s: &mut SongBuilder,
    who: NodeRef<Strings>,
    (bar, step, len): (usize, usize, usize),
    (pitch, bowing): (f32, Bowing),
    loud: f32,
) {
    let at = sixteenths(bar * GRID + step);
    let hit = Bow::at(pitch).bowing(bowing);
    s.note(who, Note::new(at, sixteenths(len), hit).velocity(loud));
}

/// The cello's broken chord: root, fifth, octave, third, fifth and back,
/// an eighth each.
fn broken(c: Chord) -> [f32; 8] {
    let up = [0.0, 7.0, 12.0, 12.0 + c.third, 19.0];
    let turn = [0usize, 1, 2, 3, 4, 3, 2, 1];
    turn.map(|i| c.cello + up.get(i).copied().unwrap_or(0.0))
}

/// Bars 1 to 4 and 5 to 12: the accompaniment, the tune over it from bar 5.
fn first_half(s: &mut SongBuilder, q: &Quintet) {
    for bar in 0..12 {
        let Some(c) = ROUND.get(bar % 8).copied() else {
            continue;
        };
        let (intro, phrase) = (bar < 4, bar.saturating_sub(4));
        // Alone, the accompaniment is played out: plucks and bows over the
        // fingerboard are quiet beside a drawn bow.
        let lift = if intro { 1.5 } else { 1.0 };
        // The inner voices, over the fingerboard until the tune comes.
        let inner = if intro { Bowing::Tasto } else { Bowing::Long };
        bow(s, q.second, (bar, 0, GRID), (c.second, inner), 0.5 * lift);
        bow(s, q.viola, (bar, 0, GRID), (c.viola, inner), 0.5 * lift);
        for (i, pitch) in broken(c).into_iter().enumerate() {
            let lean = if i % 4 == 0 { 0.66 } else { 0.55 };
            let how = (pitch, Bowing::Pizzicato);
            bow(s, q.cello, (bar, 2 * i, 2), how, lean * lift);
        }
        if intro {
            for step in [0, 8] {
                bow(s, q.bass, (bar, step, 8), (c.bass, Bowing::Pizzicato), 0.95);
            }
            continue;
        }
        bow(s, q.bass, (bar, 0, GRID), (c.bass, Bowing::Long), 0.6);
        for &(step, len, pitch) in TUNE.get(phrase).copied().unwrap_or(&[]) {
            let loud = 0.78 * swell(phrase, step);
            bow(s, q.first, (bar, step, len), (pitch, Bowing::Long), loud);
        }
    }
}

/// Bars 13 to 20: the answer, fuller.
fn second_half(s: &mut SongBuilder, q: &Quintet) {
    for phrase in 0..8 {
        let bar = 12 + phrase;
        let Some(c) = ROUND.get(phrase).copied() else {
            continue;
        };
        for (i, &(step, len, pitch)) in ANSWER
            .get(phrase)
            .copied()
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            // The bar's first note is slid up into.
            let how = if i == 0 { Bowing::Slide(2) } else { Bowing::Long };
            let loud = 0.9 * swell(phrase, step);
            bow(s, q.first, (bar, step, len), (pitch, how), loud);
        }
        let halves = UNDER.get(phrase).copied().unwrap_or([c.second; 2]);
        for (i, pitch) in halves.into_iter().enumerate() {
            let loud = 0.62 * swell(phrase, 8 * i);
            bow(s, q.second, (bar, 8 * i, 8), (pitch, Bowing::Long), loud);
        }
        let high = SHIMMER.get(phrase).copied().unwrap_or(c.viola);
        bow(s, q.viola, (bar, 0, GRID), (high, Bowing::Tremolo), 0.45);
        // The cello's short strokes: root, octave, fifth, octave.
        for i in 0..8 {
            let over = [0.0, 12.0, 7.0, 12.0].get(i % 4).copied().unwrap_or(0.0);
            let lean = if i % 4 == 0 { 0.8 } else { 0.62 };
            let how = (c.cello + over, Bowing::Staccato);
            bow(s, q.cello, (bar, 2 * i, 2), how, lean);
        }
        bow(s, q.bass, (bar, 0, GRID), (c.bass, Bowing::Long), 0.75);
    }
}

/// Bars 21 to 24: Gm, A, and D major held for two bars under a plucked
/// chord climbing through it.
fn close(s: &mut SongBuilder, q: &Quintet) {
    let long = Bowing::Long;
    // Gm.
    bow(s, q.first, (20, 0, GRID), (74.0, long), 0.7);
    bow(s, q.second, (20, 0, GRID), (70.0, long), 0.55);
    bow(s, q.viola, (20, 0, GRID), (62.0, long), 0.55);
    bow(s, q.cello, (20, 0, GRID), (55.0, long), 0.6);
    bow(s, q.bass, (20, 0, GRID), (31.0, long), 0.65);
    // A, its leading tone on top.
    bow(s, q.first, (21, 0, 12), (73.0, long), 0.62);
    bow(s, q.first, (21, 12, 4), (76.0, long), 0.55);
    bow(s, q.second, (21, 0, GRID), (69.0, long), 0.5);
    bow(s, q.viola, (21, 0, GRID), (64.0, long), 0.5);
    bow(s, q.cello, (21, 0, GRID), (57.0, long), 0.55);
    bow(s, q.bass, (21, 0, GRID), (33.0, long), 0.6);
    // D major, quietly, over the fingerboard.
    let soft = Bowing::Tasto;
    bow(s, q.first, (22, 0, 2 * GRID), (74.0, soft), 0.6);
    bow(s, q.second, (22, 0, 2 * GRID), (66.0, soft), 0.5);
    bow(s, q.viola, (22, 0, 2 * GRID), (57.0, soft), 0.5);
    bow(s, q.bass, (22, 0, 2 * GRID), (38.0, long), 0.55);
    for (i, pitch) in [38.0, 45.0, 50.0, 54.0, 57.0, 62.0].into_iter().enumerate() {
        let how = (pitch, Bowing::Pizzicato);
        bow(s, q.cello, (22, 2 * i, 8), how, 0.6 - 0.04 * i as f32);
    }
    bow(s, q.cello, (23, 0, GRID), (38.0, soft), 0.45);
}

/// The whole piece as a song.
fn song() -> Result<Song, String> {
    let tempo = Tempo::hold(MBPM).map_err(|e| format!("{e:?}"))?;
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)])
        .map_err(|e| format!("{e:?}"))?;
    let mut s = SongBuilder::new(map);
    // A hall: three seconds of tail, a little larger and darker than a room.
    let hall = Space {
        decay: 3.2,
        size: 1.4,
        damp: 0.5,
        predelay: 0.02,
        ..Space::PLAIN
    };
    let desk = Desk::with_master(&mut s, hall, MasterSettings::BAND);
    // Each player its own bow noise, seated left to right as a quartet
    // sits, the bass behind the cello.
    let mut seat = |preset, seed, level, pan, room| {
        let player = s.add(Strings::new(preset).seed(seed));
        let track = Track {
            level,
            pan,
            room: Some(room),
            ..Track::PLAIN
        };
        desk.track(&mut s, player.pair(), track);
        player
    };
    let q = Quintet {
        first: seat(bowed::VIOLIN, 11, 2.0, -0.3, -10.0),
        second: seat(bowed::VIOLIN, 23, 0.0, -0.12, -10.0),
        viola: seat(bowed::VIOLA, 37, 1.0, 0.15, -10.0),
        cello: seat(bowed::CELLO, 41, 4.0, 0.35, -12.0),
        bass: seat(bowed::DOUBLE_BASS, 53, 2.0, 0.2, -16.0),
    };
    first_half(&mut s, &q);
    second_half(&mut s, &q);
    close(&mut s, &q);
    s.build().map_err(|e| format!("{e:?}"))
}

/// The rendered piece on the audio callback: its samples added to the
/// output until they run out.
struct Playback {
    samples: Arc<[f32]>,
    at: usize,
}

impl play::Source for Playback {
    fn add(&mut self, out: &mut [f32]) {
        let rest = self.samples.get(self.at..).unwrap_or(&[]);
        for (o, s) in out.iter_mut().zip(rest) {
            *o += *s;
        }
        self.at = self.at.saturating_add(out.len());
    }
}

fn run(out: &Path, listen: bool) -> Result<(), String> {
    let song = song()?;
    let seconds = BARS as f64 * 4.0 * 60_000.0 / f64::from(MBPM) + TAIL_S;
    let frames = (seconds * f64::from(RATE)) as usize;
    let samples = mixer::render(&song, frames, 2).map_err(|e| format!("{e:?}"))?;
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    play::wav::write(out, &samples).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: {seconds:.1} s, peak {peak:.3}", out.display());
    if listen {
        let speakers = play::Out::start();
        let sound = speakers.add_music(Playback {
            samples: samples.into(),
            at: 0,
        });
        if !sound.sounding() {
            return Err("no audio output to play it on".to_string());
        }
        std::thread::sleep(Duration::from_secs_f64(seconds + 0.5));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let listen = args.iter().any(|a| a == "--play");
    let out = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map_or_else(|| PathBuf::from("bowed-song.wav"), PathBuf::from);
    match run(&out, listen) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bowed-song: {e}");
            ExitCode::FAILURE
        }
    }
}
