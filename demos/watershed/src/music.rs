//! The soundtrack: an original score for WATERSHED, played on gameta's
//! instruments (`song`, `instruments`, `mixer`, `play`).
//!
//! The idea is confluence. Small motifs start alone, the way rain gathers
//! into streams, and join into bigger lines the way streams join into
//! rivers: the bansuri's "spring" (three notes), the kanun's "stream" (a
//! running figure of eighths), the strings' "river" (the two joined, slow).
//! Every voice is legato and in three: 72 BPM in 3/4, no drum kit, no
//! four-on-the-floor.
//!
//! - I, the drop (0-60 s, D Dorian): rain as random glass drops, the
//!   spring alone on the mountain, the stream joining it, then the river
//!   (strings, pizzicato bass, a choir) as the drop reaches the Amazon.
//! - II, the great rivers (60-120 s): one great river every 20 s, each
//!   with the theme in its own voice (fiddle, flute and harp, bansuri and
//!   choir) over the same slow harmony.
//! - III, every river (120-170 s): the basins light one by one, each a
//!   new voice on a pedal A; then the key changes up to E Lydian as every
//!   river on Earth appears, the whole band at once.
//! - IV, never the sea (170-210 s, E Hijaz): oud, ney and darbuka in the
//!   deserts where rivers end in salt; then home to E major for the end.

use engine::clock::{Tempo, TempoMap};
use engine::music::{Score, T, envelope, humanize, onsets};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;

/// The demo's tempo, its bar (3/4) in seconds, and its length in bars.
pub const BPM: f64 = 72.0;
pub const BEAT: f64 = 60.0 / BPM;
pub const BAR: f64 = 3.0 * BEAT;
pub const BARS: f64 = 92.0;
pub const SECONDS: f64 = BARS * BAR;
/// The song's own tempo: a beat is a second, a tick about a millisecond.
const SONG_BPM: f32 = 60.0;

/// Where the acts and the key change fall (bars).
pub const ACT_II: f64 = 24.0;
pub const ACT_III: f64 = 48.0;
pub const EVERY: f64 = 58.0;
pub const ACT_IV: f64 = 68.0;
pub const HOME: f64 = 80.0;
pub const OUTRO: f64 = 84.0;

fn tick(s: f64) -> u32 {
    (s.max(0.0) * f64::from(T)).round() as u32
}

/// The second of `beat` (fractional) of `bar`.
fn at(bar: f64, beat: f64) -> f64 {
    bar * BAR + beat * BEAT
}

// ---------------------------------------------------------------- tracks

const STRINGS: u64 = 1;
const LOW: u64 = 2;
const KANUN: u64 = 3;
const HARP: u64 = 4;
const BANSURI: u64 = 5;
const FLUTE: u64 = 6;
const FIDDLE: u64 = 7;
const CHOIR: u64 = 8;
const BASS: u64 = 9;
const TIMPANI: u64 = 10;
const RAIN: u64 = 11;
const GLASS: u64 = 12;
const BOWL: u64 = 13;
const OUD: u64 = 14;
const NEY: u64 = 15;
const DARBUKA: u64 = 16;
const TAPAN: u64 = 17;
const DRONE: u64 = 18;

/// The tracks: (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 18] = [
    (STRINGS, "strings", "strings", 0.0, 0.75, 0.42, false),
    (LOW, "low strings", "strings", -0.1, 0.6, 0.4, false),
    (KANUN, "kanun", "kanun", -0.3, 0.55, 0.5, false),
    (HARP, "harp", "pluck", 0.35, 0.65, 0.45, false),
    (BANSURI, "bansuri", "bansuri", 0.2, 0.7, 0.45, true),
    (FLUTE, "flute", "flute", -0.2, 0.7, 0.4, true),
    (FIDDLE, "fiddle", "fiddle", 0.15, 0.6, 0.38, true),
    (CHOIR, "choir", "choir", 0.0, 0.85, 0.45, false),
    (BASS, "bass", "upright", 0.0, 0.25, 0.5, true),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.42, false),
    (RAIN, "rain", "struck glass", 0.0, 0.8, 0.32, false),
    (GLASS, "glass", "glass", 0.25, 0.85, 0.3, false),
    (BOWL, "bowl", "bowl", -0.2, 0.85, 0.75, false),
    (OUD, "oud", "oud", -0.25, 0.45, 0.5, true),
    (NEY, "ney", "ney", 0.3, 0.8, 0.4, true),
    (DARBUKA, "darbuka", "struck darbuka", 0.1, 0.35, 0.45, false),
    (TAPAN, "tapan", "tapan", -0.05, 0.4, 0.35, false),
    (DRONE, "drone", "chant", 0.0, 0.7, 0.35, false),
];

fn stroke(inst: &str, word: &str) -> Option<Sound> {
    let k = instruments::Instrument::named(inst)?.drum(word)?;
    Some(Sound::Drum(k))
}

#[derive(Clone, Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: f64, len: f64, midi: i32, loud: f32) {
        self.notes.entry(id).or_default().push(Note {
            at: tick(at),
            len: tick(len).max(1),
            sound: Sound::Pitch(midi as f32),
            loud: (loud * humanize(tick(at), id as u32)).clamp(0.0, 1.0),
        });
    }

    fn hit(&mut self, id: u64, at: f64, sound: Option<Sound>, loud: f32) {
        if let Some(sound) = sound {
            self.notes.entry(id).or_default().push(Note {
                at: tick(at),
                len: tick(0.3),
                sound,
                loud: (loud * humanize(tick(at), id as u32)).clamp(0.0, 1.0),
            });
        }
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }
}

// ---------------------------------------------------------------- modes

/// A mode: its tonic (MIDI) and its seven steps.
#[derive(Clone, Copy)]
struct Mode {
    root: i32,
    steps: [i32; 7],
}

const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const HIJAZ: [i32; 7] = [0, 1, 4, 5, 7, 8, 10];
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

impl Mode {
    /// Degree `d` (0 the tonic, 7 its octave, negative below).
    fn deg(self, d: i32) -> i32 {
        let o = d.div_euclid(7);
        let i = d.rem_euclid(7) as usize;
        self.root + 12 * o + self.steps.get(i).copied().unwrap_or(0)
    }
}

/// The mode at bar `bar`.
fn mode_at(bar: f64) -> Mode {
    if bar < EVERY {
        Mode {
            root: 62,
            steps: DORIAN,
        }
    } else if bar < ACT_IV {
        Mode {
            root: 64,
            steps: LYDIAN,
        }
    } else if bar < HOME {
        Mode {
            root: 64,
            steps: HIJAZ,
        }
    } else {
        Mode {
            root: 64,
            steps: MAJOR,
        }
    }
}

/// The chord (degrees of the mode) under bar `bar`: two bars each.
fn chord_at(bar: f64) -> [i32; 3] {
    let b = bar.floor() as i64;
    let i = (b / 2).rem_euclid(4) as usize;
    let cycle: [[i32; 3]; 4] = if bar < EVERY {
        if (ACT_III..EVERY).contains(&bar) {
            // A pedal on the fifth, gathering for the change.
            [[4, 6, 8], [4, 7, 9], [4, 6, 8], [4, 8, 11]]
        } else {
            // i, IV, VII, i (Dorian: the major fourth).
            [[0, 2, 4], [3, 5, 7], [-1, 1, 3], [0, 2, 4]]
        }
    } else if bar < ACT_IV {
        // I, II, I, vi in Lydian: the raised fourth shines.
        [[0, 2, 4], [1, 3, 5], [0, 2, 4], [-2, 0, 2]]
    } else if bar < HOME {
        [[0, 2, 4], [1, 3, 5], [0, 2, 4], [-1, 1, 3]]
    } else {
        [[0, 2, 4], [3, 5, 7], [4, 6, 8], [0, 2, 4]]
    };
    cycle.get(i).copied().unwrap_or([0, 2, 4])
}

// ---------------------------------------------------------------- motifs

/// The spring: three notes, (beat, beats long, degree), one bar.
const SPRING: [(f64, f64, i32); 3] = [(0.0, 1.0, 7), (1.0, 0.5, 8), (1.5, 1.5, 11)];
/// Its answer, the next bar.
const SPRING_ANSWER: [(f64, f64, i32); 3] = [(0.0, 1.5, 10), (1.5, 0.5, 9), (2.0, 1.0, 7)];
/// The stream: six eighths a bar, two bars (degrees over the chord root).
const STREAM: [[i32; 6]; 2] = [[0, 2, 4, 7, 4, 2], [1, 4, 6, 8, 6, 4]];
/// The river: the spring and the stream joined, slow (beat, beats, degree)
/// over four bars.
const RIVER: [(f64, f64, i32); 8] = [
    (0.0, 2.0, 7),
    (2.0, 1.0, 8),
    (3.0, 3.0, 11),
    (6.0, 1.5, 10),
    (7.5, 1.5, 9),
    (9.0, 1.0, 7),
    (10.0, 1.0, 6),
    (11.0, 1.0, 4),
];

fn spring(p: &mut Parts, id: u64, bar: f64, octave: i32, loud: f32) {
    let m = mode_at(bar);
    let line = if (bar.floor() as i64) % 2 == 0 {
        SPRING
    } else {
        SPRING_ANSWER
    };
    for (b, len, d) in line {
        p.tone(
            id,
            at(bar, b),
            len * BEAT * 0.98,
            m.deg(d) + 12 * octave,
            loud,
        );
    }
}

fn stream(p: &mut Parts, id: u64, bar: f64, octave: i32, loud: f32) {
    let m = mode_at(bar);
    let root = chord_at(bar).first().copied().unwrap_or(0);
    let fig = STREAM
        .get((bar.floor() as usize) % 2)
        .copied()
        .unwrap_or([0; 6]);
    for (k, d) in fig.iter().enumerate() {
        let swell = 1.0 - 0.15 * ((k as f32) - 2.5).abs() / 2.5;
        p.tone(
            id,
            at(bar, k as f64 * 0.5),
            BEAT * 0.9,
            m.deg(root + d) + 12 * octave,
            loud * swell,
        );
    }
}

/// The river theme from `bar` over four bars.
fn river(p: &mut Parts, id: u64, bar: f64, octave: i32, loud: f32) {
    let m = mode_at(bar);
    for (b, len, d) in RIVER {
        p.tone(
            id,
            at(bar, b),
            len * BEAT * 1.02,
            m.deg(d) + 12 * octave,
            loud,
        );
    }
}

/// The chord of `bar`, held two bars by `id` at `octave`.
fn pad(p: &mut Parts, id: u64, bar: f64, octave: i32, loud: f32) {
    let m = mode_at(bar);
    for d in chord_at(bar) {
        p.tone(
            id,
            at(bar, 0.0),
            2.0 * BAR * 0.99,
            m.deg(d) + 12 * octave,
            loud,
        );
    }
}

/// Pizzicato bass: the chord's root on one, its fifth on three.
fn bass(p: &mut Parts, bar: f64, loud: f32) {
    let m = mode_at(bar);
    let r = chord_at(bar).first().copied().unwrap_or(0);
    p.tone(BASS, at(bar, 0.0), BEAT * 1.6, m.deg(r) - 24, loud);
    p.tone(
        BASS,
        at(bar, 2.0),
        BEAT * 0.9,
        m.deg(r + 4) - 24,
        loud * 0.8,
    );
}

/// Harp: the chord rolled up and down in eighths.
fn harp(p: &mut Parts, bar: f64, loud: f32) {
    let m = mode_at(bar);
    let c = chord_at(bar);
    let order = [0usize, 1, 2, 0, 2, 1];
    for (k, &i) in order.iter().enumerate() {
        let d = c.get(i).copied().unwrap_or(0) + if k == 3 { 7 } else { 0 };
        p.tone(
            HARP,
            at(bar, k as f64 * 0.5),
            BEAT * 1.5,
            m.deg(d) + 12,
            loud,
        );
    }
}

/// Rain: glass drops at random moments of the bar, `n` of them.
fn rain(p: &mut Parts, bar: f64, n: u32, loud: f32) {
    let m = mode_at(bar);
    let pent = [0, 1, 2, 4, 5];
    let b = bar as u32;
    for k in 0..n {
        let h = engine::hud::hash(b, k);
        let when = f64::from(h & 0xfff) / 4096.0 * 3.0;
        let d = pent.get(((h >> 12) % 5) as usize).copied().unwrap_or(0)
            + 7 * (1 + ((h >> 16) % 2) as i32);
        let l = loud * (0.5 + 0.5 * ((h >> 20) & 0xff) as f32 / 255.0);
        p.tone(RAIN, at(bar, when), 0.6, m.deg(d), l);
    }
}

/// Timpani on the downbeat, a roll into `bar + 1` when `roll`.
fn timpani(p: &mut Parts, bar: f64, loud: f32, roll: bool) {
    let m = mode_at(bar);
    let r = chord_at(bar).first().copied().unwrap_or(0);
    p.tone(TIMPANI, at(bar, 0.0), BEAT * 2.0, m.deg(r) - 24, loud);
    if roll {
        for k in 0..12 {
            let f = f64::from(k) / 12.0;
            p.tone(
                TIMPANI,
                at(bar, 3.0 * f),
                BEAT * 0.3,
                m.deg(r) - 24,
                loud * (0.3 + 0.7 * f as f32),
            );
        }
    }
}

fn compose() -> Parts {
    let mut p = Parts::default();
    let doum = stroke("struck darbuka", "doum");
    let tek = stroke("struck darbuka", "tek");
    let ka = stroke("struck darbuka", "ka");
    let boom = stroke("tapan", "boom");
    let switch = stroke("tapan", "switch");
    // Bowls ring in each act.
    for bar in [0.0, ACT_II, ACT_III, ACT_IV, OUTRO] {
        p.tone(BOWL, at(bar, 0.0), 8.0, mode_at(bar).deg(0) - 24, 0.85);
    }
    for b in 0..BARS as u32 {
        let bar = f64::from(b);
        let even = b % 2 == 0;
        let m = mode_at(bar);
        match bar {
            // I: the title, rain gathering, the glass holding a fifth.
            x if x < 6.0 => {
                rain(&mut p, bar, 2 + b, 0.5);
                if even {
                    p.tone(GLASS, at(bar, 0.0), 2.0 * BAR, m.deg(7), 0.5);
                    p.tone(GLASS, at(bar, 0.0), 2.0 * BAR, m.deg(11), 0.4);
                }
            }
            // The rain on Mismi, and the spring alone.
            x if x < 12.0 => {
                rain(&mut p, bar, 7, 0.55);
                if b >= 7 {
                    spring(&mut p, BANSURI, bar, 0, 0.6);
                }
                if even {
                    p.tone(LOW, at(bar, 0.0), 2.0 * BAR, m.deg(0) - 12, 0.35);
                }
            }
            // The source: the stream joins the spring.
            x if x < 16.0 => {
                rain(&mut p, bar, 4, 0.45);
                spring(&mut p, BANSURI, bar, 0, 0.6);
                stream(&mut p, KANUN, bar, 0, 0.55);
                if even {
                    pad(&mut p, LOW, bar, -1, 0.35);
                }
            }
            // To the Atlantic: the river, strings and bass, then the choir.
            x if x < ACT_II => {
                stream(&mut p, KANUN, bar, 0, 0.5);
                bass(&mut p, bar, 0.6);
                if even {
                    pad(&mut p, STRINGS, bar, 0, 0.45);
                    pad(&mut p, LOW, bar, -1, 0.4);
                }
                if b % 4 == 0 {
                    river(&mut p, FIDDLE, bar, 0, 0.55);
                }
                if b >= 20 && even {
                    pad(&mut p, CHOIR, bar, 0, 0.5);
                }
                if b == 23 {
                    timpani(&mut p, bar, 0.6, true);
                }
            }
            // II: three great rivers, eight bars each.
            x if x < ACT_III => {
                let k = ((bar - ACT_II) / 8.0).floor() as u32;
                let local = b - ACT_II as u32 - k * 8;
                bass(&mut p, bar, 0.55);
                if even {
                    pad(&mut p, STRINGS, bar, 0, 0.42);
                    pad(&mut p, LOW, bar, -1, 0.4);
                }
                if local == 0 {
                    timpani(&mut p, bar, 0.75, false);
                }
                match k {
                    // The Nile: fiddle and kanun.
                    0 => {
                        stream(&mut p, KANUN, bar, 0, 0.5);
                        if local.is_multiple_of(4) {
                            river(&mut p, FIDDLE, bar, 0, 0.6);
                        }
                    }
                    // The Mississippi: flute and harp.
                    1 => {
                        harp(&mut p, bar, 0.5);
                        if local.is_multiple_of(4) {
                            river(&mut p, FLUTE, bar, 0, 0.55);
                        }
                        if local >= 4 {
                            spring(&mut p, BANSURI, bar, 0, 0.35);
                        }
                    }
                    // The Ganges and Brahmaputra: bansuri, choir, everyone.
                    _ => {
                        stream(&mut p, KANUN, bar, 0, 0.45);
                        harp(&mut p, bar, 0.4);
                        if local.is_multiple_of(4) {
                            river(&mut p, BANSURI, bar, 0, 0.6);
                            river(&mut p, FIDDLE, bar, -1, 0.4);
                        }
                    }
                }
                if local >= 4 && even {
                    pad(&mut p, CHOIR, bar, 0, 0.5);
                }
                if b == ACT_III as u32 - 1 {
                    timpani(&mut p, bar, 0.5, true);
                }
            }
            // III: the basins light one by one: voices enter on a pedal A.
            x if x < EVERY => {
                let n = b - ACT_III as u32;
                p.hit(TAPAN, at(bar, 0.0), boom, 0.5 + 0.04 * n as f32);
                p.hit(TAPAN, at(bar, 2.0), switch, 0.3);
                p.hit(TAPAN, at(bar, 2.5), switch, 0.25);
                if even {
                    pad(&mut p, LOW, bar, -1, 0.42);
                    pad(&mut p, STRINGS, bar, 0, 0.3 + 0.02 * n as f32);
                }
                stream(&mut p, KANUN, bar, 0, 0.4);
                if n >= 2 {
                    harp(&mut p, bar, 0.4);
                }
                if n >= 4 {
                    spring(&mut p, FLUTE, bar, 0, 0.45);
                }
                if n >= 6 {
                    spring(&mut p, BANSURI, bar, -1, 0.4);
                    bass(&mut p, bar, 0.55);
                }
                if n >= 8 && even {
                    pad(&mut p, CHOIR, bar, 0, 0.45);
                }
                if b == EVERY as u32 - 1 {
                    timpani(&mut p, bar, 0.8, true);
                }
            }
            // Every river on Earth: E Lydian, the whole band.
            x if x < ACT_IV => {
                let n = b - EVERY as u32;
                p.hit(TAPAN, at(bar, 0.0), boom, 0.7);
                p.hit(TAPAN, at(bar, 1.5), switch, 0.3);
                p.hit(TAPAN, at(bar, 2.0), switch, 0.35);
                p.hit(TAPAN, at(bar, 2.5), switch, 0.3);
                bass(&mut p, bar, 0.65);
                stream(&mut p, KANUN, bar, 0, 0.5);
                harp(&mut p, bar, 0.45);
                if even {
                    pad(&mut p, STRINGS, bar, 0, 0.5);
                    pad(&mut p, LOW, bar, -1, 0.45);
                    pad(&mut p, CHOIR, bar, 0, 0.55);
                    timpani(&mut p, bar, 0.6, false);
                }
                if n.is_multiple_of(4) && n + 4 <= (ACT_IV - EVERY) as u32 {
                    river(&mut p, FLUTE, bar, 0, 0.6);
                    river(&mut p, FIDDLE, bar, 0, 0.5);
                    river(&mut p, BANSURI, bar, -1, 0.45);
                }
                rain(&mut p, bar, 3, 0.35);
            }
            // IV: the inland rivers, Hijaz on E.
            x if x < HOME => {
                let n = b - ACT_IV as u32;
                if even {
                    p.tone(DRONE, at(bar, 0.0), 2.0 * BAR, m.deg(0) - 12, 0.45);
                    p.tone(DRONE, at(bar, 0.0), 2.0 * BAR, m.deg(4) - 12, 0.3);
                }
                if n >= 1 {
                    p.hit(DARBUKA, at(bar, 0.0), doum, 0.7);
                    p.hit(DARBUKA, at(bar, 1.0), tek, 0.45);
                    p.hit(DARBUKA, at(bar, 1.5), ka, 0.3);
                    p.hit(DARBUKA, at(bar, 2.0), doum, 0.5);
                    p.hit(DARBUKA, at(bar, 2.5), tek, 0.4);
                }
                // The oud sings the spring and the stream in Hijaz.
                if n.is_multiple_of(2) {
                    spring(&mut p, OUD, bar, -1, 0.6);
                } else {
                    stream(&mut p, OUD, bar, -1, 0.45);
                }
                if n >= 4 && n.is_multiple_of(4) {
                    river(&mut p, NEY, bar, 0, 0.5);
                }
                if n >= 6 {
                    stream(&mut p, KANUN, bar, 0, 0.4);
                }
                if n >= 8 && even {
                    pad(&mut p, STRINGS, bar, -1, 0.35);
                }
            }
            // Home: E major, the river once more.
            x if x < OUTRO => {
                bass(&mut p, bar, 0.55);
                harp(&mut p, bar, 0.45);
                stream(&mut p, KANUN, bar, 0, 0.4);
                if even {
                    pad(&mut p, STRINGS, bar, 0, 0.5);
                    pad(&mut p, CHOIR, bar, 0, 0.5);
                    pad(&mut p, LOW, bar, -1, 0.42);
                }
                if b == HOME as u32 {
                    river(&mut p, FIDDLE, bar, 0, 0.6);
                    river(&mut p, FLUTE, bar, 1, 0.4);
                    timpani(&mut p, bar, 0.7, false);
                }
            }
            // The end: the spring alone again, the rain thinning to nothing.
            _ => {
                let n = b - OUTRO as u32;
                rain(&mut p, bar, 5u32.saturating_sub(n / 2), 0.4);
                if n < 6 {
                    harp(&mut p, bar, 0.35 - 0.04 * n as f32);
                }
                if even && n < 6 {
                    pad(&mut p, STRINGS, bar, 0, 0.4);
                }
                if n == 0 || n == 4 {
                    river(&mut p, BANSURI, bar, 0, 0.5);
                }
                if n == 6 {
                    p.tone(STRINGS, at(bar, 0.0), 2.0 * BAR, m.deg(0), 0.4);
                    p.tone(STRINGS, at(bar, 0.0), 2.0 * BAR, m.deg(4), 0.35);
                    p.tone(LOW, at(bar, 0.0), 2.0 * BAR, m.deg(0) - 12, 0.4);
                    p.tone(HARP, at(bar, 0.0), 2.0, m.deg(7), 0.4);
                }
            }
        }
    }
    // Nothing sounds past the end.
    let end = tick(SECONDS - 0.05);
    for part in p.notes.values_mut() {
        part.retain(|n| n.at < end && n.loud > 0.0);
        for n in part.iter_mut() {
            n.len = n.len.min(end - n.at);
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
    let bars = (SECONDS / 4.0).ceil() as u32;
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
            echo: 0.2,
            level: 1.15,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures: envelopes, 1 on
/// a note's onset and decaying: `kick` the timpani, bass and drums;
/// `lead` the melodies; `drone` the strings and choir; `rain` the glass drops
/// and the harp.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub lead: f32,
    pub drone: f32,
    pub rain: f32,
}

struct Events {
    kick: Vec<f64>,
    lead: Vec<f64>,
    drone: Vec<f64>,
    rain: Vec<f64>,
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
        Events {
            kick: of(&[TIMPANI, BASS, DARBUKA, TAPAN]),
            lead: of(&[BANSURI, FLUTE, FIDDLE, OUD, NEY]),
            drone: of(&[STRINGS, CHOIR, LOW, DRONE, BOWL]),
            rain: of(&[RAIN, HARP, KANUN]),
        }
    })
}

/// The pulse at `t` seconds.
pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 6.0),
        lead: envelope(&e.lead, t, 3.0),
        drone: envelope(&e.drone, t, 1.2),
        rain: envelope(&e.rain, t, 8.0),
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
        SECONDS / 4.0
    }

    /// Every river on Earth (eight bars of E Lydian), in song bars.
    fn groove(&self) -> (f64, f64) {
        (at(EVERY, 0.0) / 4.0, at(EVERY + 8.0, 0.0) / 4.0)
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    /// A fade in, and out over the last two bars.
    fn gain(&self, beat: f64) -> f32 {
        let t = beat;
        let in_ = (t / 1.5).clamp(0.0, 1.0);
        let out = ((SECONDS - t) / (2.0 * BAR)).clamp(0.0, 1.0);
        (in_ * out) as f32
    }

    fn tempo(&self) -> TempoMap {
        TempoMap {
            tempos: vec![Tempo {
                bar: 0.0,
                bpm: BPM,
                beats: 3.0,
            }],
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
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

    #[test]
    fn the_length_and_the_clock_agree() {
        assert!((engine::music::length(&Music) - SECONDS).abs() < 1e-9);
        let c = Music.tempo().clock(at(10.0, 2.0));
        assert!(
            (c.bar - 10.0 - 2.0 / 3.0).abs() < 1e-9 && (c.beat - 2.0).abs() < 1e-9,
            "{c:?}"
        );
        assert!((150.0..=240.0).contains(&SECONDS));
    }

    /// D Dorian, then E Lydian from the key change, E Hijaz in the
    /// deserts, E major at the end.
    #[test]
    fn the_modes_and_the_key_change() {
        let tonal = [
            STRINGS, LOW, KANUN, HARP, BANSURI, FLUTE, FIDDLE, CHOIR, BASS, RAIN, OUD, NEY,
        ];
        let check = |a: f64, b: f64, root: i32, steps: [i32; 7]| {
            let c = classes(&tonal, at(a, 0.0), at(b, 0.0));
            assert!(!c.is_empty());
            let set: Vec<i32> = steps.iter().map(|s| (root + s).rem_euclid(12)).collect();
            for k in c {
                assert!(set.contains(&k), "bars {a}-{b}: {k} outside {set:?}");
            }
        };
        check(0.0, EVERY, 2, DORIAN);
        check(EVERY, ACT_IV, 4, LYDIAN);
        check(ACT_IV, HOME, 4, HIJAZ);
        check(HOME, BARS, 4, MAJOR);
        assert!(
            classes(&[STRINGS, CHOIR], at(EVERY, 0.0), at(ACT_IV, 0.0)).contains(&10),
            "the Lydian fourth A#"
        );
    }

    /// Voices join: the first act's motifs enter one after another.
    #[test]
    fn the_streams_join() {
        let first = |id: u64| {
            parts()
                .of(id)
                .first()
                .map(|n| f64::from(n.at) / f64::from(T))
                .unwrap()
        };
        assert!(first(RAIN) < first(BANSURI));
        assert!(first(BANSURI) < first(KANUN));
        assert!(first(KANUN) < first(FIDDLE));
        assert!(first(FIDDLE) <= first(CHOIR));
    }

    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, ..) in TRACKS {
            let Some(onset) = parts()
                .of(id)
                .first()
                .map(|n| f64::from(n.at) / f64::from(T))
            else {
                quiet.push((id, 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            seq.seek((onset - 0.02).max(0.0));
            let mut buf = vec![0.0f32; (SR * 3.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = rms(&buf);
            println!("track {id} at {onset:.1} s: rms {level:.4}");
            if level < 0.002 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The whole song: below clipping, the key change the loudest stretch.
    #[test]
    fn whole_song_levels() {
        let buf = render(0.0, SECONDS);
        let s = |a: f64, b: f64| {
            let i = |x: f64| ((x * f64::from(SR)) as usize * 2).min(buf.len());
            rms(buf.get(i(a)..i(b)).unwrap_or(&[]))
        };
        let top = peak(&buf);
        println!("peak {top:.3}");
        let mut t = 0.0;
        while t < SECONDS {
            println!("{t:5.0}  {:.4}", s(t, t + 10.0));
            t += 10.0;
        }
        assert!(top < 0.98, "peak {top}");
        let every = s(at(EVERY, 0.0), at(ACT_IV, 0.0));
        assert!(
            every > s(0.0, at(12.0, 0.0)) * 1.5,
            "the world's rivers swell"
        );
        assert!(every > s(at(ACT_IV, 0.0), at(HOME, 0.0)));
    }

    #[test]
    fn pulse_stays_in_range() {
        let mut t = 0.0;
        while t < SECONDS {
            let q = pulse(t);
            for v in [q.kick, q.lead, q.drone, q.rain] {
                assert!((0.0..=1.0).contains(&v));
            }
            t += 0.37;
        }
    }
}
