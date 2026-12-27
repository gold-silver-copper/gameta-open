//! A short piece for string quintet in D minor, written as data and played
//! on the bowed-string models (`synth::instruments::node::cello`: two violins, a
//! viola, a cello and a double bass), each through a strip of one desk into
//! a hall and a master.
//!
//! ```text
//! quintet [OUT.wav] [--play]
//! ```
//!
//! Twenty-four bars at 72 bpm over Dm Bb F C Gm Dm Bb A:
//!
//! - bars 1 to 4: the accompaniment alone (plucked cello, plucked bass,
//!   the inner voices over the fingerboard);
//! - bars 5 to 12: the first violin's tune over it, the bass now bowed;
//! - bars 13 to 20: the tune's answer an octave up, the second violin under it, the
//!   viola's tremolo, the cello's short strokes;
//! - bars 21 to 24: Gm, A, and a D major chord left to ring.

use std::process::ExitCode;

use dsp::MasterSettings;
use dsp::cello::{Ask, Bowing};
use synth::fx::desk::{Desk, Track};
use synth::instruments::node::cello;
use synth::song::{Beat, Song, SongBuilder};
use string_songs::{ANSWER, GRID, HALL, ROUND, TUNE, asked, broken, finish, seconds, sixteenths, swell, tempo};

/// Thousandths of a beat a minute.
const MBPM: u32 = 72_000;
const BARS: usize = 24;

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

/// A player's line, as it is written.
type Line = Vec<(Beat, Beat, Ask)>;

/// The five players' lines.
#[derive(Default)]
struct Quintet {
    first: Line,
    second: Line,
    viola: Line,
    cello: Line,
    bass: Line,
}

/// One note of `who`, at sixteenth `step` of `bar`.
fn bow(
    who: &mut Line,
    (bar, step, len): (usize, usize, usize),
    (pitch, bowing): (f32, Bowing),
    loud: f32,
) {
    let ask = Ask {
        bowing,
        loud: cello::loud(loud),
        vibrato: if len >= 4 { 0.8 } else { 0.0 },
        ..Ask::new(0.0, 0.0, pitch)
    };
    who.push((sixteenths(bar * GRID + step), sixteenths(len), ask));
}

/// Bars 1 to 4 and 5 to 12: the accompaniment, the tune over it from bar 5.
fn first_half(q: &mut Quintet) {
    for bar in 0..12 {
        let Some(c) = ROUND.get(bar % 8).copied() else {
            continue;
        };
        let (intro, phrase) = (bar < 4, bar.saturating_sub(4));
        // Alone, the accompaniment is played out: plucks and bows over the
        // fingerboard are quiet beside a drawn bow.
        let lift = if intro { 1.5 } else { 1.0 };
        // The inner voices, over the fingerboard until the tune comes.
        let inner = Bowing::Long;
        bow(&mut q.second, (bar, 0, GRID), (c.second, inner), 0.5 * lift);
        bow(&mut q.viola, (bar, 0, GRID), (c.viola, inner), 0.5 * lift);
        for (i, pitch) in broken(c).into_iter().enumerate() {
            let lean = if i % 4 == 0 { 0.66 } else { 0.55 };
            let how = (pitch, Bowing::Plucked);
            bow(&mut q.cello, (bar, 2 * i, 2), how, lean * lift);
        }
        if intro {
            for step in [0, 8] {
                bow(&mut q.bass, (bar, step, 8), (c.bass, Bowing::Plucked), 0.95);
            }
            continue;
        }
        bow(&mut q.bass, (bar, 0, GRID), (c.bass, Bowing::Long), 0.6);
        for &(step, len, pitch) in TUNE.get(phrase).copied().unwrap_or(&[]) {
            let loud = 0.78 * swell(phrase, step);
            bow(&mut q.first, (bar, step, len), (pitch, Bowing::Long), loud);
        }
    }
}

/// Bars 13 to 20: the answer, fuller.
fn second_half(q: &mut Quintet) {
    for phrase in 0..8 {
        let bar = 12 + phrase;
        let Some(c) = ROUND.get(phrase).copied() else {
            continue;
        };
        for &(step, len, pitch) in ANSWER.get(phrase).copied().unwrap_or(&[]) {
            let loud = 0.9 * swell(phrase, step);
            bow(&mut q.first, (bar, step, len), (pitch, Bowing::Long), loud);
        }
        let halves = UNDER.get(phrase).copied().unwrap_or([c.second; 2]);
        for (i, pitch) in halves.into_iter().enumerate() {
            let loud = 0.62 * swell(phrase, 8 * i);
            bow(&mut q.second, (bar, 8 * i, 8), (pitch, Bowing::Long), loud);
        }
        let high = SHIMMER.get(phrase).copied().unwrap_or(c.viola);
        bow(&mut q.viola, (bar, 0, GRID), (high, Bowing::Tremolo), 0.45);
        // The cello's short strokes: root, octave, fifth, octave.
        for i in 0..8 {
            let over = [0.0, 12.0, 7.0, 12.0].get(i % 4).copied().unwrap_or(0.0);
            let lean = if i % 4 == 0 { 0.8 } else { 0.62 };
            bow(&mut q.cello, (bar, 2 * i, 1), (c.cello + over, Bowing::Long), lean);
        }
        bow(&mut q.bass, (bar, 0, GRID), (c.bass, Bowing::Long), 0.75);
    }
}

/// Bars 21 to 24: Gm, A, and D major held for two bars under a plucked
/// chord climbing through it.
fn close(q: &mut Quintet) {
    let long = Bowing::Long;
    // Gm.
    bow(&mut q.first, (20, 0, GRID), (74.0, long), 0.7);
    bow(&mut q.second, (20, 0, GRID), (70.0, long), 0.55);
    bow(&mut q.viola, (20, 0, GRID), (62.0, long), 0.55);
    bow(&mut q.cello, (20, 0, GRID), (55.0, long), 0.6);
    bow(&mut q.bass, (20, 0, GRID), (31.0, long), 0.65);
    // A, its leading tone on top.
    bow(&mut q.first, (21, 0, 12), (73.0, long), 0.62);
    bow(&mut q.first, (21, 12, 4), (76.0, long), 0.55);
    bow(&mut q.second, (21, 0, GRID), (69.0, long), 0.5);
    bow(&mut q.viola, (21, 0, GRID), (64.0, long), 0.5);
    bow(&mut q.cello, (21, 0, GRID), (57.0, long), 0.55);
    bow(&mut q.bass, (21, 0, GRID), (33.0, long), 0.6);
    // D major, quietly, over the fingerboard.
    let soft = Bowing::Long;
    bow(&mut q.first, (22, 0, 2 * GRID), (74.0, soft), 0.6);
    bow(&mut q.second, (22, 0, 2 * GRID), (66.0, soft), 0.5);
    bow(&mut q.viola, (22, 0, 2 * GRID), (57.0, soft), 0.5);
    bow(&mut q.bass, (22, 0, 2 * GRID), (38.0, long), 0.55);
    for (i, pitch) in [38.0, 45.0, 50.0, 54.0, 57.0, 62.0].into_iter().enumerate() {
        let how = (pitch, Bowing::Plucked);
        bow(&mut q.cello, (22, 2 * i, 8), how, 0.6 - 0.04 * i as f32);
    }
    bow(&mut q.cello, (23, 0, GRID), (38.0, soft), 0.45);
}

/// The whole piece as a song.
fn song() -> Result<Song, String> {
    let mut s = SongBuilder::new(tempo(MBPM)?);
    let desk = Desk::with_master(&mut s, HALL, MasterSettings::BAND);
    let mut q = Quintet::default();
    first_half(&mut q);
    second_half(&mut q);
    close(&mut q);
    // Each player its own bow noise, seated left to right as a quartet
    // sits, the bass behind the cello. All draw over the fingerboard before
    // the tune comes and as it closes.
    let bar = |k: usize| sixteenths(k * GRID);
    let soft = [(bar(0), -0.8), (bar(4), 0.0), (bar(22), -0.8)];
    for (preset, line, seed, level, pan, room) in [
        (cello::VIOLIN, q.first, 11, 2.0, -0.3, -10.0),
        (cello::VIOLIN, q.second, 23, 0.0, -0.12, -10.0),
        (cello::VIOLA, q.viola, 37, 1.0, 0.15, -10.0),
        (cello::CELLO, q.cello, 41, 4.0, 0.35, -12.0),
        (cello::BASS, q.bass, 53, 2.0, 0.2, -16.0),
    ] {
        let player = cello::play(&mut s, preset, seed, line, &soft);
        let track = Track {
            level,
            pan,
            room: Some(room),
            ..Track::PLAIN
        };
        desk.track(&mut s, player.pair(), track);
    }
    s.build().map_err(|e| format!("{e:?}"))
}

fn main() -> ExitCode {
    let (out, listen) = asked("quintet.wav");
    let done = song().and_then(|song| finish(&song, seconds(BARS, MBPM), &out, listen));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("quintet: {e}");
            ExitCode::FAILURE
        }
    }
}
