//! The soundtrack: an original systems-music score for LIVE, played on
//! gameta's instruments, and written anew from the feeds every run.
//!
//! - The pulse is the aircraft in the air: a steady stream of eighth
//!   notes at 92 BPM for a quiet sky up to 116 for a busy one, with a
//!   pattern of twelve eighths on marimba built up note by note (an
//!   additive process), faster the busier the sky.
//! - II, the busy hemispheres: a second marimba plays the same pattern a
//!   little faster and drifts ahead of the first, one note every four
//!   patterns (phasing); claves pulse in a Euclidean rhythm with as many
//!   strokes in twelve as the sky has thousands of aircraft (four to
//!   twelve); vibes and an upright bass breathe chords in long swells.
//! - III, the restless Earth: B Aeolian; two woodblocks play one rhythm,
//!   the second shifting a note on every two patterns; each earthquake of
//!   the replay strikes when it strikes on screen: glass for the small
//!   ones (pitched by longitude), a temple bell from magnitude 2.5,
//!   timpani and gong from 4.5. The fires set the shaker's density.
//! - IV, overhead: D Lydian again; glass arpeggios for the ISS, then the
//!   marimba pattern taken apart note by note (subtraction) into the night
//!   and a last chord.
//!
//! After the acts, in the live view, the score keeps following the world:
//! each new aircraft report rewrites the pulse and the claves (and the
//! parts that breathe with them) for the traffic now, and each newly
//! reported earthquake strikes once, as it arrives ([`follow`],
//! [`strike`], applied on the music thread in [`Score::ride`]).
//!
//! The song runs at 60 BPM (a beat is a second) and every note is placed
//! at the tick of its real time, so the acts land on the scenes whatever
//! the pulse; [`Score::tempo`] gives the pictures the pulse's own clock.

use crate::live::timeline::{self, LENGTH, QUAKE_LEN, QUAKE_START};
use engine::clock::TempoMap;
use engine::music::{Bus, Parts as NoteMap, Score, Seat, build_sheet, humanize, pick, tick};
use synth::sheet::{Note, Sheet, Sound, TICKS};
use std::sync::{Arc, Mutex};

const SONG_BPM: f32 = 60.0;
const SONG_BARS: f64 = LENGTH / 4.0;

/// What the score is written from.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    pub flights: usize,
    /// The replay's quakes: when (demo seconds), magnitude, longitude.
    pub quakes: Vec<(f64, f32, f32)>,
    pub fires: usize,
}

impl Busy {
    /// The score for the state `s` with the acts set at `epoch`.
    pub fn of(s: &crate::live::feeds::State, epoch: f64) -> Busy {
        let shift = s.origin - epoch;
        Busy {
            flights: s.flights.data.len(),
            quakes: s
                .quakes
                .data
                .iter()
                .filter_map(|q| timeline::quake_at(f64::from(q.dt) + shift).map(|t| (t, q.mag, q.lon)))
                .collect(),
            fires: s.fires.data.len(),
        }
    }

    /// How busy the sky is, 0..1 (3,000 to 12,000 aircraft).
    pub fn sky(&self) -> f64 {
        ((self.flights as f64 - 3000.0) / 9000.0).clamp(0.0, 1.0)
    }

    /// The pulse, quarter notes a minute.
    pub fn bpm(&self) -> f64 {
        92.0 + 24.0 * self.sky()
    }

    /// Clave strokes in twelve.
    pub fn claves(&self) -> u32 {
        ((self.flights as f64 / 1000.0).round() as u32).clamp(4, 12)
    }

    /// How busy the fires are, 0..1 (2,000 to 40,000).
    pub fn burning(&self) -> f64 {
        ((self.fires as f64 - 2000.0) / 38_000.0).clamp(0.0, 1.0)
    }
}

static BUSY: Mutex<Option<Busy>> = Mutex::new(None);

/// Sets what the score is written from, before it is played.
pub fn set(b: Busy) {
    if let Ok(mut g) = BUSY.lock() {
        *g = Some(b);
    }
    // The score and its pulse are written again from it.
    if let Ok(mut g) = PARTS.lock() {
        *g = None;
    }
    if let Ok(mut g) = EVENTS.lock() {
        *g = None;
    }
}

/// What the score is written from: the feeds at load, or (before any
/// load, as for `--wav`) the recorded snapshot.
pub fn busy() -> Busy {
    if let Some(b) = BUSY.lock().ok().and_then(|g| g.clone()) {
        return b;
    }
    let b = crate::live::feeds::State::recorded(0.0).map_or(
        Busy {
            flights: 0,
            quakes: Vec::new(),
            fires: 0,
        },
        |s| Busy::of(&s, s.recorded),
    );
    set(b.clone());
    b
}

// ---------------------------------------------------------------- the tracks

const MARIMBA: u64 = 1;
const PHASE: u64 = 2;
const VIBES: u64 = 3;
const BASS: u64 = 4;
const CLAVE: u64 = 5;
const GLASS: u64 = 6;
const SPARK: u64 = 7;
const REED: u64 = 8;
const CHOIR: u64 = 9;
const WOOD_A: u64 = 10;
const WOOD_B: u64 = 11;
const BELL: u64 = 12;
const TIMPANI: u64 = 13;
const GONG: u64 = 14;
const SHAKER: u64 = 15;
const BOX: u64 = 16;

/// The tracks: (id, name, row, pan, room, level).
pub const TRACKS: [Seat; 16] = [
    (MARIMBA, "marimba", "marimba", -0.35, 0.35, 0.62),
    (PHASE, "phase", "marimba", 0.35, 0.35, 0.58),
    (VIBES, "vibes", "vibes", 0.1, 0.55, 0.42),
    (BASS, "bass", "upright", 0.0, 0.2, 0.5),
    (CLAVE, "clave", "clave", 0.4, 0.3, 0.32),
    (GLASS, "glass", "glass", -0.15, 0.8, 0.34),
    (SPARK, "spark", "glass", 0.35, 0.75, 0.272),
    (REED, "reed", "oboe", -0.2, 0.6, 0.8),
    (CHOIR, "choir", "choir", 0.0, 0.8, 0.36),
    (WOOD_A, "wood a", "woodblock", -0.45, 0.3, 0.42),
    (WOOD_B, "wood b", "woodblock", 0.45, 0.3, 0.42),
    (BELL, "bell", "temple bell", 0.0, 0.8, 0.42),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.4),
    (GONG, "gong", "gong", 0.0, 0.85, 0.5),
    (SHAKER, "shaker", "chocalho", -0.35, 0.3, 0.24),
    (BOX, "music box", "music box", 0.25, 0.7, 0.35),
];

#[derive(Clone, Default)]
struct Parts {
    notes: NoteMap,
    /// The quakes' hits, seconds.
    hits: Vec<f64>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        if at < LENGTH {
            self.notes.tone_human(id, at, len, midi, loud);
        }
    }

    fn hit(&mut self, id: u64, at: f64, sound: Sound, loud: f32) {
        if at < LENGTH {
            self.notes.hit(id, at, 0.2, sound, loud);
        }
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.of(id)
    }
}

// ---------------------------------------------------------------- material

/// The pattern of twelve eighths, D Lydian (D E F# G# A B C#).
const PATTERN_I: [f32; 12] = [74.0, 78.0, 81.0, 76.0, 83.0, 81.0, 74.0, 80.0, 78.0, 83.0, 76.0, 81.0];
/// The same shape in B Aeolian (B C# D E F# G A).
const PATTERN_III: [f32; 12] = [71.0, 74.0, 78.0, 73.0, 79.0, 78.0, 71.0, 76.0, 74.0, 79.0, 73.0, 78.0];
/// The order the pattern's notes come in (the additive process) and go.
const BUILD: [usize; 12] = [0, 6, 3, 9, 1, 7, 4, 10, 2, 8, 5, 11];
/// The woodblocks' rhythm in twelve.
const WOOD: [bool; 12] = [true, true, false, true, true, true, false, true, false, true, true, false];

/// The chord cycle: (bass, chord), D Lydian.
const CHORDS_I: [(f32, [f32; 4]); 4] = [
    (38.0, [62.0, 69.0, 73.0, 76.0]),
    (38.0, [64.0, 68.0, 71.0, 76.0]),
    (37.0, [61.0, 64.0, 68.0, 73.0]),
    (35.0, [62.0, 66.0, 69.0, 73.0]),
];
/// The cycle in B Aeolian.
const CHORDS_III: [(f32, [f32; 4]); 4] = [
    (35.0, [62.0, 66.0, 71.0, 73.0]),
    (43.0, [62.0, 67.0, 71.0, 74.0]),
    (38.0, [62.0, 66.0, 69.0, 76.0]),
    (40.0, [64.0, 67.0, 71.0, 74.0]),
];
/// Pitches for the quakes' glass, west to east (D Lydian's pentatonic).
const QUAKE_GLASS: [f32; 8] = [81.0, 83.0, 85.0, 86.0, 88.0, 90.0, 93.0, 95.0];

/// Bjorklund's even spread of `k` strokes in `n`.
pub fn euclid(k: u32, n: u32) -> Vec<bool> {
    (0..n).map(|i| (i * k) % n.max(1) < k.min(n)).collect()
}

/// The marimba (and its phasing twin) from `a` to `b` seconds at eighth
/// `e`, `notes` (0..12) of the pattern sounding at each moment.
#[allow(clippy::too_many_arguments)]
fn pattern(p: &mut Parts, id: u64, a: f64, b: f64, e: f64, pat: &[f32; 12], notes: impl Fn(f64) -> f64, loud: f32) {
    let mut t = a;
    let mut k = 0usize;
    while t < b {
        let slot = k % 12;
        let order = BUILD.iter().position(|&s| s == slot).unwrap_or(0) as f64;
        if order < notes(t)
            && let Some(m) = pat.get(slot)
        {
            let accent = if slot.is_multiple_of(3) { 1.0 } else { 0.82 };
            p.tone(id, t, e * 1.5, *m, loud * accent);
        }
        t += e;
        k += 1;
    }
}

/// The chords breathing: each chord pulses on eighths, swelling in and
/// out over `bars` patterns, from `a` to `b`.
#[allow(clippy::too_many_arguments)]
fn breaths(p: &mut Parts, a: f64, b: f64, e: f64, chords: &[(f32, [f32; 4]); 4], vibes: f32, bass: f32, reed: f32) {
    let breath = e * 24.0;
    let mut t = a;
    let mut i = 0usize;
    while t < b {
        let Some((root, chord)) = pick(chords, i) else { break };
        let n = 24;
        for k in 0..n {
            let at = t + f64::from(k) * e;
            if at >= b {
                break;
            }
            let x = f64::from(k) / f64::from(n);
            let swell = (std::f64::consts::PI * x).sin().powf(1.5) as f32;
            if vibes > 0.0 {
                for (j, m) in chord.iter().enumerate() {
                    if (k + j as i32) % 2 == 0 {
                        p.tone(VIBES, at, e * 1.2, *m, vibes * (0.25 + 0.75 * swell));
                    }
                }
            }
            if bass > 0.0 && k % 3 == 0 {
                p.tone(BASS, at, e * 2.5, root, bass * (0.35 + 0.65 * swell));
            }
        }
        if reed > 0.0
            && let (Some(top), Some(mid)) = (chord.get(3), chord.get(1))
        {
            p.tone(REED, t + breath * 0.1, breath * 0.8, top - 12.0, reed);
            p.tone(REED, t + breath * 0.15, breath * 0.75, *mid, reed * 0.8);
        }
        t += breath;
        i += 1;
    }
}

// ---------------------------------------------------------------- the score

fn compose(busy: &Busy) -> Parts {
    let mut p = Parts::default();
    let e = 30.0 / busy.bpm();
    let sky = busy.sky();
    let wood = (Sound::Stroke("high"), Sound::Stroke("low"));
    let clave = Sound::Stroke("hit");
    let shake = Sound::Stroke("hit");
    let (act_ii, act_iii, act_iv, outro) = (56.0, QUAKE_START, 150.0, 196.0);

    // Title: a chord breathing on vibes, glass held over it.
    breaths(&mut p, 1.0, 14.0, e, &CHORDS_I, 0.55, 0.0, 0.0);
    p.tone(GLASS, 2.0, 11.0, 74.0, 0.5);
    p.tone(GLASS, 5.0, 8.5, 81.0, 0.4);
    p.tone(CHOIR, 7.0, 8.0, 69.0, 0.45);

    // I: the pattern builds note by note, faster the busier the sky.
    let build = 2.0 + 2.5 * sky;
    pattern(&mut p, MARIMBA, 14.0, act_ii, e, &PATTERN_I, |t| ((t - 14.0) / (12.0 * e) * build / 4.0 + 2.0).min(12.0), 0.6);
    breaths(&mut p, 14.0, 44.0, e, &CHORDS_I, 0.4, 0.5, 0.0);
    // The Moon: glass and the music box, the pulse thinned.
    for k in 0..12 {
        let t = 44.0 + k as f64 * e * 3.0;
        if let Some(m) = pick(&PATTERN_I, k * 5) {
            p.tone(BOX, t, e * 4.0, m + 12.0, 0.4);
        }
    }
    p.tone(GLASS, 44.5, 11.0, 85.0, 0.4);
    p.tone(CHOIR, 45.0, 10.5, 66.0, 0.35);

    // II: the phasing, the claves, the breaths with the bass and reeds.
    pattern(&mut p, MARIMBA, act_ii, act_iii, e, &PATTERN_I, |_| 12.0, 0.62);
    let drift = e * (1.0 - 1.0 / 48.0);
    pattern(&mut p, PHASE, act_ii, act_iii, drift, &PATTERN_I, |_| 12.0, 0.55);
    let clave_pat = euclid(busy.claves(), 12);
    let mut t = 60.0;
    let mut k = 0usize;
    while t < act_iii {
        if clave_pat.get(k % 12).copied().unwrap_or(false) {
            p.hit(CLAVE, t, clave, if k.is_multiple_of(12) { 0.9 } else { 0.65 });
        }
        t += e;
        k += 1;
    }
    breaths(&mut p, act_ii, act_iii, e, &CHORDS_I, 0.4, 0.6, 0.3);

    // III: B Aeolian; the woodblocks shifting; the quakes; the fires.
    pattern(&mut p, MARIMBA, act_iii, act_iv, e, &PATTERN_III, |_| 12.0, 0.5);
    breaths(&mut p, act_iii, act_iv, e, &CHORDS_III, 0.3, 0.6, 0.25);
    let mut t = act_iii;
    let mut k = 0usize;
    while t < act_iv - 0.01 {
        let shift = k / 24;
        if WOOD.get(k % 12).copied().unwrap_or(false) {
            p.hit(WOOD_A, t, wood.0, 0.6);
        }
        if WOOD.get((k + shift) % 12).copied().unwrap_or(false) {
            p.hit(WOOD_B, t, wood.1, 0.55);
        }
        t += e;
        k += 1;
    }
    for &(at, mag, lon) in &busy.quakes {
        let col = (((f64::from(lon) + 180.0) / 360.0 * QUAKE_GLASS.len() as f64) as usize).min(QUAKE_GLASS.len() - 1);
        let m = QUAKE_GLASS.get(col).copied().unwrap_or(81.0);
        if mag < 2.5 {
            p.tone(SPARK, at, 0.6, m, 0.15 + 0.12 * mag.max(0.0));
        } else if mag < 4.5 {
            p.tone(BELL, at, 3.0, m - 24.0, 0.35 + 0.15 * (mag - 2.5));
            p.hits.push(at);
        } else {
            p.tone(TIMPANI, at, 2.0, 35.0, 0.6 + 0.1 * (mag - 4.5).min(3.0));
            p.tone(GONG, at, 6.0, 47.0, 0.5 + 0.1 * (mag - 4.5).min(3.0));
            p.hits.push(at);
        }
    }
    // The fires: a shaker in sixteenths, as dense as they are many.
    let fires_from = QUAKE_START + QUAKE_LEN;
    let density = 0.35 + 0.6 * busy.burning();
    let mut t = fires_from;
    let mut k = 0u32;
    while t < act_iv {
        let r = humanize(k, 77) * 10.0 - 9.0;
        if k.is_multiple_of(2) || f64::from(r) < density {
            p.hit(SHAKER, t, shake, if k.is_multiple_of(4) { 0.7 } else { 0.4 });
        }
        t += e * 0.5;
        k += 1;
    }

    // IV: the ISS's glass arpeggios over the pattern; then the night
    // takes it apart; the last chord.
    pattern(&mut p, MARIMBA, act_iv, outro, e, &PATTERN_I, |t| if t < 174.0 { 12.0 } else { (12.0 - (t - 174.0) / (22.0 / 9.0)).max(3.0) }, 0.5);
    pattern(&mut p, PHASE, act_iv, 174.0, e, &PATTERN_I, |t| (12.0 - (t - act_iv) / 2.0).max(0.0), 0.4);
    breaths(&mut p, act_iv, outro, e, &CHORDS_I, 0.35, 0.5, 0.3);
    let mut t = act_iv;
    let mut k = 0usize;
    while t < 174.0 {
        let arp = [74.0, 78.0, 81.0, 85.0, 88.0, 92.0];
        if let Some(m) = pick(&arp, k) {
            p.tone(SPARK, t, e * 2.0, m, 0.32);
        }
        t += e;
        k += 1;
    }
    for (i, &(at, m)) in [(150.0, 86.0), (158.0, 88.0), (166.0, 90.0)].iter().enumerate() {
        p.tone(GLASS, at, 7.5, m, 0.35 + 0.05 * i as f32);
    }
    for k in 0..16 {
        let t = 175.0 + k as f64 * 1.3;
        if let Some(m) = pick(&PATTERN_I, k * 7) {
            p.tone(BOX, t, 1.5, m + 12.0, 0.35);
        }
    }
    p.tone(CHOIR, 176.0, 19.0, 62.0, 0.35);
    p.tone(CHOIR, 180.0, 15.0, 69.0, 0.3);
    // The outro: a pulse on the last chord, and the bell.
    if let Some(&home) = CHORDS_I.first() {
        breaths(&mut p, outro, LENGTH - 3.0, e, &[home; 4], 0.35, 0.45, 0.0);
    }
    for (m, l) in [(62.0, 0.4), (69.0, 0.35), (73.0, 0.3), (76.0, 0.3)] {
        p.tone(GLASS, outro + 2.0, 13.0, m + 12.0, l);
    }
    p.tone(CHOIR, outro, 14.0, 66.0, 0.35);
    p.tone(BELL, LENGTH - 6.0, 5.5, 50.0, 0.5);
    p.hits.push(LENGTH - 6.0);
    p.notes.sort();
    p.hits.sort_by(f64::total_cmp);
    p
}

static PARTS: Mutex<Option<Arc<Parts>>> = Mutex::new(None);
static EVENTS: Mutex<Option<Arc<Events>>> = Mutex::new(None);

/// The score as written for this load, written the first time it's asked.
fn parts() -> Arc<Parts> {
    if let Some(p) = PARTS.lock().ok().and_then(|g| g.clone()) {
        return p;
    }
    let p = Arc::new(compose(&busy()));
    if let Ok(mut g) = PARTS.lock() {
        *g = Some(p.clone());
    }
    p
}

fn sheet_of(p: &Parts) -> Sheet {
    build_sheet(
        SONG_BPM,
        Bus {
            tape: 0.0,
            echo: 0.18,
            level: 0.8,
        },
        &TRACKS,
        |id| p.of(id).to_vec())
}

// ---------------------------------------------------------------- pulse

engine::follow! {
    /// What the music is doing at a moment, for the pictures: envelopes, each
    /// 1 on an onset and decaying: `tick` the marimba, `chord` the vibes,
    /// `hit` the quakes and bells, `bell` the glass and music box.
    pub struct Pulse {
        tick: 9.0 = of(&[MARIMBA]),
        chord: 3.0 = of(&[VIBES]),
        hit: 3.0 = p.hits.clone(),
        bell: 2.5 = of(&[GLASS, SPARK, BOX]),
    }
    given {
        let p = parts();
        let of = |ids: &[u64]| p.notes.onsets_of(ids, SONG_BPM);
    }
}

/// The same as [`parts`], of when its notes start.
fn events() -> Arc<Events> {
    if let Some(e) = EVENTS.lock().ok().and_then(|g| g.clone()) {
        return e;
    }
    let e = Arc::new(Events::listen());
    if let Ok(mut g) = EVENTS.lock() {
        *g = Some(e.clone());
    }
    e
}

// ---------------------------------------------------------------- following the world live

/// Tracks the live view rewrites for the traffic now.
const FOLLOWING: [u64; 6] = [MARIMBA, PHASE, CLAVE, VIBES, BASS, REED];

#[derive(Default)]
struct Live {
    /// Tracks written again for the world now, with their notes.
    written: Vec<(u64, Vec<Note>)>,
    /// Quakes to strike: magnitude, longitude.
    waiting: Vec<(f32, f32)>,
    /// Quakes that strike, on whose track.
    strikes: Vec<(u64, Note)>,
    /// Whether the score has changed since it was last asked for.
    changed: bool,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn live(f: impl FnOnce(&mut Live)) {
    if let Ok(mut g) = LIVE.lock() {
        f(g.get_or_insert_with(Live::default));
    }
}

/// The score follows `flights` in the air and `fires` burning now: the
/// pulse and the parts that move with it are written again.
pub fn follow(flights: usize, fires: usize) {
    let b = Busy {
        flights,
        quakes: Vec::new(),
        fires,
    };
    let p = compose(&b);
    let written = FOLLOWING.iter().map(|&id| (id, p.of(id).to_vec())).collect();
    eprintln!("live: the score follows {flights} aircraft: pulse {:.1} BPM", b.bpm());
    live(|l| (l.written, l.changed) = (written, true));
}

/// A newly reported quake strikes once, now.
pub fn strike(mag: f32, lon: f32) {
    live(|l| l.waiting.push((mag, lon)));
}

/// The track, sound and loudness a quake of `mag` at `lon` strikes with.
fn quake_voice(mag: f32, lon: f32) -> (u64, f32, f32) {
    let col = (((f64::from(lon) + 180.0) / 360.0 * QUAKE_GLASS.len() as f64) as usize).min(QUAKE_GLASS.len() - 1);
    let m = QUAKE_GLASS.get(col).copied().unwrap_or(81.0);
    if mag < 2.5 {
        (SPARK, m, 0.2 + 0.12 * mag.max(0.0))
    } else if mag < 4.5 {
        (BELL, m - 24.0, 0.35 + 0.15 * (mag - 2.5))
    } else {
        (GONG, 47.0, 0.5 + 0.1 * (mag - 4.5).min(3.0))
    }
}

/// The sheet with the world in it, where that changed since it was last asked for at
/// `beat`. A quake strikes a quarter of a second on, and is off the sheet four beats later.
fn news(beat: f64) -> Option<Sheet> {
    let mut g = LIVE.try_lock().ok()?;
    let l = g.as_mut()?;
    let struck = l.strikes.len();
    l.strikes.retain(|(_, n)| (f64::from(n.at) / f64::from(TICKS) - beat).abs() < 4.0);
    let quakes = std::mem::take(&mut l.waiting);
    let gone = l.strikes.len() < struck;
    if !(std::mem::take(&mut l.changed) || gone || !quakes.is_empty()) {
        return None;
    }
    l.strikes.extend(quakes.into_iter().map(|(mag, lon)| {
        let (id, m, loud) = quake_voice(mag, lon);
        let note = Note {
            at: tick(beat + 0.25),
            len: tick(3.0),
            sound: Sound::Pitch(m),
            loud: loud.clamp(0.0, 1.0),
        };
        (id, note)
    }));
    let mut sheet = sheet_of(&parts());
    for p in &mut sheet.players {
        if let Some((_, notes)) = l.written.iter().find(|w| w.0 == p.id) {
            p.notes.clone_from(notes);
        }
        p.notes.extend(l.strikes.iter().filter(|s| s.0 == p.id).map(|s| s.1));
    }
    Some(sheet)
}

// ---------------------------------------------------------------- the score

pub struct Music;

impl Score for Music {
    fn sheet(&self) -> Sheet {
        sheet_of(&parts())
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    /// The phasing of Act II.
    fn groove(&self) -> (f64, f64) {
        (60.0 / 4.0, 100.0 / 4.0)
    }

    fn news(&self, beat: f64) -> Option<Sheet> {
        news(beat)
    }

    fn gain(&self, beat: f64) -> f32 {
        // At 60 BPM a beat is a second.
        ((LENGTH - beat) / 1.5).clamp(0.0, 1.0) as f32
    }

    /// The pulse's own clock, in bars of twelve eighths (six beats).
    fn tempo(&self) -> TempoMap {
        TempoMap {
            tempos: vec![engine::clock::Tempo {
                bar: 0.0,
                bpm: busy().bpm(),
                beats: 6.0,
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{SR, T, TEMPLATE_INSTRUMENTS, peak, render_sheet, rms, silent_parts};

    fn quiet() -> Busy {
        Busy {
            flights: 2500,
            quakes: vec![(110.0, 2.0, -150.0), (115.0, 3.1, 10.0), (120.0, 5.2, 140.0)],
            fires: 1000,
        }
    }

    fn busy_sky() -> Busy {
        Busy {
            flights: 13_000,
            quakes: (0..200).map(|i| (105.0 + f64::from(i) * 0.12, 1.0 + (i % 5) as f32, -180.0 + i as f32 * 1.8)).collect(),
            fires: 40_000,
        }
    }

    /// None of the other demos' template sounds.
    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(!TEMPLATE_INSTRUMENTS.contains(&inst), "{inst}");
        }
    }

    /// The sky sets the pulse, outside the template's 120-124 BPM, and
    /// the claves' density; a busier sky makes a different score.
    #[test]
    fn the_sky_sets_the_pulse() {
        let (q, b) = (quiet(), busy_sky());
        assert!((q.bpm() - 92.0).abs() < 1e-9 && (b.bpm() - 116.0).abs() < 1e-9);
        for x in [q.bpm(), b.bpm()] {
            assert!(!(119.0..=125.0).contains(&x));
        }
        assert_eq!((q.claves(), b.claves()), (4, 12));
        assert_eq!(euclid(4, 12).iter().filter(|x| **x).count(), 4);
        let (pq, pb) = (compose(&q), compose(&b));
        let n = |p: &Parts, id| p.of(id).len();
        assert!(n(&pb, MARIMBA) > n(&pq, MARIMBA), "a faster pulse plays more notes");
        assert!(n(&pb, CLAVE) > 2 * n(&pq, CLAVE));
        assert!(n(&pb, SHAKER) > n(&pq, SHAKER));
    }

    /// Every quake of the replay strikes, at its moment, by magnitude.
    #[test]
    fn quakes_strike() {
        let p = compose(&quiet());
        let at = |id: u64| p.of(id).iter().map(|n| f64::from(n.at) / f64::from(T)).collect::<Vec<_>>();
        assert!(at(SPARK).iter().any(|t| (t - 110.0).abs() < 0.01));
        assert!(at(BELL).iter().any(|t| (t - 115.0).abs() < 0.01));
        assert!(at(TIMPANI).iter().any(|t| (t - 120.0).abs() < 0.01) && at(GONG).iter().any(|t| (t - 120.0).abs() < 0.01));
        assert!(p.hits.iter().any(|t| (t - 120.0).abs() < 0.01));
    }

    /// The second marimba drifts ahead of the first through Act II.
    #[test]
    fn the_marimbas_phase() {
        let p = compose(&quiet());
        let starts = |id: u64| -> Vec<f64> {
            p.of(id)
                .iter()
                .map(|n| f64::from(n.at) / f64::from(T))
                .filter(|t| (56.0..104.0).contains(t))
                .collect()
        };
        let (a, b) = (starts(MARIMBA), starts(PHASE));
        assert!(b.len() > a.len(), "the faster one plays more: {} {}", a.len(), b.len());
        // They start together and end a few notes apart.
        assert!((a[0] - b[0]).abs() < 0.01);
        let drift = (b[b.len() - 1] - a[a.len() - 1]).abs();
        assert!(drift < 0.5, "{drift}");
    }

    /// The modes: D Lydian, then B Aeolian in Act III.
    #[test]
    fn the_modes_hold() {
        let p = compose(&busy_sky());
        let tonal = [MARIMBA, PHASE, VIBES, BASS, GLASS, REED, CHOIR];
        for k in p.notes.classes(&tonal, tick(0.0), tick(104.0)) {
            assert!([2, 4, 6, 8, 9, 11, 1].contains(&k), "act I-II pitch class {k}");
        }
        for k in p.notes.classes(&[MARIMBA, VIBES, BASS], tick(104.5), tick(149.0)) {
            assert!([11, 1, 2, 4, 6, 7, 9].contains(&k), "act III pitch class {k}");
        }
    }

    /// Each part, soloed where the score has it play, is heard; the song
    /// stays under clipping.
    #[test]
    fn every_part_sounds() {
        let p = compose(&busy_sky());
        let s = sheet_of(&p);
        assert_eq!(s.players.len(), TRACKS.len(), "every instrument exists");
        let quiet = silent_parts(
            &s,
            TRACKS.iter().map(|&(id, ..)| {
                (id, p.of(id).first().map(|n| f64::from(n.at) / f64::from(T) - 0.02))
            }),
            2.0,
            0.002,
            rms,
        );
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
        let buf = render_sheet(&s, 110.0, 8.0);
        let peak = peak(&buf);
        assert!(peak < 0.98, "peak {peak}");
    }

    /// Live, a new report rewrites the pulse, and a new quake strikes once, then its
    /// track is itself again.
    #[test]
    fn the_score_follows_live() {
        set(quiet());
        let count = |s: &Sheet, id: u64| s.players.iter().find(|p| p.id == id).map_or(0, |p| p.notes.len());
        let still = Music.sheet();
        assert!(Music.news(80.0).is_none(), "nothing has happened");
        follow(13_000, 40_000);
        strike(3.0, 0.0);
        let now = Music.news(80.0).expect("the world changed");
        assert!(count(&now, CLAVE) > 2 * count(&still, CLAVE), "a busier sky, more claves");
        assert_eq!(count(&now, BELL), count(&still, BELL) + 1, "the quake strikes now");
        assert!(now.song(SR as u32).is_ok());
        assert!(Music.news(81.0).is_none(), "and only once");
        let after = Music.news(85.0).expect("the quake is over");
        assert_eq!(count(&after, BELL), count(&still, BELL));
    }
}
