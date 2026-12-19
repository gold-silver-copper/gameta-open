//! The Prelude of J. S. Bach's first suite for cello alone (BWV 1007), on
//! the bowed cello, played rather than read out:
//!
//! - **slurs** are one stroke of the bow with the finger moving under it
//!   (one note, its `PITCH` stepped), the other notes a bow each;
//! - **dynamics** follow a plan over the piece (the bow's weight, its
//!   level and its brightness together), each bass note leant on;
//! - **vibrato** is kept off the running sixteenths and let grow on the two
//!   notes that are held;
//! - **time** breathes: every bass note is given a little longer, the
//!   fermata of bar 22 waits, and the last three bars broaden into the
//!   final chord.
//!
//! ```text
//! prelude [OUT.wav] [--play]
//! ```
//!
//! The notes and slurs are the Mutopia Project's edition (typeset by
//! Andreas Scherer from Schirmer, 1916; public domain), bars 33 to 36
//! written out as the one line they sound.

use std::process::ExitCode;

use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::{Bow, Strings, bowed, levels};
use song::{Beat, Curve, Edge, NodeRef, Note, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use string_songs::{GRID, RATE, asked, finish, sixteenths};

/// A separate bow, the start of a slur, and a note inside one.
const B: u8 = 0;
const S: u8 = 1;
const I: u8 = 2;

/// Bars 1 to 41, a note a triple: its length in sixteenths, its pitch
/// (MIDI), and how it is bowed ([`B`], [`S`], [`I`]). Bar 42 is the chord.
#[rustfmt::skip]
const BARS: [&[(u8, u8, u8)]; 41] = [
    // 1
    &[
        (1, 43, S), (1, 50, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 50, B), (1, 59, B), (1, 50, B),
        (1, 43, S), (1, 50, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 50, B), (1, 59, B), (1, 50, B),
    ],
    // 2
    &[
        (1, 43, S), (1, 52, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 52, B), (1, 60, B), (1, 52, B),
        (1, 43, S), (1, 52, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 52, B), (1, 60, B), (1, 52, B),
    ],
    // 3
    &[
        (1, 43, S), (1, 54, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 54, B), (1, 60, B), (1, 54, B),
        (1, 43, S), (1, 54, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 54, B), (1, 60, B), (1, 54, B),
    ],
    // 4
    &[
        (1, 43, S), (1, 55, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 55, B), (1, 59, B), (1, 55, B),
        (1, 43, S), (1, 55, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 55, B), (1, 59, B), (1, 54, B),
    ],
    // 5
    &[
        (1, 43, S), (1, 52, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 55, B), (1, 54, B), (1, 55, B),
        (1, 52, B), (1, 55, B), (1, 54, B), (1, 55, B), (1, 47, B), (1, 50, B), (1, 49, B), (1, 47, B),
    ],
    // 6
    &[
        (1, 49, S), (1, 55, I), (1, 57, I), (1, 55, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 55, B),
        (1, 49, S), (1, 55, I), (1, 57, I), (1, 55, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 55, B),
    ],
    // 7
    &[
        (1, 54, S), (1, 57, I), (1, 62, I), (1, 61, B), (1, 62, B), (1, 57, B), (1, 55, B), (1, 57, B),
        (1, 54, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 50, B), (1, 54, B), (1, 52, B), (1, 50, B),
    ],
    // 8
    &[
        (1, 40, S), (1, 47, I), (1, 55, I), (1, 54, B), (1, 55, B), (1, 47, B), (1, 55, B), (1, 47, B),
        (1, 40, S), (1, 47, I), (1, 55, I), (1, 54, B), (1, 55, B), (1, 47, B), (1, 55, B), (1, 47, B),
    ],
    // 9
    &[
        (1, 40, S), (1, 49, I), (1, 50, I), (1, 52, B), (1, 50, B), (1, 49, B), (1, 47, B), (1, 45, B),
        (1, 55, S), (1, 54, I), (1, 52, I), (1, 62, B), (1, 61, B), (1, 59, B), (1, 57, B), (1, 55, B),
    ],
    // 10
    &[
        (1, 54, S), (1, 52, I), (1, 50, I), (1, 62, B), (1, 57, B), (1, 62, B), (1, 54, B), (1, 57, B),
        (1, 50, S), (1, 52, I), (1, 54, I), (1, 57, B), (1, 55, B), (1, 54, B), (1, 52, B), (1, 50, B),
    ],
    // 11
    &[
        (1, 56, B), (1, 50, B), (1, 53, S), (1, 52, I), (1, 53, I), (1, 50, B), (1, 56, B), (1, 50, B),
        (1, 59, B), (1, 50, B), (1, 53, S), (1, 52, I), (1, 53, I), (1, 50, B), (1, 56, B), (1, 50, B),
    ],
    // 12
    &[
        (1, 48, S), (1, 52, I), (1, 57, I), (1, 59, B), (1, 60, B), (1, 57, B), (1, 52, B), (1, 50, B),
        (1, 48, S), (1, 52, I), (1, 57, I), (1, 59, B), (1, 60, B), (1, 57, B), (1, 54, B), (1, 52, B),
    ],
    // 13
    &[
        (1, 51, S), (1, 54, I), (1, 51, I), (1, 54, B), (1, 57, B), (1, 54, B), (1, 57, B), (1, 54, B),
        (1, 51, S), (1, 54, I), (1, 51, I), (1, 54, B), (1, 57, B), (1, 54, B), (1, 57, B), (1, 54, B),
    ],
    // 14
    &[
        (1, 55, S), (1, 54, I), (1, 52, I), (1, 55, B), (1, 54, B), (1, 55, B), (1, 57, B), (1, 54, B),
        (1, 55, B), (1, 54, B), (1, 52, B), (1, 50, B), (1, 48, B), (1, 47, B), (1, 45, B), (1, 43, B),
    ],
    // 15
    &[
        (1, 42, S), (1, 48, I), (1, 50, I), (1, 48, B), (1, 50, B), (1, 48, B), (1, 50, B), (1, 48, B),
        (1, 42, S), (1, 48, I), (1, 50, I), (1, 48, B), (1, 50, B), (1, 48, B), (1, 50, B), (1, 48, B),
    ],
    // 16
    &[
        (1, 43, S), (1, 47, I), (1, 53, I), (1, 52, B), (1, 53, B), (1, 47, B), (1, 53, B), (1, 47, B),
        (1, 43, S), (1, 47, I), (1, 53, I), (1, 52, B), (1, 53, B), (1, 47, B), (1, 53, B), (1, 47, B),
    ],
    // 17
    &[
        (1, 43, S), (1, 48, I), (1, 52, I), (1, 50, B), (1, 52, B), (1, 48, B), (1, 52, B), (1, 48, B),
        (1, 43, S), (1, 48, I), (1, 52, I), (1, 50, B), (1, 52, B), (1, 48, B), (1, 52, B), (1, 48, B),
    ],
    // 18
    &[
        (1, 43, S), (1, 54, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 54, B), (1, 60, B), (1, 54, B),
        (1, 43, S), (1, 54, I), (1, 60, I), (1, 59, B), (1, 60, B), (1, 54, B), (1, 60, B), (1, 54, B),
    ],
    // 19
    &[
        (1, 43, S), (1, 50, I), (1, 59, I), (1, 57, B), (1, 59, B), (1, 55, B), (1, 54, B), (1, 52, B),
        (1, 50, B), (1, 48, B), (1, 47, B), (1, 45, B), (1, 43, B), (1, 42, B), (1, 40, B), (1, 38, B),
    ],
    // 20
    &[
        (1, 37, S), (1, 45, I), (1, 52, I), (1, 54, B), (1, 55, B), (1, 52, B), (1, 54, B), (1, 55, B),
        (1, 37, S), (1, 45, I), (1, 52, I), (1, 54, B), (1, 55, B), (1, 52, B), (1, 54, B), (1, 55, B),
    ],
    // 21
    &[
        (1, 36, S), (1, 45, I), (1, 50, I), (1, 52, B), (1, 54, B), (1, 50, B), (1, 52, B), (1, 54, B),
        (1, 36, S), (1, 45, I), (1, 50, I), (1, 52, B), (1, 54, B), (1, 50, B), (1, 52, B), (1, 54, B),
    ],
    // 22
    &[
        (1, 36, S), (1, 45, I), (1, 50, I), (1, 54, B), (1, 57, B), (1, 61, B), (3, 62, B), (1, 45, B),
        (1, 47, B), (1, 48, B), (1, 50, B), (1, 52, B), (1, 54, B), (1, 55, B),
    ],
    // 23
    &[
        (1, 57, B), (1, 54, B), (1, 50, B), (1, 52, B), (1, 54, B), (1, 55, B), (1, 57, B), (1, 59, B),
        (1, 60, B), (1, 57, B), (1, 54, B), (1, 55, B), (1, 57, B), (1, 59, B), (1, 60, B), (1, 62, B),
    ],
    // 24
    &[
        (1, 63, S), (1, 62, I), (1, 61, I), (1, 62, B), (1, 62, S), (1, 60, I), (1, 59, I), (1, 60, B),
        (1, 60, B), (1, 57, B), (1, 54, B), (1, 52, B), (1, 50, B), (1, 45, B), (1, 47, B), (1, 48, B),
    ],
    // 25
    &[
        (1, 38, S), (1, 45, I), (1, 50, I), (1, 54, B), (1, 57, B), (1, 59, B), (1, 60, B), (1, 57, B),
        (1, 59, B), (1, 55, B), (1, 50, B), (1, 48, B), (1, 47, B), (1, 43, B), (1, 45, B), (1, 47, B),
    ],
    // 26
    &[
        (1, 38, S), (1, 43, I), (1, 47, I), (1, 50, B), (1, 55, B), (1, 57, B), (1, 59, B), (1, 55, B),
        (1, 61, S), (1, 58, I), (1, 57, I), (1, 58, B), (1, 58, S), (1, 57, I), (1, 56, I), (1, 57, B),
    ],
    // 27
    &[
        (1, 57, S), (1, 55, I), (1, 54, I), (1, 55, B), (1, 55, B), (1, 52, B), (1, 49, B), (1, 47, B),
        (1, 45, S), (1, 49, I), (1, 52, I), (1, 55, B), (1, 57, B), (1, 61, B), (1, 62, B), (1, 61, B),
    ],
    // 28
    &[
        (1, 62, B), (1, 57, B), (1, 54, S), (1, 52, I), (1, 54, I), (1, 57, B), (1, 50, B), (1, 54, B),
        (1, 45, B), (1, 50, B), (1, 49, B), (1, 47, B), (1, 45, B), (1, 43, B), (1, 42, B), (1, 40, B),
    ],
    // 29
    &[
        (2, 38, B), (1, 60, S), (1, 59, I), (1, 57, I), (1, 55, I), (1, 54, I), (1, 52, I), (1, 50, I),
        (1, 60, S), (1, 59, I), (1, 57, I), (1, 55, I), (1, 54, I), (1, 52, I), (1, 50, I),
    ],
    // 30
    &[
        (1, 48, I), (1, 59, S), (1, 57, I), (1, 55, I), (1, 54, I), (1, 52, I), (1, 50, I), (1, 48, I),
        (1, 47, I), (1, 57, S), (1, 55, I), (1, 54, I), (1, 52, I), (1, 50, I), (1, 48, I), (1, 47, I),
    ],
    // 31
    &[
        (1, 45, I), (1, 55, S), (1, 54, I), (1, 52, I), (1, 54, B), (1, 57, B), (1, 50, B), (1, 57, B),
        (1, 52, B), (1, 57, B), (1, 54, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 52, B), (1, 57, B),
    ],
    // 32
    &[
        (1, 54, B), (1, 57, B), (1, 50, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 52, B), (1, 57, B),
        (1, 54, B), (1, 57, B), (1, 50, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 52, B), (1, 57, B),
    ],
    // 33
    &[
        (1, 54, B), (1, 57, B), (1, 50, B), (1, 57, B), (1, 52, B), (1, 57, B), (1, 54, B), (1, 57, B),
        (1, 55, B), (1, 57, B), (1, 57, B), (1, 57, B), (1, 59, B), (1, 57, B), (1, 50, B), (1, 57, B),
    ],
    // 34
    &[
        (1, 57, B), (1, 57, B), (1, 59, B), (1, 57, B), (1, 60, B), (1, 57, B), (1, 50, B), (1, 57, B),
        (1, 59, B), (1, 57, B), (1, 60, B), (1, 57, B), (1, 62, B), (1, 57, B), (1, 59, B), (1, 57, B),
    ],
    // 35
    &[
        (1, 60, B), (1, 57, B), (1, 59, B), (1, 57, B), (1, 60, B), (1, 57, B), (1, 57, B), (1, 57, B),
        (1, 59, B), (1, 57, B), (1, 57, B), (1, 57, B), (1, 59, B), (1, 57, B), (1, 55, B), (1, 57, B),
    ],
    // 36
    &[
        (1, 57, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 57, B), (1, 57, B), (1, 54, B), (1, 57, B),
        (1, 55, B), (1, 57, B), (1, 54, B), (1, 57, B), (1, 55, B), (1, 57, B), (1, 52, B), (1, 57, B),
    ],
    // 37
    &[
        (1, 54, B), (1, 57, B), (1, 50, B), (1, 52, B), (1, 53, B), (1, 50, B), (1, 54, B), (1, 50, B),
        (1, 55, B), (1, 50, B), (1, 56, B), (1, 50, B), (1, 57, B), (1, 50, B), (1, 58, B), (1, 50, B),
    ],
    // 38
    &[
        (1, 59, B), (1, 50, B), (1, 60, B), (1, 50, B), (1, 61, B), (1, 50, B), (1, 62, B), (1, 50, B),
        (1, 63, B), (1, 50, B), (1, 64, B), (1, 50, B), (1, 65, B), (1, 50, B), (1, 66, B), (1, 50, B),
    ],
    // 39
    &[
        (1, 67, S), (1, 59, I), (1, 50, I), (1, 59, B), (1, 67, B), (1, 59, B), (1, 67, B), (1, 59, B),
        (1, 67, S), (1, 59, I), (1, 50, I), (1, 59, B), (1, 67, B), (1, 59, B), (1, 67, B), (1, 59, B),
    ],
    // 40
    &[
        (1, 67, S), (1, 57, I), (1, 50, I), (1, 57, B), (1, 67, B), (1, 57, B), (1, 67, B), (1, 57, B),
        (1, 67, S), (1, 57, I), (1, 50, I), (1, 57, B), (1, 67, B), (1, 57, B), (1, 67, B), (1, 57, B),
    ],
    // 41
    &[
        (1, 66, S), (1, 60, I), (1, 50, I), (1, 60, B), (1, 66, B), (1, 60, B), (1, 66, B), (1, 60, B),
        (1, 66, S), (1, 60, I), (1, 50, I), (1, 60, B), (1, 66, B), (1, 60, B), (1, 66, B), (1, 60, B),
    ],
];

/// The last chord, low to high: G2, B3, G4.
const CHORD: [f32; 3] = [43.0, 59.0, 67.0];

/// Thousandths of a beat a minute the piece moves at when nothing holds it
/// back.
const MBPM: f64 = 64_000.0;

/// How loud each bar begins, 0 (as soft as it gets) to 1 (as loud): bar 1
/// first, the chord's bar last. Between bars it moves evenly.
const PLAN: [f32; 42] = [
    0.50, 0.55, 0.60, 0.55, 0.60, 0.62, 0.68, 0.58, 0.62, 0.70, 0.55, 0.62, 0.58, 0.66, 0.50,
    0.55, 0.58, 0.64, 0.72, 0.55, 0.50, 0.60, 0.62, 0.66, 0.62, 0.68, 0.72, 0.76, 0.78, 0.68,
    0.45, 0.48, 0.52, 0.58, 0.64, 0.70, 0.72, 0.82, 0.95, 0.92, 0.90, 1.00,
];

/// The bar of the fermata (from 0) and the sixteenths its held D lasts.
const FERMATA: usize = 21;
const HELD: std::ops::Range<usize> = 6..9;

/// How fast sixteenth `step` of bar `bar` (from 0) goes, as a share of
/// [`MBPM`].
fn pace(bar: usize, step: usize) -> f64 {
    // The bass notes of a bar are leant on.
    let lean = match step {
        0 => 0.86,
        8 => 0.93,
        1 => 0.97,
        _ => 1.02,
    };
    let along = step as f64 / GRID as f64;
    let phrase = match bar {
        0 => 0.94,
        18 => 0.96,
        19 | 20 => 0.97,
        // The fermata: slowing into the held note, waiting on it, gathering after.
        FERMATA => {
            return match step {
                0..=3 => 0.95,
                4 => 0.85,
                5 => 0.7,
                6..=8 => 0.28,
                9 => 0.7,
                10 => 0.8,
                11 => 0.9,
                _ => 1.0,
            };
        }
        28 | 29 => 1.03,
        // The open A's bars begin held back and are let go.
        30..=35 => 0.96 + 0.014 * (bar - 30) as f64,
        // The climb pushes on, and broadens at its top.
        36 => 1.03,
        37 if step >= 12 => 0.9,
        37 => 1.03,
        38 => 0.94,
        39 => 0.92,
        // The last bar of sixteenths slows into the chord.
        40 if step >= 8 => 0.85 - 0.3 * (along - 0.5) * 2.0,
        40 => 0.9,
        // The chord: rolled quickly, then held.
        41 if step == 0 => 1.6,
        41 => 0.5,
        _ => 1.0,
    };
    lean * phrase
}

/// The piece's time: a tempo a sixteenth.
fn time() -> Result<TempoMap, String> {
    let mut segments = Vec::new();
    for bar in 0..PLAN.len() {
        for step in 0..GRID {
            let mbpm = (MBPM * pace(bar, step)).round() as u32;
            let tempo = Tempo::hold(mbpm).map_err(|e| format!("{e:?}"))?;
            segments.push((sixteenths(bar * GRID + step), tempo));
        }
    }
    TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &segments).map_err(|e| format!("{e:?}"))
}

/// How loud sixteenth `at` of the piece is, 0 to 1: the plan, with the
/// first note of each half bar leant on.
fn loud(at: usize) -> f32 {
    let (bar, step) = (at / GRID, at % GRID);
    let from = PLAN.get(bar).copied().unwrap_or(0.6);
    let to = PLAN.get(bar + 1).copied().unwrap_or(from);
    let plan = from + (to - from) * step as f32 / GRID as f32;
    let lean = match step % 8 {
        0 => 0.08,
        4 => 0.03,
        _ => 0.0,
    };
    // The fermata's note is grown into.
    let held = if bar == FERMATA && HELD.contains(&step) {
        0.15
    } else {
        0.0
    };
    (plan + lean + held).clamp(0.0, 1.0)
}

/// A loudness as the bow's level (dB).
fn level(loud: f32) -> f32 {
    (loud - 0.6) * 18.0
}

/// The furthest a finger reaches along one string under a bow, in
/// semitones: wider than this, a slur crosses to another string.
const REACH: f32 = 12.0;

/// One stroke of the bow: where it starts (sixteenths), the notes under it
/// (each a length and a pitch), and whether it carries a slur on from the
/// stroke before (across a string: joined to it, not begun afresh).
struct Stroke {
    at: usize,
    joined: bool,
    notes: Vec<(usize, f32)>,
}

/// The score as strokes: each other note one, each slur one for as long as
/// its notes lie within a finger's [`REACH`] on one string.
fn strokes() -> Vec<Stroke> {
    let mut out: Vec<Stroke> = Vec::new();
    let mut at = 0;
    for &(len, pitch, how) in BARS.iter().copied().flatten() {
        let note = (usize::from(len), f32::from(pitch));
        let reached = out.last().is_some_and(|stroke| {
            let pitches = stroke.notes.iter().map(|n| n.1).chain([note.1]);
            let (low, high) = pitches.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p), h.max(p)));
            high - low <= REACH
        });
        match out.last_mut() {
            Some(stroke) if how == I && reached => stroke.notes.push(note),
            _ => out.push(Stroke {
                at,
                joined: how == I,
                notes: vec![note],
            }),
        }
        at += usize::from(len);
    }
    out
}

/// A stroke as one note of the cello: bowed at its lowest pitch (the string
/// it lies on), the finger stepping to each note in turn, its level
/// following the plan, vibrato only if it is held.
fn bowed_stroke(s: &mut SongBuilder, cello: NodeRef<Strings>, stroke: &Stroke) {
    let low = stroke.notes.iter().map(|n| n.1).fold(f32::MAX, f32::min);
    let len: usize = stroke.notes.iter().map(|n| n.0).sum();
    let first = loud(stroke.at);
    let (mut fingers, mut levels) = (Vec::new(), Vec::new());
    let mut into = 0;
    for &(n, pitch) in &stroke.notes {
        fingers.push((sixteenths(into), pitch - low));
        levels.push((sixteenths(into), level(loud(stroke.at + into))));
        into += n;
    }
    // A bow alone tapers; a slur carries to its last note.
    let last = levels.last().map_or(0.0, |l| l.1);
    let taper = if stroke.notes.len() == 1 { 1.5 } else { 0.5 };
    levels.push((sixteenths(len), last - taper));
    // A finger lands in about a hundredth of a second.
    let land = Edge::After(Beat::parts::<64>(1));
    let held = len >= 3 && stroke.notes.len() == 1;
    let vibrato = if held {
        Curve::new([(Beat::ZERO, 0.2), (sixteenths(len), 1.6)])
    } else {
        Curve::constant(0.3)
    };
    // A slur carried across a string is laid on, not struck.
    let join = if stroke.joined { 0.12 } else { 0.0 };
    let note = Note::new(sixteenths(stroke.at), sixteenths(len), Bow::at(low))
        .velocity((0.35 + 0.6 * first - join).clamp(0.3, 1.0))
        .curve(Strings::PITCH, Curve::steps(land, fingers))
        .curve(Strings::GAIN, Curve::new(levels))
        .curve(Strings::FORCE, Curve::constant(0.8 + 0.5 * first - join))
        .curve(Strings::TIMBRE, Curve::constant(((first - 0.6) * 0.8).clamp(-0.6, 0.6)))
        .curve(Strings::VIBRATO, vibrato);
    s.note(cello, note);
}

/// The last chord: its bass struck first and left, the upper two notes
/// held, swelling into their vibrato and dying away.
fn chord(s: &mut SongBuilder, cello: NodeRef<Strings>) {
    let at = BARS.len() * GRID;
    let full = level(1.0);
    for (i, pitch) in CHORD.into_iter().enumerate() {
        let (start, len) = if i == 0 { (0, 6) } else { (1, GRID - 1) };
        let end = sixteenths(len);
        let dies = Curve::new([
            (Beat::ZERO, full),
            (sixteenths(len / 2), full - 1.0),
            (end, full - 16.0),
        ]);
        let note = Note::new(sixteenths(at + start), end, Bow::at(pitch))
            .velocity(0.95)
            .curve(Strings::GAIN, dies)
            .curve(Strings::FORCE, Curve::constant(1.3))
            .curve(Strings::VIBRATO, Curve::new([(Beat::ZERO, 0.3), (end, 1.5)]));
        s.note(cello, note);
    }
}

/// The Prelude as a song, and how many seconds it lasts.
fn song() -> Result<(Song, f64), String> {
    let map = time()?;
    let end = map
        .frame(sixteenths(PLAN.len() * GRID))
        .map_err(|e| format!("{e:?}"))?;
    let mut s = SongBuilder::new(map);
    // A stone room for one cello: a longer, brighter tail than a hall's.
    let room = Space {
        decay: 2.8,
        size: 1.3,
        damp: 0.35,
        predelay: 0.025,
        ..Space::PLAIN
    };
    let desk = Desk::with_master(&mut s, room, MasterSettings::BAND);
    let cello = s.add(Strings::new(bowed::CELLO));
    let track = Track {
        level: levels::of("cello").unwrap_or(0.0),
        room: Some(-9.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, cello.pair(), track);
    for stroke in strokes() {
        bowed_stroke(&mut s, cello, &stroke);
    }
    chord(&mut s, cello);
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    Ok((song, end.0 as f64 / f64::from(RATE)))
}

fn main() -> ExitCode {
    let (out, listen) = asked("bach-prelude.wav");
    let done = song().and_then(|(song, length)| finish(&song, length, &out, listen));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("prelude: {e}");
            ExitCode::FAILURE
        }
    }
}
