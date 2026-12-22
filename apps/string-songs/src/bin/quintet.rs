//! A short piece for string quintet in D minor, written as data and played
//! on the bowed-string models (`synth::instruments::node::Strings`: two violins, a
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

use dsp::{Bowing, MasterSettings};
use synth::fx::desk::{Desk, Track};
use synth::instruments::node::{Bow, Strings, bowed};
use synth::song::{NodeRef, Note, Song, SongBuilder};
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

/// The five players.
struct Quintet {
    first: NodeRef<Strings>,
    second: NodeRef<Strings>,
    viola: NodeRef<Strings>,
    cello: NodeRef<Strings>,
    bass: NodeRef<Strings>,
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
        for &(step, len, pitch) in ANSWER.get(phrase).copied().unwrap_or(&[]) {
            let loud = 0.9 * swell(phrase, step);
            bow(s, q.first, (bar, step, len), (pitch, Bowing::Long), loud);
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
    let mut s = SongBuilder::new(tempo(MBPM)?);
    let desk = Desk::with_master(&mut s, HALL, MasterSettings::BAND);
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
