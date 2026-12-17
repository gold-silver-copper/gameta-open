//! The soundtrack: an original score for DEEP TIME, played on gameta's
//! instruments (`song`, `instruments`, `mixer`, `play`).
//!
//! The idea is the tempo itself: time compresses as the clock runs from
//! Pangaea to tomorrow, so the music starts near 40 BPM in five-four
//! drones and accelerates without a break to 180 BPM in two-four, then
//! stops dead. A song has one tempo, so the song runs at 60 BPM (a beat is
//! a second, a tick about a millisecond) and every note is placed at the
//! tick of its real time under the tempo curve; [`Music::tempo`] gives the
//! pictures the same curve, bar by bar, with each bar's meter.
//!
//! - I, the drift (0-70 s, 5/4, pelog on E): tanpura and organ pedal, a
//!   gamelan (gong, kempul, kenong, kethuk, saron, bonang) whose cycles
//!   speed up; motif I is the saron's five-note balungan. The Himalaya
//!   rises at 60 s.
//! - II, the ice (70-120 s, 6/4, whole tone on C): a singing bowl, temple
//!   bells and glass in wide silence; motif II is a glass figure; a
//!   distant ney and choir.
//! - III, the thaw (120-160 s, 12/8 feel, G Mixolydian): life arrives as
//!   interlocking Ewe polyrhythms: gankogui bell, axatse, kagan, kidi,
//!   sogo, atsimevu, marimba in three against four; motif III on balafon.
//! - IV, tomorrow (160-220 s, B Phrygian, B Lydian from the climax at
//!   200 s): a heartbeat on surdo and sub, a clock-tick motif on kanun
//!   over woodblock, a Shepard-tone riser under the sea-level climb, motif
//!   I squeezed from a 5/4 bar into a 2/4 one, and dead silence.

use engine::clock::{Tempo, TempoMap};
use engine::music::{Score, T, envelope, humanize, onsets, since};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;

/// The length of the soundtrack in seconds.
pub const SONG_SECONDS: f64 = 220.0;
/// The song's own tempo: a beat is a second, a tick about a millisecond.
const SONG_BPM: f32 = 60.0;
/// Bars of four beats at the song's own tempo.
const SONG_BARS: f64 = SONG_SECONDS / 4.0;
/// Where everything stops dead: the start of the last two-four bar.
const STOP: f64 = SONG_SECONDS - 2.0 * 60.0 / 180.0;
/// The breaths: near silence before each act.
const BREATHS: [(f64, f64); 3] = [(68.5, 70.0), (118.5, 120.0), (158.5, 160.0)];

// ---------------------------------------------------------------- the tempo curve

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    Drift,
    Rise,
    Ice,
    Thaw,
    Life,
    Swell,
    Tomorrow,
    Climax,
    Collapse,
}

/// A stretch of musical bars ending at `end` seconds, in bars of `beats`,
/// accelerating from `from` to `to` BPM (scaled to end on time).
struct Span {
    scene: Scene,
    end: f64,
    beats: f64,
    bars: u32,
    from: f64,
    to: f64,
}

const SPANS: [Span; 9] = [
    Span {
        scene: Scene::Drift,
        end: 60.0,
        beats: 5.0,
        bars: 10,
        from: 40.0,
        to: 56.0,
    },
    Span {
        scene: Scene::Rise,
        end: 70.0,
        beats: 5.0,
        bars: 2,
        from: 59.8,
        to: 60.2,
    },
    Span {
        scene: Scene::Ice,
        end: 120.0,
        beats: 6.0,
        bars: 10,
        from: 64.0,
        to: 86.0,
    },
    Span {
        scene: Scene::Thaw,
        end: 136.0,
        beats: 4.0,
        bars: 7,
        from: 96.0,
        to: 108.0,
    },
    Span {
        scene: Scene::Life,
        end: 151.0,
        beats: 4.0,
        bars: 7,
        from: 112.0,
        to: 112.0,
    },
    Span {
        scene: Scene::Swell,
        end: 160.0,
        beats: 6.0,
        bars: 3,
        from: 116.0,
        to: 124.0,
    },
    Span {
        scene: Scene::Tomorrow,
        end: 200.0,
        beats: 4.0,
        bars: 24,
        from: 126.0,
        to: 160.0,
    },
    Span {
        scene: Scene::Climax,
        end: 210.0,
        beats: 4.0,
        bars: 7,
        from: 168.0,
        to: 168.0,
    },
    Span {
        scene: Scene::Collapse,
        end: 220.0,
        beats: 2.0,
        bars: 15,
        from: 180.0,
        to: 180.0,
    },
];

/// One musical bar: when it starts (seconds), its tempo and meter, its
/// scene, its place in the scene (`n`) and in the song (`i`).
#[derive(Clone, Copy, Debug)]
struct Bar {
    start: f64,
    bpm: f64,
    beats: f64,
    scene: Scene,
    n: u32,
    i: u32,
}

impl Bar {
    /// Seconds a beat lasts.
    fn beat(&self) -> f64 {
        60.0 / self.bpm
    }
    /// The second `beat` (from the bar's start) falls on.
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
        let steps = f64::from(s.bars.max(2) - 1);
        let raw: Vec<f64> = (0..s.bars)
            .map(|k| s.from * (s.to / s.from).powf(f64::from(k) / steps))
            .collect();
        let natural: f64 = raw.iter().map(|bpm| s.beats * 60.0 / bpm).sum();
        let scale = natural / (s.end - start);
        for (n, bpm) in (0u32..).zip(raw) {
            let bar = Bar {
                start,
                bpm: bpm * scale,
                beats: s.beats,
                scene: s.scene,
                n,
                i: out.len() as u32,
            };
            start += bar.len();
            out.push(bar);
        }
        start = s.end;
    }
    out
}

fn layout() -> &'static [Bar] {
    static BARS: std::sync::OnceLock<Vec<Bar>> = std::sync::OnceLock::new();
    BARS.get_or_init(lay_out)
}

/// The tick of second `s` at the song's 60 BPM.
fn tick(s: f64) -> u32 {
    (s.max(0.0) * f64::from(T)).round() as u32
}

// ---------------------------------------------------------------- the tracks

const TANPURA: u64 = 1;
const PEDAL: u64 = 2;
const GONG: u64 = 3;
const KEMPUL: u64 = 4;
const KENONG: u64 = 5;
const KETHUK: u64 = 6;
const SARON: u64 = 7;
const BONANG: u64 = 8;
const TIMPANI: u64 = 9;
const CHOIR: u64 = 10;
const BOWL: u64 = 11;
const GLASS: u64 = 12;
const SPARKLE: u64 = 13;
const BELL: u64 = 14;
const NEY: u64 = 15;
const GANKOGUI: u64 = 16;
const AXATSE: u64 = 17;
const KAGAN: u64 = 18;
const KIDI: u64 = 19;
const SOGO: u64 = 20;
const ATSIMEVU: u64 = 21;
const BALAFON: u64 = 22;
const MARIMBA: u64 = 23;
const BASS: u64 = 24;
const BANSURI: u64 = 25;
const HEART: u64 = 26;
const SUB: u64 = 27;
const TICK: u64 = 28;
const KANUN: u64 = 29;
const RISER: u64 = 30;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 30] = [
    (TANPURA, "tanpura", "tanpura", -0.25, 0.6, 0.6, false),
    (PEDAL, "pedal", "organ pedal", 0.0, 0.2, 0.42, true),
    (GONG, "gong", "gong", 0.0, 0.8, 0.6, false),
    (KEMPUL, "kempul", "kempul", 0.15, 0.6, 0.55, false),
    (KENONG, "kenong", "kenong", -0.15, 0.6, 0.55, false),
    (KETHUK, "kethuk", "kethuk", 0.3, 0.5, 1.0, false),
    (SARON, "saron", "struck saron", 0.1, 0.55, 0.55, false),
    (BONANG, "bonang", "struck bonang", -0.3, 0.55, 0.45, false),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.35, false),
    (CHOIR, "choir", "choir", 0.0, 0.8, 0.55, false),
    (BOWL, "bowl", "bowl", 0.2, 0.8, 0.7, false),
    (GLASS, "glass", "glass", -0.2, 0.85, 0.6, false),
    (SPARKLE, "sparkle", "struck glass", 0.4, 0.85, 0.3, false),
    (BELL, "bell", "temple bell", -0.1, 0.8, 0.45, false),
    (NEY, "ney", "ney", 0.3, 0.8, 0.4, true),
    (GANKOGUI, "gankogui", "gankogui", 0.35, 0.35, 0.35, false),
    (AXATSE, "axatse", "axatse", -0.4, 0.3, 0.8, false),
    (KAGAN, "kagan", "kagan", 0.25, 0.35, 0.35, false),
    (KIDI, "kidi", "kidi", -0.2, 0.35, 0.33, false),
    (SOGO, "sogo", "sogo", 0.1, 0.35, 0.33, false),
    (ATSIMEVU, "atsimevu", "atsimevu", -0.05, 0.4, 0.36, false),
    (BALAFON, "balafon", "balafon", -0.3, 0.45, 0.55, false),
    (MARIMBA, "marimba", "marimba", 0.3, 0.45, 0.55, false),
    (BASS, "bass", "tumbao bass", 0.0, 0.15, 0.42, true),
    (BANSURI, "bansuri", "bansuri", 0.15, 0.7, 0.4, true),
    (HEART, "heart", "surdo", 0.0, 0.2, 0.7, false),
    (SUB, "sub", "sub", 0.0, 0.0, 0.5, true),
    (TICK, "tick", "woodblock", 0.35, 0.3, 0.6, false),
    (KANUN, "kanun", "kanun", -0.25, 0.5, 0.6, false),
    (RISER, "riser", "organ", 0.0, 0.7, 0.9, false),
];

/// The modelled drums' strokes, looked up once.
struct Strokes {
    bell_lo: Option<Sound>,
    bell_hi: Option<Sound>,
    shake: Option<Sound>,
    kagan_open: Option<Sound>,
    kagan_press: Option<Sound>,
    kidi_open: Option<Sound>,
    kidi_press: Option<Sound>,
    sogo_open: Option<Sound>,
    sogo_press: Option<Sound>,
    lead_open: Option<Sound>,
    lead_slap: Option<Sound>,
    lead_rim: Option<Sound>,
    surdo: Option<Sound>,
    tick: Option<Sound>,
    tock: Option<Sound>,
    kethuk: Option<Sound>,
}

fn stroke(inst: &str, word: &str) -> Option<Sound> {
    let k = instruments::Instrument::named(inst)?.drum(word)?;
    Some(Sound::Drum(k))
}

impl Strokes {
    fn new() -> Strokes {
        Strokes {
            bell_lo: stroke("gankogui", "low bell"),
            bell_hi: stroke("gankogui", "high bell"),
            shake: stroke("axatse", "shake"),
            kagan_open: stroke("kagan", "open"),
            kagan_press: stroke("kagan", "press"),
            kidi_open: stroke("kidi", "open"),
            kidi_press: stroke("kidi", "press"),
            sogo_open: stroke("sogo", "open"),
            sogo_press: stroke("sogo", "press"),
            lead_open: stroke("atsimevu", "open"),
            lead_slap: stroke("atsimevu", "slap"),
            lead_rim: stroke("atsimevu", "rim"),
            surdo: stroke("surdo", "open"),
            tick: stroke("woodblock", "high"),
            tock: stroke("woodblock", "low"),
            kethuk: stroke("kethuk", "hit"),
        }
    }
}

#[derive(Clone, Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
    /// The big hits, in seconds.
    hits: Vec<f64>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        self.notes.entry(id).or_default().push(Note {
            at: tick(at),
            len: tick(len).max(1),
            sound: Sound::Pitch(midi),
            loud: loud.clamp(0.0, 1.0),
        });
    }

    fn hit(&mut self, id: u64, at: f64, sound: Option<Sound>, loud: f32) {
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

// ---------------------------------------------------------------- motifs

/// Motif I: the saron's balungan, five notes a bar, pelog on E (E F G B C).
const MOTIF_I: [[f32; 5]; 2] = [
    [71.0, 72.0, 67.0, 65.0, 64.0],
    [65.0, 67.0, 71.0, 72.0, 72.0],
];
/// Motif I again in B Lydian, degree for degree.
const MOTIF_I_LYDIAN: [[f32; 5]; 2] = [
    [78.0, 80.0, 75.0, 73.0, 71.0],
    [73.0, 75.0, 78.0, 80.0, 80.0],
];

/// Motif II: glass in whole tones, (beat, beats long, MIDI), two bars of six.
const MOTIF_II: [&[(f64, f64, f32)]; 2] = [
    &[(0.0, 3.0, 78.0), (1.5, 3.0, 76.0), (3.0, 4.0, 86.0)],
    &[(0.0, 3.0, 84.0), (2.0, 5.0, 82.0)],
];

/// The ney, far off over the ice: (bar of the act, beat, beats long, MIDI).
const NEY_LINE: [(u32, f64, f64, f32); 5] = [
    (5, 1.0, 3.0, 74.0),
    (5, 4.0, 2.0, 72.0),
    (6, 0.0, 4.0, 70.0),
    (6, 4.0, 2.0, 68.0),
    (7, 0.0, 5.0, 66.0),
];

/// Motif III: the balafon over twelve pulses, two bars (pulse, MIDI).
const MOTIF_III: [&[(u32, f32)]; 2] = [
    &[
        (0, 74.0),
        (2, 71.0),
        (3, 74.0),
        (5, 76.0),
        (6, 79.0),
        (8, 76.0),
        (9, 74.0),
        (11, 71.0),
    ],
    &[
        (0, 69.0),
        (2, 71.0),
        (3, 74.0),
        (5, 71.0),
        (6, 69.0),
        (8, 67.0),
        (9, 69.0),
        (11, 74.0),
    ],
];

/// The thaw's chords, a bar each: (bass root, triad), G F C G.
const THAW_CHORDS: [(f32, [f32; 3]); 4] = [
    (43.0, [55.0, 59.0, 62.0]),
    (41.0, [53.0, 57.0, 60.0]),
    (48.0, [55.0, 60.0, 64.0]),
    (43.0, [55.0, 59.0, 62.0]),
];

/// Motif IV: the clock's escapement in eighths on kanun, B Phrygian.
const MOTIF_IV: [[f32; 8]; 2] = [
    [71.0, 72.0, 71.0, 66.0, 71.0, 72.0, 74.0, 72.0],
    [71.0, 72.0, 71.0, 66.0, 67.0, 66.0, 64.0, 66.0],
];
/// The same in B Lydian, from the climax.
const MOTIF_IV_LYDIAN: [[f32; 8]; 2] = [
    [71.0, 73.0, 75.0, 73.0, 71.0, 73.0, 78.0, 77.0],
    [71.0, 73.0, 75.0, 78.0, 80.0, 78.0, 75.0, 73.0],
];

fn pick<const N: usize, X: Copy>(table: &[X; N], k: u32) -> Option<X> {
    table.get(k as usize % N.max(1)).copied()
}

// ---------------------------------------------------------------- the acts

/// I. The drift: geological drones and a gamelan whose cycles speed up.
fn drift(p: &mut Parts, b: &Bar, s: &Strokes) {
    let i = b.i;
    let up = (b.start / 60.0).clamp(0.0, 1.0) as f32;
    let rise = b.scene == Scene::Rise;
    p.tone(PEDAL, b.start, b.len() + 0.05, 40.0, 0.45 + 0.3 * up);
    // The tanpura in four against the bar's five.
    for (beat, m) in [(0.0, 47.0), (1.25, 52.0), (2.5, 52.0), (3.75, 40.0)] {
        let w = humanize(i, (beat * 4.0) as u32);
        p.tone(TANPURA, b.at(beat), 4.0, m, 0.65 * w);
    }
    if i == 0 {
        p.tone(BOWL, 0.0, 10.0, 40.0, 0.8);
    }
    // The gong closes each cycle: every two bars, then every bar.
    if !rise && (i.is_multiple_of(2) || i >= 8) {
        p.tone(GONG, b.start, 7.0, 40.0, 0.45 + 0.3 * up);
    }
    if i % 2 == 1 {
        p.tone(KEMPUL, b.start, 3.0, 35.0, 0.6);
    }
    if i >= 6 {
        p.tone(
            KEMPUL,
            b.at(2.5),
            3.0,
            if i.is_multiple_of(2) { 36.0 } else { 31.0 },
            0.6,
        );
    }
    if i >= 4 {
        for (beat, m) in [(1.25, 52.0), (3.75, 55.0)] {
            p.tone(KENONG, b.at(beat), 2.0, m, 0.6);
        }
        for beat in [2.0, 4.5] {
            p.hit(KETHUK, b.at(beat), s.kethuk, 1.0);
        }
    }
    // Motif I on saron: one note a beat, then two.
    let line = pick(&MOTIF_I, i).unwrap_or([64.0; 5]);
    if i >= 2 {
        let per = if i >= 8 { 2 } else { 1 };
        for (j, &m) in (0u32..).zip(line.iter()) {
            for r in 0..per {
                let beat = f64::from(j) + f64::from(r) / f64::from(per);
                let accent = if r == 0 { 1.0 } else { 0.6 };
                let loud = (0.65 + 0.25 * up) * accent * humanize(i, j * 4 + r);
                p.tone(SARON, b.at(beat), b.beat() / f64::from(per), m, loud);
            }
        }
    }
    // The bonang elaborates: two notes a beat, then four.
    if i >= 6 {
        let per = if rise { 4 } else { 2 };
        for j in 0..5u32 {
            for r in 0..per {
                let m = line.get(((j + r) % 5) as usize).copied().unwrap_or(64.0);
                let beat = f64::from(j) + f64::from(r) / f64::from(per);
                let loud = if r == 0 { 0.7 } else { 0.5 };
                p.tone(
                    BONANG,
                    b.at(beat),
                    b.beat() / f64::from(per),
                    m,
                    loud * (0.8 + 0.2 * up),
                );
            }
        }
    }
    if (4..10).contains(&i) {
        p.tone(TIMPANI, b.start, 2.0, 40.0, 0.45 + 0.4 * up);
        p.hits.push(b.start);
    }
    if i == 9 {
        // A timpani roll into the hit.
        for s in 0..48u32 {
            let x = f64::from(s) / 48.0;
            let m = if s.is_multiple_of(2) { 40.0 } else { 47.0 };
            p.tone(
                TIMPANI,
                b.start + x * b.len(),
                0.4,
                m,
                0.15 + 0.4 * x as f32,
            );
        }
    }
    if rise {
        if b.n == 0 {
            // The Himalaya rises.
            p.tone(GONG, b.start, 9.0, 40.0, 0.85);
            p.tone(TIMPANI, b.start, 3.0, 40.0, 0.8);
            p.tone(TIMPANI, b.start, 3.0, 28.0, 0.7);
            p.tone(BELL, b.start, 6.0, 40.0, 0.55);
            p.hit(HEART, b.start, s.surdo, 0.8);
            p.hits.push(b.start);
        } else {
            p.tone(GONG, b.start, 5.0, 40.0, 0.7);
        }
        for m in [52.0, 59.0, 64.0, 65.0] {
            p.tone(CHOIR, b.start, b.len() + 0.05, m, 0.6);
        }
    }
}

/// II. The ice: sparse glass and bells, wide silence, whole tones on C.
fn ice(p: &mut Parts, b: &Bar) {
    let n = b.n;
    let up = n as f32 / 9.0;
    if n.is_multiple_of(2) {
        p.tone(BOWL, b.start, 9.0, 38.0, 0.75);
    }
    if n >= 2 {
        p.tone(PEDAL, b.start, b.len() + 0.05, 36.0, 0.25 + 0.2 * up);
    }
    p.tone(
        BELL,
        b.start,
        5.0,
        if n.is_multiple_of(2) { 60.0 } else { 54.0 },
        0.45 + 0.2 * up,
    );
    if n >= 8 {
        p.tone(BELL, b.at(3.0), 4.0, 56.0, 0.5);
    }
    if n >= 2
        && let Some(line) = pick(&MOTIF_II, n)
    {
        for &(beat, len, m) in line {
            p.tone(GLASS, b.at(beat), len * b.beat(), m, 0.6 + 0.25 * up);
        }
    }
    if n >= 8 {
        // The ice cracks: glass climbing in quarters.
        for j in 0..6u32 {
            let m = 72.0 + 2.0 * j as f32;
            p.tone(
                GLASS,
                b.at(f64::from(j)),
                b.beat(),
                m,
                0.4 + 0.05 * j as f32,
            );
        }
    }
    if n % 2 == 1 {
        let m = pick(&[86.0, 84.0, 82.0, 80.0, 78.0], n / 2).unwrap_or(86.0);
        p.tone(SPARKLE, b.at(4.5), 1.0, m, 0.6);
    }
    if n >= 4 && n.is_multiple_of(2) {
        let triad = if (n / 2).is_multiple_of(2) {
            [60.0, 64.0, 68.0]
        } else {
            [62.0, 66.0, 70.0]
        };
        for m in triad {
            p.tone(CHOIR, b.start, 2.0 * b.len(), m, 0.35 + 0.3 * up);
        }
    }
    for &(bar, beat, len, m) in &NEY_LINE {
        if bar == n {
            p.tone(NEY, b.at(beat), len * b.beat(), m, 0.6);
        }
    }
}

/// III. The thaw: life arrives as interlocking polyrhythms, G Mixolydian.
fn thaw(p: &mut Parts, b: &Bar, s: &Strokes) {
    let a = b.i.saturating_sub(22);
    let pulses = (b.beats * 3.0) as u32;
    let pt = |q: u32| b.at(f64::from(q) / 3.0);
    let pulse = b.beat() / 3.0;
    let (root, triad) = pick(&THAW_CHORDS, a).unwrap_or((43.0, [55.0, 59.0, 62.0]));
    let swell = b.scene == Scene::Swell;
    let call = pick(&MOTIF_III, a).unwrap_or(&[]);
    for q in 0..pulses {
        let r = q % 12;
        let w = humanize(b.i, q);
        // The bell: the standard Ewe pattern, seven strokes in twelve.
        if [0, 2, 4, 5, 7, 9, 11].contains(&r) {
            p.hit(
                GANKOGUI,
                pt(q),
                if r == 0 { s.bell_lo } else { s.bell_hi },
                0.6,
            );
        }
        if a >= 1 {
            match r % 3 {
                0 => p.hit(AXATSE, pt(q), s.shake, 0.6),
                2 => p.hit(AXATSE, pt(q), s.shake, 0.35),
                _ => {}
            }
            // Marimba in three against the four beats, and its echo.
            if r % 4 == 0 {
                let m = triad.get(((q / 4) % 3) as usize).copied().unwrap_or(55.0);
                p.tone(MARIMBA, pt(q), 3.0 * pulse, m, 0.7 * w);
            }
            if a >= 5 && r % 4 == 2 {
                let m = triad
                    .get(((q / 4 + 1) % 3) as usize)
                    .copied()
                    .unwrap_or(59.0);
                p.tone(MARIMBA, pt(q), 2.0 * pulse, m + 12.0, 0.45 * w);
            }
        }
        if a >= 2 {
            for &(at, m) in call {
                if at == r {
                    p.tone(BALAFON, pt(q), 2.0 * pulse, m, 0.75 * w);
                }
            }
        }
        if a >= 3 {
            match r % 3 {
                2 => p.hit(KAGAN, pt(q), s.kagan_open, 0.6),
                1 => p.hit(KAGAN, pt(q), s.kagan_press, 0.35),
                _ => {}
            }
            match r {
                0 => p.tone(BASS, pt(q), 2.0 * pulse, root, 0.9),
                7 => p.tone(BASS, pt(q), pulse, root + 7.0, 0.65),
                9 => p.tone(BASS, pt(q), 2.0 * pulse, root + 12.0, 0.55),
                _ => {}
            }
        }
        if a >= 4 {
            match r {
                3 | 4 | 9 | 10 => p.hit(KIDI, pt(q), s.kidi_open, 0.6),
                0 | 6 => p.hit(KIDI, pt(q), s.kidi_press, 0.4),
                _ => {}
            }
        }
        if a >= 7 {
            match r {
                0 | 5 | 8 => p.hit(SOGO, pt(q), s.sogo_open, 0.65),
                3 | 11 => p.hit(SOGO, pt(q), s.sogo_press, 0.4),
                _ => {}
            }
        }
        if a >= 8 {
            // The master drum calls, a phrase over two bars.
            let strike = if a.is_multiple_of(2) {
                match r {
                    0 | 1 => s.lead_slap,
                    2 | 6 => s.lead_open,
                    8 => s.lead_rim,
                    _ => None,
                }
            } else {
                match r {
                    3 | 4 | 9 | 10 => s.lead_open,
                    5 | 11 => s.lead_slap,
                    _ => None,
                }
            };
            p.hit(ATSIMEVU, pt(q), strike, 0.7);
        }
    }
    // The bansuri over the groove, rising through the swell.
    if swell {
        let m = 79.0 + 2.0 * b.n as f32;
        p.tone(BANSURI, b.start, b.len() * 0.95, m, 0.7);
        for m in [55.0, 59.0, 62.0, 67.0] {
            p.tone(CHOIR, b.start, b.len() + 0.05, m, 0.45 + 0.1 * b.n as f32);
        }
        if b.n == 2 {
            for k in 0..36u32 {
                let x = f64::from(k) / 36.0;
                p.tone(
                    TIMPANI,
                    b.start + x * b.len(),
                    0.3,
                    43.0,
                    0.2 + 0.5 * x as f32,
                );
            }
        }
    } else if a >= 10 {
        let line: &[(f64, f64, f32)] = if a.is_multiple_of(2) {
            &[(0.0, 2.0, 74.0), (2.0, 2.0, 76.0)]
        } else {
            &[(0.0, 3.0, 79.0), (3.0, 1.0, 77.0)]
        };
        for &(beat, len, m) in line {
            p.tone(BANSURI, b.at(beat), len * b.beat(), m, 0.6);
        }
    }
}

/// IV. Tomorrow: a heartbeat, a clock, the riser; B Phrygian, then Lydian.
fn tomorrow(p: &mut Parts, b: &Bar, s: &Strokes) {
    let n = b.n;
    let lydian = b.scene != Scene::Tomorrow;
    let collapse = b.scene == Scene::Collapse;
    let early = b.scene == Scene::Tomorrow && n < 12;
    let prog = ((b.start - 160.0) / 50.0).clamp(0.0, 1.0) as f32;
    let beats = b.beats as u32;
    // The heartbeat: lub-dub on the surdo with a sub under it.
    for beat in 0..beats {
        if early && beat % 2 == 1 {
            continue;
        }
        let t = b.at(f64::from(beat));
        p.hit(HEART, t, s.surdo, 0.8 + 0.2 * prog);
        if !collapse {
            p.hit(HEART, b.at(f64::from(beat) + 0.4), s.surdo, 0.5);
        }
        p.tone(SUB, t, 0.35 * b.beat(), 35.0, 0.85);
    }
    // The clock: tick and tock, then eighths.
    let per = if b.scene == Scene::Tomorrow && n < 8 {
        1
    } else {
        2
    };
    for j in 0..beats * per {
        let t = b.at(f64::from(j) / f64::from(per));
        p.hit(TICK, t, if j % 2 == 0 { s.tick } else { s.tock }, 0.5);
    }
    // Motif IV, the escapement.
    if !(b.scene == Scene::Tomorrow && n < 4) {
        let line = if lydian {
            pick(&MOTIF_IV_LYDIAN, n)
        } else {
            pick(&MOTIF_IV, n)
        }
        .unwrap_or([71.0; 8]);
        let (from, count) = if collapse { ((n % 2) * 4, 4) } else { (0, 8) };
        for j in 0..count {
            let m = line.get((from + j) as usize).copied().unwrap_or(71.0);
            let loud = if j % 2 == 0 { 0.8 } else { 0.6 };
            p.tone(
                KANUN,
                b.at(f64::from(j) / 2.0),
                b.beat() / 2.0,
                m,
                loud * (0.75 + 0.25 * prog),
            );
        }
    }
    // The pedal: B, leaning on the Phrygian C; B alone once Lydian.
    let low = !lydian && (n / 2) % 2 == 1;
    let root = if low { 36.0 } else { 35.0 };
    p.tone(PEDAL, b.start, b.len() + 0.05, root, 0.5 + 0.2 * prog);
    let chord: &[f32] = match b.scene {
        Scene::Tomorrow if n >= 12 && low => &[60.0, 64.0, 67.0],
        Scene::Tomorrow if n >= 12 => &[59.0, 62.0, 66.0],
        Scene::Climax => &[59.0, 63.0, 66.0, 70.0],
        Scene::Collapse if n % 4 < 2 => &[59.0, 63.0, 66.0, 70.0],
        Scene::Collapse => &[61.0, 65.0, 68.0, 71.0],
        _ => &[],
    };
    if !collapse || n.is_multiple_of(2) {
        let len = if collapse { 2.0 * b.len() } else { b.len() };
        for &m in chord {
            p.tone(CHOIR, b.start, len + 0.05, m, 0.5 + 0.2 * prog);
        }
    }
    if b.scene == Scene::Tomorrow && n >= 8 {
        p.tone(TIMPANI, b.start, 1.5, 47.0, 0.55 + 0.3 * prog);
        p.hits.push(b.start);
    }
    if b.scene == Scene::Tomorrow && n >= 22 {
        for k in 0..24u32 {
            let x = f64::from(k) / 24.0;
            p.tone(
                TIMPANI,
                b.start + x * b.len(),
                0.2,
                47.0,
                0.3 + 0.5 * x as f32,
            );
        }
    }
    if b.scene == Scene::Climax {
        if n == 0 {
            p.tone(GONG, b.start, 9.0, 35.0, 1.0);
            p.hits.push(b.start);
        }
        p.tone(TIMPANI, b.start, 1.5, 35.0, 0.9);
        p.tone(
            BELL,
            b.start,
            3.0,
            if n.is_multiple_of(2) { 59.0 } else { 54.0 },
            0.6,
        );
        for (j, m) in (0u32..).zip([71.0, 75.0, 78.0, 82.0]) {
            p.tone(SPARKLE, b.at(f64::from(j)), 1.0, m, 0.5);
        }
    }
    if collapse {
        // Motif I, all of its 5/4 bar squeezed into a 2/4 one.
        let line = pick(&MOTIF_I_LYDIAN, n).unwrap_or([71.0; 5]);
        for (j, &m) in (0u32..).zip(line.iter()) {
            let beat = f64::from(j) * b.beats / 5.0;
            p.tone(SARON, b.at(beat), b.len() / 5.0, m, 0.8);
            p.tone(BONANG, b.at(beat), b.len() / 5.0, m, 0.55);
        }
        if n.is_multiple_of(4) {
            p.tone(GONG, b.start, 3.0, 35.0, 0.7);
        }
    }
}

/// A Shepard-tone riser from 160 s to the stop: five octave-spaced organ
/// voices sliding up, faded in and out at the edges of their range, so
/// the climb never arrives; it rises ever faster.
fn riser(p: &mut Parts) {
    let step = 0.125;
    let mut risen = 0.0f64;
    let mut t = 160.0;
    while t < STOP {
        let x = (t - 160.0) / (STOP - 160.0);
        for k in 0..5 {
            let m = 36.0 + 12.0 * f64::from(k) + risen.rem_euclid(12.0);
            let edge = ((m - 36.0) / 60.0 * std::f64::consts::PI).sin().powi(2);
            let loud = edge * (0.2 + 0.6 * x);
            p.tone(RISER, t, step + 0.02, m as f32, loud as f32);
        }
        risen += step * (0.4 + 1.6 * x * x);
        t += step;
    }
}

/// The whole score.
fn compose() -> Parts {
    let s = Strokes::new();
    let mut p = Parts::default();
    for b in layout() {
        match b.scene {
            Scene::Drift | Scene::Rise => drift(&mut p, b, &s),
            Scene::Ice => ice(&mut p, b),
            Scene::Thaw | Scene::Life | Scene::Swell => thaw(&mut p, b, &s),
            Scene::Tomorrow | Scene::Climax | Scene::Collapse => tomorrow(&mut p, b, &s),
        }
    }
    riser(&mut p);
    // The breaths and the dead stop: nothing starts in them, and what
    // sounds into them is cut.
    let mut quiet: Vec<(u32, u32)> = BREATHS.iter().map(|&(a, b)| (tick(a), tick(b))).collect();
    quiet.push((tick(STOP), u32::MAX));
    for part in p.notes.values_mut() {
        part.retain(|n| !quiet.iter().any(|&(lo, hi)| n.at >= lo && n.at < hi));
        for n in part.iter_mut() {
            for &(lo, _) in &quiet {
                if n.at < lo && n.at + n.len > lo {
                    n.len = lo - n.at;
                }
            }
        }
        part.sort_by_key(|n| n.at);
    }
    p
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    let bars = SONG_BARS as u32;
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
            echo: 0.15,
            level: 0.8,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures to move on:
/// envelopes, each 1 on a note's onset and decaying: `kick` the heartbeat,
/// hits and drums; `lead` the act's motif; `drone` the drones and gongs;
/// `bell` the bells, glass and gamelan.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub lead: f32,
    pub drone: f32,
    pub bell: f32,
}

struct Events {
    kick: Vec<f64>,
    heart: Vec<f64>,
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
            onsets(&all, SONG_BPM)
        };
        let mut kick = of(&[HEART, TIMPANI, KIDI, SOGO, ATSIMEVU]);
        kick.extend(&p.hits);
        kick.sort_by(f64::total_cmp);
        kick.dedup();
        Events {
            kick,
            heart: of(&[HEART]),
            lead: of(&[SARON, GLASS, BALAFON, KANUN]),
            drone: of(&[PEDAL, TANPURA, GONG, CHOIR, BOWL]),
            bell: of(&[KEMPUL, KENONG, KETHUK, BONANG, SPARKLE, BELL, GANKOGUI]),
        }
    })
}

/// The pulse at `t` seconds into the song.
pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 7.0),
        lead: envelope(&e.lead, t, 4.0),
        drone: envelope(&e.drone, t, 2.0),
        bell: envelope(&e.bell, t, 2.5),
    }
}

// ---------------------------------------------------------------- the mix

/// The crescendos: the strips that swell rise from 0.8 to 1.2 through them.
const RAMPS: [(f64, f64); 4] = [(50.0, 60.0), (108.0, 118.5), (151.0, 158.5), (188.0, 200.0)];

fn swell(t: f64) -> f32 {
    RAMPS
        .iter()
        .find(|(a, b)| t >= *a && t < *b)
        .map_or(1.0, |(a, b)| 0.8 + 0.4 * ((t - a) / (b - a)) as f32)
}

/// Levels the pump rides: (track, resting level, ducks under the
/// heartbeat, swells through a crescendo).
const RIDDEN: [(u64, f32, bool, bool); 9] = [
    (PEDAL, 0.42, true, true),
    (GONG, 0.6, false, true),
    (TIMPANI, 0.35, false, true),
    (CHOIR, 0.55, true, true),
    (GLASS, 0.6, false, true),
    (BELL, 0.45, false, true),
    (SUB, 0.5, false, false),
    (KANUN, 0.6, false, true),
    (RISER, 0.9, true, true),
];

/// The score, as the engine plays it.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    /// Four bars of the thaw's steady groove (G F C G), in song bars.
    fn groove(&self) -> (f64, f64) {
        let at = |i: usize| layout().get(i).map_or(0.0, |b| b.start / 4.0);
        (at(30), at(34))
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        // At the song's 60 BPM a beat is a second.
        let t = beat;
        let duck = match since(&events().heart, t) {
            Some(s) if t >= 160.0 => 1.0 - 0.4 * (-s * 14.0).exp() as f32,
            _ => 1.0,
        };
        let up = swell(t);
        for (id, level, ducks, swells) in RIDDEN {
            if let Some(st) = seq.strip(id) {
                st.level = level * if ducks { duck } else { 1.0 } * if swells { up } else { 1.0 };
            }
        }
    }

    fn gain(&self, beat: f64) -> f32 {
        let t = beat;
        let breath = BREATHS
            .iter()
            .find(|(a, b)| t >= *a && t < *b)
            .map_or(1.0, |(a, _)| {
                1.0 - 0.93 * ((t - a) / 0.05).clamp(0.0, 1.0) as f32
            });
        let stop = 1.0 - ((t - STOP) / 0.015).clamp(0.0, 1.0) as f32;
        breath * stop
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

    /// The song as the speakers hear it (ride and gain), from `from` for
    /// `secs` seconds.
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

    /// Pitch classes of the notes of `ids` sounding from `a` to `b` seconds.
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
    fn the_fixed_points_hold() {
        assert!((engine::music::length(&Music) - SONG_SECONDS).abs() < 1e-9);
        let map = Music.tempo();
        let bars = layout();
        let start = |scene: Scene| bars.iter().find(|b| b.scene == scene).map(|b| b.start);
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
        assert!(near(start(Scene::Rise), 60.0), "the hit at 60 s");
        assert!(near(start(Scene::Ice), 70.0));
        assert!(near(start(Scene::Thaw), 120.0));
        assert!(near(start(Scene::Tomorrow), 160.0));
        assert!(near(start(Scene::Climax), 200.0));
        assert!(near(start(Scene::Collapse), 210.0));
        let last = bars.last().map_or(0.0, |b| b.start + b.len());
        assert!((last - SONG_SECONDS).abs() < 1e-6);
        // The pictures' clock agrees with the bars, and the tempo climbs.
        for b in bars {
            assert!(
                (map.seconds_at(f64::from(b.i)) - b.start).abs() < 1e-6,
                "bar {}",
                b.i
            );
        }
        let bpms: Vec<f64> = bars.iter().map(|b| b.bpm).collect();
        assert!(
            bpms.windows(2)
                .all(|w| w.first() <= w.get(1).map(|x| x + 1e-9).as_ref())
        );
        assert!(bpms.first().is_some_and(|&b| (40.0..45.0).contains(&b)));
        assert!(bpms.last().is_some_and(|&b| (b - 180.0).abs() < 1e-6));
        let (a, b) = Music.groove();
        assert!((8.0..=16.0).contains(&((b - a) * 4.0)));
        assert!(a * 4.0 >= 120.0 && b * 4.0 <= 160.0);
        println!("bar  start    bpm  beats  scene");
        for b in bars {
            println!(
                "{:3}  {:6.2}  {:6.1}  {}  {:?}",
                b.i, b.start, b.bpm, b.beats, b.scene
            );
        }
    }

    /// Notes fall on the tempo curve's beats: the saron in the drift and
    /// the clock in Act IV land on whole or half beats of their bars.
    #[test]
    fn notes_follow_the_tempo_curve() {
        let map = Music.tempo();
        let p = parts();
        for (id, a, b, grid) in [
            (SARON, 0.0, 70.0, 2.0),
            (TICK, 160.0, 219.0, 2.0),
            (GANKOGUI, 120.0, 160.0, 3.0),
        ] {
            for n in p
                .of(id)
                .iter()
                .filter(|n| n.at >= tick(a) && n.at < tick(b))
            {
                let s = f64::from(n.at) / f64::from(T);
                let c = map.clock(s);
                let x = c.beat * grid;
                assert!(
                    (x - x.round()).abs() < 0.02,
                    "track {id} at {s:.3}: beat {:.3}",
                    c.beat
                );
            }
        }
    }

    /// None of the other demos' template sounds.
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

    /// Each part, soloed at a moment the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let at: [(u64, f64); 30] = [
            (TANPURA, 1.0),
            (PEDAL, 1.0),
            (GONG, 0.2),
            (KEMPUL, 7.1),
            (KENONG, 28.0),
            (KETHUK, 28.0),
            (SARON, 13.0),
            (BONANG, 40.0),
            (TIMPANI, 59.9),
            (CHOIR, 60.0),
            (BOWL, 0.0),
            (GLASS, 80.0),
            (SPARKLE, 77.0),
            (BELL, 70.0),
            (NEY, 96.0),
            (GANKOGUI, 120.0),
            (AXATSE, 123.0),
            (KAGAN, 128.0),
            (KIDI, 131.0),
            (SOGO, 138.0),
            (ATSIMEVU, 140.0),
            (BALAFON, 125.0),
            (MARIMBA, 123.0),
            (BASS, 128.0),
            (BANSURI, 146.0),
            (HEART, 160.0),
            (SUB, 160.0),
            (TICK, 160.0),
            (KANUN, 170.0),
            (RISER, 190.0),
        ];
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, t) in at {
            assert!(!parts().of(id).is_empty(), "track {id} has notes");
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            // From just before its first note at or after `t`.
            let onset = parts()
                .of(id)
                .iter()
                .map(|n| f64::from(n.at) / f64::from(T))
                .find(|&s| s >= t)
                .unwrap_or(t);
            seq.seek((onset - 0.02).max(0.0));
            let mut buf = vec![0.0f32; (SR * 3.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = rms(&buf);
            println!("track {id} at {t:.1} s: rms {level:.4}");
            if level < 0.003 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The breaths fall nearly silent between louder music.
    #[test]
    fn breaths_are_quieter_than_around_them() {
        for (lo, hi) in BREATHS {
            let from = lo - 2.0;
            let buf = render(from, hi + 1.0 - from);
            let at = |s: f64| ((s - from) * f64::from(SR)) as usize * 2;
            let slice = |a: f64, b: f64| {
                buf.get(at(a).min(buf.len())..at(b).min(buf.len()))
                    .unwrap_or(&[])
            };
            let before = rms(slice(lo - 1.5, lo));
            let quiet = rms(slice(lo + 0.1, hi));
            let after = rms(slice(hi, hi + 1.0));
            println!("{lo}-{hi}: before {before:.4}, breath {quiet:.4}, after {after:.4}");
            assert!(
                quiet < before * 0.15 && quiet < after * 0.15,
                "{lo}: {before} {quiet} {after}"
            );
        }
    }

    /// The modes: pelog on E, whole tones on C, G Mixolydian, then B
    /// Phrygian turning B Lydian at the climax.
    #[test]
    fn modes_and_the_climax_change() {
        let check = |ids: &[u64], a: f64, b: f64, set: &[i32]| {
            let c = classes(ids, a, b);
            assert!(!c.is_empty(), "{a}-{b} has notes");
            for k in c {
                assert!(set.contains(&k), "{a}-{b}: pitch class {k} outside {set:?}");
            }
        };
        let tonal_i = [
            TANPURA, PEDAL, GONG, KEMPUL, KENONG, SARON, BONANG, CHOIR, TIMPANI,
        ];
        check(&tonal_i, 0.0, 70.0, &[4, 5, 7, 11, 0]);
        let tonal_ii = [BOWL, PEDAL, BELL, GLASS, SPARKLE, CHOIR, NEY];
        check(&tonal_ii, 70.0, 120.0, &[0, 2, 4, 6, 8, 10]);
        let tonal_iii = [BALAFON, MARIMBA, BASS, BANSURI, CHOIR];
        check(&tonal_iii, 120.0, 160.0, &[7, 9, 11, 0, 2, 4, 5]);
        let tonal_iv = [PEDAL, SUB, KANUN, CHOIR, SARON, BONANG, BELL, SPARKLE];
        check(&tonal_iv, 160.0, 200.0, &[11, 0, 2, 4, 6, 7, 9]);
        check(&tonal_iv, 200.0, SONG_SECONDS, &[11, 1, 3, 5, 6, 8, 10]);
        // The clock motif turns from C to C sharp at the climax.
        assert!(classes(&[KANUN], 160.0, 200.0).contains(&0));
        assert!(classes(&[KANUN], 200.0, 210.0).contains(&1));
    }

    /// The pulse follows the real onsets: 1 on a note, decaying, 0..1.
    #[test]
    fn pulse_follows_the_notes() {
        let first = |id: u64| {
            parts()
                .of(id)
                .first()
                .map_or(-1.0, |n| f64::from(n.at) / f64::from(T))
        };
        assert!(pulse(first(SARON)).lead > 0.99);
        assert!(pulse(first(BOWL)).drone > 0.99);
        assert!(pulse(first(HEART)).kick > 0.99);
        assert!(pulse(first(GANKOGUI)).bell > 0.99);
        assert!(pulse(60.0).kick > 0.99, "the hit");
        assert!(pulse(first(HEART) + 0.3).kick < 0.2);
        let mut t = 0.0;
        while t < SONG_SECONDS {
            let q = pulse(t);
            for v in [q.kick, q.lead, q.drone, q.bell] {
                assert!((0.0..=1.0).contains(&v));
            }
            t += 0.37;
        }
    }

    /// The whole song as the speakers hear it: below clipping, Act IV the
    /// loudest, and dead silence after the stop.
    #[test]
    fn whole_song_levels() {
        let buf = render(0.0, SONG_SECONDS + 1.0);
        let at = |s: f64| ((s * f64::from(SR)) as usize * 2).min(buf.len());
        let slice = |a: f64, b: f64| buf.get(at(a)..at(b)).unwrap_or(&[]);
        println!("seconds   rms     peak");
        let mut t = 0.0;
        while t < SONG_SECONDS {
            let x = slice(t, t + 10.0);
            println!("{t:3}-{:3}  {:.4}  {:.4}", t + 10.0, rms(x), peak(x));
            t += 10.0;
        }
        let acts = [(0.0, 70.0), (70.0, 120.0), (120.0, 160.0), (160.0, 220.0)];
        let level: Vec<f32> = acts.iter().map(|&(a, b)| rms(slice(a, b))).collect();
        for ((a, b), l) in acts.iter().zip(&level) {
            println!("act {a}-{b}: rms {l:.4}, peak {:.4}", peak(slice(*a, *b)));
        }
        let top = peak(&buf);
        println!("song peak {top:.4}");
        assert!(top < 0.95, "peak {top}");
        let (i, ii, iii, iv) = (level.first(), level.get(1), level.get(2), level.get(3));
        assert!(ii < iii && iii < iv && i < iv, "acts {level:?}");
        assert!(
            rms(slice(200.0, 210.0)) > rms(slice(160.0, 200.0)),
            "the climax"
        );
        let tail = peak(slice(STOP + 0.1, SONG_SECONDS + 1.0));
        assert!(tail < 0.01, "dead stop: {tail}");
    }
}
