//! The contrast: eight bars of another, darker music that the breaks then
//! attack, played by a band of four or five and recorded. Its harmony
//! leaves home through modal, lament, pedal or deceptive turns, pivots in
//! bar 7 and closes on the tonic in bar 8. Its lead is a tune shaped by
//! varied contour archetypes in one of seven phrase plans (sentence, period,
//! call-and-response, rising sequence, ostinato riff, wide arch or
//! fragmented bursts) and closed one of six ways; under it a rhythmic
//! ostinato on the chord's tones, a pad voice-led bar to bar, now and then
//! a counter-line moving against the lead, and a bell on accented bars.

use super::D;
use crate::pattern::draw::{Draw, Key};
use crate::pattern::form::Placed;
use crate::pattern::score::{Fretted, Mark, Pitch, Rigged, Sounding, Vel, Voice, Voiced};
use crate::pattern::time::{Q, Refused, refuse};
use ::synth::instruments::Played;
use ::synth::instruments::node::bowed::{self, Bow, BowedPreset, Strings};
use ::synth::instruments::node::guitar::{self, Guitar};
use ::synth::instruments::node::struck::{self, Bars, Struck, StruckPreset};
use ::synth::instruments::node::sung::{self, ChoirPreset};
use ::synth::instruments::node::synth;
use ::synth::instruments::node::{
    Choirs, Grand, Hands, Harpsichord, Key as Pressed, Keyed, Listed, Pad, Pipes, Sung, Swell,
    Tines, TinesPreset, Tone, WaveSynth, band, pad, tines,
};
use dsp::{Bowing, Touch};

/// The modes a contrast may be in, by place: phrygian, locrian, harmonic
/// minor, hijaz, minor, major, dorian, lydian.
const SCALES: [[i32; 7]; 8] = [
    [0, 1, 3, 5, 7, 8, 10],
    [0, 1, 3, 5, 6, 8, 10],
    [0, 2, 3, 5, 7, 8, 11],
    [0, 1, 4, 5, 7, 8, 10],
    [0, 2, 3, 5, 7, 8, 10],
    [0, 2, 4, 5, 7, 9, 11],
    [0, 2, 3, 5, 7, 9, 10],
    [0, 2, 4, 6, 7, 9, 11],
];

/// The first four chords a lighter theme may open with, the two that open
/// its answer, and the chord its seventh bar turns on (the dominant in a
/// major mode, the flat seventh in a minor one).
const LIGHT_FOURS: [[i32; 4]; 16] = [
    [0, 5, 2, 6],
    [0, 5, 3, 4],
    [0, 3, 5, 4],
    [0, 6, 5, 6],
    [0, 2, 3, 5],
    [0, 3, 6, 2],
    [3, 4, 2, 5],
    [5, 3, 0, 4],
    [0, 1, 0, 1],
    [0, 3, 0, 3],
    [0, 4, 5, 2],
    [0, 6, 3, 0],
    [3, 0, 4, 5],
    [0, 0, 3, 4],
    [5, 6, 0, 2],
    [1, 4, 0, 5],
];
const LIGHT_TWOS: [[i32; 2]; 10] = [
    [5, 3],
    [3, 5],
    [0, 5],
    [2, 3],
    [3, 4],
    [1, 4],
    [5, 2],
    [6, 3],
    [1, 3],
    [3, 2],
];

/// Who may play the lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lead {
    Violin,
    Viola,
    Cello,
    Glass,
    Theremin,
    MusicBox,
    Vibes,
    Epiano,
    Glockenspiel,
    Square,
}

impl Key for Lead {
    fn key(self) -> u64 {
        match self {
            Lead::Violin => 1,
            Lead::Viola => 2,
            Lead::Cello => 3,
            Lead::Glass => 4,
            Lead::Theremin => 5,
            Lead::MusicBox => 6,
            Lead::Vibes => 7,
            Lead::Epiano => 8,
            Lead::Glockenspiel => 9,
            Lead::Square => 10,
        }
    }
}

/// Who may hold the chords under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chords {
    DarkPads,
    ChoirPads,
    Organ,
    AirPads,
    Strings,
    Epiano,
    CleanKeys,
    Grand,
}

impl Key for Chords {
    fn key(self) -> u64 {
        match self {
            Chords::DarkPads => 1,
            Chords::ChoirPads => 2,
            Chords::Organ => 3,
            Chords::AirPads => 4,
            Chords::Strings => 5,
            Chords::Epiano => 6,
            Chords::CleanKeys => 7,
            Chords::Grand => 8,
        }
    }
}

/// Who may sing or bow the counter-line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Counter {
    DoubleBass,
    /// A men's chant pitched low: the witch voice.
    Chant,
    Cello,
}

/// Who may strike the bell (the theme's tolling).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toll {
    TamTam,
    Gong,
    TempleBell,
    Bell,
    Bowl,
    Glockenspiel,
}

impl Key for Toll {
    fn key(self) -> u64 {
        match self {
            Toll::TamTam => 1,
            Toll::Gong => 2,
            Toll::TempleBell => 3,
            Toll::Bell => 4,
            Toll::Bowl => 5,
            Toll::Glockenspiel => 6,
        }
    }
}

/// A world's band: its modes (places in the table of modes), the lead's
/// rhythms, who may play each role, how often the counter-line comes,
/// the bars the bell strikes.
pub(super) struct Band {
    pub scales: &'static [(usize, u32)],
    /// Its changes: the first four chords, the two that open the answer,
    /// the chord its seventh bar turns on in a minor mode.
    pub fours: &'static [[i32; 4]],
    pub twos: &'static [[i32; 2]],
    pub turn: i32,
    /// The rhythms its chords are struck in (none: held a bar), and who
    /// holds a pad under them besides (none: no one).
    pub comp: &'static [Cell],
    pub pads: &'static [(Chords, u32)],
    pub cells: &'static [Cell],
    pub leads: &'static [(Lead, u32)],
    pub figures: &'static [(Figure, u32)],
    pub chords: &'static [(Chords, u32)],
    pub counter: (Counter, f64),
    pub bells: &'static [(Toll, u32)],
    pub bell_bars: &'static [u32],
}

/// The dark band: bowed strings in tremolo, an ostinato, cloud pads, the
/// double bass now and then, a tam-tam, a gong or a temple bell.
pub(super) const DARK: Band = Band {
    fours: &FOURS,
    twos: &TWOS,
    turn: 1,
    comp: &[],
    pads: &[],
    scales: &[(0, 2), (1, 1), (2, 1), (3, 1)],
    cells: &CELLS,
    leads: &[(Lead::Violin, 2), (Lead::Viola, 1), (Lead::Cello, 1)],
    figures: &[
        (Figure::Violin, 2),
        (Figure::Viola, 2),
        (Figure::Harpsichord, 1),
        (Figure::Bell, 1),
        (Figure::Kenong, 1),
    ],
    chords: &[(Chords::DarkPads, 1)],
    counter: (Counter::DoubleBass, 0.6),
    bells: &[(Toll::TamTam, 1), (Toll::Gong, 1), (Toll::TempleBell, 1)],
    bell_bars: &[0, 2, 4, 6],
};

/// The melodic band: a music box, vibes, an electric piano, a glockenspiel
/// or a square lead singing the old lyric rhythms; the electric piano,
/// clean keys or the grand comping; a marimba or clean keys on the figure;
/// air pads or strings held under; a cello now and then; a bell, a bowl or
/// a glockenspiel.
pub(super) const MELODIC: Band = Band {
    scales: &[(4, 2), (6, 1), (5, 1), (7, 1)],
    fours: &LIGHT_FOURS,
    twos: &LIGHT_TWOS,
    turn: 6,
    comp: &[
        &[(0, 8), (8, 8)],
        &[(0, 12), (12, 4)],
        &[(0, 6), (6, 6), (12, 4)],
        &[(2, 6), (8, 8)],
        &[(0, 4), (6, 6), (12, 4)],
    ],
    pads: &[(Chords::AirPads, 2), (Chords::Strings, 1)],
    cells: &LYRIC,
    leads: &[
        (Lead::MusicBox, 2),
        (Lead::Vibes, 2),
        (Lead::Epiano, 2),
        (Lead::Glockenspiel, 1),
        (Lead::Square, 1),
    ],
    figures: &[
        (Figure::Marimba, 2),
        (Figure::MusicBox, 1),
        (Figure::CleanKeys, 1),
    ],
    chords: &[
        (Chords::Epiano, 2),
        (Chords::CleanKeys, 1),
        (Chords::Grand, 1),
    ],
    counter: (Counter::Cello, 0.4),
    bells: &[(Toll::Bell, 1), (Toll::Bowl, 1), (Toll::Glockenspiel, 1)],
    bell_bars: &[0, 4],
};

// The genres share the phrase writer, but give its question and answer
// different pockets, harmonic vocabularies and players.
pub(super) const MASH: Band = Band {
    leads: &[(Lead::Square, 2), (Lead::Violin, 1)],
    figures: &[(Figure::Harpsichord, 1), (Figure::Kenong, 1)],
    chords: &[(Chords::Organ, 1)],
    cells: &[
        &[(0, 3), (3, 2), (6, 2), (9, 3), (12, 4)],
        &[(0, 6), (7, 1), (12, 4)],
        &[(2, 2), (6, 2), (10, 2), (14, 2)],
        &[(0, 2), (2, 1), (3, 1), (6, 2), (10, 4)],
        &[(4, 4), (10, 2), (12, 2), (14, 2)],
        &[(0, 3), (6, 3), (12, 4)],
        &[(6, 2), (8, 6)],
    ],
    ..DARK
};

pub(super) const LOLI: Band = Band {
    scales: &[(5, 3), (7, 2)],
    leads: &[(Lead::Square, 3), (Lead::Glockenspiel, 1)],
    figures: &[(Figure::MusicBox, 1)],
    counter: (Counter::Cello, 0.0),
    cells: &[
        &[(0, 2), (2, 1), (3, 1), (4, 3), (8, 2), (10, 2), (12, 4)],
        &[(0, 3), (3, 1), (4, 2), (6, 2), (8, 6)],
        &[(2, 2), (4, 2), (6, 2), (8, 2), (10, 2), (12, 2)],
        &[(0, 2), (3, 2), (6, 2), (10, 2), (12, 4)],
        &[(4, 2), (6, 2), (8, 4), (14, 2)],
        &[(0, 4), (6, 2), (8, 2), (10, 6)],
        &[(0, 6), (8, 2), (10, 6)],
    ],
    ..MELODIC
};

pub(super) const NEURO: Band = Band {
    scales: &[(0, 2), (4, 1)],
    leads: &[(Lead::Glass, 2), (Lead::Theremin, 1)],
    cells: &[
        &[(0, 6), (10, 4)],
        &[(0, 3), (6, 2), (11, 5)],
        &[(4, 8)],
        &[(2, 3), (8, 2), (12, 4)],
        &[(6, 4), (12, 2)],
        &[(0, 2), (4, 2), (9, 3), (14, 2)],
        &[(0, 2), (2, 2), (6, 2), (8, 2), (12, 4)],
    ],
    figures: &[(Figure::CleanKeys, 1)],
    counter: (Counter::DoubleBass, 0.0),
    bell_bars: &[0],
    ..DARK
};

pub(super) const RAGGA: Band = Band {
    scales: &[(6, 2), (4, 1)],
    comp: &[
        &[(2, 1), (6, 1), (10, 1), (14, 1)],
        &[(2, 1), (6, 1), (10, 1), (13, 1), (14, 1)],
        &[(2, 2), (6, 1), (10, 2), (14, 1)],
    ],
    cells: &[
        &[(2, 2), (6, 2), (10, 2), (14, 2)],
        &[(2, 4), (8, 2), (12, 4)],
        &[(0, 3), (6, 2), (8, 4), (14, 2)],
        &[(4, 2), (6, 2), (10, 4)],
        &[(2, 2), (4, 2), (8, 2), (10, 2), (14, 2)],
        &[(6, 6)],
        &[(0, 4), (6, 4), (10, 2), (12, 4)],
    ],
    chords: &[(Chords::Organ, 2), (Chords::CleanKeys, 1)],
    leads: &[(Lead::Epiano, 2), (Lead::Vibes, 1)],
    figures: &[(Figure::Marimba, 1)],
    pads: &[],
    counter: (Counter::Chant, 0.65),
    ..MELODIC
};

/// Lyric rhythms: a bar's notes, sixteenths and lengths — sparse breaths,
/// off-beat pickups, syncopated calls and cascading runs.
const LYRIC: [Cell; 16] = [
    &[(0, 12)],
    &[(4, 10)],
    &[(2, 6), (8, 8)],
    &[(0, 6), (10, 6)],
    &[(0, 8), (8, 4), (12, 4)],
    &[(0, 4), (4, 4), (8, 2), (10, 6)],
    &[(0, 6), (6, 2), (8, 4), (12, 4)],
    &[(0, 4), (4, 2), (6, 4), (10, 6)],
    &[(2, 2), (4, 4), (10, 2), (12, 4)],
    &[(4, 2), (6, 4), (10, 6)],
    &[(0, 2), (2, 2), (4, 4), (8, 8)],
    &[(0, 6), (6, 4), (10, 2), (12, 4)],
    &[(0, 8), (8, 2), (10, 2), (12, 2), (14, 2)],
    &[(0, 2), (2, 4), (6, 2), (8, 6), (14, 2)],
    &[(2, 2), (4, 2), (6, 2), (8, 4), (12, 4)],
    &[(0, 2), (2, 2), (4, 2), (8, 2), (10, 2), (12, 4)],
];

/// The witch band: glass or a theremin in whole, half and haunted delayed
/// phrases, a music box or a bell, dark pads, the organ or the choir holding
/// the chords, the witch voice always, a bell.
pub(super) const WITCH: Band = Band {
    fours: &FOURS,
    twos: &TWOS,
    turn: 1,
    comp: &[],
    pads: &[],
    scales: &[(4, 2), (0, 2), (2, 1)],
    cells: &[
        &[(0, 16)],
        &[(0, 8), (8, 8)],
        &[(4, 12)],
        &[(0, 10), (10, 6)],
        &[(2, 6), (8, 8)],
        &[(0, 6), (6, 4), (10, 6)],
    ],
    leads: &[(Lead::Glass, 2), (Lead::Theremin, 1)],
    figures: &[(Figure::MusicBox, 1), (Figure::Bell, 1)],
    chords: &[
        (Chords::DarkPads, 2),
        (Chords::Organ, 1),
        (Chords::ChoirPads, 1),
    ],
    counter: (Counter::Chant, 1.0),
    bells: &[(Toll::Bell, 1), (Toll::TempleBell, 1)],
    bell_bars: &[0, 4],
};

/// The first four chords a dark theme may open with, and the two that
/// open its answer (as degrees of its mode): phrygian leans, lament
/// descents, pedal points, deceptive turns and off-tonic arrivals.
const FOURS: [[i32; 4]; 16] = [
    [0, 1, 0, 6],
    [0, 0, 1, 0],
    [0, 5, 1, 0],
    [0, 3, 1, 0],
    [0, 1, 2, 1],
    [0, 6, 1, 0],
    [0, 6, 5, 4],
    [0, 5, 4, 3],
    [0, 2, 6, 5],
    [0, 3, 4, 5],
    [0, 4, 5, 3],
    [0, 5, 3, 4],
    [0, 0, 5, 6],
    [0, 0, 3, 4],
    [0, 3, 0, 6],
    [5, 6, 0, 0],
];
const TWOS: [[i32; 2]; 10] = [
    [0, 5],
    [3, 0],
    [0, 6],
    [5, 3],
    [5, 6],
    [2, 5],
    [3, 4],
    [6, 5],
    [4, 5],
    [1, 6],
];

/// A song's harmony: its tonic (a pitch class), its mode and the theme's
/// eight chords (degrees).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Harmony {
    pub key: i32,
    scale: [i32; 7],
    pub chords: [i32; 8],
}

impl Harmony {
    /// The mode's name.
    pub fn mode(&self) -> &'static str {
        match SCALES.iter().position(|s| *s == self.scale) {
            Some(0) => "phrygian",
            Some(1) => "locrian",
            Some(2) => "harmonic minor",
            Some(3) => "hijaz",
            Some(4) => "minor",
            Some(5) => "major",
            Some(6) => "dorian",
            Some(7) => "lydian",
            _ => "?",
        }
    }

    /// Degree `d` (any octave) in semitones from the tonic.
    pub fn degree(&self, d: i32) -> i32 {
        let o = d.div_euclid(7);
        self.scale
            .get(d.rem_euclid(7) as usize)
            .copied()
            .unwrap_or(0)
            + 12 * o
    }

    /// Degree `d` as a pitch (MIDI), in the octave of C3.
    fn pitch(&self, d: i32) -> i32 {
        48 + self.key + self.degree(d)
    }

    /// The chord of the theme's bar `bar` (round its eight).
    pub fn chord(&self, bar: i64) -> i32 {
        self.chords
            .get(bar.rem_euclid(8) as usize)
            .copied()
            .unwrap_or(0)
    }
}

/// The degree of the triad on `chord` nearest degree `d` (above it only,
/// if `up`).
fn chord_tone(chord: i32, d: i32, up: bool) -> i32 {
    let tones = (-3..=3).flat_map(|o| [0, 2, 4].map(|t| chord + t + 7 * o));
    tones
        .filter(|t| !up || *t > d)
        .min_by_key(|t| (t - d).abs())
        .unwrap_or(chord)
}

/// The degree of the triad on `chord` nearest degree `d`, strictly below it.
fn chord_tone_below(chord: i32, d: i32) -> i32 {
    let tones = (-3..=3).flat_map(|o| [0, 2, 4].map(|t| chord + t + 7 * o));
    tones
        .filter(|t| *t < d)
        .min_by_key(|t| (t - d).abs())
        .unwrap_or(chord)
}

/// Move `anchor` up or down `rise` chord tones within `chord`'s triad.
fn step_chord_tone(chord: i32, mut anchor: i32, rise: i32) -> i32 {
    if rise > 0 {
        for _ in 0..rise {
            anchor = chord_tone(chord, anchor, true);
        }
    } else if rise < 0 {
        for _ in 0..rise.unsigned_abs() {
            anchor = chord_tone_below(chord, anchor);
        }
    }
    anchor
}

pub(super) fn harmony(t: &Draw, band: &Band) -> Result<Harmony, Refused> {
    let scale = *t.pick(D::Scale, 0, band.scales)?;
    let scale = SCALES.get(scale).copied().unwrap_or([0, 1, 3, 5, 7, 8, 10]);
    let fours: Vec<(usize, u32)> = (0..band.fours.len()).map(|i| (i, 1)).collect();
    let [a, b, c, d] = band
        .fours
        .get(*t.pick(D::Fours, 0, &fours)?)
        .copied()
        .unwrap_or([0, 1, 0, 6]);
    let twos: Vec<(usize, u32)> = (0..band.twos.len()).map(|i| (i, 1)).collect();
    let [e, f] = band
        .twos
        .get(*t.pick(D::Twos, 0, &twos)?)
        .copied()
        .unwrap_or([0, 5]);
    // Bar 7 turnaround: dominant/subdominant/supertonic in major modes, or
    // the band's modal turn varied with dominant, subtonic and subdominant.
    let turn = if scale.get(2).copied() == Some(4) {
        *t.pick(D::Twos, 1, &[(4i32, 3), (3, 1), (1, 1)])?
    } else {
        let mut turns: Vec<(i32, u32)> = vec![(band.turn, 3)];
        for (deg, w) in [(4i32, 2u32), (6, 2), (3, 1)] {
            if !turns.iter().any(|(x, _)| *x == deg) {
                turns.push((deg, w));
            }
        }
        *t.pick(D::Twos, 1, &turns)?
    };
    Ok(Harmony {
        key: (t.unit(D::Key, 0) * 12.0).floor() as i32,
        scale,
        chords: [a, b, c, d, e, f, turn, 0],
    })
}

/// A rhythm of one bar: each note's sixteenth and length.
type Cell = &'static [(u32, u32)];

/// The dark lead's rhythms: haunted sparse holds, off-beat entrances with
/// negative space, syncopated calls and urgent cascading bursts.
const CELLS: [Cell; 16] = [
    &[(0, 16)],
    &[(0, 10)],
    &[(4, 12)],
    &[(6, 10)],
    &[(0, 8), (8, 8)],
    &[(2, 6), (10, 6)],
    &[(0, 6), (6, 2), (8, 8)],
    &[(0, 3), (3, 3), (6, 10)],
    &[(2, 4), (6, 2), (10, 6)],
    &[(0, 8), (8, 4), (12, 4)],
    &[(4, 4), (8, 2), (10, 6)],
    &[(0, 4), (6, 4), (12, 4)],
    &[(0, 2), (2, 2), (4, 6), (10, 6)],
    &[(0, 2), (2, 2), (4, 2), (6, 2), (8, 8)],
    &[(2, 2), (4, 2), (6, 3), (9, 3), (12, 4)],
    &[(0, 2), (3, 2), (6, 2), (8, 2), (10, 2), (12, 4)],
];

/// A note of the theme: its bar and sixteenth, length, degree, loudness.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    bar: u32,
    step: u32,
    len: u32,
    d: i32,
    loud: f64,
}

/// A contour: scale steps from the bar's anchor, one for each note, shaped
/// by one of five archetypes (stepwise lyrical, wide arpeggiated leaps,
/// narrow brooding oscillation, descending sigh or ascending fanfare).
fn contour(t: &Draw, n: usize, salt: i64) -> Result<Vec<i32>, Refused> {
    if n == 0 {
        return Ok(Vec::new());
    }
    let arch = *t.pick(
        D::Melody,
        salt + 50,
        &[(0u8, 1), (1, 1), (2, 1), (3, 1), (4, 1)],
    )?;
    let start = match arch {
        // Descending sigh: enters high above the chord tone and falls.
        3 => *t.pick(D::Melody, salt, &[(2i32, 2u32), (4, 3), (5, 1)])?,
        // Ascending fanfare: launches from the anchor or a third below.
        4 => *t.pick(D::Melody, salt, &[(0i32, 3u32), (-2, 1)])?,
        _ => 0,
    };
    let mut out = Vec::with_capacity(n);
    out.push(start);
    let (mut at, mut last) = (start, 0i32);
    for k in 1..n as i64 {
        let (step, lo, hi) = match arch {
            // Stepwise lyrical: smooth motion, a leap answered by a step back.
            0 => {
                let s = if last.abs() >= 3 {
                    -last.signum()
                } else {
                    *t.pick(
                        D::Melody,
                        salt + k,
                        &[(-2i32, 1u32), (-1, 4), (1, 4), (2, 2), (3, 1), (-3, 1)],
                    )?
                };
                (s, -3, 5)
            }
            // Wide arpeggiated leaps: 3rds, 5ths and octaves.
            1 => {
                let s = if last.abs() >= 4 {
                    -2 * last.signum()
                } else {
                    *t.pick(
                        D::Melody,
                        salt + k,
                        &[(-4i32, 2u32), (-2, 3), (2, 3), (4, 2), (7, 1), (-7, 1)],
                    )?
                };
                (s, -3, 7)
            }
            // Narrow brooding oscillation: tight b2/m3 tension around anchor.
            2 => {
                let s = *t.pick(
                    D::Melody,
                    salt + k,
                    &[(-1i32, 4u32), (1, 4), (-2, 2), (2, 1), (0, 2)],
                )?;
                (s, -2, 2)
            }
            // Descending sigh: cascading fall with rare upward breath.
            3 => {
                let s = *t.pick(
                    D::Melody,
                    salt + k,
                    &[(-1i32, 4u32), (-2, 3), (-3, 1), (1, 1)],
                )?;
                (s, -3, 6)
            }
            // Ascending fanfare: triadic/stepwise upward surge.
            _ => {
                let s = *t.pick(
                    D::Melody,
                    salt + k,
                    &[(1i32, 3u32), (2, 3), (3, 2), (-1, 1)],
                )?;
                (s, -2, 7)
            }
        };
        at = (at + step).clamp(lo, hi);
        last = step;
        out.push(at);
    }
    Ok(out)
}

/// A bar of the lead: its rhythm, its contour, how far over the line's
/// home it starts.
type LeadBar<'a> = (&'a [(u32, u32)], &'a [i32], i32);

/// The lead's eight bars from contrasting motifs, shaped by one of seven
/// phrase plans and closed one of six ways. All pitches stay strictly on
/// degrees of `h.scale` and all notes are monophonic within `[0, 8 bars)`.
fn lead(t: &Draw, h: &Harmony, cells: &[Cell]) -> Result<Vec<Note>, Refused> {
    let keyed: Vec<(usize, u32)> = (0..cells.len()).map(|i| (i, 1)).collect();
    let ra_idx = *t.pick(D::Cell, 0, &keyed)?;
    let ra: Cell = cells.get(ra_idx).copied().unwrap_or(&[]);
    let others: Vec<(usize, u32)> = (0..cells.len())
        .filter(|i| cells.get(*i).is_some_and(|c| c.len() != ra.len()))
        .map(|i| (i, 1))
        .collect();
    let rb_pool: &[(usize, u32)] = if others.is_empty() { &keyed } else { &others };
    let rb: Cell = cells
        .get(*t.pick(D::Cell, 1, rb_pool)?)
        .copied()
        .unwrap_or(ra);

    // Sparse response cell (deliberate negative space for call-and-response),
    // sustained hold cell, and urgent burst cell (for fragmented motifs).
    let sparse_pool: [Cell; 4] = [&[(8, 8)], &[(6, 8)], &[(4, 10)], &[(2, 4), (10, 6)]];
    let sparse: Cell = sparse_pool
        .get(*t.pick(D::Cell, 2, &[(0usize, 1), (1, 1), (2, 1), (3, 1)])?)
        .copied()
        .unwrap_or(&[(8, 8)]);
    let hold_pool: [Cell; 2] = [&[(0, 14)], &[(2, 12)]];
    let hold: Cell = hold_pool
        .get(*t.pick(D::Cell, 3, &[(0usize, 1), (1, 1)])?)
        .copied()
        .unwrap_or(&[(0, 14)]);
    let burst: Cell = if ra.len() >= rb.len() && ra.len() >= 3 {
        ra
    } else if rb.len() >= 3 {
        rb
    } else {
        &[(0, 4), (4, 4), (8, 4), (12, 4)]
    };

    let ca = contour(t, ra.len(), 0)?;
    let cb = contour(t, rb.len(), 100)?;
    let cs = contour(t, sparse.len(), 200)?;
    let ch = contour(t, hold.len(), 300)?;
    let cburst = contour(t, burst.len(), 400)?;
    let turned: Vec<i32> = ca.iter().map(|c| -c).collect();

    // A half close: the motif's first half, then one long note.
    let mut half: Vec<(u32, u32)> = ra.iter().copied().filter(|r| r.0 < 8).collect();
    half.iter_mut().for_each(|r| r.1 = r.1.min(8 - r.0));
    half.push((8, 8));

    let a: LeadBar = (ra, &ca, 0);
    let b: LeadBar = (rb, &cb, 1);
    let inv: LeadBar = (ra, &turned, 0);
    let mid: LeadBar = (&half, &ca, 0);
    let ans: LeadBar = (sparse, &cs, 0);
    let sust: LeadBar = (hold, &ch, 0);
    let rush: LeadBar = (burst, &cburst, 0);

    fn lift(x: LeadBar<'_>, by: i32) -> LeadBar<'_> {
        (x.0, x.1, x.2 + by)
    }

    let plan = *t.pick(
        D::Plan,
        0,
        &[(0u8, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1)],
    )?;
    let bars: [LeadBar; 7] = match plan {
        // 0. Classic sentence: a, a', b, half-close; inverted, lifted b, b.
        0 => [a, a, b, mid, inv, lift(b, 1), b],
        // 1. Period with register lift: low/mid antecedent, lifted consequent.
        1 => [
            a,
            lift(b, -1),
            lift(a, 1),
            mid,
            lift(a, 2),
            lift(b, 1),
            lift(inv, 1),
        ],
        // 2. Call-and-response: active calls answered by sparse breathing bars.
        2 => [a, ans, lift(a, 1), lift(ans, -1), b, lift(ans, 1), inv],
        // 3. Rising sequence: cascading climb across bars 1-6 into bar 7 turn.
        3 => [
            lift(a, -1),
            a,
            lift(a, 1),
            lift(b, 1),
            lift(a, 2),
            lift(b, 2),
            lift(inv, 1),
        ],
        // 4. Hypnotic ostinato riff: tight 2-bar motif with harmonic/octave
        //    mutation and a dramatic sustained break in bar 6.
        4 => [a, b, a, lift(b, 1), lift(a, 2), lift(sust, 2), b],
        // 5. Wide-arch cantabile: tender start, soaring climax at bars 4-5,
        //    graceful descent into bar 7.
        5 => [
            lift(sust, -1),
            a,
            lift(b, 1),
            lift(a, 2),
            lift(b, 3),
            lift(inv, 1),
            lift(ans, -1),
        ],
        // 6. Fragmented asymmetric motif: alternating urgent bursts and long
        //    held sustained tones.
        _ => [
            rush,
            sust,
            lift(rush, 1),
            lift(sust, -1),
            lift(rush, 2),
            lift(sust, 1),
            rush,
        ],
    };

    let home = *t.pick(D::Home, 0, &[(0i32, 1), (2, 1), (4, 1), (5, 1), (7, 1)])?;
    // Dynamic swell shapes across the eight bars.
    let shapes = [
        [0.62, 0.68, 0.78, 0.66, 0.70, 0.76, 0.86, 0.72],
        [0.84, 0.80, 0.74, 0.70, 0.80, 0.74, 0.68, 0.60],
        [0.60, 0.72, 0.84, 0.64, 0.60, 0.72, 0.84, 0.74],
        [0.54, 0.64, 0.76, 0.88, 0.86, 0.72, 0.64, 0.58],
        [0.78, 0.56, 0.80, 0.58, 0.82, 0.60, 0.84, 0.70],
        [0.52, 0.58, 0.64, 0.70, 0.76, 0.82, 0.88, 0.78],
    ];
    let keyed: Vec<(usize, u32)> = (0..shapes.len()).map(|i| (i, 1)).collect();
    let shape = shapes
        .get(*t.pick(D::Swell, 0, &keyed)?)
        .copied()
        .unwrap_or([0.7; 8]);
    let loud = |bar: u32, k: usize| {
        shape.get(bar as usize).copied().unwrap_or(0.7) + if k == 0 { 0.08 } else { 0.0 }
    };

    let mut out: Vec<Note> = Vec::new();
    let mut at = home;
    for (bar, (bar_cells, steps, rise)) in (0u32..).zip(bars) {
        let chord = h.chord(i64::from(bar));
        let base = chord_tone(chord, home, false);
        let anchor = step_chord_tone(chord, base, rise);
        let n = bar_cells.len();
        for (k, ((step, len), c)) in bar_cells
            .iter()
            .zip(steps.iter().chain(std::iter::repeat(&0)))
            .enumerate()
        {
            let mut d = anchor + c;
            // In sentence/period forms, the restatement turns its final note;
            // long notes settle onto tones of the current chord.
            if bar == 1 && k + 1 == n && (plan == 0 || plan == 1) {
                d += 1;
            }
            if *len >= 8 || (bar == 3 && k + 1 == n) {
                d = chord_tone(chord, d, false);
            }
            out.push(Note {
                bar,
                step: *step,
                len: *len,
                d,
                loud: loud(bar, k),
            });
            at = d;
        }
        // Optional pickup into the third bar when the second leaves room.
        if bar == 1 && t.chance(D::Melody, 900, 0.5) && bar_cells.iter().all(|(s, l)| s + l <= 14) {
            let next = chord_tone(h.chord(2), at, true);
            out.push(Note {
                bar,
                step: 14,
                len: 2,
                d: next - 1,
                loud: loud(bar, 1),
            });
        }
    }

    // The close: six genuinely distinct cadences into bar 8's tonic degree.
    let tonic = 7 * (at + 3).div_euclid(7);
    let last = if out.last().is_some_and(|n| n.bar == 6) {
        out.pop().map_or(12, |n| n.step.min(14))
    } else {
        12
    };
    let prev_end = out
        .last()
        .filter(|n| n.bar == 6)
        .map_or(0, |n| n.step + n.len);
    let n = |bar, step, len, d, k| Note {
        bar,
        step,
        len,
        d,
        loud: loud(bar, k),
    };
    match *t.pick(
        D::Close,
        0,
        &[(0u8, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1)],
    )? {
        // 0. Stepwise descent tied over the bar line onto beat 3.
        0 => out.extend([
            n(6, last, 16 - last + 4, tonic + 2, 1),
            n(7, 4, 4, tonic + 1, 1),
            n(7, 8, 8, tonic, 0),
        ]),
        // 1. Ascending leading-tone resolution from below into syncopated tonic.
        1 => out.extend([
            n(6, last, 16 - last, tonic - 2, 1),
            n(7, 0, 6, tonic - 1, 1),
            n(7, 6, 10, tonic, 0),
        ]),
        // 2. Plagal drop: 4th -> 3rd -> tonic.
        2 => out.extend([
            n(6, last, 16 - last, tonic + 3, 1),
            n(7, 0, 4, tonic + 3, 1),
            n(7, 4, 4, tonic + 2, 1),
            n(7, 8, 8, tonic, 0),
        ]),
        // 3. High-octave arrival: dominant leap -> leading tone -> upper tonic.
        3 => {
            let high = if tonic <= 0 { tonic + 7 } else { tonic };
            out.extend([
                n(6, last, 16 - last, high - 3, 1),
                n(7, 0, 4, high - 1, 1),
                n(7, 4, 12, high, 0),
            ]);
        }
        // 4. Dramatic early tonic hold with empty bar 8 breath on beats 3-4.
        4 => {
            let early = last.clamp(8, 12).max(prev_end).min(14);
            let approach = if at >= tonic { tonic + 1 } else { tonic - 1 };
            if early >= prev_end + 2 {
                out.push(n(6, early - 2, 2, approach, 1));
            }
            out.push(n(6, early, 16 - early + 6, tonic, 0));
        }
        // 5. Delayed syncopated tonic arrival late in bar 8.
        _ => out.extend([
            n(6, last, 16 - last, tonic + 4, 1),
            n(7, 0, 6, tonic + 2, 1),
            n(7, 6, 4, tonic + 1, 1),
            n(7, 10, 6, tonic, 0),
        ]),
    }

    // Enforce strict monophonic ordering, zero overlap and [0, 8 bars) bounds.
    out.sort_by_key(|note| 16 * note.bar + note.step);
    out.dedup_by_key(|note| 16 * note.bar + note.step);
    let mut clean: Vec<Note> = Vec::with_capacity(out.len());
    for mut note in out {
        let start = 16 * note.bar + note.step;
        if start >= 128 {
            continue;
        }
        note.len = note.len.min(128 - start);
        if note.len == 0 {
            continue;
        }
        if let Some(prev) = clean.last_mut() {
            let prev_start = 16 * prev.bar + prev.step;
            if prev_start + prev.len > start {
                prev.len = start - prev_start;
            }
        }
        clean.push(note);
    }
    clean.retain(|note| note.len > 0);
    Ok(clean)
}

/// The pitches an instrument plays (MIDI, whole), as its row declares.
fn range(of: &impl Listed) -> (i32, i32) {
    let (lo, hi) = of.range();
    (lo.ceil() as i32, hi.floor() as i32)
}

/// Pitches moved by octaves together so their middle sits nearest
/// `centre` (kept a half octave inside the range where it fits), each kept
/// inside `lo..=hi` by octaves (at its edge where the range is narrower
/// than an octave).
fn seat(pitches: &mut [i32], centre: i32, (lo, hi): (i32, i32)) {
    let centre = if hi - lo >= 12 {
        centre.clamp(lo + 6, hi - 6)
    } else {
        (lo + hi) / 2
    };
    let n = pitches.len().max(1) as i32;
    let mean = pitches.iter().sum::<i32>() / n;
    let shift = 12 * ((centre - mean) as f64 / 12.0).round() as i32;
    for p in pitches.iter_mut() {
        *p += shift;
        while *p > hi {
            *p -= 12;
        }
        while *p < lo {
            *p += 12;
        }
        *p = (*p).min(hi);
    }
}

/// Bar `bar`, sixteenth `step` of the theme.
fn when(bar: u32, step: u32) -> Q {
    Q::sixteenths(i64::from(16 * bar + step))
}

fn sounding<H>(at: Q, len: u32, hit: H, loud: f64) -> Result<Placed<Sounding<H>>, Refused> {
    Ok(Placed {
        at,
        len: Q::sixteenths(i64::from(len)),
        v: Sounding {
            hit,
            vel: Vel::new(loud.clamp(0.0, 1.0))?,
            glide: None,
        },
    })
}

/// Who plays the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Figure {
    Violin,
    Viola,
    Harpsichord,
    Bell,
    Kenong,
    MusicBox,
    Marimba,
    CleanKeys,
}

impl Key for Figure {
    fn key(self) -> u64 {
        match self {
            Figure::Violin => 1,
            Figure::Viola => 2,
            Figure::Harpsichord => 3,
            Figure::Bell => 4,
            Figure::Kenong => 5,
            Figure::MusicBox => 6,
            Figure::Marimba => 7,
            Figure::CleanKeys => 8,
        }
    }
}

/// The theme as recorded, in two stems: the lead, and the band under it
/// (figure, pad, counter-line, bell), each with what is struck on its
/// slices.
pub(super) struct Theme {
    pub lead: Box<dyn Voice>,
    /// The lead an octave from its seat, where a section doubles it.
    pub octave: Option<Box<dyn Voice>>,
    /// Who plays the lead.
    pub voice: &'static str,
    /// How far its stem is lifted (dB).
    pub lift: f32,
    pub lead_marks: Vec<(Q, Mark)>,
    pub band: Vec<Box<dyn Voice>>,
    pub band_marks: Vec<(Q, Mark)>,
    /// The pad, where the band has one, and what it strikes.
    pub pad: Option<Box<dyn Voice>>,
    pub pad_marks: Vec<(Q, Mark)>,
    /// Each pitch its writer plays and the bar of the eight it plays it in.
    pub pitched: Vec<(u32, i32)>,
    /// Whether they are held to the scale (another writer's riff is not).
    pub keyed: bool,
}

/// Notes moved `by` semitones, where every one of them stays in
/// `compass`: whether they were.
fn shifted<T>(notes: &mut [(Q, u32, i32, f64, T)], by: i32, (lo, hi): (i32, i32)) -> bool {
    if notes.iter().any(|n| !(lo..=hi).contains(&(n.2 + by))) {
        return false;
    }
    for n in notes {
        n.2 += by;
    }
    true
}

fn bowed(
    preset: BowedPreset,
    notes: &[(Q, u32, i32, f64, Bowing)],
) -> Result<Box<dyn Voice>, Refused> {
    let notes = (notes.iter())
        .map(|(at, len, p, loud, how)| sounding(*at, *len, Bow::at(*p as f32).bowing(*how), *loud))
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Box::new(Voiced {
        recipe: Strings::new(preset),
        notes,
        pitch: Some(Strings::PITCH),
        levels: Vec::new(),
    }))
}

fn rung(preset: StruckPreset, notes: &[(Q, u32, i32, f64)]) -> Result<Box<dyn Voice>, Refused> {
    let notes = (notes.iter())
        .map(|(at, len, p, loud)| {
            let hit = Struck {
                pitch: *p as f32,
                stroke: dsp::Stroke::Note,
            };
            sounding(*at, *len, hit, *loud)
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Box::new(Voiced {
        recipe: Bars::new(preset),
        notes,
        pitch: Some(Bars::PITCH),
        levels: Vec::new(),
    }))
}

/// Pitches seated in a voice's compass around `centre`, for its own
/// notes.
fn seated<T>(notes: &mut [(Q, u32, i32, f64, T)], centre: i32, compass: (i32, i32)) {
    let mut pitches: Vec<i32> = notes.iter().map(|n| n.2).collect();
    seat(&mut pitches, centre, compass);
    for (n, p) in notes.iter_mut().zip(pitches) {
        n.2 = p;
    }
}

/// The notes of what has keys (an electric piano, a harpsichord), each held as
/// written.
fn keys_of<K>(
    recipe: K,
    port: ::synth::song::Port<K, ::synth::song::Semitones>,
    notes: &[(Q, u32, i32, f64, ())],
) -> Result<Box<dyn Voice>, Refused>
where
    K: Listed + ::synth::song::Kind<Hit = Keyed> + Clone,
{
    let notes = (notes.iter())
        .map(|(at, len, p, l, ())| {
            let key = Keyed {
                pitch: *p as f32,
                touch: dsp::Keystroke::Note,
            };
            sounding(*at, *len, key, *l)
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Box::new(Voiced {
        recipe,
        notes,
        pitch: Some(port),
        levels: Vec::new(),
    }))
}

fn tines_of(
    preset: TinesPreset,
    notes: &[(Q, u32, i32, f64, ())],
) -> Result<Box<dyn Voice>, Refused> {
    keys_of(Tines::new(preset), Tines::PITCH, notes)
}

/// A voice of tones (a synth's, a theremin's) from notes.
fn toned<K>(
    recipe: K,
    port: ::synth::song::Port<K, ::synth::song::Semitones>,
    notes: &[(Q, u32, i32, f64, ())],
) -> Result<Box<dyn Voice>, Refused>
where
    K: Listed + ::synth::song::Kind<Hit = Tone> + Clone,
{
    let notes = (notes.iter())
        .map(|(at, len, p, l, ())| sounding(*at, *len, Tone::at(*p as f32), *l))
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Box::new(Voiced {
        recipe,
        notes,
        pitch: Some(port),
        levels: Vec::new(),
    }))
}

/// The pitches a chords' voice plays, as its row declares (a pad's
/// declares none: whatever a song may write).
fn chord_compass(voice: Chords) -> (i32, i32) {
    match voice {
        Chords::DarkPads | Chords::AirPads => (0, 127),
        Chords::ChoirPads => range(&Choirs::new(sung::CHOIR_PADS)),
        Chords::Organ => range(&Pipes::new()),
        Chords::Strings => range(&WaveSynth::new(synth::STRINGS)),
        Chords::CleanKeys => range(&Tines::new(tines::CLEAN_KEYS)),
        Chords::Epiano => range(&Tines::new(tines::EPIANO)),
        Chords::Grand => range(&Grand::new()),
    }
}

/// The chords' voice holding or striking `notes`.
fn chords(
    t: &Draw,
    voice: Chords,
    notes: &[(Q, u32, i32, f64, ())],
) -> Result<Box<dyn Voice>, Refused> {
    let pad = |preset: pad::PadPreset| -> Result<Box<dyn Voice>, Refused> {
        let notes = (notes.iter())
            .map(|(at, len, p, l, ())| sounding(*at, *len, Swell { pitch: *p as f32 }, *l))
            .collect::<Result<Vec<_>, Refused>>()?;
        Ok(Box::new(Voiced {
            recipe: Pad::of(preset),
            notes,
            pitch: Some(Pad::PITCH),
            levels: Vec::new(),
        }))
    };
    match voice {
        Chords::DarkPads => pad(pad::DARK_PADS),
        Chords::AirPads => pad(pad::AIR_PADS),
        Chords::ChoirPads => sung(t, sung::CHOIR_PADS, notes),
        Chords::Organ => {
            let notes = (notes.iter())
                .map(|(at, len, p, l, ())| sounding(*at, *len, Pressed::at(*p as f32), *l))
                .collect::<Result<Vec<_>, Refused>>()?;
            Ok(Box::new(Voiced {
                recipe: Pipes::new(),
                notes,
                pitch: Some(Pipes::PITCH),
                levels: Vec::new(),
            }))
        }
        Chords::Strings => toned(WaveSynth::new(synth::STRINGS), WaveSynth::PITCH, notes),
        Chords::CleanKeys => tines_of(tines::CLEAN_KEYS, notes),
        Chords::Epiano => tines_of(tines::EPIANO, notes),
        Chords::Grand => {
            let notes = (notes.iter())
                .map(|(at, len, p, l, ())| {
                    let key = Keyed {
                        pitch: *p as f32,
                        touch: dsp::Keystroke::Pedalled,
                    };
                    sounding(*at, *len, key, *l)
                })
                .collect::<Result<Vec<_>, Refused>>()?;
            Ok(Box::new(Voiced {
                recipe: Grand::new(),
                notes,
                pitch: None,
                levels: Vec::new(),
            }))
        }
    }
}

/// A choir's voice from notes.
/// (Who sings is this song's own.)
fn sung(
    t: &Draw,
    preset: ChoirPreset,
    notes: &[(Q, u32, i32, f64, ())],
) -> Result<Box<dyn Voice>, Refused> {
    let notes = (notes.iter())
        .map(|(at, len, p, l, ())| sounding(*at, *len, Sung::at(*p as f32), *l))
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Box::new(Voiced {
        recipe: Choirs::new(preset).seed(t.stream("singers") as u32),
        notes,
        pitch: Some(Choirs::PITCH),
        levels: Vec::new(),
    }))
}

/// The theme: the lead, the figure, the chords, the counter-line (always,
/// or now and then), the bell, each of the world's band; what is struck on
/// each slice is the lead's and the band's notes.
pub(super) fn theme(t: &Draw, h: &Harmony, band: &Band) -> Result<Theme, Refused> {
    let mut players: Vec<Box<dyn Voice>> = Vec::new();
    let mut marks: Vec<(Q, Mark)> = Vec::new();
    let mut pitched: Vec<(u32, i32)> = Vec::new();
    let bar_of = |at: Q| at.floor().max(0) as u32;

    // The lead: bowed, or a synth's or a theremin's long tones.
    let line = lead(t, h, band.cells)?;
    let who = *t.pick(D::LeadVoice, 0, band.leads)?;
    let lead_marks: Vec<(Q, Mark)> = (line.iter())
        .map(|n| (when(n.bar, n.step), Mark::Tone))
        .collect();
    let notes: Vec<(Q, u32, i32, f64, ())> = (line.iter())
        .map(|n| (when(n.bar, n.step), n.len, h.pitch(n.d), n.loud, ()))
        .collect();
    pitched.extend(line.iter().map(|n| (n.bar, h.pitch(n.d))));
    // (Built twice where a section doubles it: an octave down from a high
    // seat, up from a low one.)
    let voiced = |shift: i32| -> Result<Option<Box<dyn Voice>>, Refused> {
        let mut notes = notes.clone();
        Ok(Some(match who {
            Lead::Violin | Lead::Viola | Lead::Cello => {
                let (preset, centre) = match who {
                    Lead::Violin => (bowed::VIOLIN, 74),
                    Lead::Viola => (bowed::VIOLA, 67),
                    _ => (bowed::CELLO, 55),
                };
                let compass = range(&Strings::new(preset));
                seated(&mut notes, centre, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                // The arm's tremolo, as the old app's lead was bowed (since
                // c85a7360e it keeps the long bow's tone), but a cello's
                // lowest notes, MIDI 44 and under, on a long bow: there it
                // still leans to its octave (s5/instruments.md).
                let bows: Vec<(Q, u32, i32, f64, Bowing)> = (notes.iter())
                    .map(|(at, len, p, l, ())| {
                        let low = who == Lead::Cello && *p <= 44;
                        let how = if low { Bowing::Long } else { Bowing::Tremolo };
                        (*at, *len, *p, *l, how)
                    })
                    .collect();
                bowed(preset, &bows)?
            }
            Lead::Glass => {
                let synth = WaveSynth::new(synth::GLASS);
                let compass = range(&synth);
                seated(&mut notes, 74, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                toned(synth, WaveSynth::PITCH, &notes)?
            }
            Lead::Theremin => {
                let hands = Hands::new(Played::Theremin);
                let compass = range(&hands);
                seated(&mut notes, 72, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                toned(hands, Hands::PITCH, &notes)?
            }
            Lead::Epiano => {
                let compass = range(&Tines::new(tines::EPIANO));
                seated(&mut notes, 72, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                tines_of(tines::EPIANO, &notes)?
            }
            Lead::MusicBox | Lead::Vibes | Lead::Glockenspiel => {
                let (preset, centre) = match who {
                    Lead::MusicBox => (struck::MUSIC_BOX, 79),
                    Lead::Glockenspiel => (struck::GLOCKENSPIEL, 84),
                    _ => (struck::VIBES, 72),
                };
                let compass = range(&Bars::new(preset));
                seated(&mut notes, centre, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                let struck: Vec<(Q, u32, i32, f64)> =
                    notes.iter().map(|n| (n.0, n.1, n.2, n.3)).collect();
                rung(preset, &struck)?
            }
            Lead::Square => {
                let synth = band::Band::new(band::SQUARE_LEAD);
                let compass = range(&synth);
                seated(&mut notes, 74, compass);
                if !shifted(&mut notes, shift, compass) {
                    return Ok(None);
                }
                toned(synth, band::Band::PITCH, &notes)?
            }
        }))
    };
    let Some(lead_voice) = voiced(0)? else {
        return refuse("a lead out of its own compass");
    };
    let way = match who {
        Lead::Viola | Lead::Cello => 12,
        _ => -12,
    };
    let octave = match voiced(way)? {
        Some(o) => Some(o),
        None => voiced(-way)?,
    };

    // The figure: the chord's tones (including diatonic 7th/9th color tones)
    // in varied arpeggio orders and rhythmic ostinato patterns so the backing
    // groove differs across songs while feeding the hook tape every bar.
    let orders = [
        [0usize, 1, 2, 4],
        [0, 2, 1, 4],
        [4, 2, 1, 0],
        [0, 1, 2, 1],
        [0, 2, 4, 2],
        [0, 0, 1, 2],
        [0, 2, 3, 2],
        [4, 3, 2, 1],
        [0, 4, 2, 4],
        [1, 2, 4, 5],
    ];
    let keyed: Vec<(usize, u32)> = (0..orders.len()).map(|i| (i, 1)).collect();
    let order = orders
        .get(*t.pick(D::Order, 0, &keyed)?)
        .copied()
        .unwrap_or([0, 1, 2, 4]);
    let fig_pattern: Cell = match *t.pick(
        D::Every,
        0,
        &[(0u8, 2), (1, 2), (2, 2), (3, 2), (4, 1), (5, 1)],
    )? {
        // Driving straight 16ths.
        0 => &[
            (0, 1),
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 1),
            (5, 1),
            (6, 1),
            (7, 1),
            (8, 1),
            (9, 1),
            (10, 1),
            (11, 1),
            (12, 1),
            (13, 1),
            (14, 1),
            (15, 1),
        ],
        // Steady 8th-note pulse.
        1 => &[
            (0, 2),
            (2, 2),
            (4, 2),
            (6, 2),
            (8, 2),
            (10, 2),
            (12, 2),
            (14, 2),
        ],
        // Syncopated 3-3-2 tresillo arpeggio.
        2 => &[(0, 3), (3, 3), (6, 2), (8, 3), (11, 3), (14, 2)],
        // Galloping broken 16ths.
        3 => &[
            (0, 2),
            (2, 1),
            (3, 1),
            (4, 2),
            (6, 2),
            (8, 2),
            (10, 1),
            (11, 1),
            (12, 2),
            (14, 2),
        ],
        // Airy off-beat syncopated stabs with breathing space.
        4 => &[(2, 2), (4, 2), (6, 2), (10, 2), (12, 2), (14, 2)],
        // Spacious quarter-note chime ostinato with late pickup.
        _ => &[(0, 4), (4, 4), (8, 4), (12, 2), (14, 2)],
    };
    let accents: &[u32] =
        match *t.pick(D::Accents, 0, &[(0u8, 1), (1, 1), (2, 1), (3, 1), (4, 1)])? {
            0 => &[0, 3, 6, 8, 11, 14],
            1 => &[0, 4, 8, 12],
            2 => &[2, 6, 10, 14],
            3 => &[0, 6, 12],
            _ => &[0, 2, 8, 10, 14],
        };
    let figure = *t.pick(D::FigureVoice, 0, band.figures)?;
    let mut fig: Vec<(Q, u32, i32, f64, ())> = Vec::new();
    for bar in 0..8u32 {
        let c = h.chord(i64::from(bar));
        let ladder = [c, c + 2, c + 4, c + 6, c + 7, c + 9, c + 11];
        for (k, &(step, len)) in fig_pattern.iter().enumerate() {
            let which = order.get(k % 4).copied().unwrap_or(0);
            let d = ladder.get(which + (k / 4) % 2).copied().unwrap_or(c);
            let loud = if accents.contains(&step) { 0.68 } else { 0.5 };
            fig.push((when(bar, step), len, h.pitch(d), loud, ()));
            marks.push((when(bar, step), Mark::Tone));
        }
    }
    let (centre, compass) = match figure {
        Figure::Violin => (64, range(&Strings::new(bowed::VIOLIN))),
        Figure::Viola => (64, range(&Strings::new(bowed::VIOLA))),
        Figure::Bell => (70, range(&Bars::new(struck::BELL))),
        Figure::Kenong => (70, range(&Bars::new(struck::KENONG))),
        Figure::MusicBox => (79, range(&Bars::new(struck::MUSIC_BOX))),
        Figure::Marimba => (67, range(&Bars::new(struck::MARIMBA))),
        Figure::CleanKeys => (67, range(&Tines::new(tines::CLEAN_KEYS))),
        Figure::Harpsichord => (70, range(&Harpsichord::new())),
    };
    seated(&mut fig, centre, compass);
    pitched.extend(fig.iter().map(|f| (bar_of(f.0), f.2)));
    let struck_fig: Vec<(Q, u32, i32, f64)> = fig.iter().map(|f| (f.0, f.1, f.2, f.3)).collect();
    let staccato: Vec<(Q, u32, i32, f64, Bowing)> = (fig.iter())
        .map(|(at, len, p, l, ())| (*at, *len, *p, *l, Bowing::Staccato))
        .collect();
    players.push(match figure {
        Figure::Violin => bowed(bowed::VIOLIN, &staccato)?,
        Figure::Viola => bowed(bowed::VIOLA, &staccato)?,
        Figure::Bell => rung(struck::BELL, &struck_fig)?,
        Figure::Kenong => rung(struck::KENONG, &struck_fig)?,
        Figure::MusicBox => rung(struck::MUSIC_BOX, &struck_fig)?,
        Figure::Marimba => rung(struck::MARIMBA, &struck_fig)?,
        Figure::CleanKeys => tines_of(tines::CLEAN_KEYS, &fig)?,
        Figure::Harpsichord => keys_of(Harpsichord::new(), Harpsichord::PITCH, &fig)?,
    });

    // The chords: a root below and the chord's three tones over it, each
    // voice moving as little as it can bar to bar, a bar each (a cloud
    // pad's shared tones struck again hold on).
    // (Each kept by octaves in what both who strikes them and who holds
    // them play: led only to the nearest tone, the voices of a falling
    // progression walked down under an organ's lowest key, and the take
    // was refused.)
    let chord_voice = *t.pick(D::ChordVoice, 0, band.chords)?;
    let pad_voice = match band.pads {
        [] => None,
        pads => Some(*t.pick(D::PadVoice, 0, pads)?),
    };
    let (lo, hi) = pad_voice
        .map(chord_compass)
        .into_iter()
        .fold(chord_compass(chord_voice), |(lo, hi), (l, h)| {
            (lo.max(l), hi.min(h))
        });
    let kept = |p: i32| {
        if hi - lo < 11 {
            p
        } else if p < lo {
            p + 12 * ((lo - p + 11) / 12)
        } else if p > hi {
            p - 12 * ((p - hi + 11) / 12)
        } else {
            p
        }
    };
    let mut last = [57, 60, 64];
    let mut held: Vec<(Q, u32, i32, f64, ())> = Vec::new();
    for bar in 0..8u32 {
        let c = h.chord(i64::from(bar));
        let mut next = last;
        for (v, d) in next.iter_mut().zip([c, c + 2, c + 4]) {
            let pc = (h.pitch(d)).rem_euclid(12);
            let near = (*v - 6..=*v + 5)
                .find(|p: &i32| p.rem_euclid(12) == pc)
                .unwrap_or(*v);
            *v = kept(near);
        }
        last = next;
        let root = kept(36 + (h.key + h.degree(c)).rem_euclid(12));
        for p in [root].iter().chain(last.iter()) {
            held.push((when(bar, 0), 16, *p, 0.55, ()));
        }
    }
    pitched.extend(held.iter().map(|x| (bar_of(x.0), x.2)));
    // (Where the band comps, its chords are struck in one of its rhythms,
    // the same each bar; a pad holds them under besides.)
    let comped: Vec<(Q, u32, i32, f64, ())> = match band.comp {
        [] => held.clone(),
        comp => {
            let keyed: Vec<(usize, u32)> = (0..comp.len()).map(|i| (i, 1)).collect();
            let cell: Cell = comp
                .get(*t.pick(D::Comp, 0, &keyed)?)
                .copied()
                .unwrap_or(&[(0, 16)]);
            (held.iter())
                .flat_map(|(at, _, p, _, ())| {
                    cell.iter().map(move |(step, len)| {
                        let loud = if step % 4 == 0 { 0.62 } else { 0.52 };
                        (
                            at.plus(Q::sixteenths(i64::from(*step))).unwrap_or(*at),
                            *len,
                            *p,
                            loud,
                            (),
                        )
                    })
                })
                .collect()
        }
    };
    // (The pad a player of its own: a section thinned to the lead and the
    // pad keeps it.)
    let pad = match pad_voice {
        None => None,
        Some(voice) => Some(chords(t, voice, &held)?),
    };
    let pad_marks: Vec<(Q, Mark)> = (0..8u32).map(|bar| (when(bar, 0), Mark::Tone)).collect();
    players.push(chords(t, chord_voice, &comped)?);

    // The counter-line: a chord tone on beats 1 and 3 of each bar, down
    // where the lead rises and up where it falls, a step between where the
    // next bar's note is a third away; the double bass, or the witch
    // voice low.
    let (counter, chance) = band.counter;
    if t.chance(D::Counter, 0, chance) {
        let first_of = |bar: u32| {
            (line.iter())
                .find(|n| n.bar == bar)
                .map_or(0, |n| h.pitch(n.d))
        };
        let mut firsts = Vec::new();
        let mut d = 2;
        for bar in 0..8u32 {
            let c = h.chord(i64::from(bar));
            let rising = bar > 0 && first_of(bar) > first_of(bar - 1);
            d = match (bar, rising) {
                (0, _) => c + 2,
                (7, _) => chord_tone(c, d, false),
                (_, true) => chord_tone(c, d - 3, false),
                (_, false) => chord_tone(c, d + 1, false),
            };
            firsts.push(d);
        }
        let mut notes: Vec<(Q, u32, i32, f64, ())> = Vec::new();
        for bar in 0..8u32 {
            let c = h.chord(i64::from(bar));
            let here = firsts.get(bar as usize).copied().unwrap_or(0);
            let next = firsts.get(bar as usize + 1).copied().unwrap_or(here);
            let between = match next - here {
                2 => here + 1,
                -2 => here - 1,
                _ => chord_tone(c, here + if next > here { 1 } else { -3 }, false),
            };
            if bar == 7 {
                notes.push((when(bar, 0), 16, h.pitch(here), 0.62, ()));
            } else {
                notes.push((when(bar, 0), 8, h.pitch(here), 0.62, ()));
                notes.push((when(bar, 8), 8, h.pitch(between), 0.62, ()));
            }
        }
        pitched.extend(notes.iter().map(|x| (bar_of(x.0), x.2)));
        players.push(match counter {
            Counter::DoubleBass => {
                seated(&mut notes, 40, range(&Strings::new(bowed::DOUBLE_BASS)));
                let bows: Vec<(Q, u32, i32, f64, Bowing)> = (notes.iter())
                    .map(|(at, len, p, l, ())| (*at, *len, *p, *l, Bowing::Long))
                    .collect();
                bowed(bowed::DOUBLE_BASS, &bows)?
            }
            Counter::Cello => {
                seated(&mut notes, 48, range(&Strings::new(bowed::CELLO)));
                let bows: Vec<(Q, u32, i32, f64, Bowing)> = (notes.iter())
                    .map(|(at, len, p, l, ())| (*at, *len, *p, *l, Bowing::Long))
                    .collect();
                bowed(bowed::CELLO, &bows)?
            }
            Counter::Chant => {
                // (Seated a fifth higher and sung out: at 46 and 0.62 the
                // witch voice read -47 dBFS under the theremin.)
                for n in &mut notes {
                    n.3 = 0.9;
                }
                seated(&mut notes, 53, range(&Choirs::new(sung::CHANT)));
                sung(t, sung::CHANT, &notes)?
            }
        });
    }

    // The bell: struck on the chord's root at the head of the world's bars.
    let preset = match *t.pick(D::Bell, 0, band.bells)? {
        Toll::TamTam => struck::TAM_TAM,
        Toll::Gong => struck::GONG,
        Toll::TempleBell => struck::TEMPLE_BELL,
        Toll::Bell => struck::BELL,
        Toll::Bowl => struck::BOWL,
        Toll::Glockenspiel => struck::GLOCKENSPIEL,
    };
    let mut strokes: Vec<(Q, u32, i32, f64, ())> = (band.bell_bars.iter())
        .map(|bar| {
            let c = h.chord(i64::from(*bar));
            (
                when(*bar, 0),
                32,
                36 + (h.key + h.degree(c)).rem_euclid(12),
                0.7,
                (),
            )
        })
        .collect();
    let compass = range(&Bars::new(preset));
    seated(
        &mut strokes,
        compass.0 + (compass.1 - compass.0) / 3,
        compass,
    );
    marks.extend(strokes.iter().map(|s| (s.0, Mark::Tone)));
    let strokes: Vec<(Q, u32, i32, f64)> = strokes.iter().map(|s| (s.0, s.1, s.2, s.3)).collect();
    pitched.extend(strokes.iter().map(|x| (bar_of(x.0), x.2)));
    players.push(rung(preset, &strokes)?);

    marks.sort_by_key(|m| m.0);
    // (The arm's tremolo sits 6 to 9 dB under a long bow on the violin and
    // the viola, 7 to 13 on the cello: its stem lifted by the ears table,
    // 4.5 dB where at 6 the violin's breakdown read 1.5 dB over its long
    // bow's, 13 where at 9 a cello's mislead read 6 dB under his quiet
    // sections; the theremin 3 dB down.)
    let lift = match who {
        Lead::Violin | Lead::Viola => 4.5,
        Lead::Cello => 13.0,
        Lead::Theremin => -3.0,
        _ => 0.0,
    };
    let voice = match who {
        Lead::Violin => "violin",
        Lead::Viola => "viola",
        Lead::Cello => "cello",
        Lead::Glass => "glass",
        Lead::Theremin => "theremin",
        Lead::MusicBox => "music box",
        Lead::Vibes => "vibes",
        Lead::Epiano => "electric piano",
        Lead::Glockenspiel => "glockenspiel",
        Lead::Square => "square lead",
    };
    Ok(Theme {
        lead: lead_voice,
        octave,
        voice,
        lift,
        lead_marks,
        band: players,
        band_marks: marks,
        pad,
        pad_marks,
        pitched,
        keyed: true,
    })
}

/// Blackgaze's harmony: a major key, its eight bars one of three
/// progressions of the lab's `gaze-band` kind (I vi IV V), a chord a bar.
pub(super) fn gaze_harmony(t: &Draw) -> Result<Harmony, Refused> {
    let keys: Vec<(i64, u32)> = (0..12).map(|k| (k, 1)).collect();
    let key = *t.pick(D::Key, 0, &keys)? as i32;
    let ways = [
        [0, 5, 3, 4],
        [0, 3, 5, 4],
        [5, 3, 0, 4],
        [3, 0, 4, 5],
        [0, 2, 3, 4],
        [3, 5, 0, 4],
    ];
    let keyed: Vec<(usize, u32)> = (0..ways.len()).map(|k| (k, 1)).collect();
    let four = ways
        .get(*t.pick(D::Fours, 0, &keyed)?)
        .copied()
        .unwrap_or([0, 5, 3, 4]);
    let mut chords = [0; 8];
    for (b, c) in chords.iter_mut().enumerate() {
        *c = four.get(b % 4).copied().unwrap_or(0);
    }
    Ok(Harmony {
        key,
        scale: SCALES.get(5).copied().unwrap_or([0, 2, 4, 5, 7, 9, 11]),
        chords,
    })
}

/// War metal's harmony: a phrygian or locrian key, its chords crawling a
/// step of the mode at a time (in phrygian and locrian the step above the
/// tonic a semitone), one of three walks; the sub and the kick follow it.
pub(super) fn war_harmony(t: &Draw) -> Result<Harmony, Refused> {
    let keys: Vec<(i64, u32)> = (0..12).map(|k| (k, 1)).collect();
    let key = *t.pick(D::Key, 0, &keys)? as i32;
    let scale = *t.pick(D::Scale, 0, &[(0usize, 1), (1, 1)])?;
    let crawls = [
        [0, 1, 0, -1, 0, 1, 2, 1],
        [0, 0, 1, 1, 0, 0, -1, 1],
        [0, 1, 2, 1, 0, -1, 0, 1],
        [0, -1, 0, 1, 0, -1, -2, -1],
        [0, 1, 0, 2, 1, 0, -1, 0],
        [0, 0, -1, 1, 0, 2, 1, 0],
    ];
    let keyed: Vec<(usize, u32)> = (0..crawls.len()).map(|k| (k, 1)).collect();
    let chords = crawls
        .get(*t.pick(D::Melody, 0, &keyed)?)
        .copied()
        .unwrap_or([0; 8]);
    Ok(Harmony {
        key,
        scale: SCALES.get(scale).copied().unwrap_or([0, 1, 3, 5, 7, 8, 10]),
        chords,
    })
}

/// War metal's theme (the old app's storm writer): power chords, a root,
/// its fifth and its octave from MIDI 40, tremolo-picked in sixteenths by
/// four takes hard apart, the root crawling by semitones bar by bar; a bass
/// guitar under it the same; no thirds, no line.
pub(super) fn war(h: &Harmony) -> Result<Theme, Refused> {
    let fret = |pitch: i32, touch: Touch| -> Result<Fretted, Refused> {
        Ok(Fretted {
            pitch: Pitch::new(pitch)?,
            vel: Vel::new(0.85)?,
            touch,
            glide: None,
            joined: false,
        })
    };
    let (mut wall, mut bass, mut lead_marks) = (Vec::new(), Vec::new(), Vec::new());
    for bar in 0..8u32 {
        // (The bar's chord's root from MIDI 40, E2: a pitch class placed
        // from the E, not added to it as if it were a C; its fifth the
        // mode's own, a locrian tonic's diminished.)
        let d = h.chord(i64::from(bar));
        let root = 40 + (h.key + h.degree(d) - 4).rem_euclid(12);
        let fifth = root + h.degree(d + 4) - h.degree(d);
        for step in 0..16u32 {
            let at = when(bar, step);
            for p in [root, fifth, root + 12] {
                wall.push(Placed {
                    at,
                    len: Q::sixteenths(1),
                    v: fret(p, Touch::Tremolo)?,
                });
            }
            bass.push(Placed {
                at,
                len: Q::sixteenths(1),
                v: fret(root - 12, Touch::Tremolo)?,
            });
            if step % 4 == 0 {
                lead_marks.push((at, Mark::Tone));
            }
        }
    }
    let band_marks = lead_marks.clone();
    let pitched = (wall.iter().chain(&bass))
        .map(|n| (n.at.floor().max(0) as u32, n.v.pitch.get()))
        .collect();
    Ok(Theme {
        lead: Box::new(Rigged {
            guitar: Guitar::with(guitar::GUITAR.patch).seed(9),
            takes: 4,
            // (Narrower than the gaze wall's: his war metal's 1.2 to 4 kHz
            // side sits 6 to 7 dB under its middle.)
            spread: 0.65,
            notes: wall,
        }),
        octave: None,
        voice: "tremolo power chords",
        lift: 0.0,
        lead_marks,
        band: vec![Box::new(Rigged {
            guitar: Guitar::with(guitar::BASSGTR.patch),
            takes: 1,
            spread: 0.0,
            notes: bass,
        })],
        band_marks,
        pad: None,
        pad_marks: Vec::new(),
        pitched,
        keyed: true,
    })
}

/// Blackgaze's theme (the lab's `gaze-band`): a wall of four guitar takes
/// tremolo-picking each bar's chord in sixteenths high up (its three
/// tones from MIDI 61, its root again on top), hard apart; a bass guitar
/// picking the root the same way; a line on top, two half notes a bar.
pub(super) fn gaze(h: &Harmony) -> Result<Theme, Refused> {
    let fret = |pitch: i32, vel: f64, touch: Touch| -> Result<Fretted, Refused> {
        Ok(Fretted {
            pitch: Pitch::new(pitch)?,
            vel: Vel::new(vel)?,
            touch,
            glide: None,
            joined: false,
        })
    };
    let into = |p: i32, lo: i32| lo + (p - lo).rem_euclid(12);
    let (mut wall, mut bass, mut line) = (Vec::new(), Vec::new(), Vec::new());
    let (mut lead_marks, mut band_marks) = (Vec::new(), Vec::new());
    for bar in 0..8u32 {
        let d = h.chord(i64::from(bar));
        let tone = |k: i32| h.key + h.degree(d + k);
        let chord = [
            into(tone(0), 61),
            into(tone(2), 61),
            into(tone(4), 61),
            into(tone(0), 73),
        ];
        for step in 0..16u32 {
            let at = when(bar, step);
            for p in chord {
                wall.push(Placed {
                    at,
                    len: Q::sixteenths(1),
                    v: fret(p, 0.8, Touch::Tremolo)?,
                });
            }
            bass.push(Placed {
                at,
                len: Q::sixteenths(1),
                // (The bass guitar from MIDI 28, as the recipe has it: an
                // octave up it filled 120 to 250 Hz where his has 60 to 120.)
                v: fret(into(tone(0), 28), 0.8, Touch::Tremolo)?,
            });
            if step % 4 == 0 {
                lead_marks.push((at, Mark::Tone));
            }
        }
        for (half, k) in [4, 2].into_iter().enumerate() {
            let at = when(bar, 8 * half as u32);
            line.push(Placed {
                at,
                len: Q::sixteenths(8),
                v: fret(into(tone(k), 72), 0.8, Touch::Picked)?,
            });
            band_marks.push((at, Mark::Tone));
        }
    }
    let rig = |guitar: Guitar, takes: u8, spread: f32, notes| -> Box<dyn Voice> {
        Box::new(Rigged {
            guitar,
            takes,
            spread,
            notes,
        })
    };
    let pitched = (wall.iter().chain(&bass).chain(&line))
        .map(|n| (n.at.floor().max(0) as u32, n.v.pitch.get()))
        .collect();
    Ok(Theme {
        // (Its takes 0.65 apart: wider, its 1.2 to 4 kHz side outran all
        // of his exports.)
        lead: rig(Guitar::with(guitar::GUITAR.patch).seed(5), 4, 1.0, wall),
        octave: None,
        voice: "tremolo wall",
        lift: 0.0,
        lead_marks,
        band: vec![
            rig(Guitar::with(guitar::BASSGTR.patch), 1, 0.0, bass),
            rig(
                Guitar::with(guitar::LEAD_GUITAR.patch).seed(2),
                1,
                0.0,
                line,
            ),
        ],
        band_marks,
        pad: None,
        pad_marks: Vec::new(),
        pitched,
        keyed: true,
    })
}

/// A drone's harmony: the tonic `key` (a pitch class) held in phrygian,
/// every bar on the open string (a metal riff's).
pub(super) fn drone(key: i32) -> Harmony {
    Harmony {
        key: key.rem_euclid(12),
        scale: SCALES[0],
        chords: [0; 8],
    }
}

/// Another writer's riff as the theme: its guitars the lead, its bass and
/// a dark pad on the open string and its fifth (a bar each, over the
/// slams) the band; what is struck on each slice is the riff's notes.
pub(super) fn riffed(riff: &crate::pattern::thall::Published) -> Result<Theme, Refused> {
    let lead_marks: Vec<(Q, Mark)> = (riff.guitars.notes.iter())
        .map(|n| (n.at, Mark::Tone))
        .collect();
    // (The riff's own bass alone under it: the thall book has no pad
    // under the riff.)
    let band_marks: Vec<(Q, Mark)> = (riff.bass.notes.iter())
        .map(|n| (n.at, Mark::Tone))
        .collect();
    Ok(Theme {
        // (Its takes about half apart: breakcore's image is narrow.)
        lead: Box::new(Rigged {
            spread: 0.5,
            ..riff.guitars.clone()
        }),
        octave: None,
        voice: "eight-string riff",
        lift: 0.0,
        lead_marks,
        band: vec![Box::new(riff.bass.clone())],
        band_marks,
        pad: None,
        pad_marks: Vec::new(),
        // (Its notes published, so the sub keeps off its low ones.)
        pitched: (riff.guitars.notes.iter())
            .chain(&riff.bass.notes)
            .map(|n| (n.at.floor().clamp(0, 7) as u32, n.v.pitch.get()))
            .collect(),
        keyed: false,
    })
}
