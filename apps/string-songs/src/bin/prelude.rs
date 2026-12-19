//! The Prelude of J. S. Bach's first suite for cello alone (BWV 1007), on
//! the bowed cello, played rather than read out:
//!
//! - **slurs** are one stroke of the bow, each note under it slurred on
//!   from the last, the other notes a bow each;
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

use dsp::{BowedPatch, MasterSettings};
use fx::desk::{Desk, Space, Track};
use fx::{Band, Both};
use instruments::node::{Bow, BowedPreset, Strings, bowed, levels};
use song::{Beat, Curve, NodeRef, Note, Song, SongBuilder, SongFrame, Tempo, TempoMap};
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

/// Bells on the cello (Hz, Q, dB): where its third-octave spectrum over the
/// whole piece stood off the three cellists'.
const TONE: [(f32, f32, f32); 10] = [
    (68.0, 2.0, -6.0),
    (100.0, 4.0, -8.0),
    (125.0, 5.0, 5.5),
    (160.0, 4.0, -3.5),
    (250.0, 4.0, -3.0),
    (630.0, 3.0, -6.0),
    (820.0, 2.0, 3.0),
    (1500.0, 0.8, -15.0),
    (5000.0, 2.0, -4.0),
    (10000.0, 0.8, 11.0),
];

/// The last chord, low to high: G2, B3, G4.
const CHORD: [f32; 3] = [43.0, 59.0, 67.0];

/// How loud each bar is, 0 (as soft as it gets) to 1 (as loud): bar 1
/// first, the chord's bar last. Between bars it moves evenly. The shape is
/// the middle one, a bar at a time, of three cellists' recordings of the
/// piece (Yo-Yo Ma, Ophelie Gaillard, Mischa Maisky), a decibel a twentieth.
const PLAN: [f32; 42] = [
    0.40, 0.42, 0.62, 0.49, 0.55, 0.62, 0.66, 0.59, 0.66, 0.68, 0.66, 0.46, 0.56, 0.69, 0.57,
    0.52, 0.65, 0.80, 0.74, 0.76, 0.75, 0.48, 0.64, 0.70, 0.71, 0.78, 0.80, 0.78, 0.42, 0.56,
    0.64, 0.44, 0.48, 0.62, 0.51, 0.52, 0.57, 0.93, 0.84, 0.85, 0.79, 0.85,
];

/// How long each bar takes, in seconds: the middle one of the same three
/// recordings, a bar at a time. About 72 beats a minute, broader through
/// the long scales of bars 19 and 20 and into bar 29, waiting on bar 22's
/// fermata, quick again in the open A's bars and slowing into the chord.
const BAR_S: [f64; 42] = [
    3.53, 3.18, 3.25, 3.68, 3.59, 3.33, 3.27, 3.25, 3.41, 3.32, 3.63, 3.34, 3.36, 3.19, 3.45,
    3.22, 3.15, 3.52, 4.14, 4.08, 3.26, 5.86, 3.24, 3.22, 3.46, 3.72, 3.63, 4.05, 4.98, 3.40,
    3.74, 3.22, 3.08, 3.30, 3.17, 3.09, 3.77, 3.68, 3.24, 3.22, 4.31, 5.00,
];

/// The bar of the fermata (from 0) and the sixteenths its held D lasts.
const FERMATA: usize = 21;
const HELD: std::ops::Range<usize> = 6..9;

/// How long sixteenth `step` of bar `bar` (from 0) is against the others of
/// its bar.
fn share(bar: usize, step: usize) -> f64 {
    match (bar, step) {
        // The fermata: slowing into the held note, waiting on it, gathering after.
        (FERMATA, 0..=3) => 1.0,
        (FERMATA, 4) => 1.1,
        (FERMATA, 5) => 1.3,
        (FERMATA, 6..=8) => 2.37,
        (FERMATA, 9) => 1.5,
        (FERMATA, 10) => 1.25,
        (FERMATA, 11) => 1.1,
        (FERMATA, _) => 1.0,
        // The last bar of sixteenths slows into the chord.
        (40, 8..) => 1.0 + 0.1 * (step - 7) as f64,
        // The chord is rolled quickly, then held.
        (41, 0) => 0.25,
        // The bass notes of a bar are leant on; no two other notes are
        // quite as long as each other.
        (_, 0) => 1.18,
        (_, 8) => 1.08,
        (_, 1) => 1.03,
        _ => 0.98 + 0.025 * f64::from(uneven(bar * GRID + step, 1)),
    }
}

/// A number from -1 to 1 that is always the same for sixteenth `at` and
/// `what` it is for: the small unevenness of a hand.
fn uneven(at: usize, what: u32) -> f32 {
    let mut h = (at as u32).wrapping_mul(0x9E37_79B9) ^ what.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 32_767.5 - 1.0
}

/// The piece's time: a tempo a sixteenth, each bar as long as [`BAR_S`]
/// says.
fn time() -> Result<TempoMap, String> {
    let mut segments = Vec::new();
    for (bar, seconds) in BAR_S.into_iter().enumerate() {
        let whole: f64 = (0..GRID).map(|step| share(bar, step)).sum();
        for step in 0..GRID {
            // (A sixteenth of `d` seconds is a quarter of a beat at 15 / d a minute.)
            let d = seconds * share(bar, step) / whole;
            let tempo = Tempo::hold((15_000.0 / d).round() as u32).map_err(|e| format!("{e:?}"))?;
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
        0 => 0.06,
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

/// A loudness as decibels from the piece's middle.
fn level(loud: f32) -> f32 {
    (loud - 0.6) * 20.0
}

/// How fast the bow is drawn (a note's velocity) for a stroke `db` from the
/// middle: the model's own loudness, measured a note at a time, read
/// backwards. A faster bow is louder and a little brighter, as a bow is.
fn bow_speed(db: f32) -> f32 {
    const MEASURED: [(f32, f32); 6] = [
        (-10.3, 0.15),
        (-4.5, 0.35),
        (0.0, 0.55),
        (3.5, 0.75),
        (6.6, 0.95),
        (7.4, 1.0),
    ];
    let mut speed = 0.15;
    for pair in MEASURED.windows(2) {
        if let [(d0, v0), (d1, v1)] = *pair
            && db >= d0
        {
            speed = v0 + (v1 - v0) * ((db - d0) / (d1 - d0)).min(1.0);
        }
    }
    speed
}

/// How a bow that is not on a bass note starts: this at the softest, and
/// this much more at the loudest (1: a plain stroke).
const ATTACK: (f32, f32) = (0.4, 0.4);

/// How far the cello's open strings ring in sympathy with the others
/// (`dsp::BowedPatch::sympathy`).
const SYMPATHY: f32 = 0.25;

/// How fast the held notes are rocked against the cello's own vibrato: a
/// little slower, as a cellist's is on a long note.
const ROCK: f32 = 0.9;

/// How much brighter the cello's harder strokes are, and how much duller
/// each lower string (`dsp::BowedPatch::edge`, `dull`).
const EDGE: f32 = 3.0;
const DULL: f32 = 0.6;

/// How long a stopped string rings once its bow has gone, against the
/// model's own (`dsp::BowedPatch::rings`).
const RINGS: f32 = 0.3;

/// The cello's open strings: a note on one has no finger to rock or to
/// land a shade off.
const OPEN: [f32; 4] = [36.0, 43.0, 50.0, 57.0];

/// One stroke of the bow: where it starts (sixteenths), and the notes under
/// it (each a length and a pitch).
struct Stroke {
    at: usize,
    notes: Vec<(usize, f32)>,
}

/// The score as strokes: each slur one, each other note one.
fn strokes() -> Vec<Stroke> {
    let mut out: Vec<Stroke> = Vec::new();
    let mut at = 0;
    for &(len, pitch, how) in BARS.iter().copied().flatten() {
        let note = (usize::from(len), f32::from(pitch));
        match out.last_mut() {
            Some(stroke) if how == I => stroke.notes.push(note),
            _ => out.push(Stroke {
                at,
                notes: vec![note],
            }),
        }
        at += usize::from(len);
    }
    out
}

/// A stroke on the cello: its first note bowed, each note after it slurred
/// on under the same bow (held a moment past the next one's start, which
/// takes it over). How loud a note is is how fast the bow moves, and a
/// louder note is a brighter one. Vibrato only on a note that is held.
fn bowed_stroke(s: &mut SongBuilder, cello: NodeRef<Strings>, stroke: &Stroke) {
    let alone = stroke.notes.len() == 1;
    // No two strokes are quite as loud as each other.
    let own = 0.3 * uneven(stroke.at, 2);
    // A bow alone is lifted a moment before the next and tapers; a slurred
    // note lasts into the next, which takes the bow over.
    let lift = Beat::parts::<128>(1);
    let over = Beat::parts::<64>(1);
    let mut into = 0;
    for (i, &(len, pitch)) in stroke.notes.iter().enumerate() {
        let at = stroke.at + into;
        into += len;
        let last = i + 1 == stroke.notes.len();
        let whole = sixteenths(len);
        let length = if !last {
            whole.checked_add(over).unwrap_or(whole)
        } else if alone && len == 1 {
            whole.checked_sub(lift).unwrap_or(whole)
        } else {
            whole
        };
        let db = level(loud(at)) + own;
        // A stopped note lands within a few cents of true; an open string
        // has no finger to land, or to rock.
        let open = OPEN.contains(&pitch);
        let off = if open { 0.0 } else { 0.04 * uneven(at, 3) };
        let vibrato = if alone && len >= 3 {
            Curve::new([(Beat::ZERO, 0.2), (length, 2.1)])
        } else if open {
            Curve::constant(0.0)
        } else {
            Curve::constant(0.3)
        };
        let taper = if !last {
            0.0
        } else if alone {
            2.5
        } else {
            0.5
        };
        // How the bow starts: bitten on the bass notes of a loud bar, laid
        // on in a soft one, and laid on gently for a note that is held.
        let full = loud(at);
        let attack = if alone && len >= 3 {
            0.5
        } else if at.is_multiple_of(8) {
            1.0 + 1.5 * (full - 0.6).max(0.0)
        } else {
            ATTACK.0 + ATTACK.1 * full
        };
        // The held note's vibrato is slower and wider than the hand's own.
        let rock = if alone && len >= 3 { ROCK } else { 1.0 };
        // A note at an open string's pitch is played on that string, open,
        // as a cellist plays this piece: it rings on under what follows.
        let plain = match OPEN.iter().position(|o| *o == pitch) {
            Some(string) => Bow::at(pitch).on(string as u8),
            None => Bow::at(pitch),
        };
        let hit = if i == 0 {
            plain.attack(attack.clamp(0.25, 4.0)).rocked(rock)
        } else {
            plain.slurred()
        };
        let note = Note::new(sixteenths(at), length, hit)
            .velocity(bow_speed(db))
            .curve(Strings::PITCH, Curve::constant(off))
            .curve(Strings::GAIN, Curve::new([(Beat::ZERO, 0.0), (length, -taper)]))
            .curve(Strings::TIMBRE, Curve::constant((db / 9.0).clamp(-1.0, 1.0)))
            .curve(Strings::VIBRATO, vibrato);
        s.note(cello, note);
    }
}

/// The last chord: its bass struck first and left, the upper two notes
/// held, swelling into their vibrato and dying away.
fn chord(s: &mut SongBuilder, cello: NodeRef<Strings>) {
    let at = BARS.len() * GRID;
    for (i, pitch) in CHORD.into_iter().enumerate() {
        let (start, len) = if i == 0 { (0, 6) } else { (1, GRID - 1) };
        let end = sixteenths(len);
        let dies = Curve::new([
            (Beat::ZERO, 0.0),
            (sixteenths(2 * len / 3), -2.0),
            (end, -6.0),
        ]);
        // (G on its open string, B on the D string, the top G on the A.)
        let hit = Bow::at(pitch).on(i as u8 + 1).attack(1.5).rocked(ROCK);
        let note = Note::new(sixteenths(at + start), end, hit)
            .velocity(bow_speed(level(0.95)))
            .curve(Strings::GAIN, dies)
            .curve(Strings::FORCE, Curve::constant(1.2))
            .curve(Strings::TIMBRE, Curve::constant(0.8))
            .curve(Strings::VIBRATO, Curve::new([(Beat::ZERO, 0.3), (end, 2.0)]));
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
    // A hall, as the cellists are recorded in: a long tail, heard a good
    // deal of.
    let room = Space {
        decay: 1.0,
        size: 0.6,
        damp: 0.5,
        predelay: 0.02,
        ..Space::PLAIN
    };
    let desk = Desk::with_master(&mut s, room, MasterSettings::BAND);
    // A cello whose open strings ring with what is played on the others.
    let patch = BowedPatch {
        sympathy: SYMPATHY,
        edge: EDGE,
        dull: DULL,
        rings: RINGS,
        ..BowedPatch::CELLO
    };
    let cello = s.add(Strings::new(BowedPreset {
        patch,
        ..bowed::CELLO
    }));
    // The cello's tone brought toward the reference's long-term spectrum.
    let mut sound = cello.pair();
    for (hz, q, db) in TONE {
        let eq = s.add(Both::<Band>::new());
        s.bind(eq, Both::port(Band::FREQ), Curve::constant(hz));
        s.bind(eq, Both::port(Band::Q), Curve::constant(q));
        s.bind(eq, Both::port(Band::GAIN), Curve::constant(db));
        sound = s.chain(sound, eq);
    }
    let track = Track {
        level: levels::of("cello").unwrap_or(0.0),
        room: Some(0.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, sound, track);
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
