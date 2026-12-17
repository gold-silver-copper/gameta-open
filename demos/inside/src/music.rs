//! The soundtrack: an original score for INSIDE on gameta's instruments,
//! slow and heavy, 50 BPM in four (a bar is 4.8 s), no drum kit, no pads,
//! no saws: struck and bowed metal over the planet's own notes.
//!
//! - The drone is the Earth's chord: its gravest free oscillations, the
//!   modes a great earthquake rings it with (0S2 every 53.9 minutes, 0T2
//!   43.9, 0S3 35.6, 0S5 19.8; PREM's periods, observed after Chile 1960
//!   and Sumatra 2004), raised seventeen octaves into hearing: near E1,
//!   G1, B1 and A2, off the piano's tuning as the planet is. So the score
//!   is in E, Phrygian (E F G A B C D), for the crust, the mantle and the
//!   outer core.
//! - The descent sings the P-wave speed: through the Moho and the mantle
//!   a horn holds PREM's Vp at the camera's depth, a semitone for every
//!   6% faster, jumping where the rock changes.
//! - The earthquake plays its arrivals: the 2011 Tohoku rupture is a
//!   gong, and every P and S wave the ray tracer brings back to the
//!   surface is a note when it arrives (25 minutes in 24 seconds), P on
//!   a bright bell, S on a low gong, higher the nearer; the shadow behind
//!   the core is a silence, and a woodblock counts the minutes.
//! - At the inner core the key changes: a major third up, to G# Lydian,
//!   for the solid heart and the field and aurora after it.

use crate::prem;
use engine::music::{Score, T, envelope, humanize, onsets};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;

pub const BPM: f32 = 50.0;
/// The song in bars of four.
pub const BARS: f64 = 49.0;
/// Seconds in a bar.
pub const BAR_SECONDS: f64 = 4.8;
/// Where things happen, in bars: the Moho under Tibet, the rupture, the
/// key change at the inner core.
pub const MOHO_BAR: f64 = 10.5;
pub const QUAKE_BAR: f64 = 23.0;
pub const QUAKE_BARS: f64 = 5.0;
pub const KEY_BAR: f64 = 32.0;
/// Seconds of real travel time in the quake scene (25 minutes).
pub const QUAKE_SECONDS: f64 = 1500.0;

/// The Earth's gravest modes: name and period, seconds.
pub const MODES: [(&str, f64); 4] = [
    ("0S2", 3233.5),
    ("0T2", 2632.0),
    ("0S3", 2134.0),
    ("0S5", 1190.0),
];

/// A mode's period raised 17 octaves, as a MIDI pitch.
pub fn mode_pitch(period: f64) -> f32 {
    let f = 131_072.0 / period;
    (69.0 + 12.0 * (f / 440.0).log2()) as f32
}

// ---------------------------------------------------------------- tracks

const SUB: u64 = 1;
const MODE: u64 = 2;
const CHANT: u64 = 3;
const GONG: u64 = 4;
const BOWL: u64 = 5;
const TBELL: u64 = 6;
const PBELL: u64 = 7;
const SGONG: u64 = 8;
const TIMPANI: u64 = 9;
const TAPAN: u64 = 10;
const VP: u64 = 11;
const CHOIR: u64 = 12;
const VIBES: u64 = 13;
const GLASS: u64 = 14;
const SPARK: u64 = 15;
const TICK: u64 = 16;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 16] = [
    (SUB, "sub", "subbass", 0.0, 0.0, 0.55, true),
    (MODE, "modes", "strings", 0.0, 0.7, 0.42, false),
    (CHANT, "chant", "chant", -0.15, 0.7, 0.5, false),
    (GONG, "gong", "struck gong", 0.0, 0.85, 0.75, false),
    (BOWL, "bowl", "bowl", 0.25, 0.85, 0.6, false),
    (TBELL, "temple bell", "temple bell", -0.25, 0.8, 0.5, false),
    (PBELL, "p waves", "bell", 0.35, 0.7, 0.32, false),
    (SGONG, "s waves", "gong", -0.35, 0.75, 0.5, false),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.5, false),
    (TAPAN, "tapan", "tapan", 0.05, 0.5, 0.55, false),
    (VP, "p speed", "horn", 0.1, 0.6, 0.4, true),
    (CHOIR, "choir", "choir", 0.0, 0.85, 0.5, false),
    (VIBES, "vibes", "vibes", 0.3, 0.7, 0.45, false),
    (GLASS, "glass", "glass", -0.3, 0.85, 0.4, false),
    (SPARK, "sparkle", "struck glass", 0.45, 0.85, 0.28, false),
    (TICK, "minutes", "mokugyo", 0.4, 0.4, 0.5, false),
];

fn tick(beat: f64) -> u32 {
    (beat.max(0.0) * f64::from(T)).round() as u32
}

fn stroke(inst: &str, word: &str) -> Option<Sound> {
    let k = instruments::Instrument::named(inst)?.drum(word)?;
    Some(Sound::Drum(k))
}

#[derive(Clone, Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
}

impl Parts {
    /// A pitched note at `beat` lasting `len` beats.
    fn tone(&mut self, id: u64, beat: f64, len: f64, midi: f32, loud: f32) {
        self.notes.entry(id).or_default().push(Note {
            at: tick(beat),
            len: tick(len).max(1),
            sound: Sound::Pitch(midi),
            loud: loud.clamp(0.0, 1.0),
        });
    }

    fn hit(&mut self, id: u64, beat: f64, sound: Option<Sound>, loud: f32) {
        if let Some(sound) = sound {
            let wobble = humanize(tick(beat), id as u32);
            self.notes.entry(id).or_default().push(Note {
                at: tick(beat),
                len: tick(1.0),
                sound,
                loud: (loud * wobble).clamp(0.0, 1.0),
            });
        }
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }
}

// ---------------------------------------------------------------- the keys

/// E Phrygian, then G# Lydian: the scale's degrees from the tonic.
const PHRYGIAN: [f32; 7] = [0.0, 1.0, 3.0, 5.0, 7.0, 8.0, 10.0];
const LYDIAN: [f32; 7] = [0.0, 2.0, 4.0, 6.0, 7.0, 9.0, 11.0];

/// Degree `d` (any integer, 7 an octave) of the key at bar `bar`, from
/// the tonic at `octave` (E2 = 40 in Phrygian, G#2 = 44 after the change).
fn degree(bar: f64, d: i32, octave: i32) -> f32 {
    let (root, scale) = if bar >= KEY_BAR {
        (44.0, &LYDIAN)
    } else {
        (40.0, &PHRYGIAN)
    };
    let o = d.div_euclid(7);
    let step = scale.get(d.rem_euclid(7) as usize).copied().unwrap_or(0.0);
    root + 12.0 * (o + octave) as f32 + step
}

/// The Earth's chord at bar `bar`, raised `up` semitones (and a major
/// third more after the key change).
fn earth_chord(bar: f64, up: f32) -> [f32; 4] {
    let shift = if bar >= KEY_BAR { 4.0 } else { 0.0 } + up;
    MODES.map(|(_, p)| mode_pitch(p) + shift)
}

// ---------------------------------------------------------------- the descent

/// PREM's P speed at the camera's depth `bar` bars in, sung as a pitch:
/// E3 for 5.8 km/s, a semitone for every 6% faster.
pub fn vp_pitch(depth_km: f64) -> f32 {
    let vp = prem::at_side(prem::R_EARTH - depth_km, false).vp.max(1.0);
    (52.0 + 12.0 * (vp / 5.8).log2()) as f32
}

// ---------------------------------------------------------------- the quake

/// The arrivals the score plays: the first wave of each kind in each
/// 4-degree band of distance, as (wave, degrees, seconds after the
/// rupture).
pub fn played_arrivals() -> Vec<(prem::Wave, f64, f64)> {
    let fan = prem::tohoku_fan(crate::timeline::QUAKE_DEPTH);
    let mut seen = std::collections::BTreeSet::new();
    prem::arrivals(fan)
        .into_iter()
        .filter(|(w, d, t)| {
            *t <= QUAKE_SECONDS && seen.insert((*w == prem::Wave::S, (d / 4.0).floor() as i64))
        })
        .collect()
}

/// The beat a moment `seconds` after the rupture is heard on.
pub fn quake_beat(seconds: f64) -> f64 {
    QUAKE_BAR * 4.0 + seconds / QUAKE_SECONDS * QUAKE_BARS * 4.0 * 0.92
}

// ---------------------------------------------------------------- composing

fn compose() -> Parts {
    let mut p = Parts::default();
    let gong = stroke("struck gong", "hit");
    let boom = stroke("tapan", "boom");
    let wood = stroke("mokugyo", "hit");
    let bars = BARS as u32;
    for b in 0..bars {
        let bar = f64::from(b);
        let at = |beat: f64| bar * 4.0 + beat;
        let act = match b {
            0..=2 => 0,
            3..=11 => 1,
            12..=22 => 2,
            23..=31 => 3,
            32..=35 => 4,
            _ => 5,
        };
        // The Earth's chord: the sub on its gravest mode every two bars,
        // the strings two octaves up holding the rest.
        let chord = earth_chord(bar, 0.0);
        if b.is_multiple_of(2) && b < 48 {
            let grave = chord.first().copied().unwrap_or(28.0);
            let swell = [0.55, 0.6, 0.75, 0.9, 0.8, 0.65]
                .get(act)
                .copied()
                .unwrap_or(0.6);
            p.tone(SUB, at(0.0), 8.2, grave, swell);
            if b >= 2 {
                for (i, m) in chord.iter().enumerate().skip(1) {
                    let loud = 0.35 + 0.1 * i as f32 * if act == 3 { 1.3 } else { 1.0 };
                    p.tone(MODE, at(0.0), 8.1, m + 24.0, loud);
                }
            }
        }
        // Scene changes land on a struck gong.
        if [0, 3, 12, 23, 32, 36, 46].contains(&b) {
            p.hit(GONG, at(0.0), gong, 0.9);
        }
        match act {
            0 => {
                if b == 0 {
                    p.tone(BOWL, at(0.0), 12.0, degree(bar, 0, 0), 0.8);
                }
                if b == 2 {
                    p.tone(BOWL, at(0.0), 8.0, degree(bar, 4, 0), 0.7);
                    p.tone(TIMPANI, at(3.0), 1.0, 28.0, 0.5);
                }
            }
            1 => crust(&mut p, b, bar),
            2 => mantle(&mut p, b, bar, boom),
            3 => core(&mut p, b, bar, boom),
            4 => inner(&mut p, b, bar),
            _ => field(&mut p, b, bar),
        }
    }
    descent(&mut p);
    quake(&mut p, gong, boom, wood);
    for part in p.notes.values_mut() {
        part.sort_by_key(|n| n.at);
    }
    p
}

/// Act I: the crust. The temple bell's motif, stones settling, a bowl,
/// and the Moho as a timpani step.
fn crust(p: &mut Parts, b: u32, bar: f64) {
    let at = |beat: f64| bar * 4.0 + beat;
    // Motif: E, F, B below, answered.
    let motif: [(f64, i32); 4] = if b.is_multiple_of(2) {
        [(0.0, 7), (1.5, 8), (3.0, 4), (3.5, 5)]
    } else {
        [(0.0, 7), (1.5, 6), (2.5, 5), (3.0, 4)]
    };
    for (i, (beat, d)) in (0u32..).zip(motif) {
        p.tone(
            TBELL,
            at(beat),
            2.0,
            degree(bar, d, 1),
            0.55 * humanize(b, i),
        );
    }
    if b.is_multiple_of(3) {
        p.tone(BOWL, at(0.0), 8.0, degree(bar, 0, 0), 0.55);
    }
    // Small shards of rock, irregular.
    for k in 0..5u32 {
        let h = humanize(b * 7 + k, 3) - 0.9;
        let beat = f64::from(k) * 0.8 + f64::from(h) * 5.0;
        p.tone(
            SPARK,
            at(beat),
            0.5,
            degree(bar, 14 + (k as i32 * 3) % 7, 1),
            0.25,
        );
    }
    if b == 6 {
        // The cut opens: a slow timpani roll.
        for s in 0..16u32 {
            let x = f64::from(s) / 16.0;
            p.tone(TIMPANI, at(x * 4.0), 0.4, 28.0, 0.15 + 0.35 * x as f32);
        }
    }
    let moho = MOHO_BAR * 4.0;
    if b == MOHO_BAR as u32 {
        p.tone(TIMPANI, moho, 2.0, 28.0, 0.85);
        p.tone(TIMPANI, moho, 2.0, 35.0, 0.6);
    }
}

/// The horn sings Vp at the camera's depth through the Moho scene and the
/// descent, a note every half beat.
fn descent(p: &mut Parts) {
    let (from, to) = (9.0 * 4.0, 15.0 * 4.0);
    let mut beat = from + 0.5;
    while beat < to - 0.5 {
        let bar = beat / 4.0;
        if let Some(depth) = crate::timeline::probe_depth(bar) {
            let m = vp_pitch(depth);
            let swell = (0.35 + 0.3 * ((bar - 9.0) / 6.0)) as f32;
            p.tone(VP, beat, 0.55, m, swell);
        }
        beat += 0.5;
    }
}

/// Act II: the mantle, slow and heavy. Monks, the tapan in half time,
/// slabs falling and plumes rising in the temple bell.
fn mantle(p: &mut Parts, b: u32, bar: f64, boom: Option<Sound>) {
    let at = |beat: f64| bar * 4.0 + beat;
    if b.is_multiple_of(2) {
        p.tone(CHANT, at(0.0), 8.0, degree(bar, 0, 0), 0.5);
        p.tone(CHANT, at(0.0), 8.0, degree(bar, 4, 0), 0.4);
    }
    let heavy = b >= 15;
    // The tapan: one and the and of three, a ghost before the bar.
    p.hit(TAPAN, at(0.0), boom, if heavy { 0.95 } else { 0.6 });
    p.hit(TAPAN, at(2.5), boom, if heavy { 0.7 } else { 0.4 });
    if heavy {
        p.hit(TAPAN, at(3.75), boom, 0.35);
    }
    if (15..19).contains(&b) {
        // Slabs: cold rock sinking, a falling line.
        for (i, d) in (0u32..).zip([11, 10, 9, 8, 7]) {
            p.tone(
                TBELL,
                at(f64::from(i) * 0.75),
                1.5,
                degree(bar, d - (b as i32 - 15), 1),
                0.55,
            );
        }
        p.tone(TIMPANI, at(0.0), 1.5, 28.0, 0.45);
    }
    if (19..23).contains(&b) {
        // Plumes: hot rock rising.
        for (i, d) in (0u32..).zip([0, 1, 2, 4, 5]) {
            p.tone(
                TBELL,
                at(f64::from(i) * 0.75),
                1.5,
                degree(bar, d + (b as i32 - 19), 1),
                0.55,
            );
        }
        p.tone(BOWL, at(0.0), 6.0, degree(bar, 4, 0), 0.45);
        if b == 22 {
            p.tone(CHOIR, at(0.0), 4.0, degree(bar, 0, 1), 0.4);
        }
    }
}

/// Act III: the core. The quake's own notes (in [`quake`]), then the
/// liquid outer core: the sub rolling in triplets, a low choir.
fn core(p: &mut Parts, b: u32, bar: f64, boom: Option<Sound>) {
    let at = |beat: f64| bar * 4.0 + beat;
    if b < 28 {
        return;
    }
    for k in 0..12u32 {
        let beat = f64::from(k) / 3.0;
        let grave = earth_chord(bar, 0.0).first().copied().unwrap_or(28.0);
        let lift = if k % 3 == 0 { 1.0 } else { 0.6 };
        p.tone(
            SUB,
            at(beat),
            0.3,
            grave + 12.0,
            0.4 * lift * humanize(b, k),
        );
    }
    p.tone(CHOIR, at(0.0), 4.0, degree(bar, 0, 1), 0.4);
    p.tone(CHOIR, at(0.0), 4.0, degree(bar, 2, 1), 0.35);
    p.hit(TAPAN, at(0.0), boom, 0.55);
    if b == 31 {
        for s in 0..24u32 {
            let x = f64::from(s) / 24.0;
            p.tone(TIMPANI, at(x * 4.0), 0.3, 32.0, 0.15 + 0.5 * x as f32);
        }
    }
}

/// The rupture and the arrivals.
fn quake(p: &mut Parts, gong: Option<Sound>, boom: Option<Sound>, wood: Option<Sound>) {
    let start = QUAKE_BAR * 4.0;
    p.hit(TAPAN, start, boom, 1.0);
    p.tone(TIMPANI, start, 3.0, 28.0, 1.0);
    p.tone(SUB, start, 6.0, 28.0, 1.0);
    p.hit(GONG, start + 0.02, gong, 1.0);
    for (wave, delta, seconds) in played_arrivals() {
        let beat = quake_beat(seconds);
        // Nearer is higher: degree 14 (two octaves up) at the source down
        // to 0 at the antipode.
        let d = 14 - (delta / 180.0 * 14.0).round() as i32;
        match wave {
            prem::Wave::P => p.tone(PBELL, beat, 2.0, degree(QUAKE_BAR, d, 2), 0.55),
            prem::Wave::S => p.tone(SGONG, beat, 3.0, degree(QUAKE_BAR, d, 0), 0.65),
        }
    }
    let mut minute = 1.0;
    while minute * 60.0 <= QUAKE_SECONDS {
        p.hit(TICK, quake_beat(minute * 60.0), wood, 0.45);
        minute += 1.0;
    }
}

/// The inner core: the key change. A choir in G# Lydian, the vibes in
/// slow crystals.
fn inner(p: &mut Parts, b: u32, bar: f64) {
    let at = |beat: f64| bar * 4.0 + beat;
    for (d, loud) in [(0, 0.5), (2, 0.42), (4, 0.4), (3, 0.3)] {
        p.tone(CHOIR, at(0.0), 4.0, degree(bar, d, 1), loud);
    }
    let figure = [7, 9, 11, 10, 14, 11, 9, 10];
    for (k, d) in (0u32..).zip(figure) {
        p.tone(
            VIBES,
            at(f64::from(k) * 0.5),
            1.0,
            degree(bar, d + (b as i32 - 32) % 2, 1),
            0.5 * humanize(b, k),
        );
    }
    if b == 32 {
        p.tone(BOWL, at(0.0), 12.0, degree(bar, 0, 0), 0.8);
        p.tone(TIMPANI, at(0.0), 2.0, 32.0, 0.9);
    }
}

/// Act IV: the field and the aurora, in the new key: glass, bowls, the
/// temple bell rising, the aurora's sparkle, and the end.
fn field(p: &mut Parts, b: u32, bar: f64) {
    let at = |beat: f64| bar * 4.0 + beat;
    if b >= 48 {
        return;
    }
    if b.is_multiple_of(2) {
        p.tone(GLASS, at(0.0), 8.0, degree(bar, 7, 1), 0.4);
        p.tone(GLASS, at(0.0), 8.0, degree(bar, 11, 1), 0.3);
        p.tone(BOWL, at(0.0), 8.0, degree(bar, 0, 0), 0.5);
    }
    if (36..43).contains(&b) {
        let line: [(f64, i32); 4] = if b.is_multiple_of(2) {
            [(0.0, 7), (1.0, 8), (2.0, 9), (3.0, 11)]
        } else {
            [(0.0, 10), (1.5, 9), (2.5, 8), (3.0, 7)]
        };
        // Over the South Atlantic Anomaly the line sags a third lower.
        let sag = if (40..43).contains(&b) { -2 } else { 0 };
        for (i, (beat, d)) in (0u32..).zip(line) {
            p.tone(
                TBELL,
                at(beat),
                2.0,
                degree(bar, d + sag, 1),
                0.5 * humanize(b, i),
            );
        }
    }
    if (43..47).contains(&b) {
        // The aurora: quick glass, scattered.
        for k in 0..16u32 {
            let d = [14, 16, 18, 15, 17, 21, 18, 16]
                .get((k % 8) as usize)
                .copied()
                .unwrap_or(14);
            p.tone(
                SPARK,
                at(f64::from(k) * 0.25),
                0.5,
                degree(bar, d, 1),
                0.3 * humanize(b, k),
            );
        }
        p.tone(CHOIR, at(0.0), 4.0, degree(bar, 0, 1), 0.38);
        p.tone(CHOIR, at(0.0), 4.0, degree(bar, 4, 1), 0.3);
    }
    if b == 47 {
        p.tone(BOWL, at(0.0), 8.0, degree(bar, 0, 0), 0.7);
        p.tone(VIBES, at(0.0), 4.0, degree(bar, 7, 1), 0.5);
        p.tone(VIBES, at(1.0), 4.0, degree(bar, 9, 1), 0.45);
        p.tone(VIBES, at(2.0), 4.0, degree(bar, 11, 1), 0.4);
    }
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    let bars = BARS as u32 + 1;
    let mut tracks = Vec::new();
    for (id, name, inst, pan, room, level, mono) in TRACKS {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            continue;
        };
        let mut t = Track::new(id, name, instrument);
        t.pan = pan;
        t.room = room;
        t.mono = mono;
        t.strip.level = level;
        t.set_notes(p.of(id).to_vec());
        tracks.push(t);
    }
    Song {
        bpm: BPM,
        bus: song::Bus {
            lofi: 0.0,
            echo: 0.2,
            level: 0.8,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures: envelopes, 1 on
/// an onset and decaying. `kick` the gongs and drums, `lead` the motifs
/// and the horn, `drone` the sub and the chord, `bell` the arrivals, the
/// vibes and the glass.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub lead: f32,
    pub drone: f32,
    pub bell: f32,
}

struct Events {
    kick: Vec<f64>,
    lead: Vec<f64>,
    drone: Vec<f64>,
    bell: Vec<f64>,
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| {
            let all: Vec<Note> = ids
                .iter()
                .flat_map(|&id| p.of(id).iter().cloned())
                .collect();
            let mut v = onsets(&all, BPM);
            v.sort_by(f64::total_cmp);
            v
        };
        Events {
            kick: of(&[GONG, TAPAN, TIMPANI]),
            lead: of(&[TBELL, VP]),
            drone: of(&[SUB, MODE, CHANT, CHOIR, BOWL]),
            bell: of(&[PBELL, SGONG, VIBES, SPARK, TICK]),
        }
    })
}

/// The pulse at `t` seconds into the song.
pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 3.0),
        lead: envelope(&e.lead, t, 3.0),
        drone: envelope(&e.drone, t, 1.0),
        bell: envelope(&e.bell, t, 4.0),
    }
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

    /// The field and its glass (bars 36 to 40).
    fn groove(&self) -> (f64, f64) {
        (36.0, 40.0)
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let bar = beat / 4.0;
        let fade_in = (beat / 1.5).clamp(0.0, 1.0);
        let fade_out = ((BARS - bar) / 1.5).clamp(0.0, 1.0);
        (fade_in * fade_out) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use std::sync::Arc;

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    fn classes(ids: &[u64], a: f64, b: f64) -> Vec<i32> {
        ids.iter()
            .flat_map(|&id| parts().of(id).iter())
            .filter(|n| n.at >= tick(a * 4.0) && n.at < tick(b * 4.0))
            .filter_map(|n| match n.sound {
                Sound::Pitch(m) => Some((m.round() as i32).rem_euclid(12)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_length_and_the_earth_chord() {
        assert!((engine::music::length(&Music) - BARS * BAR_SECONDS).abs() < 1e-9);
        let m: Vec<f32> = MODES.iter().map(|(_, p)| mode_pitch(*p)).collect();
        println!("the Earth's chord: {m:?}");
        // 0S2 near E1 (28), 0S3 near B1 (35), 0S5 near A2 (45).
        assert!(m.first().is_some_and(|x| (x - 28.0).abs() < 0.5));
        assert!(m.get(2).is_some_and(|x| (x - 35.0).abs() < 0.5));
        assert!(m.get(3).is_some_and(|x| (x - 45.0).abs() < 0.5));
    }

    /// None of the older demos' template sounds.
    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(
                ![
                    "saw pluck",
                    "saw lead",
                    "tight kit",
                    "storm kit",
                    "dark pads",
                    "air pads",
                    "808 bass"
                ]
                .contains(&inst),
                "{inst}"
            );
        }
    }

    /// E Phrygian before the inner core, G# Lydian from it.
    #[test]
    fn the_key_changes_at_the_inner_core() {
        let tonal = [TBELL, CHANT, CHOIR, VIBES, BOWL, GLASS, PBELL, SGONG];
        let check = |a: f64, b: f64, set: &[i32]| {
            let c = classes(&tonal, a, b);
            assert!(!c.is_empty());
            for k in c {
                assert!(set.contains(&k), "bars {a}-{b}: pitch class {k}");
            }
        };
        check(0.0, KEY_BAR, &[4, 5, 7, 9, 11, 0, 2]);
        check(KEY_BAR, BARS, &[8, 10, 0, 2, 3, 5, 7]);
    }

    /// The quake's notes follow the ray tracer: P before S, a silence
    /// for the shadow, nothing after the scene.
    #[test]
    fn the_arrivals_are_the_notes() {
        let a = played_arrivals();
        let first = |w: prem::Wave| a.iter().find(|x| x.0 == w).map(|x| x.2);
        assert!(first(prem::Wave::P) < first(prem::Wave::S));
        let p_far: Vec<f64> = a
            .iter()
            .filter(|x| x.0 == prem::Wave::P)
            .map(|x| x.1)
            .collect();
        assert!(
            !p_far.iter().any(|d| (101.0..108.0).contains(d)),
            "the shadow is quiet: {p_far:?}"
        );
        assert!(
            a.iter()
                .filter(|x| x.0 == prem::Wave::S)
                .all(|x| x.1 < 101.0),
            "no S past the core"
        );
        let end = quake_beat(QUAKE_SECONDS) / 4.0;
        assert!(end < QUAKE_BAR + QUAKE_BARS);
        assert_eq!(
            parts().of(PBELL).len(),
            a.iter().filter(|x| x.0 == prem::Wave::P).count()
        );
    }

    /// Each part, soloed where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, ..) in TRACKS {
            let first = parts()
                .of(id)
                .first()
                .map(|n| f64::from(n.at) / f64::from(T));
            let Some(onset) = first else {
                quiet.push((id, 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            // The sequencer seeks in beats.
            seq.seek((onset - 0.02).max(0.0));
            let mut buf = vec![0.0f32; (SR * 2.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = rms(&buf);
            println!("track {id} at beat {onset:.1}: rms {level:.4}");
            if level < 0.001 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The whole song below clipping, the quake the loudest moment.
    #[test]
    fn whole_song_levels() {
        let mut pump = Pump::new(&Music, Arc::new(Spectrum::default()));
        let secs = BARS * BAR_SECONDS;
        let mut buf = vec![0.0f32; (secs * f64::from(SR)) as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        let peak = buf.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let mut t = 0.0;
        while t < secs {
            println!("{t:5.1}  rms {:.4}", rms(slice(t, t + BAR_SECONDS * 2.0)));
            t += BAR_SECONDS * 2.0;
        }
        println!("peak {peak:.3}");
        assert!(peak < 0.95, "peak {peak}");
        let quake = rms(slice(
            QUAKE_BAR * BAR_SECONDS,
            (QUAKE_BAR + 1.0) * BAR_SECONDS,
        ));
        let crust = rms(slice(3.0 * BAR_SECONDS, 9.0 * BAR_SECONDS));
        assert!(quake > crust, "the rupture {quake} over the crust {crust}");
    }
}
