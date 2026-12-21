//! The soundtrack: an original score for TSERKVA on gameta's instruments,
//! 60 BPM in four (a bar is four seconds), 50 bars, in the musics of the
//! Carpathian villages the churches stand in.
//!
//! - **The trembita** opens it: the Hutsul alpine horn, three metres of
//!   spruce with no holes and no valves, so it can only sound the natural
//!   harmonics of its one fundamental. Its calls here are exactly those
//!   partials (a D1 fundamental, partials 4 to 12, untempered: the 7th a
//!   flat C, the 11th the "Hutsul" half-sharp G), and a second horn
//!   answers from across the valley.
//! - **ZRUB** builds the church to an axe: every log course laid is a knock
//!   (the pictures count the same knocks), over open-fifth drones, tsymbaly
//!   (hammered dulcimer) and a fiddle in the Hutsul mode (D E F G# A B C).
//! - **MAKIVKY**: the sopilka (shepherd's flute) and strings in D Dorian,
//!   the big bell, and the monks' *ison* coming in under the cupolas.
//! - **ZOLOTO**: *prostopinije*, the Carpatho-Rusyn "plain chant": a modal
//!   melody recited on its reciting tone over a held tonic, then voiced in
//!   parallel by the choir, as the cantor and the village sing it.
//! - **DZVINYTSIA**: the bells. The great bell tolls each bar on D with
//!   the timpani, the middle bells answer, the small bells ring their
//!   quick figures (*dzvony*); the last bar turns to D major, the door to...
//! - **KOLIADA**: a winter carol in G major, choir, strings and fiddle,
//!   glass for the snow, and the great bell once more at the end.

use engine::music::{Parts as NoteMap, Score, build_song, envelope, humanize, stroke};
use synth::score as song;
use synth::score::seq as mixer;
use synth::score::{Note, Song, Sound};

pub const BPM: f32 = 60.0;
/// The song in bars of four.
pub const BARS: f64 = 50.0;
/// Seconds in a bar.
pub const BAR_SECONDS: f64 = 4.0;

/// Where the scenes start, in bars.
pub const ZRUB: f64 = 0.0;
pub const MAKIVKY: f64 = 10.0;
pub const ZOLOTO: f64 = 20.0;
pub const DZVINYTSIA: f64 = 31.0;
pub const KOLIADA: f64 = 40.0;

/// The building: the axe knocks from `BUILD_FROM` to `ROOF_FROM` bars,
/// one a log course; the roofs rise until `ROOF_TO`.
pub const BUILD_FROM: f64 = 2.0;
pub const ROOF_FROM: f64 = 8.0;
pub const ROOF_TO: f64 = 10.0;
/// The knock rhythm in each bar (a kolomyika's long-short shape).
const KNOCKS: [f64; 6] = [0.0, 0.5, 1.0, 2.0, 2.5, 3.0];

/// The trembita's fundamental (D1) as MIDI, and the partials it calls on.
pub const TREMBITA_ROOT: f32 = 26.0;
pub const PARTIALS: std::ops::RangeInclusive<u32> = 4..=12;

/// Partial `n` of the trembita, untempered, as a MIDI pitch.
pub fn partial(n: u32) -> f32 {
    TREMBITA_ROOT + 12.0 * (n.max(1) as f32).log2()
}

// ---------------------------------------------------------------- tracks

const SUB: u64 = 1;
const STRINGS: u64 = 2;
const CELLO: u64 = 3;
const TREMBITA: u64 = 4;
const ECHO: u64 = 5;
const AXE: u64 = 6;
const FIDDLE: u64 = 7;
const TSYMBALY: u64 = 8;
const SOPILKA: u64 = 9;
const MONKS: u64 = 10;
const CHANT: u64 = 11;
const CHOIR: u64 = 12;
const SMALL: u64 = 13;
const GREAT: u64 = 14;
const GONG: u64 = 15;
const MIDDLE: u64 = 16;
const TIMPANI: u64 = 17;
const GLOCK: u64 = 18;
const VIBES: u64 = 19;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 19] = [
    (SUB, "sub", "subbass", 0.0, 0.0, 0.42, true),
    (STRINGS, "strings", "strings", 0.0, 0.7, 0.36, false),
    (CELLO, "cello", "cello", -0.15, 0.6, 0.42, false),
    (TREMBITA, "trembita", "horn", -0.3, 0.85, 0.42, true),
    (ECHO, "trembita across the valley", "horn", 0.55, 0.97, 0.2, true),
    (AXE, "axe", "mokugyo", 0.2, 0.55, 0.42, false),
    (FIDDLE, "fiddle", "fiddle", 0.25, 0.6, 0.34, false),
    (TSYMBALY, "tsymbaly", "kanun", -0.35, 0.6, 0.3, false),
    (SOPILKA, "sopilka", "flute", 0.2, 0.75, 0.36, false),
    (MONKS, "ison", "dark choir", 0.0, 0.85, 0.4, false),
    (CHANT, "cantor", "chant", -0.1, 0.8, 0.42, false),
    (CHOIR, "choir", "choir", 0.05, 0.85, 0.4, false),
    (SMALL, "small bells", "bell", 0.35, 0.75, 0.42, false),
    (GREAT, "great bell", "temple bell", -0.1, 0.85, 0.95, false),
    (GONG, "gong", "struck gong", 0.0, 0.85, 0.5, false),
    (MIDDLE, "middle bells", "tubular bells", -0.3, 0.8, 0.5, false),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.7, false),
    (GLOCK, "snow", "glass", 0.4, 0.85, 0.2, false),
    (VIBES, "gold", "vibes", -0.35, 0.8, 0.26, false),
];

#[derive(Clone, Default)]
struct Parts(NoteMap);

impl Parts {
    fn tone(&mut self, id: u64, beat: f64, len: f64, midi: f32, loud: f32) {
        self.0.tone_human(id, beat, len, midi, loud);
    }

    fn hit(&mut self, id: u64, beat: f64, sound: Option<Sound>, loud: f32) {
        self.0.hit(id, beat, 1.0, sound, loud);
    }

    fn of(&self, id: u64) -> &[Note] {
        self.0.of(id)
    }
}

// ---------------------------------------------------------------- modes

/// The Hutsul mode (the "Ukrainian Dorian": a raised fourth), D Dorian,
/// G major: degrees from the tonic.
pub const HUTSUL: [f32; 7] = [0.0, 2.0, 3.0, 6.0, 7.0, 9.0, 10.0];
pub const DORIAN: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0];
pub const MAJOR: [f32; 7] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0];
/// D3 and G3.
const D: f32 = 50.0;
const G: f32 = 55.0;

/// Degree `d` (any integer, 7 an octave) of `scale` on `root`.
fn deg(root: f32, scale: &[f32; 7], d: i32) -> f32 {
    let step = scale.get(d.rem_euclid(7) as usize).copied().unwrap_or(0.0);
    root + 12.0 * d.div_euclid(7) as f32 + step
}

// ---------------------------------------------------------------- the build

/// When each log course is laid: the axe's knocks, in beats.
pub fn knock_beats() -> Vec<f64> {
    let mut v = Vec::new();
    let mut bar = BUILD_FROM;
    while bar < ROOF_FROM {
        v.extend(KNOCKS.iter().map(|k| bar * 4.0 + k));
        bar += 1.0;
    }
    v
}

/// How far the walls are built at `t` seconds: the knocks so far over
/// all of them, plus how far the next log has fallen into place.
pub fn walls_built(t: f64) -> f64 {
    let knocks = knock_beats();
    let beat = t / BAR_SECONDS * 4.0;
    let n = knocks.partition_point(|&k| k <= beat);
    if n >= knocks.len() {
        return 1.0;
    }
    // The next log swings in over the half beat before its knock.
    let fall = knocks
        .get(n)
        .map_or(0.0, |&k| (1.0 - (k - beat) / 0.5).clamp(0.0, 1.0));
    (n as f64 + fall * 0.999) / knocks.len() as f64
}

/// How far the roofs are raised at `t` seconds (0..1).
pub fn roofs_raised(t: f64) -> f64 {
    let bar = t / BAR_SECONDS;
    ((bar - ROOF_FROM) / (ROOF_TO - ROOF_FROM - 0.25)).clamp(0.0, 1.0)
}

/// The great bell's strokes, in bars.
pub fn great_bell_bars() -> Vec<f64> {
    let mut v: Vec<f64> = (DZVINYTSIA as u32..KOLIADA as u32).map(f64::from).collect();
    v.push(48.0);
    v
}

// ---------------------------------------------------------------- composing

/// A trembita call: (beat, length, partial).
type Call = &'static [(f64, f64, u32)];
const CALL_A: Call = &[
    (0.0, 1.5, 8),
    (1.5, 0.5, 9),
    (2.0, 0.5, 10),
    (2.5, 1.5, 12),
    (4.0, 0.5, 10),
    (4.5, 0.5, 9),
    (5.0, 1.0, 10),
    (6.0, 2.0, 8),
];
const CALL_B: Call = &[
    (0.0, 0.5, 6),
    (0.5, 0.5, 8),
    (1.0, 1.0, 10),
    (2.0, 0.5, 11),
    (2.5, 0.5, 12),
    (3.0, 1.0, 11),
    (4.0, 1.0, 10),
    (5.0, 0.5, 9),
    (5.5, 0.5, 8),
    (6.0, 0.5, 7),
    (6.5, 1.5, 6),
];

fn call(p: &mut Parts, at: f64, notes: Call, loud: f32) {
    for &(b, len, n) in notes {
        p.tone(TREMBITA, at + b, len, partial(n), loud);
        // Across the valley, a beat and a half later, softer.
        p.tone(ECHO, at + b + 1.5, len, partial(n), loud * 0.7);
    }
}

/// The open-fifth drone: the sub on D, the strings D and A, each two
/// bars from `from` to `to`.
fn drone(p: &mut Parts, from: u32, to: u32, loud: f32) {
    for b in (from..to).step_by(2) {
        let at = f64::from(b) * 4.0;
        p.tone(SUB, at, 8.2, 38.0, loud);
        p.tone(STRINGS, at, 8.2, D, loud * 0.7);
        p.tone(STRINGS, at, 8.2, D + 7.0, loud * 0.6);
    }
}

/// Scene I: the dawn, the trembita, the build.
fn zrub(p: &mut Parts) {
    call(p, 0.5, CALL_A, 0.62);
    call(p, 4.0 * 4.0, CALL_B, 0.5);
    drone(p, 0, 10, 0.5);
    let wood = stroke("mokugyo", "hit");
    for (i, k) in knock_beats().iter().enumerate() {
        let accent = if (*k).fract() == 0.0 && (*k as u32).is_multiple_of(4) { 0.72 } else { 0.52 };
        p.hit(AXE, *k, wood, accent * humanize(i as u32, 6));
    }
    // Tsymbaly: rippling eighths on the drone, from the first log.
    let figure = [0, 4, 7, 9, 7, 4, 2, 4];
    for b in 2u32..10 {
        for (k, d) in (0u32..).zip(figure) {
            let up = if b >= 6 { 2 } else { 0 };
            p.tone(
                TSYMBALY,
                f64::from(b) * 4.0 + f64::from(k) * 0.5,
                0.6,
                deg(D + 12.0, &HUTSUL, d + up * i32::from(k % 2 == 1)),
                0.42,
            );
        }
    }
    // The fiddle, in the Hutsul mode: the raised fourth leaning on the
    // fifth, the kolomyika's long-short steps.
    let tune: [&[(f64, f64, i32)]; 2] = [
        &[(0.0, 1.0, 4), (1.0, 0.5, 3), (1.5, 0.5, 4), (2.0, 1.0, 5), (3.0, 1.0, 4), (4.0, 0.5, 3), (4.5, 0.5, 2), (5.0, 1.0, 3), (6.0, 2.0, 1)],
        &[(0.0, 0.5, 1), (0.5, 0.5, 2), (1.0, 1.0, 3), (2.0, 1.0, 4), (3.0, 0.5, 3), (3.5, 0.5, 2), (4.0, 1.0, 1), (5.0, 1.0, 2), (6.0, 2.0, 0)],
    ];
    for (i, b) in (4u32..8).step_by(2).enumerate() {
        let phrase = tune.get(i % 2).copied().unwrap_or(&[]);
        for &(beat, len, d) in phrase {
            p.tone(FIDDLE, f64::from(b) * 4.0 + beat, len, deg(D + 12.0, &HUTSUL, d), 0.6);
        }
    }
    // The roofs go up: a timpani roll swelling to the cross.
    for k in 0..32u32 {
        let at = ROOF_FROM * 4.0 + f64::from(k) * 0.25;
        p.tone(TIMPANI, at, 0.3, 38.0, 0.25 + 0.5 * k as f32 / 32.0);
    }
    for (d, loud) in [(0, 0.45), (4, 0.4), (7, 0.38)] {
        p.tone(CHOIR, ROOF_FROM * 4.0 + 4.0, 4.2, deg(D, &DORIAN, d), loud);
    }
}

/// Scene II: the cupolas at alpenglow: the sopilka, the monks coming in.
fn makivky(p: &mut Parts) {
    let gong = stroke("struck gong", "hit");
    p.hit(GONG, MAKIVKY * 4.0, gong, 0.8);
    p.hit(GONG, 15.0 * 4.0, gong, 0.55);
    // Dm, C, G, Dm, F, C, Dm across the scene, two bars each.
    let chords: [[i32; 3]; 5] = [[0, 2, 4], [-1, 1, 3], [3, 5, 7], [2, 4, 6], [0, 2, 4]];
    for (i, chord) in chords.iter().enumerate() {
        let at = (MAKIVKY + 2.0 * i as f64) * 4.0;
        p.tone(SUB, at, 8.2, deg(D - 12.0, &DORIAN, chord[0]), 0.48);
        for (k, d) in chord.iter().enumerate() {
            p.tone(STRINGS, at, 8.2, deg(D, &DORIAN, *d), 0.36 + 0.04 * k as f32);
        }
        if i >= 2 {
            p.tone(MONKS, at, 8.2, deg(D - 12.0, &DORIAN, 0), 0.5);
            p.tone(MONKS, at, 8.2, deg(D - 12.0, &DORIAN, 4), 0.4);
        }
    }
    call(p, MAKIVKY * 4.0 + 1.0, CALL_B, 0.5);
    let tune: [(f64, f64, i32); 16] = [
        (0.0, 1.5, 4), (1.5, 0.5, 5), (2.0, 1.0, 6), (3.0, 1.0, 7),
        (4.0, 2.0, 5), (6.0, 2.0, 4),
        (8.0, 1.0, 3), (9.0, 1.0, 4), (10.0, 1.0, 5), (11.0, 1.0, 3),
        (12.0, 3.0, 4), (16.0, 1.5, 7), (17.5, 0.5, 8), (18.0, 2.0, 9),
        (20.0, 2.0, 7), (22.0, 6.0, 4),
    ];
    for rep in 0..2 {
        let at = (12.0 + 4.0 * f64::from(rep)) * 4.0;
        for &(beat, len, d) in &tune {
            if beat + at < 20.0 * 4.0 - 0.5 {
                p.tone(SOPILKA, at + beat, len, deg(D + 12.0, &DORIAN, d), 0.55);
            }
        }
    }
    call(p, 18.0 * 4.0, CALL_A, 0.45);
    for (d, loud) in [(0, 0.35), (2, 0.3), (4, 0.3)] {
        p.tone(CHOIR, 18.0 * 4.0, 8.0, deg(D, &DORIAN, d), loud);
    }
}

/// Scene III: prostopinije in the nave. Phrases of two bars: (beat,
/// length, degree of D Dorian from D3), recited on A, closing on D.
const CHANT_PHRASES: [&[(f64, f64, i32)]; 5] = [
    &[(0.0, 1.0, 0), (1.0, 1.0, 2), (2.0, 1.0, 3), (3.0, 2.0, 4), (5.0, 1.0, 4), (6.0, 1.0, 3), (7.0, 1.0, 4)],
    &[(0.0, 0.5, 4), (0.5, 0.5, 4), (1.0, 0.5, 4), (1.5, 0.5, 4), (2.0, 1.0, 5), (3.0, 1.0, 4), (4.0, 1.0, 3), (5.0, 1.0, 2), (6.0, 2.0, 1)],
    &[(0.0, 1.0, 2), (1.0, 1.0, 4), (2.0, 1.0, 5), (3.0, 1.0, 6), (4.0, 2.0, 7), (6.0, 1.0, 6), (7.0, 1.0, 5)],
    &[(0.0, 0.5, 4), (0.5, 0.5, 4), (1.0, 0.5, 4), (1.5, 0.5, 5), (2.0, 1.0, 4), (3.0, 1.0, 3), (4.0, 1.0, 2), (5.0, 1.0, 3), (6.0, 2.0, 2)],
    &[(0.0, 1.0, 3), (1.0, 1.0, 2), (2.0, 1.0, 1), (3.0, 1.0, 2), (4.0, 4.0, 0)],
];
/// The chord under each phrase (degrees of D Dorian from D3).
const CHANT_CHORDS: [[i32; 3]; 5] = [[0, 2, 4], [-1, 1, 3], [2, 4, 7], [-4, -2, 0], [0, 4, 7]];

fn zoloto(p: &mut Parts) {
    let start = ZOLOTO as u32;
    // The ison: the monks hold the tonic under everything.
    for b in (start..DZVINYTSIA as u32).step_by(2) {
        let at = f64::from(b) * 4.0;
        p.tone(MONKS, at, 8.2, D - 12.0, 0.55);
        p.tone(SUB, at, 8.2, 38.0, 0.35);
    }
    for (i, phrase) in CHANT_PHRASES.iter().enumerate() {
        let at = (ZOLOTO + 2.0 * i as f64) * 4.0;
        // The cantor alone the first time round, the choir joining.
        for &(beat, len, d) in *phrase {
            p.tone(CHANT, at + beat, len, deg(D, &DORIAN, d), 0.62);
        }
        if i >= 2 {
            let chord = CHANT_CHORDS.get(i).copied().unwrap_or([0, 2, 4]);
            for (k, d) in chord.iter().enumerate() {
                p.tone(CHOIR, at, 8.0, deg(D, &DORIAN, *d), 0.36 - 0.03 * k as f32);
            }
            p.tone(CELLO, at, 4.0, deg(D - 12.0, &DORIAN, chord[0]), 0.5);
            p.tone(CELLO, at + 4.0, 4.0, deg(D - 12.0, &DORIAN, chord[2] - 7), 0.45);
        }
        // A hand bell at the close of each phrase.
        p.tone(SMALL, at + 7.0, 1.0, deg(D + 24.0, &DORIAN, 4), 0.4);
        // Gold: the vibes catching the candles.
        for k in 0..4u32 {
            let d = [0, 4, 2, 6].get(k as usize % 4).copied().unwrap_or(0);
            p.tone(VIBES, at + f64::from(k) * 2.0 + 0.5, 1.5, deg(D + 24.0, &DORIAN, d), 0.32);
        }
    }
}

/// Scene IV: the bells.
fn dzvinytsia(p: &mut Parts) {
    let gong = stroke("struck gong", "hit");
    let from = DZVINYTSIA as u32;
    let to = KOLIADA as u32;
    for b in from..to {
        let at = f64::from(b) * 4.0;
        // The great bell and the timpani on the bar; the middle bells answer.
        p.tone(GREAT, at, 4.0, 50.0, 0.8);
        p.tone(TIMPANI, at, 1.0, 38.0, 0.8);
        p.tone(TIMPANI, at + 2.0, 1.0, 33.0, 0.55);
        p.tone(MIDDLE, at + 1.0, 2.0, deg(D + 12.0, &DORIAN, 4), 0.5);
        p.tone(MIDDLE, at + 3.0, 2.0, deg(D + 12.0, &DORIAN, if b.is_multiple_of(2) { 2 } else { 3 }), 0.45);
        if (b - from).is_multiple_of(4) {
            p.hit(GONG, at, gong, 0.6);
        }
        // The small bells' figures, quicker as the ringing builds.
        let figure: [i32; 8] = if b.is_multiple_of(2) { [7, 9, 11, 9, 8, 7, 6, 7] } else { [11, 9, 7, 8, 9, 7, 6, 4] };
        let n: u32 = if b >= from + 4 { 16 } else { 8 };
        for k in 0..n {
            let step = 4.0 / f64::from(n);
            let d = figure.get(k as usize % 8).copied().unwrap_or(7);
            let accent = if k.is_multiple_of(4) { 0.5 } else { 0.36 };
            p.tone(SMALL, at + f64::from(k) * step, step * 1.5, deg(D + 12.0, &DORIAN, d), accent);
        }
        p.tone(SUB, at, 4.1, 38.0, 0.45);
        if b < to - 1 {
            p.tone(STRINGS, at, 4.1, D, 0.3);
            p.tone(STRINGS, at, 4.1, D + 7.0, 0.3);
        }
        if b >= from + 5 && b < to - 1 {
            for (d, loud) in [(0, 0.3), (2, 0.28), (4, 0.28)] {
                p.tone(CHOIR, at, 4.1, deg(D, &DORIAN, d), loud);
            }
        }
    }
    // The turn: D major, the dominant of the carol's G.
    let at = f64::from(to - 1) * 4.0;
    for (m, loud) in [(D, 0.4), (D + 4.0, 0.36), (D + 7.0, 0.36), (D + 12.0, 0.3)] {
        p.tone(CHOIR, at, 4.1, m, loud);
        p.tone(STRINGS, at, 4.1, m, loud * 0.8);
    }
}

/// Scene V: the carol, G major. Phrases of two bars: (beat, length,
/// degree from G3).
const CAROL: [&[(f64, f64, i32)]; 4] = [
    &[(0.0, 1.0, 4), (1.0, 1.0, 4), (2.0, 1.0, 5), (3.0, 1.0, 4), (4.0, 1.0, 3), (5.0, 1.0, 2), (6.0, 2.0, 1)],
    &[(0.0, 1.0, 2), (1.0, 1.0, 3), (2.0, 1.0, 4), (3.0, 1.0, 2), (4.0, 1.0, 1), (5.0, 1.0, 0), (6.0, 2.0, 0)],
    &[(0.0, 1.0, 4), (1.0, 1.0, 7), (2.0, 1.0, 6), (3.0, 1.0, 5), (4.0, 1.0, 4), (5.0, 1.0, 3), (6.0, 2.0, 4)],
    &[(0.0, 1.0, 2), (1.0, 1.0, 4), (2.0, 1.0, 3), (3.0, 1.0, 1), (4.0, 2.0, 0), (6.0, 2.0, 0)],
];
/// The chord of each bar of the carol (roots, degrees from G).
const CAROL_ROOTS: [i32; 8] = [0, 4, 0, 4, 0, 3, 5, 0];

fn koliada(p: &mut Parts) {
    for (i, phrase) in CAROL.iter().enumerate() {
        let at = (KOLIADA + 2.0 * i as f64) * 4.0;
        for &(beat, len, d) in *phrase {
            p.tone(CHOIR, at + beat, len, deg(G + 12.0, &MAJOR, d), 0.55);
            // The fiddle a sixth below the second time.
            if i >= 2 {
                p.tone(FIDDLE, at + beat, len, deg(G + 12.0, &MAJOR, d - 2), 0.38);
            }
        }
    }
    for (k, root) in CAROL_ROOTS.iter().enumerate() {
        let at = (KOLIADA + k as f64) * 4.0;
        for (j, d) in [0, 2, 4].iter().enumerate() {
            p.tone(STRINGS, at, 4.1, deg(G, &MAJOR, root + d), 0.34 - 0.03 * j as f32);
        }
        p.tone(CELLO, at, 4.0, deg(G - 12.0, &MAJOR, *root), 0.5);
        p.tone(SUB, at, 4.1, deg(G - 24.0, &MAJOR, *root), 0.35);
        // Snow: the glockenspiel, scattered.
        for s in 0..6u32 {
            let beat = f64::from((s * 5 + k as u32 * 3) % 16) * 0.25;
            let d = [7, 9, 11, 14, 11, 12].get(s as usize % 6).copied().unwrap_or(7);
            p.tone(GLOCK, at + beat, 0.5, deg(G + 12.0, &MAJOR, d), 0.3 * humanize(s, k as u32));
        }
    }
    // The end: the great bell, and the chord held.
    let at = 48.0 * 4.0;
    p.tone(GREAT, at, 8.0, 43.0, 0.75);
    for (d, loud) in [(0, 0.45), (2, 0.38), (4, 0.38), (7, 0.32)] {
        p.tone(CHOIR, at, 7.5, deg(G, &MAJOR, d), loud);
        p.tone(STRINGS, at, 7.5, deg(G, &MAJOR, d), loud * 0.8);
    }
    p.tone(SUB, at, 7.5, deg(G - 24.0, &MAJOR, 0), 0.4);
    for (k, d) in [7, 9, 11, 14].iter().enumerate() {
        p.tone(GLOCK, at + k as f64 * 0.75, 2.0, deg(G + 12.0, &MAJOR, *d), 0.3);
    }
}

fn compose() -> Parts {
    let mut p = Parts::default();
    zrub(&mut p);
    makivky(&mut p);
    zoloto(&mut p);
    dzvinytsia(&mut p);
    koliada(&mut p);
    p.0.sort();
    p
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    build_song(
        BPM,
        song::Bus {
            lofi: 0.0,
            echo: 0.22,
            level: 1.0,
        },
        BARS as usize + 1,
        &TRACKS,
        |id| p.of(id).to_vec(),
    )
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures: envelopes, 1 on
/// an onset and decaying. `bell` the great bell, gong and timpani; `ring`
/// the small and middle bells, the glockenspiel and vibes; `voice` the
/// chant, choir and horns; `knock` the axe; `drone` the held notes.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub bell: f32,
    pub ring: f32,
    pub voice: f32,
    pub knock: f32,
    pub drone: f32,
}

struct Events {
    bell: Vec<f64>,
    ring: Vec<f64>,
    voice: Vec<f64>,
    knock: Vec<f64>,
    drone: Vec<f64>,
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| p.0.onsets_of(ids, BPM);
        Events {
            bell: of(&[GREAT, GONG, TIMPANI]),
            ring: of(&[SMALL, MIDDLE, GLOCK, VIBES]),
            voice: of(&[CHANT, CHOIR, TREMBITA, SOPILKA, FIDDLE]),
            knock: of(&[AXE]),
            drone: of(&[SUB, STRINGS, MONKS]),
        }
    })
}

/// The pulse at `t` seconds into the song.
pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        bell: envelope(&e.bell, t, 1.6),
        ring: envelope(&e.ring, t, 5.0),
        voice: envelope(&e.voice, t, 1.5),
        knock: envelope(&e.knock, t, 9.0),
        drone: envelope(&e.drone, t, 0.6),
    }
}

/// Seconds since each of the last `N` great-bell strokes at `t` (the
/// golden rings the bell sends out), newest first; large when none.
pub fn bell_ages<const N: usize>(t: f64) -> [f32; N] {
    let strokes: Vec<f64> = great_bell_bars().iter().map(|b| b * BAR_SECONDS).collect();
    let n = strokes.partition_point(|&s| s <= t);
    std::array::from_fn(|k| {
        n.checked_sub(k + 1)
            .and_then(|i| strokes.get(i))
            .map_or(1e3, |s| (t - s) as f32)
    })
}

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        BARS
    }

    /// The prostopinije's middle (bars 24 to 28): the choir over the ison.
    fn groove(&self) -> (f64, f64) {
        (24.0, 28.0)
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let bar = beat / 4.0;
        let fade_in = (beat / 1.0).clamp(0.0, 1.0);
        let fade_out = ((BARS - bar) / 1.25).clamp(0.0, 1.0);
        (fade_in * fade_out) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{SR, T, TEMPLATE_INSTRUMENTS, peak, render_slice, rms, silent_parts, tick};

    fn classes(ids: &[u64], a: f64, b: f64) -> Vec<i32> {
        parts().0.classes(ids, tick(a * 4.0), tick(b * 4.0))
    }

    fn within(ids: &[u64], a: f64, b: f64, root: i32, scale: &[f32; 7]) {
        let set: Vec<i32> = scale.iter().map(|s| (root + *s as i32).rem_euclid(12)).collect();
        let c = classes(ids, a, b);
        assert!(!c.is_empty(), "bars {a}-{b} have notes");
        for k in c {
            assert!(set.contains(&k), "bars {a}-{b}: pitch class {k} outside {set:?}");
        }
    }

    #[test]
    fn the_song_is_three_minutes_twenty() {
        let len = engine::music::length(&Music);
        assert!((len - BARS * BAR_SECONDS).abs() < 1e-9);
        assert!((180.0..=210.0).contains(&len), "{len}");
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let last = TRACKS
            .iter()
            .flat_map(|&(id, ..)| parts().of(id).iter())
            .map(|n| f64::from(n.at + n.len) / f64::from(T) / 4.0)
            .fold(0.0, f64::max);
        assert!(last <= BARS + 0.1, "nothing rings past the end: bar {last}");
    }

    /// None of the older demos' template sounds.
    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(!TEMPLATE_INSTRUMENTS.contains(&inst), "{inst}");
        }
    }

    /// A trembita has no holes: every note it plays is a natural partial
    /// of its fundamental, untempered (the 7th and 11th off the piano).
    #[test]
    fn the_trembita_plays_only_its_harmonics() {
        for id in [TREMBITA, ECHO] {
            let notes = parts().of(id);
            assert!(notes.len() > 20);
            for n in notes {
                let Sound::Pitch(m) = n.sound else {
                    panic!("a pitched horn");
                };
                let ratio = 2f32.powf((m - TREMBITA_ROOT) / 12.0);
                let k = ratio.round();
                assert!((ratio - k).abs() < 1e-3, "{m} is partial {ratio}");
                assert!(PARTIALS.contains(&(k as u32)), "partial {k}");
            }
        }
        // The 7th partial is a third of a semitone flat of C.
        assert!((partial(7) - 60.0 + 0.31).abs() < 0.01, "{}", partial(7));
    }

    /// The modes: the fiddle in the Hutsul mode, the chant in D Dorian,
    /// the carol in G major.
    #[test]
    fn each_scene_keeps_its_mode() {
        within(&[FIDDLE, TSYMBALY], ZRUB, MAKIVKY, 2, &HUTSUL);
        within(&[CHANT, CHOIR, MONKS, CELLO, VIBES, SMALL], ZOLOTO, DZVINYTSIA, 2, &DORIAN);
        within(&[SOPILKA, STRINGS, MONKS], MAKIVKY, ZOLOTO, 2, &DORIAN);
        within(&[CHOIR, STRINGS, CELLO, FIDDLE, GLOCK], KOLIADA, BARS, 7, &MAJOR);
        // The prostopinije closes on its tonic.
        let last = parts()
            .of(CHANT)
            .iter()
            .filter(|n| f64::from(n.at) < DZVINYTSIA * 4.0 * f64::from(T))
            .max_by_key(|n| n.at)
            .map(|n| n.sound);
        assert_eq!(last, Some(Sound::Pitch(D)));
    }

    /// The walls go up knock by knock, only while the axe sounds, and are
    /// whole before the roofs rise.
    #[test]
    fn the_build_follows_the_axe() {
        let knocks = parts().of(AXE);
        assert_eq!(knocks.len(), knock_beats().len());
        let mut last = -1.0;
        let mut t = 0.0;
        while t < ROOF_TO * BAR_SECONDS + 1.0 {
            let w = walls_built(t);
            assert!(w >= last && (0.0..=1.0).contains(&w), "{t}: {w}");
            last = w;
            t += 0.05;
        }
        assert_eq!(walls_built(BUILD_FROM * BAR_SECONDS - 1.0), 0.0);
        assert_eq!(walls_built(ROOF_FROM * BAR_SECONDS), 1.0);
        assert_eq!(roofs_raised(ROOF_FROM * BAR_SECONDS - 0.1), 0.0);
        assert_eq!(roofs_raised(ROOF_TO * BAR_SECONDS), 1.0);
        // Just after each knock, that course is down.
        for (i, k) in knock_beats().iter().enumerate() {
            let t = k / 4.0 * BAR_SECONDS + 0.01;
            let w = walls_built(t);
            assert!(w >= (i + 1) as f64 / knock_beats().len() as f64 - 1e-9, "{i}: {w}");
        }
    }

    /// The rings start at the great bell's strokes.
    #[test]
    fn bell_ages_count_from_the_strokes() {
        let s = DZVINYTSIA * BAR_SECONDS;
        let a: [f32; 3] = bell_ages(s + 0.5);
        assert!((a[0] - 0.5).abs() < 1e-4 && a[1] > 100.0);
        let b: [f32; 3] = bell_ages(s + BAR_SECONDS + 0.25);
        assert!((b[0] - 0.25).abs() < 1e-4 && (b[1] - 4.25).abs() < 1e-4);
        let notes = parts().of(GREAT);
        assert_eq!(notes.len(), great_bell_bars().len());
    }

    /// Each part, soloed where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        let quiet = silent_parts(
            &s,
            TRACKS.iter().map(|&(id, ..)| {
                (id, parts().of(id).first().map(|n| f64::from(n.at) / f64::from(T) - 0.02))
            }),
            2.0,
            0.001,
            rms,
        );
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The whole song: finite, below clipping, never silent inside a
    /// scene, the bells the loudest scene.
    #[test]
    fn whole_song_levels() {
        let secs = BARS * BAR_SECONDS;
        let buf = render_slice(&Music, 0.0, secs);
        assert!(buf.iter().all(|x| x.is_finite()));
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        let peak = peak(&buf);
        let mut t = 2.0;
        while t < secs - 6.0 {
            let r = rms(slice(t, t + BAR_SECONDS));
            println!("{t:5.1}  rms {r:.4}");
            assert!(r > 0.005, "silent at {t}: {r}");
            t += BAR_SECONDS;
        }
        println!("peak {peak:.3}");
        assert!(peak < 0.95, "peak {peak}");
        let bells = rms(slice(DZVINYTSIA * BAR_SECONDS, KOLIADA * BAR_SECONDS));
        let dawn = rms(slice(0.0, MAKIVKY * BAR_SECONDS));
        assert!(bells > dawn, "the bells {bells} over the dawn {dawn}");
    }
}
