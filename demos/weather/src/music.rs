//! The soundtrack: weather as music, played on gameta's instruments.
//!
//! - Wind is tempo and density. Each bar's tempo comes from the wind it
//!   shows: through the hurricane it is Ian's best-track wind, bar by bar
//!   (66 dotted-quarter beats a minute at 30 kt, 127 at 140 kt), and the
//!   kanun's ripples and the rain thicken with it.
//! - Pressure is harmony. The mode brightens and darkens with the sea-level
//!   pressure a scene shows: Lydian under high pressure, through Ionian,
//!   Mixolydian, Dorian and Aeolian, to Phrygian in a deep low; the bass
//!   sinks as Ian's central pressure falls.
//! - Rain is granular percussion: grains on chocalho and axatse at random
//!   moments, never on a grid, as dense as the rain, and raindrops pitched
//!   on struck glass.
//! - Thunder lands on the drops: timpani, tapan and gong on downbeats, and
//!   over Manhattan each strike's flash comes first, as early as its
//!   distance says (343 m a second).
//! - True silence in the eye, and a key change as the storm comes ashore
//!   (D to F, at 19:05 UTC).
//!
//! A song has one tempo, so it runs at 60 BPM (a beat is a second) and
//! each note sits at the tick of its real time; [`Music::tempo`] gives the
//! pictures the same bars. Meters are 6/8, 7/8, 5/4, 3/4 and 4/4, counted
//! in their own pulses.

use crate::story::{self, ASHORE, CITY, END, EYE, FLASHES, IAN, JET, LANDFALL, OUTRO, RAIN, SILENCE, TRADES, WHOLE};
use engine::clock::{Tempo, TempoMap};
use engine::music::{Score, T, envelope, humanize, onsets};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;

const SONG_BPM: f32 = 60.0;
const SONG_BARS: f64 = END / 4.0;

// ---------------------------------------------------------------- the bars

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Title,
    Jet,
    Trades,
    Rain,
    Ian,
    Eye,
    Landfall,
    City,
    Flashes,
    Whole,
    Outro,
}

/// A stretch of bars ending at `end` seconds, of `beats` pulses, its
/// tempo (pulses a minute) at `u` 0..1 through it.
struct Span {
    part: Part,
    end: f64,
    beats: f64,
    bars: u32,
    bpm: fn(f64) -> f64,
}

/// Through the hurricane, the wind: 50 + 0.55 kt dotted quarters a minute,
/// counted in eighths.
fn ian_bpm(u: f64) -> f64 {
    let t = IAN + u * (EYE - IAN);
    let (kt, _) = story::ian_at(story::ian_hours(t));
    (50.0 + 0.55 * kt) * 3.0
}

fn landfall_bpm(u: f64) -> f64 {
    let t = LANDFALL + u * (CITY - LANDFALL);
    let (kt, _) = story::ian_at(story::ian_hours(t));
    40.0 + 0.7 * kt
}

const SPANS: [Span; 11] = [
    Span { part: Part::Title, end: JET, beats: 6.0, bars: 5, bpm: |_| 150.0 },
    Span { part: Part::Jet, end: TRADES, beats: 7.0, bars: 13, bpm: |u| 240.0 + 20.0 * u },
    Span { part: Part::Trades, end: RAIN, beats: 6.0, bars: 10, bpm: |_| 216.0 },
    Span { part: Part::Rain, end: IAN, beats: 5.0, bars: 5, bpm: |_| 96.0 },
    Span { part: Part::Ian, end: EYE, beats: 6.0, bars: 22, bpm: ian_bpm },
    Span { part: Part::Eye, end: LANDFALL, beats: 4.0, bars: 5, bpm: |_| 60.0 },
    Span { part: Part::Landfall, end: CITY, beats: 3.0, bars: 12, bpm: landfall_bpm },
    Span { part: Part::City, end: FLASHES, beats: 6.0, bars: 20, bpm: |u| 216.0 - 12.0 * u },
    Span { part: Part::Flashes, end: WHOLE, beats: 7.0, bars: 10, bpm: |_| 240.0 },
    Span { part: Part::Whole, end: OUTRO, beats: 6.0, bars: 9, bpm: |_| 180.0 },
    Span { part: Part::Outro, end: END, beats: 6.0, bars: 7, bpm: |_| 150.0 },
];

/// One bar: its start (s), tempo (pulses a minute), pulses, part, place
/// in the part (`n` of `of`) and in the song (`i`).
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub start: f64,
    pub bpm: f64,
    pub beats: f64,
    pub part: Part,
    pub n: u32,
    pub of: u32,
    pub i: u32,
}

impl Bar {
    fn beat(&self) -> f64 {
        60.0 / self.bpm
    }
    fn at(&self, beat: f64) -> f64 {
        self.start + beat * self.beat()
    }
    fn len(&self) -> f64 {
        self.beats * self.beat()
    }
}

fn lay_out() -> Vec<Bar> {
    let mut out = Vec::new();
    let mut start = 0.0;
    for s in &SPANS {
        let dur = s.end - start;
        let n = s.bars as usize;
        // Each bar's tempo is the span's at the bar's own start: found by
        // laying the bars out, and again on the times that gives.
        let mut u: Vec<f64> = (0..n).map(|k| k as f64 / n as f64).collect();
        let mut bpm: Vec<f64> = Vec::new();
        for _ in 0..8 {
            let raw: Vec<f64> = u.iter().map(|&x| (s.bpm)(x)).collect();
            let natural: f64 = raw.iter().map(|b| s.beats * 60.0 / b).sum();
            let scale = natural / dur;
            bpm = raw.iter().map(|b| b * scale).collect();
            let mut at = 0.0;
            for (x, b) in u.iter_mut().zip(&bpm) {
                *x = at / dur;
                at += s.beats * 60.0 / b;
            }
        }
        for (n, bpm) in (0u32..).zip(bpm) {
            let bar = Bar {
                start,
                bpm,
                beats: s.beats,
                part: s.part,
                n,
                of: s.bars,
                i: out.len() as u32,
            };
            start += bar.len();
            out.push(bar);
        }
        start = s.end;
    }
    out
}

pub fn layout() -> &'static [Bar] {
    static BARS: std::sync::OnceLock<Vec<Bar>> = std::sync::OnceLock::new();
    BARS.get_or_init(lay_out)
}

/// The starts of the city storm's bars (the strikes' thunder lands on them).
pub fn city_bars() -> Vec<f64> {
    layout().iter().filter(|b| b.part == Part::City).map(|b| b.start).collect()
}

fn tick(s: f64) -> u32 {
    (s.max(0.0) * f64::from(T)).round() as u32
}

// ---------------------------------------------------------------- harmony

/// The modes from bright to dark.
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const IONIAN: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MIXOLYDIAN: [i32; 7] = [0, 2, 4, 5, 7, 9, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const AEOLIAN: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

/// The mode for a sea-level pressure (hPa): high pressure bright, a deep
/// low dark.
pub fn mode_for(hpa: f64) -> &'static [i32; 7] {
    match hpa {
        p if p >= 1018.0 => &LYDIAN,
        p if p >= 1011.0 => &IONIAN,
        p if p >= 1004.0 => &MIXOLYDIAN,
        p if p >= 990.0 => &DORIAN,
        p if p >= 965.0 => &AEOLIAN,
        _ => &PHRYGIAN,
    }
}

const D: i32 = 62;
const F: i32 = 65;

/// The pressure (hPa) the harmony follows at `t`: what each scene shows
/// (a ridge under the jet, the trade-wind belt, the rain belt, Ian's
/// centre, a storm over New York, then fair weather).
pub fn pressure(t: f64) -> f64 {
    match t {
        t if t < JET => 1020.0,
        t if t < TRADES => 1019.0,
        t if t < RAIN => 1013.0,
        t if t < IAN => 1007.0,
        t if t < CITY => story::ian_at(story::ian_hours(t)).1,
        t if t < FLASHES => 1002.0,
        t if t < WHOLE => 1009.0,
        _ => 1020.0,
    }
}

/// The key's root (MIDI) at `t`: D, and F from the moment Ian comes
/// ashore until the storm passes on.
pub fn root(t: f64) -> i32 {
    if (ASHORE..FLASHES).contains(&t) { F } else { D }
}

/// Degree `deg` (any integer) of the mode at `t`, from octave `base` of
/// the root.
fn degree(t: f64, deg: i32, octave: i32) -> f32 {
    let m = mode_for(pressure(t));
    let (o, d) = (deg.div_euclid(7), deg.rem_euclid(7) as usize);
    (root(t) + 12 * (octave + o) + m.get(d).copied().unwrap_or(0)) as f32
}

// ---------------------------------------------------------------- tracks

const PAD: u64 = 1;
const CHANT: u64 = 2;
const BASS: u64 = 3;
const WALK: u64 = 4;
const KANUN: u64 = 5;
const NEY: u64 = 6;
const FIDDLE: u64 = 7;
const MARIMBA: u64 = 8;
const VIBES: u64 = 9;
const BELL: u64 = 10;
const GLASS: u64 = 11;
const GRAIN: u64 = 12;
const SHAKE: u64 = 13;
const TIMP: u64 = 14;
const GONG: u64 = 15;
const BOOM: u64 = 16;
const SURDO: u64 = 17;
const CAIXA: u64 = 18;
const CRACK: u64 = 19;
const HORN: u64 = 20;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 20] = [
    (PAD, "pad", "strings", 0.0, 0.75, 0.42, false),
    (CHANT, "chant", "chant", 0.0, 0.85, 0.5, false),
    (BASS, "bass", "subbass", 0.0, 0.1, 0.55, true),
    (WALK, "walk", "upright", -0.1, 0.3, 0.6, true),
    (KANUN, "kanun", "kanun", 0.3, 0.5, 0.42, false),
    (NEY, "ney", "ney", -0.25, 0.8, 0.5, true),
    (FIDDLE, "fiddle", "fiddle", 0.25, 0.6, 0.42, true),
    (MARIMBA, "marimba", "struck marimba", -0.3, 0.45, 0.55, false),
    (VIBES, "vibes", "vibes", 0.35, 0.6, 0.4, false),
    (BELL, "bell", "temple bell", -0.2, 0.85, 0.42, false),
    (GLASS, "glass", "struck glass", 0.2, 0.85, 0.32, false),
    (GRAIN, "grain", "chocalho", 0.15, 0.35, 0.5, false),
    (SHAKE, "shake", "axatse", -0.35, 0.35, 0.55, false),
    (TIMP, "timpani", "timpani", 0.0, 0.7, 0.5, false),
    (GONG, "gong", "struck gong", 0.0, 0.9, 0.55, false),
    (BOOM, "boom", "tapan", 0.0, 0.5, 0.6, false),
    (SURDO, "surdo", "surdo", 0.0, 0.25, 0.55, false),
    (CAIXA, "caixa", "caixa", 0.2, 0.3, 0.35, false),
    (CRACK, "crack", "tamborim", -0.15, 0.6, 0.45, false),
    (HORN, "horn", "horn", -0.1, 0.7, 0.42, true),
];

fn stroke(inst: &str, word: &str) -> Option<Sound> {
    let k = instruments::Instrument::named(inst)?.drum(word)?;
    Some(Sound::Drum(k))
}

struct Strokes {
    grain: Option<Sound>,
    shake: Option<Sound>,
    down: Option<Sound>,
    gong: Option<Sound>,
    boom: Option<Sound>,
    switch: Option<Sound>,
    surdo: Option<Sound>,
    surdo_mute: Option<Sound>,
    caixa: Option<Sound>,
    ghost: Option<Sound>,
    crack: Option<Sound>,
}

impl Strokes {
    fn new() -> Strokes {
        Strokes {
            grain: stroke("chocalho", "hit"),
            shake: stroke("axatse", "shake"),
            down: stroke("axatse", "down"),
            gong: stroke("struck gong", "hit"),
            boom: stroke("tapan", "boom"),
            switch: stroke("tapan", "switch"),
            surdo: stroke("surdo", "open"),
            surdo_mute: stroke("surdo", "muted"),
            caixa: stroke("caixa", "hit"),
            ghost: stroke("caixa", "ghost"),
            crack: stroke("tamborim", "hit"),
        }
    }
}

#[derive(Clone, Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
    /// Thunder and the big drops, seconds.
    thunder: Vec<f64>,
    /// Rain grains, seconds.
    rain: Vec<f64>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        if (SILENCE.0..SILENCE.1).contains(&at) {
            return;
        }
        self.notes.entry(id).or_default().push(Note {
            at: tick(at),
            len: tick(len).max(1),
            sound: Sound::Pitch(midi),
            loud: loud.clamp(0.0, 1.0),
        });
    }

    fn hit(&mut self, id: u64, at: f64, sound: Option<Sound>, loud: f32) {
        if (SILENCE.0..SILENCE.1).contains(&at) {
            return;
        }
        if let Some(sound) = sound {
            let wobble = humanize(tick(at), id as u32);
            self.notes.entry(id).or_default().push(Note {
                at: tick(at),
                len: tick(0.25),
                sound,
                loud: (loud * wobble).clamp(0.0, 1.0),
            });
        }
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }
}

/// A small deterministic random number 0..1 for (a, b).
fn rnd(a: u32, b: u32) -> f64 {
    f64::from(engine::hud::hash(a, b) & 0xffff) / 65535.0
}

/// Rain as grains: from `a` to `b` seconds, `per_s` grains a second at
/// random moments (no grid), loudness `loud`, and every so often a
/// raindrop pitched on the glass.
fn rain_grains(p: &mut Parts, k: &Strokes, a: f64, b: f64, per_s: impl Fn(f64) -> f64, loud: f32, drops: f64) {
    let mut t = a;
    let mut i = (a * 1000.0) as u32;
    while t < b {
        let rate = per_s(t).max(0.5);
        // Exponential gaps: a Poisson rain.
        let gap = -(1.0 - rnd(i, 11)).max(1e-6).ln() / rate;
        t += gap;
        if t >= b {
            break;
        }
        let v = loud * (0.35 + 0.65 * rnd(i, 12) as f32);
        if rnd(i, 13) < 0.7 {
            p.hit(GRAIN, t, k.grain, v);
        } else {
            p.hit(SHAKE, t, if rnd(i, 14) < 0.8 { k.shake } else { k.down }, v * 0.8);
        }
        if rnd(i, 15) < drops {
            let deg = [0, 2, 4, 7, 9, 11, 14].get((rnd(i, 16) * 6.99) as usize).copied().unwrap_or(0);
            p.tone(GLASS, t, 0.6, degree(t, deg, 1), 0.25 + 0.3 * rnd(i, 17) as f32);
        }
        p.rain.push(t);
        i = i.wrapping_add(1);
    }
}

/// A thunder roll and drop at `t`: tapan and gong on it, timpani rolling
/// in from `roll` seconds before.
fn thunder(p: &mut Parts, k: &Strokes, t: f64, roll: f64, loud: f32) {
    p.thunder.push(t);
    p.hit(BOOM, t, k.boom, loud);
    p.hit(GONG, t, k.gong, loud * 0.85);
    p.hit(SURDO, t, k.surdo, loud);
    let low = degree(t, 0, -3);
    let n = (roll / 0.055) as u32;
    for j in 0..n {
        let at = t - roll + f64::from(j) * 0.055;
        let swell = (f64::from(j) / f64::from(n.max(1))) as f32;
        p.tone(TIMP, at, 0.12, low, (0.15 + 0.6 * swell) * loud);
    }
    // And the rumble after, dying away.
    for j in 0..18 {
        let at = t + 0.08 + f64::from(j) * 0.09 * (1.0 + f64::from(j) * 0.05);
        p.tone(TIMP, at, 0.15, low + if j % 3 == 0 { 7.0 } else { 0.0 }, loud * 0.6 * (-f64::from(j) * 0.14).exp() as f32);
    }
}

/// The pad's chord on degree `deg` for a bar: root, third, fifth, and the
/// mode's colour (its seventh) on top.
fn chord(p: &mut Parts, id: u64, b: &Bar, deg: i32, octave: i32, loud: f32) {
    let t = b.start + 0.01;
    for (k, d) in [0, 2, 4, 6].iter().enumerate() {
        let v = if k == 3 { loud * 0.6 } else { loud };
        p.tone(id, t, b.len() * 1.02, degree(t, deg + d, octave), v);
    }
}

/// Motif W, the wind: a rising sixth that falls back by steps (degrees
/// of the mode), (pulse, pulses long, degree).
const WIND_MOTIF: [(f64, f64, i32); 6] = [(0.0, 2.0, 0), (2.0, 1.0, 1), (3.0, 3.0, 5), (6.0, 1.0, 4), (7.0, 2.0, 2), (9.0, 3.0, 1)];

fn motif(p: &mut Parts, id: u64, bars: &[&Bar], octave: i32, loud: f32, shift: i32) {
    let Some(first) = bars.first() else { return };
    let beat = first.beat();
    for (at, len, deg) in WIND_MOTIF {
        // The motif runs over the bars in order, whatever their meter.
        let mut acc = 0.0;
        for b in bars {
            if at < acc + b.beats {
                let t = b.at(at - acc);
                p.tone(id, t, len * beat * 0.95, degree(t, deg + shift, octave), loud);
                break;
            }
            acc += b.beats;
        }
    }
}

/// Kanun ripples: `per` notes a pulse up and down the mode, thickening
/// with the wind.
fn ripples(p: &mut Parts, b: &Bar, per: u32, loud: f32, seed: u32) {
    let n = (b.beats as u32) * per;
    let step = b.beat() / f64::from(per);
    for j in 0..n {
        let t = b.start + f64::from(j) * step;
        let shape = [0, 2, 4, 2, 5, 4, 7, 4, 2, 4, 1, 0];
        let deg = shape.get((j as usize + seed as usize) % shape.len()).copied().unwrap_or(0);
        let accent = if j % per == 0 { 1.0 } else { 0.7 };
        p.tone(KANUN, t, step * 1.6, degree(t, deg, 0), loud * accent * (0.85 + 0.15 * rnd(j, seed) as f32));
    }
}

fn parts() -> &'static Parts {
    static P: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    P.get_or_init(build)
}

fn build() -> Parts {
    let k = Strokes::new();
    let mut p = Parts::default();
    let bars = layout();
    let of = |part: Part| -> Vec<&Bar> { bars.iter().filter(|b| b.part == part).collect() };

    // Title: a fair-weather morning in D Lydian. Bell, a pad swelling in,
    // the first drops on glass, the wind's motif on the ney.
    for b in of(Part::Title) {
        chord(&mut p, PAD, b, if b.n % 2 == 0 { 0 } else { 1 }, -1, 0.25 + 0.06 * b.n as f32);
        if b.n % 2 == 0 {
            p.tone(BELL, b.start, 3.0, degree(b.start, 4, 0), 0.6);
        }
        p.tone(BASS, b.start, b.len(), degree(b.start, 0, -2), 0.35);
    }
    let t_bars = of(Part::Title);
    if let Some(last) = t_bars.get(3..5) {
        motif(&mut p, NEY, last, 0, 0.5, 0);
    }
    rain_grains(&mut p, &k, 3.0, JET, |t| 1.0 + t * 0.4, 0.25, 0.35);

    // The jet stream: 7/8 (2+2+3), fast. The upright walks, the kanun
    // ripples in threes like the stream, the ney sings the motif high.
    let jet = of(Part::Jet);
    for b in &jet {
        let prog = [0, 4, 1, 0, 5, 4, 3, 4];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.3);
        for (j, (beat, d)) in [(0.0, 0), (2.0, 4), (4.0, 2), (5.5, 1)].iter().enumerate() {
            let t = b.at(*beat);
            p.tone(WALK, t, b.beat() * 1.8, degree(t, deg + d, -2), if j == 0 { 0.8 } else { 0.6 });
        }
        ripples(&mut p, b, 2 + u32::from(b.n > 6), 0.32 + 0.02 * b.n as f32, b.i);
        for beat in [0.0, 2.0, 4.0] {
            p.hit(SHAKE, b.at(beat), k.shake, 0.35);
        }
        if b.n == 0 {
            p.hit(GONG, b.start, k.gong, 0.4);
        }
    }
    for pair in jet.chunks(2).skip(1).step_by(2) {
        motif(&mut p, NEY, pair, 1, 0.55, 0);
    }

    // The trades: steady easterlies in 6/8, Ionian. The marimba's three
    // against two, vibes on the off-beats, the bass on the dotted beats.
    for b in of(Part::Trades) {
        let prog = [0, 3, 4, 0, 5, 3, 1, 4, 0, 0];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.26);
        for j in 0..6u32 {
            let t = b.at(f64::from(j));
            let shape = [0, 4, 2, 7, 4, 2];
            p.tone(MARIMBA, t, 0.3, degree(t, deg + shape.get(j as usize).copied().unwrap_or(0), 0), if j % 3 == 0 { 0.6 } else { 0.42 });
        }
        for j in 0..2u32 {
            let t = b.at(f64::from(j) * 3.0);
            p.tone(WALK, t, b.beat() * 2.5, degree(t, deg, -2), 0.65);
            p.tone(VIBES, b.at(f64::from(j) * 3.0 + 1.5), 0.6, degree(t, deg + 4, 1), 0.35);
        }
        if b.n % 4 == 3 {
            p.tone(BELL, b.start, 2.5, degree(b.start, 2, 1), 0.3);
        }
    }
    rain_grains(&mut p, &k, TRADES, RAIN, |_| 3.0, 0.22, 0.1);

    // The rain belt: 5/4, Mixolydian, the choir of pressure over a
    // downpour of grains; soft thunder.
    for b in of(Part::Rain) {
        let prog = [0, 6, 3, 4, 0];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.34);
        chord(&mut p, CHANT, b, deg, -1, 0.22);
        p.tone(BASS, b.start, b.len(), degree(b.start, deg, -2), 0.5);
        for beat in [0.0, 3.0] {
            p.tone(MARIMBA, b.at(beat), 0.5, degree(b.at(beat), deg + 4, 0), 0.4);
        }
        if b.n % 2 == 1 {
            thunder(&mut p, &k, b.start, 0.8, 0.35);
        }
    }
    rain_grains(&mut p, &k, RAIN, IAN, |t| 10.0 + (t - RAIN) * 1.2, 0.3, 0.3);

    // Ian: 6/8 at the storm's own wind, the mode darkening with its
    // pressure, the sub sinking with it, ripples and rain thickening, the
    // fiddle's motif, surdo and caixa driving, thunder every fourth bar.
    let ian = of(Part::Ian);
    for b in &ian {
        let (kt, hpa) = story::ian_at(story::ian_hours(b.start));
        let force = ((kt - 30.0) / 110.0).clamp(0.0, 1.0) as f32;
        let prog = [0, 0, 5, 3, 0, 1, 5, 4];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.28 + 0.2 * force);
        // The bass steps down the mode, a degree for every 10 hPa below 1006.
        let sink = ((1006.0 - hpa) / 10.0).round().clamp(0.0, 7.0) as i32;
        p.tone(BASS, b.start, b.len(), degree(b.start, -sink, -2), 0.5 + 0.2 * force);
        let per = 1 + (force * 3.0).round() as u32;
        ripples(&mut p, b, per, 0.25 + 0.2 * force, b.i * 7);
        p.hit(SURDO, b.start, k.surdo, 0.35 + 0.45 * force);
        p.hit(SURDO, b.at(3.0), k.surdo_mute, 0.3 + 0.3 * force);
        if force > 0.25 {
            for j in 0..6 {
                p.hit(CAIXA, b.at(f64::from(j)), if j == 3 { k.caixa } else { k.ghost }, 0.2 + 0.4 * force);
            }
        }
        if force > 0.6 {
            p.hit(BOOM, b.at(4.5), k.switch, 0.4 * force);
        }
        if b.n % 4 == 0 && b.n > 0 {
            thunder(&mut p, &k, b.start, 0.6, 0.35 + 0.5 * force);
        }
    }
    for (j, pair) in ian.chunks(2).enumerate() {
        if j >= 3 && j % 2 == 1 {
            motif(&mut p, FIDDLE, pair, 1, 0.5, if j > 7 { 2 } else { 0 });
        }
    }
    rain_grains(
        &mut p,
        &k,
        IAN,
        EYE,
        |t| {
            let (kt, _) = story::ian_at(story::ian_hours(t));
            4.0 + kt * 0.35
        },
        0.4,
        0.08,
    );

    // The eye: the wall's roar, cut dead to silence (nothing sounds from
    // SILENCE.0 to SILENCE.1), then the chant in the sunlit stadium, and
    // the back wall coming.
    let eye = of(Part::Eye);
    thunder(&mut p, &k, EYE, 0.4, 0.8);
    for b in &eye {
        if b.start < SILENCE.0 {
            chord(&mut p, PAD, b, 0, -1, 0.5);
            ripples(&mut p, b, 4, 0.45, 99);
            for j in 0..16 {
                p.hit(CAIXA, b.at(f64::from(j) * 0.25), k.ghost, 0.5);
            }
            p.hit(SURDO, b.start, k.surdo, 0.8);
            p.hit(SURDO, b.at(2.0), k.surdo, 0.6);
            for j in 0..(b.len() / 0.06) as u32 {
                let at = b.start + f64::from(j) * 0.06;
                p.tone(TIMP, at, 0.1, degree(at, 0, -3), 0.45);
            }
        }
    }
    rain_grains(&mut p, &k, EYE, SILENCE.0, |_| 50.0, 0.45, 0.0);
    // The stadium: the chant, Phrygian, very soft, and one bell.
    for (j, (at, deg)) in [(105.0, 0), (107.0, 4), (109.0, 3), (111.0, 1)].iter().enumerate() {
        p.tone(CHANT, *at, 2.6, degree(*at, *deg, 0), 0.32);
        p.tone(CHANT, *at, 2.6, degree(*at, deg + 2, -1), 0.24);
        if j == 0 {
            p.tone(BELL, *at, 4.0, degree(*at, 4, 1), 0.3);
        }
    }
    rain_grains(&mut p, &k, 112.5, LANDFALL, |t| 4.0 + (t - 112.5) * 25.0, 0.42, 0.0);
    let roll = LANDFALL - 112.5;
    for j in 0..(roll / 0.05) as u32 {
        let at = 112.5 + f64::from(j) * 0.05;
        p.tone(TIMP, at, 0.1, degree(at, 0, -3), 0.1 + 0.5 * (f64::from(j) * 0.05 / roll) as f32);
    }

    // Landfall: the back wall hits at 116 (thunder), 3/4, still in D;
    // at 19:05 UTC (ASHORE) the key turns to F and the horn calls; then
    // the storm weakens inland and the tempo eases with its wind.
    thunder(&mut p, &k, LANDFALL, 0.2, 0.95);
    for b in of(Part::Landfall) {
        let (kt, _) = story::ian_at(story::ian_hours(b.start));
        let force = ((kt - 30.0) / 110.0).clamp(0.0, 1.0) as f32;
        let prog = [0, 5, 3, 4];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.4 * force + 0.12);
        p.tone(BASS, b.start, b.len(), degree(b.start, deg, -2), 0.6);
        p.hit(SURDO, b.start, k.surdo, 0.8 * force + 0.1);
        p.hit(BOOM, b.at(1.0), k.switch, 0.5 * force);
        for j in 0..6 {
            p.hit(CAIXA, b.at(f64::from(j) * 0.5), if j == 0 { k.caixa } else { k.ghost }, 0.5 * force);
        }
        ripples(&mut p, b, 4, 0.3 * force + 0.1, b.i);
    }
    thunder(&mut p, &k, ASHORE, 0.5, 1.0);
    let lf: Vec<&Bar> = of(Part::Landfall).into_iter().filter(|b| b.start >= ASHORE - 0.01).collect();
    for pair in lf.chunks(2).take(3) {
        motif(&mut p, HORN, pair, 0, 0.55, 0);
    }
    rain_grains(
        &mut p,
        &k,
        LANDFALL,
        CITY,
        |t| {
            let (kt, _) = story::ian_at(story::ian_hours(t));
            kt * 0.4
        },
        0.4,
        0.05,
    );

    // The night storm over Manhattan: F Dorian (1002 hPa), 6/8, gusty;
    // a heavy rain of grains; thunder on the bars the strikes land on,
    // each flash's crack heard on the flash only when it is close.
    let city = of(Part::City);
    for b in &city {
        let prog = [0, 0, 3, 6, 5, 3, 0, 4];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.3);
        p.tone(BASS, b.start, b.len() * 0.9, degree(b.start, deg, -2), 0.5);
        p.tone(WALK, b.at(3.0), b.beat() * 2.0, degree(b.start, deg + 4, -2), 0.5);
        // Gusts: ripples come and go.
        let gust = (f64::from(b.n) * 1.7).sin() > 0.1;
        if gust {
            ripples(&mut p, b, 2, 0.28, b.i * 3);
        }
        p.hit(SURDO, b.start, k.surdo_mute, 0.35);
    }
    for pair in city.chunks(2).skip(2).step_by(3) {
        motif(&mut p, FIDDLE, pair, 0, 0.45, 0);
    }
    for s in story::strikes() {
        let near = s.dist < 1300.0;
        thunder(&mut p, &k, s.thunder, (s.dist / 2500.0).min(1.2), (0.95 - s.dist / 6000.0) as f32);
        // Close by, the thunder comes with a crack.
        if near {
            p.hit(CRACK, s.thunder, k.crack, 0.6);
        }
    }
    rain_grains(&mut p, &k, CITY, FLASHES, |t| 26.0 + 10.0 * ((t - CITY) * 0.4).sin(), 0.45, 0.06);

    // The lightning of the whole planet: 7/8, back toward D, the glass
    // pinging like flashes, the kanun, the ney's motif.
    let fl = of(Part::Flashes);
    for b in &fl {
        let prog = [0, 4, 3, 1, 0, 5, 4, 0, 1, 0];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.3);
        p.tone(BASS, b.start, b.len(), degree(b.start, deg, -2), 0.45);
        ripples(&mut p, b, 2, 0.3, b.i * 5);
        for j in 0..5u32 {
            let t = b.start + rnd(b.i, j) * b.len();
            p.tone(GLASS, t, 0.5, degree(t, (rnd(j, b.i) * 9.0) as i32, 1), 0.35);
        }
        if b.n == 0 {
            p.hit(GONG, b.start, k.gong, 0.6);
        }
    }
    for pair in fl.chunks(2).skip(1).step_by(2) {
        motif(&mut p, NEY, pair, 1, 0.5, 0);
    }

    // The planet as a whole: 6/8, D Lydian again, every voice at once,
    // gently: the motif in canon on ney, fiddle and horn.
    let whole = of(Part::Whole);
    for b in &whole {
        let prog = [0, 1, 4, 0, 5, 1, 3, 4, 0];
        let deg = prog.get(b.n as usize % prog.len()).copied().unwrap_or(0);
        chord(&mut p, PAD, b, deg, -1, 0.34);
        chord(&mut p, CHANT, b, deg, -1, 0.18);
        p.tone(BASS, b.start, b.len(), degree(b.start, deg, -2), 0.45);
        for j in 0..6u32 {
            let t = b.at(f64::from(j));
            p.tone(MARIMBA, t, 0.3, degree(t, deg + [0, 4, 2, 7, 4, 2].get(j as usize % 6).copied().unwrap_or(0), 0), 0.35);
        }
        p.hit(SHAKE, b.start, k.shake, 0.3);
    }
    for (j, pair) in whole.chunks(2).enumerate() {
        let (id, oct) = match j {
            0 => (NEY, 1),
            1 => (FIDDLE, 1),
            2 => (HORN, 0),
            _ => (NEY, 1),
        };
        motif(&mut p, id, pair, oct, 0.45, 0);
    }
    rain_grains(&mut p, &k, WHOLE, OUTRO, |_| 3.0, 0.2, 0.25);

    // The outro: the morning's bell and pad, thinning to nothing.
    for b in of(Part::Outro) {
        let fade = 1.0 - b.n as f32 / b.of as f32;
        chord(&mut p, PAD, b, if b.n % 2 == 0 { 0 } else { 1 }, -1, 0.3 * fade + 0.05);
        if b.n % 2 == 0 {
            p.tone(BELL, b.start, 3.0, degree(b.start, 4, 0), 0.5 * fade + 0.15);
        }
        if b.n == 2 {
            motif(&mut p, NEY, &[b], 0, 0.4, 0);
        }
    }
    rain_grains(&mut p, &k, OUTRO, END - 4.0, |t| 2.5 - (t - OUTRO) * 0.12, 0.2, 0.4);
    for v in p.notes.values_mut() {
        v.sort_by_key(|n| n.at);
    }
    p.thunder.sort_by(f64::total_cmp);
    p.rain.sort_by(f64::total_cmp);
    p
}

fn song() -> Song {
    let p = parts();
    let bars = SONG_BARS.ceil() as u32 + 2;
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
        bpm: SONG_BPM,
        bus: song::Bus {
            lofi: 0.0,
            echo: 0.12,
            level: 0.8,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing, for the pictures: envelopes 1 on an onset,
/// decaying. `thunder` the drops, `rain` the grains, `lead` the motif,
/// `wind` the kanun's ripples.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub thunder: f32,
    pub rain: f32,
    pub lead: f32,
    pub wind: f32,
}

struct Events {
    thunder: Vec<f64>,
    rain: Vec<f64>,
    lead: Vec<f64>,
    wind: Vec<f64>,
}

fn events() -> &'static Events {
    static E: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| {
            let all: Vec<Note> = ids.iter().flat_map(|&id| p.of(id).iter().cloned()).collect();
            onsets(&all, SONG_BPM)
        };
        Events {
            thunder: p.thunder.clone(),
            rain: p.rain.clone(),
            lead: of(&[NEY, FIDDLE, HORN]),
            wind: of(&[KANUN]),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        thunder: envelope(&e.thunder, t, 3.0),
        rain: envelope(&e.rain, t, 25.0),
        lead: envelope(&e.lead, t, 3.0),
        wind: envelope(&e.wind, t, 8.0),
    }
}

// ---------------------------------------------------------------- the mix

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    /// The trade winds' steady 6/8, in song bars.
    fn groove(&self) -> (f64, f64) {
        let tr: Vec<&Bar> = layout().iter().filter(|b| b.part == Part::Trades).collect();
        let at = |i: usize| tr.get(i).map_or(TRADES / 4.0, |b| b.start / 4.0);
        (at(1), at(9))
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        let t = beat;
        // The storm's swell: the pad and kanun rise with Ian's wind.
        let storm = if (IAN..CITY).contains(&t) {
            let (kt, _) = story::ian_at(story::ian_hours(t));
            0.8 + 0.4 * ((kt - 30.0) / 110.0).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        for (id, level) in [(PAD, 0.42), (KANUN, 0.42), (GRAIN, 0.5)] {
            if let Some(st) = seq.strip(id) {
                st.level = level * storm;
            }
        }
    }

    /// True silence in the eye, and the fade at the very end.
    fn gain(&self, beat: f64) -> f32 {
        let t = beat;
        let eye = if (SILENCE.0..SILENCE.1).contains(&t) {
            let cut = ((t - SILENCE.0) / 0.04).clamp(0.0, 1.0);
            let back = ((SILENCE.1 - t) / 0.3).clamp(0.0, 1.0);
            1.0 - cut.min(back) as f32
        } else {
            1.0
        };
        let end = ((END - t) / 3.0).clamp(0.0, 1.0) as f32;
        eye * end
    }

    fn tempo(&self) -> TempoMap {
        TempoMap {
            tempos: layout()
                .iter()
                .map(|b| Tempo {
                    bar: f64::from(b.i),
                    bpm: b.bpm,
                    beats: b.beats,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{Pump, SR, Spectrum};
    use std::sync::Arc;

    fn render(from: f64, secs: f64) -> Vec<f32> {
        let mut pump = Pump::new(&Music, Arc::new(Spectrum::default()));
        pump.seek_seconds(from);
        let mut buf = vec![0.0f32; (secs * f64::from(SR)) as usize * 2];
        play::Render::render(&mut pump, &mut buf);
        buf
    }

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    fn classes(ids: &[u64], a: f64, b: f64) -> Vec<i32> {
        let p = parts();
        ids.iter()
            .flat_map(|&id| p.of(id).iter())
            .filter(|n| n.at >= tick(a) && n.at < tick(b))
            .filter_map(|n| match n.sound {
                Sound::Pitch(m) => Some((m.round() as i32).rem_euclid(12)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn bars_meet_the_scenes() {
        assert!((engine::music::length(&Music) - END).abs() < 1e-9);
        let bars = layout();
        let start = |part: Part| bars.iter().find(|b| b.part == part).map(|b| b.start);
        for (part, t) in [(Part::Jet, JET), (Part::Ian, IAN), (Part::Eye, EYE), (Part::Landfall, LANDFALL), (Part::City, CITY), (Part::Outro, OUTRO)] {
            assert!(start(part).is_some_and(|s| (s - t).abs() < 1e-6), "{part:?}");
        }
        let last = bars.last().map_or(0.0, |b| b.start + b.len());
        assert!((last - END).abs() < 1e-6);
        let map = Music.tempo();
        for b in bars {
            assert!((map.seconds_at(f64::from(b.i)) - b.start).abs() < 1e-6, "bar {}", b.i);
        }
        for b in bars {
            println!("{:3} {:7.2} {:6.1} {} {:?}", b.i, b.start, b.bpm, b.beats, b.part);
        }
    }

    /// The wind is the tempo: through Ian it climbs with the best track's
    /// wind, from about 66 to about 127 dotted quarters a minute.
    #[test]
    fn the_tempo_follows_the_wind() {
        let ian: Vec<&Bar> = layout().iter().filter(|b| b.part == Part::Ian).collect();
        let dq = |b: &Bar| b.bpm / 3.0;
        let (first, last) = (ian.first().map(|b| dq(b)), ian.last().map(|b| dq(b)));
        println!("ian dotted quarters {first:?} -> {last:?}");
        assert!(first.is_some_and(|x| (55.0..80.0).contains(&x)));
        assert!(last.is_some_and(|x| (110.0..140.0).contains(&x)));
        for w in ian.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (ka, _) = story::ian_at(story::ian_hours(a.start));
            let (kb, _) = story::ian_at(story::ian_hours(b.start));
            if kb > ka + 2.0 {
                assert!(b.bpm > a.bpm, "bar {} faster with the wind", b.i);
            }
        }
    }

    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(!["saw pluck", "saw lead", "tight kit", "storm kit", "dark pads", "air pads", "808 bass"].contains(&inst), "{inst}");
        }
        // No four-on-the-floor: nothing on a kit's kick at all.
        assert!(TRACKS.iter().all(|t| t.2 != "kick" && t.2 != "clap"));
    }

    /// Pressure is harmony: the modes darken as Ian deepens, and the key
    /// turns from D to F as it comes ashore.
    #[test]
    fn pressure_sets_the_mode_and_landfall_the_key() {
        assert_eq!(mode_for(1020.0), &LYDIAN);
        assert_eq!(mode_for(937.0), &PHRYGIAN);
        let set = |t: f64| -> Vec<i32> { mode_for(pressure(t)).iter().map(|d| (root(t) + d).rem_euclid(12)).collect() };
        let tonal = [PAD, BASS, KANUN, NEY, FIDDLE, MARIMBA, VIBES, WALK, HORN, CHANT];
        for (a, b) in [(0.5, 11.0), (13.0, 33.0), (35.0, 49.0), (51.0, 65.0), (90.0, 95.0), (121.0, 131.0), (133.0, 165.0), (185.0, 201.0)] {
            let allowed = set((a + b) * 0.5);
            let c = classes(&tonal, a, b);
            assert!(!c.is_empty(), "{a}-{b} has notes");
            let off: Vec<i32> = c.iter().copied().filter(|k| !allowed.contains(k)).collect();
            // The odd note at a change of mode within the span is allowed.
            assert!(off.len() * 20 <= c.len(), "{a}-{b}: {} of {} outside {allowed:?}", off.len(), c.len());
        }
        assert_eq!(root(ASHORE - 0.1), D);
        assert_eq!(root(ASHORE + 0.1), F);
        assert!(classes(&[HORN], ASHORE, CITY).contains(&(F % 12)));
        // The bass sinks as the pressure falls.
        let low = |a: f64, b: f64| {
            parts()
                .of(BASS)
                .iter()
                .filter(|n| n.at >= tick(a) && n.at < tick(b))
                .filter_map(|n| match n.sound {
                    Sound::Pitch(m) => Some(m),
                    _ => None,
                })
                .fold(200.0f32, f32::min)
        };
        assert!(low(90.0, 96.0) < low(66.0, 72.0), "{} vs {}", low(90.0, 96.0), low(66.0, 72.0));
    }

    /// Rain is grains: off any grid, and denser in the storm than in fair
    /// weather.
    #[test]
    fn rain_falls_as_grains() {
        let r = &parts().rain;
        let count = |a: f64, b: f64| r.iter().filter(|&&t| t >= a && t < b).count() as f64 / (b - a);
        println!("grains a second: title {:.1}, trades {:.1}, ian late {:.1}, city {:.1}", count(0.0, 12.0), count(34.0, 50.0), count(88.0, 96.0), count(132.0, 166.0));
        assert!(count(88.0, 96.0) > 4.0 * count(34.0, 50.0));
        assert!(count(132.0, 166.0) > 15.0);
        // Not quantised: the gaps differ.
        let gaps: Vec<f64> = r.windows(2).take(200).map(|w| w[1] - w[0]).collect();
        let distinct = gaps.iter().filter(|g| (*g - gaps[0]).abs() > 1e-3).count();
        assert!(distinct > 150);
    }

    /// True silence in the eye: the speakers give nothing at all.
    #[test]
    fn the_eye_is_silent() {
        let from = SILENCE.0 - 2.0;
        let buf = render(from, SILENCE.1 - from + 2.0);
        let at = |s: f64| (((s - from) * f64::from(SR)) as usize * 2).min(buf.len());
        let before = rms(buf.get(at(SILENCE.0 - 1.5)..at(SILENCE.0)).unwrap_or(&[]));
        let inside = peak(buf.get(at(SILENCE.0 + 0.1)..at(SILENCE.1 - 0.35)).unwrap_or(&[]));
        println!("before {before:.4}, in the eye peak {inside:.6}");
        assert!(before > 0.01);
        assert!(inside < 1e-4, "{inside}");
    }

    /// Each part, soloed where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, ..) in TRACKS {
            // Where it plays out: the rain in the city's downpour.
            let from = if [GRAIN, SHAKE].contains(&id) { CITY } else { 0.0 };
            let first = parts().of(id).iter().map(|n| f64::from(n.at) / f64::from(T)).find(|&s| s >= from);
            let Some(onset) = first else {
                quiet.push((id, 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            seq.seek((onset - 0.02).max(0.0));
            let mut buf = vec![0.0f32; (SR * 2.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = rms(&buf);
            println!("track {id} at {onset:.1}: rms {level:.4}");
            if level < 0.002 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The storm is the loudest stretch; nothing clips.
    #[test]
    fn storm_dynamics() {
        let buf = render(0.0, END + 0.5);
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        let mut t = 0.0;
        while t < END {
            let x = slice(t, t + 6.0);
            println!("{t:5.0}  rms {:.4}  peak {:.4}", rms(x), peak(x));
            t += 6.0;
        }
        let top = peak(&buf);
        assert!(top < 0.98, "peak {top}");
        let title = rms(slice(0.0, JET));
        let storm = rms(slice(86.0, 96.0));
        let landfall = rms(slice(ASHORE, ASHORE + 6.0));
        println!("title {title:.4}, storm {storm:.4}, landfall {landfall:.4}");
        assert!(storm > title * 1.5 && landfall > title * 1.5);
    }

    #[test]
    fn pulse_follows_thunder_and_rain() {
        let p = parts();
        let t0 = p.thunder.first().copied().unwrap_or(0.0);
        assert!(pulse(t0).thunder > 0.99);
        assert!(pulse(t0 + 2.0).thunder < 0.01);
        let r0 = p.rain.first().copied().unwrap_or(0.0);
        assert!(pulse(r0).rain > 0.99);
        assert!(p.thunder.iter().any(|&t| (t - LANDFALL).abs() < 1e-9), "the back wall's drop");
        assert!(p.thunder.iter().any(|&t| (t - ASHORE).abs() < 1e-9), "landfall's drop");
    }
}
