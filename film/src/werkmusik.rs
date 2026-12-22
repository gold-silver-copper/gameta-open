//! DAS WERK's score: one long piece on the film's 125 bpm grid, a different
//! sound world per act, one theme through all of it.
//!
//! The theme (in scale degrees, so each act's mode colours it):
//! `1 5 4 3 2 | 3 4 5 7 6 | 5 4 3 | 2 3 7, 1`, four bars. The clockwork
//! hears only its first two bars on a celesta; the steam engines blare it
//! in Phrygian on brass; the sky sings it in Lydian at half speed; the war
//! plays it in harmonic minor on horns and brass; zero hour has single
//! notes of it; the computers run its eighteen notes as a sixteenth-note
//! sequence that slides against the bar; the return plays it whole and in
//! major, over everything at once, and thins back to the music box and a
//! last tick.
//!
//! Every act's music is written bar by bar into events; an act's first
//! bars fade in while the act before plays two bars past its end, fading
//! out (the crossfade), and a riser or a fill leads into every lift.

mod orchestra;
mod synth;

use crate::score::Mood;
use synth::{Ev, Kind, Synth};

/// A shot as the score sees it: its length in bars of the film's tempo,
/// its act's musical style (the film's `style` field) and its mood.
pub struct Shot {
    pub bars: u32,
    pub style: String,
    pub mood: Mood,
}

/// Starts the score on `out`; what it returns keeps it playing.
pub fn play(out: &::synth::play::Out, bpm: f32, shots: Vec<Shot>) -> Box<dyn std::any::Any> {
    Box::new(out.music(Werk::new(bpm, &shots)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Uhrwerk,
    Dampf,
    Himmel,
    Krieg,
    Null,
    Rechnen,
    Rueckkehr,
}

impl Style {
    fn of(s: &str) -> Style {
        match s.trim().to_lowercase().as_str() {
            "dampf" | "steam" => Style::Dampf,
            "himmel" | "luft" | "flight" => Style::Himmel,
            "krieg" | "war" => Style::Krieg,
            "null" | "stunde" | "zero" => Style::Null,
            "rechnen" | "rechen" | "computing" => Style::Rechnen,
            "rueckkehr" | "rückkehr" | "return" => Style::Rueckkehr,
            _ => Style::Uhrwerk,
        }
    }
}

/// How hard a mood drives, 0..1.
fn energy(m: Mood) -> f32 {
    match m {
        Mood::Lament => 0.1,
        Mood::Clock => 0.25,
        Mood::Dawn => 0.3,
        Mood::Elegy | Mood::Morning => 0.45,
        Mood::Requiem => 0.5,
        Mood::March => 0.75,
        Mood::Battle | Mood::Triumph => 1.0,
    }
}

const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const HARMONIC: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
const AEOLIAN: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The theme: (scale degree from 0, beats). Four bars of 4/4.
const THEME: [(i32, f32); 18] = [
    (0, 1.0),
    (4, 0.5),
    (3, 0.5),
    (2, 1.0),
    (1, 1.0),
    (2, 0.5),
    (3, 0.5),
    (4, 1.0),
    (6, 1.5),
    (5, 0.5),
    (4, 2.0),
    (3, 1.0),
    (2, 1.0),
    (1, 1.0),
    (2, 1.0),
    (-1, 1.0),
    (0, 1.0),
    (0, 0.0),
];

/// The theme's notes as (beat from its top, beats, degree); 16 beats long.
fn theme() -> impl Iterator<Item = (f32, f32, i32)> {
    let mut t = 0.0;
    THEME.iter().filter(|n| n.1 > 0.0).map(move |&(d, len)| {
        let at = t;
        t += len;
        (at, len, d)
    })
}

/// A scale degree (any octave) as a MIDI pitch over `tonic`.
fn deg(scale: &[i32; 7], tonic: f32, d: i32) -> f32 {
    let oct = d.div_euclid(7);
    let step = scale.get(d.rem_euclid(7) as usize).copied().unwrap_or(0);
    tonic + (12 * oct + step) as f32
}

/// One style's key: its mode, tonic, and the chord roots it walks (degrees).
struct Key {
    scale: [i32; 7],
    tonic: f32,
    prog: [i32; 4],
}

fn key(s: Style) -> Key {
    match s {
        Style::Uhrwerk => Key {
            scale: DORIAN,
            tonic: 57.0,
            prog: [0, 3, 0, 6],
        },
        Style::Dampf => Key {
            scale: PHRYGIAN,
            tonic: 52.0,
            prog: [0, 1, 0, 6],
        },
        Style::Himmel => Key {
            scale: LYDIAN,
            tonic: 50.0,
            prog: [0, 1, 4, 5],
        },
        Style::Krieg => Key {
            scale: HARMONIC,
            tonic: 50.0,
            prog: [0, 5, 3, 4],
        },
        Style::Null => Key {
            scale: AEOLIAN,
            tonic: 50.0,
            prog: [0, 0, 0, 0],
        },
        Style::Rechnen => Key {
            scale: DORIAN,
            tonic: 57.0,
            prog: [0, 6, 5, 6],
        },
        Style::Rueckkehr => Key {
            scale: MAJOR,
            tonic: 50.0,
            prog: [0, 5, 3, 4],
        },
    }
}

/// Where a bar sits.
#[derive(Clone, Copy)]
struct Ctx {
    style: Style,
    mood: Mood,
    /// The bar's first beat from the top.
    at: f64,
    /// The bar in its act, from 0.
    b: u32,
    /// The bar in its shot, and the shot's bars.
    s: u32,
    n: u32,
    e: f32,
    /// Its last bar: the next shot drives harder (or is another act).
    lift: bool,
    /// Its last bar, and the next shot is in the same act.
    last: bool,
    /// In the score's last shot.
    end: bool,
}

impl Ctx {
    fn rise(&self) -> f32 {
        (self.s as f32 + 1.0) / self.n.max(1) as f32
    }
}

/// Writes events, faded by where the act starts and ends.
struct W {
    evs: Vec<Ev>,
    orch: orchestra::Parts,
    start: f64,
    end: f64,
    fade_in: bool,
}

const FADE_IN: f64 = 6.0;
const FADE_OUT: f64 = 8.0;

impl W {
    fn gain(&self, beat: f64) -> f32 {
        let mut g = 1.0;
        if self.fade_in {
            let x = ((beat - self.start) / FADE_IN).clamp(0.0, 1.0);
            g *= x * x * (3.0 - 2.0 * x);
        }
        if beat >= self.end {
            g *= (1.0 - (beat - self.end) / FADE_OUT).clamp(0.0, 1.0);
        }
        g as f32
    }

    #[allow(clippy::too_many_arguments)]
    fn ev(&mut self, beat: f64, len: f32, kind: Kind, pitch: f32, vel: f32, pan: f32, verb: f32) {
        let vel = vel * self.gain(beat);
        if vel > 0.001 {
            self.evs.push(Ev {
                beat,
                len,
                kind,
                pitch,
                vel,
                pan,
                verb,
            });
        }
    }

    fn orch(&mut self, part: usize, beat: f64, len: f32, pitch: f32, loud: f32) {
        let loud = loud * self.gain(beat);
        if loud > 0.001 {
            self.orch.note(part, beat, len, pitch, loud);
        }
    }

    fn drum(&mut self, beat: f64, word: &str, loud: f32) {
        let loud = loud * self.gain(beat);
        if loud > 0.001 {
            self.orch.drum(beat, word, loud);
        }
    }
}

/// A cheap fixed hash for patterns that look irregular but repeat.
fn hash(k: u32) -> u32 {
    let mut x = k.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^ (x >> 12)
}

fn chord(k: &Key, b: u32) -> i32 {
    k.prog.get((b % 4) as usize).copied().unwrap_or(0)
}

/// The clock: tick and tock on the beats.
fn ticks(w: &mut W, c: &Ctx, vel: f32, escapement: bool) {
    for beat in 0..4u32 {
        let at = c.at + f64::from(beat);
        w.ev(
            at,
            0.1,
            Kind::Tick,
            if beat.is_multiple_of(2) { 98.0 } else { 93.0 },
            vel,
            if beat.is_multiple_of(2) { -0.3 } else { 0.3 },
            0.2,
        );
        if escapement {
            w.ev(at + 0.5, 0.1, Kind::Tick, 105.0, vel * 0.3, 0.0, 0.1);
            w.ev(at + 0.53, 0.1, Kind::Tick, 108.0, vel * 0.2, 0.1, 0.1);
        }
    }
}

/// The interlocking clockwork figure, twelve eighths long against the bar's eight.
const FIGURE: [i32; 12] = [0, 2, 4, 7, 4, 2, 1, 4, 6, 4, 2, 4];

fn music_box(w: &mut W, c: &Ctx, k: &Key, vel: f32, voices: u32) {
    let root = chord(k, c.b);
    for step in 0..8u32 {
        let i = c.b * 8 + step;
        let at = c.at + f64::from(step) * 0.5;
        let d = FIGURE.get((i % 12) as usize).copied().unwrap_or(0);
        w.ev(
            at,
            0.5,
            Kind::MusicBox,
            deg(&k.scale, k.tonic + 24.0, d),
            vel,
            0.45,
            0.45,
        );
        if voices >= 2 {
            // The second voice slips one eighth further every four bars.
            let shift = c.b / 4 + 3;
            let d = FIGURE
                .get(((i + shift) % 12) as usize)
                .copied()
                .unwrap_or(0)
                + root;
            w.ev(
                at + 0.25,
                0.5,
                Kind::Harpsi,
                deg(&k.scale, k.tonic, d),
                vel * 0.8,
                -0.45,
                0.3,
            );
        }
        if voices >= 3 && step % 2 == 1 {
            const FIVE: [i32; 5] = [0, 4, 2, 4, 7];
            let d = FIVE
                .get(((c.b * 4 + step / 2) % 5) as usize)
                .copied()
                .unwrap_or(0)
                + root;
            w.ev(
                at + 0.25,
                0.25,
                Kind::Pluck,
                deg(&k.scale, k.tonic + 12.0, d),
                vel * 0.7,
                0.1,
                0.3,
            );
        }
    }
}

/// The theme's bar `bar` (0..3), `stretch` times slower, at `tonic`.
#[allow(clippy::too_many_arguments)]
fn theme_bar(
    w: &mut W,
    at: f64,
    bar: u32,
    stretch: f32,
    k: &Key,
    tonic: f32,
    kind: Kind,
    vel: f32,
    pan: f32,
    verb: f32,
) {
    let from = bar as f32 * 4.0 / stretch;
    for (t, len, d) in theme() {
        if t >= from && t < from + 4.0 / stretch {
            let beat = at + f64::from((t - from) * stretch);
            w.ev(
                beat,
                len * stretch * 0.95,
                kind,
                deg(&k.scale, tonic, d),
                vel * if t == from { 1.1 } else { 1.0 },
                pan,
                verb,
            );
        }
    }
}

fn uhrwerk(w: &mut W, c: &Ctx) {
    let k = key(Style::Uhrwerk);
    let e = c.e;
    ticks(
        w,
        c,
        if c.mood == Mood::Clock { 0.7 } else { 0.5 },
        e >= 0.2,
    );
    let voices = if e < 0.2 {
        1
    } else if e < 0.45 {
        2
    } else {
        3
    };
    if e >= 0.2 || c.b.is_multiple_of(2) {
        music_box(w, c, &k, 0.3 + 0.1 * e, if c.b < 2 { 1 } else { voices });
    }
    let root = chord(&k, c.b);
    if e >= 0.3 {
        w.ev(
            c.at,
            2.0,
            Kind::Harpsi,
            deg(&k.scale, k.tonic - 12.0, root),
            0.5,
            -0.1,
            0.2,
        );
        w.ev(
            c.at + 2.0,
            2.0,
            Kind::Harpsi,
            deg(&k.scale, k.tonic - 12.0, root + 4),
            0.4,
            -0.1,
            0.2,
        );
    }
    // The theme, small: its first two bars, every other four bars.
    let cyc = c.b % 8;
    let full = matches!(c.mood, Mood::Morning | Mood::Triumph);
    if cyc >= 4 && (cyc < 6 || full) {
        theme_bar(
            w,
            c.at,
            cyc - 4,
            1.0,
            &k,
            k.tonic + 24.0,
            Kind::Celesta,
            0.45,
            0.0,
            0.5,
        );
    }
    if c.lift {
        // A celesta run up into the change.
        for i in 0..8 {
            w.ev(
                c.at + 2.0 + f64::from(i) * 0.25,
                0.25,
                Kind::Celesta,
                deg(&k.scale, k.tonic + 12.0, i + 2),
                0.2 + 0.04 * i as f32,
                0.2,
                0.5,
            );
        }
    } else if c.last {
        for i in 0..4 {
            w.ev(
                c.at + 3.0 + f64::from(i) * 0.25,
                0.25,
                Kind::MusicBox,
                deg(&k.scale, k.tonic + 24.0, 7 - i),
                0.3,
                -0.2,
                0.4,
            );
        }
    }
}

fn dampf(w: &mut W, c: &Ctx) {
    let k = key(Style::Dampf);
    let e = c.e;
    let root = chord(&k, c.b);
    // The ostinato: a seven-sixteenth cell running across the bar lines.
    const CELL: [i32; 7] = [0, 0, 7, 0, 1, 0, 3];
    for step in 0..16u32 {
        let i = c.b * 16 + step;
        let at = c.at + f64::from(step) * 0.25;
        let g = i % 7;
        let d = CELL.get(g as usize).copied().unwrap_or(0) + root;
        if e >= 0.2 || g == 0 {
            w.ev(
                at,
                0.2,
                Kind::Bass,
                deg(&k.scale, k.tonic - 24.0, d),
                if g == 0 { 0.75 } else { 0.45 },
                0.0,
                0.05,
            );
        }
        // Hammers in fives.
        if e >= 0.3 && i.is_multiple_of(5) {
            let d = [0, 2, 4, 1]
                .get(((i / 5) % 4) as usize)
                .copied()
                .unwrap_or(0)
                + root;
            w.ev(
                at,
                0.5,
                Kind::Metal,
                deg(&k.scale, k.tonic + 12.0, d),
                0.22 + 0.1 * e,
                if (i / 5).is_multiple_of(2) { -0.5 } else { 0.5 },
                0.35,
            );
        }
        // Pistons.
        let kick = matches!(step, 0 | 8 | 10) || (e >= 0.7 && step == 6);
        if kick && e >= 0.25 {
            w.ev(at, 0.5, Kind::Kick, 36.0, 0.9, 0.0, 0.05);
        }
        if e >= 0.25 && matches!(step, 4 | 12) {
            w.ev(at, 0.5, Kind::Snare, 50.0, 0.7, 0.05, 0.2);
            w.ev(at, 0.5, Kind::Metal, 81.0, 0.12, 0.2, 0.2);
        }
        if e >= 0.45 && (step.is_multiple_of(2) || e >= 0.75) && step % 4 != 0 {
            w.ev(
                at,
                0.2,
                Kind::Hat,
                90.0,
                if step.is_multiple_of(2) { 0.3 } else { 0.18 },
                0.3,
                0.05,
            );
        }
    }
    // Steam.
    if e > 0.2 {
        w.ev(c.at + 3.5, 0.5, Kind::Hiss, 90.0, 0.35, -0.4, 0.3);
    }
    if e >= 0.75 && c.b % 2 == 1 {
        w.ev(c.at + 1.5, 0.4, Kind::Hiss, 90.0, 0.3, 0.4, 0.3);
    }
    // The theme on brass, every other four bars (every bar when driving hard).
    if e >= 0.4 && ((c.b / 4) % 2 == 1 || e >= 0.75) {
        theme_bar(
            w,
            c.at,
            c.b % 4,
            1.0,
            &k,
            k.tonic + 12.0,
            Kind::Brass,
            0.45,
            -0.15,
            0.3,
        );
        if e >= 0.95 {
            theme_bar(
                w,
                c.at,
                c.b % 4,
                1.0,
                &k,
                k.tonic + 5.0,
                Kind::Brass,
                0.3,
                0.2,
                0.3,
            );
        }
    }
    if c.lift {
        w.ev(c.at, 4.0, Kind::Riser, 60.0, 0.25, 0.0, 0.4);
        for i in 0..8 {
            w.ev(
                c.at + 2.0 + f64::from(i) * 0.25,
                0.25,
                Kind::Snare,
                50.0,
                0.25 + 0.07 * i as f32,
                0.0,
                0.2,
            );
        }
    } else if c.last {
        for i in 0..4 {
            w.ev(
                c.at + 3.0 + f64::from(i) * 0.25,
                0.25,
                Kind::Metal,
                70.0 + 3.0 * i as f32,
                0.3,
                -0.3 + 0.2 * i as f32,
                0.3,
            );
        }
    }
    if c.s == 0 && c.b > 0 && e >= 0.5 {
        w.ev(c.at, 1.0, Kind::Metal, 52.0, 0.5, 0.0, 0.5);
    }
}

fn himmel(w: &mut W, c: &Ctx) {
    let k = key(Style::Himmel);
    let e = c.e;
    let root = k.prog.get(((c.b / 2) % 4) as usize).copied().unwrap_or(0);
    if c.b.is_multiple_of(2) {
        for (i, d) in [0, 2, 4, 7].into_iter().enumerate() {
            let pan = -0.6 + 0.4 * i as f32;
            w.ev(
                c.at,
                7.8,
                Kind::Pad,
                deg(&k.scale, k.tonic, root + d),
                0.16,
                pan,
                0.6,
            );
        }
        w.ev(
            c.at,
            7.8,
            Kind::Tone,
            deg(&k.scale, k.tonic - 24.0, root),
            0.3,
            0.0,
            0.1,
        );
        if e >= 0.25 {
            w.ev(
                c.at,
                7.8,
                Kind::Vox,
                deg(&k.scale, k.tonic + 12.0, root + 4),
                0.18,
                -0.4,
                0.7,
            );
            w.ev(
                c.at + 0.5,
                7.3,
                Kind::Vox,
                deg(&k.scale, k.tonic + 12.0, root + 9),
                0.14,
                0.4,
                0.7,
            );
        }
    }
    if c.b.is_multiple_of(4) {
        w.ev(
            c.at,
            16.0,
            Kind::Wind,
            68.0 + (c.b % 3) as f32 * 4.0,
            0.35,
            0.0,
            0.5,
        );
    }
    // The theme at half speed: eight bars.
    if e >= 0.25 {
        let half = c.b % 8;
        theme_half(w, c.at, half, &k, k.tonic + 24.0, Kind::Lead, 0.3 + 0.1 * e);
    }
    // Half-time drums.
    if e >= 0.45 {
        w.ev(c.at, 0.5, Kind::Kick, 36.0, 0.6, 0.0, 0.1);
        w.ev(c.at + 2.0, 0.5, Kind::Snare, 52.0, 0.35, 0.0, 0.6);
        if e >= 0.7 {
            for i in 0..8 {
                w.ev(
                    c.at + f64::from(i) * 0.5,
                    0.2,
                    Kind::Hat,
                    90.0,
                    0.12,
                    0.4,
                    0.2,
                );
            }
            w.ev(c.at + 2.5, 0.5, Kind::Kick, 36.0, 0.4, 0.0, 0.1);
        }
    }
    if c.lift {
        w.ev(c.at, 4.0, Kind::Riser, 60.0, 0.22, 0.0, 0.6);
    }
}

/// The theme at half speed: bar `half` (0..7) of its eight.
fn theme_half(w: &mut W, at: f64, half: u32, k: &Key, tonic: f32, kind: Kind, vel: f32) {
    let from = half as f32 * 2.0;
    for (t, len, d) in theme() {
        if t >= from && t < from + 2.0 {
            w.ev(
                at + f64::from((t - from) * 2.0),
                len * 2.0 * 0.97,
                kind,
                deg(&k.scale, tonic, d),
                vel,
                0.1,
                0.6,
            );
        }
    }
}

fn krieg(w: &mut W, c: &Ctx) {
    use orchestra::{BRASS, CHOIR, HORN, LOW, STRINGS, TIMP};
    let k = key(Style::Krieg);
    let e = c.e;
    let root = chord(&k, c.b);
    let mood = c.mood;
    let slow = matches!(mood, Mood::Lament | Mood::Requiem | Mood::Morning);
    // The strings' chord, open-voiced, a bar long.
    let loud = 0.3 + 0.3 * e + 0.1 * c.rise();
    for d in [0, 4, 9, 7 + 7] {
        w.orch(STRINGS, c.at, 4.0, deg(&k.scale, k.tonic, root + d), loud);
    }
    w.orch(LOW, c.at, 4.0, deg(&k.scale, k.tonic - 24.0, root), 0.55);
    w.ev(
        c.at,
        4.0,
        Kind::Tone,
        deg(&k.scale, k.tonic - 24.0, root),
        0.12,
        0.0,
        0.0,
    );
    if slow {
        for d in [0, 2, 4] {
            w.orch(
                CHOIR,
                c.at,
                4.0,
                deg(&k.scale, k.tonic, root + d),
                0.3 + 0.2 * e,
            );
        }
        let half = c.b % 8;
        let from = half as f32 * 2.0;
        for (t, len, d) in theme() {
            if t >= from && t < from + 2.0 {
                w.orch(
                    HORN,
                    c.at + f64::from((t - from) * 2.0),
                    len * 2.0,
                    deg(&k.scale, k.tonic, d),
                    0.5,
                );
            }
        }
        if c.b.is_multiple_of(2) {
            w.orch(TIMP, c.at, 2.0, deg(&k.scale, 38.0, 0), 0.3);
        }
    } else {
        // The theme, low and grave on the horns; in battle the brass too.
        let tbar = c.b % 4;
        let from = tbar as f32 * 4.0;
        for (t, len, d) in theme() {
            if t >= from && t < from + 4.0 {
                let at = c.at + f64::from(t - from);
                w.orch(HORN, at, len, deg(&k.scale, k.tonic, d), 0.55);
                if e >= 0.7 {
                    w.orch(
                        BRASS,
                        at,
                        len,
                        deg(&k.scale, k.tonic - 12.0, d),
                        0.5 + 0.2 * e,
                    );
                }
            }
        }
        // Timpani: 3+3+2 eighths in battle, beats one and three otherwise.
        let t0 = deg(&k.scale, 38.0, 0);
        if e >= 0.95 {
            for (i, x) in [0.0, 1.5, 3.0].into_iter().enumerate() {
                w.orch(TIMP, c.at + x, 0.5, if i == 2 { t0 + 7.0 } else { t0 }, 0.7);
            }
            for x in [0.5, 2.0, 3.5] {
                w.orch(TIMP, c.at + x, 0.5, t0, 0.35);
            }
            for d in [0, 2, 4] {
                w.orch(
                    BRASS,
                    c.at + 2.5,
                    0.5,
                    deg(&k.scale, k.tonic, root + d),
                    0.55,
                );
            }
        } else {
            w.orch(TIMP, c.at, 1.0, t0, 0.5);
            w.orch(TIMP, c.at + 2.0, 1.0, t0 + 7.0, 0.3);
        }
        if e >= 0.7 {
            for beat in 0..4u32 {
                let at = c.at + f64::from(beat);
                w.drum(at, "k", if beat.is_multiple_of(2) { 0.6 } else { 0.35 });
                if beat % 2 == 1 {
                    w.drum(at, "s", 0.5);
                }
                if beat == 3 {
                    for s in 1..4 {
                        w.drum(at + f64::from(s) * 0.25, "s", 0.2 + 0.08 * s as f32);
                    }
                }
            }
        }
    }
    if c.lift || c.last {
        // A timpani roll into the change.
        let strokes = if c.lift { 16 } else { 8 };
        let span = if c.lift { 4.0 } else { 2.0 };
        for s in 0..strokes {
            let x = f64::from(s) * span / f64::from(strokes);
            w.orch(
                TIMP,
                c.at + 4.0 - span + x,
                0.25,
                38.0,
                0.15 + 0.5 * s as f32 / strokes as f32,
            );
        }
    }
    if c.s == 0 && c.b > 0 && e >= 0.5 {
        w.drum(c.at, "cr", 0.35);
    }
}

fn null(w: &mut W, c: &Ctx) {
    let k = key(Style::Null);
    if c.s == 0 {
        w.ev(
            c.at,
            c.n as f32 * 4.0 - 0.5,
            Kind::Tone,
            k.tonic,
            0.14,
            0.0,
            0.3,
        );
    }
    let bell_every = if c.e < 0.2 { 8 } else { 4 };
    if c.b.is_multiple_of(bell_every) {
        w.ev(c.at, 8.0, Kind::Bell, k.tonic + 26.0, 0.16, 0.5, 0.95);
    }
    // The theme in fragments: two of its notes, now and then.
    if c.b % 4 == 2 {
        let j = (c.b / 4) % 4;
        let notes = theme().skip_while(|n| n.0 < j as f32 * 4.0).take(2);
        let mut x = 0.0;
        for (_, len, d) in notes {
            w.ev(
                c.at + x,
                len * 2.0,
                Kind::MusicBox,
                deg(&k.scale, k.tonic + 24.0, d),
                0.25,
                -0.2,
                0.8,
            );
            x += f64::from(len) * 2.0;
        }
    }
    for beat in 0..4u32 {
        w.ev(
            c.at + f64::from(beat),
            0.1,
            Kind::Tick,
            if beat.is_multiple_of(2) { 98.0 } else { 93.0 },
            0.35,
            0.0,
            0.5,
        );
    }
}

fn motorik(w: &mut W, c: &Ctx, lvl: f32, gain: f32) {
    for step in 0..16u32 {
        let at = c.at + f64::from(step) * 0.25;
        if matches!(step, 0 | 8 | 10) {
            w.ev(at, 0.5, Kind::Kick, 36.0, 0.85 * gain, 0.0, 0.05);
        }
        if matches!(step, 4 | 12) {
            w.ev(at, 0.5, Kind::Snare, 52.0, 0.55 * gain, 0.0, 0.15);
        }
        if step.is_multiple_of(2) || lvl > 0.6 {
            w.ev(
                at,
                0.2,
                Kind::Hat,
                90.0,
                if step.is_multiple_of(2) { 0.25 } else { 0.12 } * gain,
                0.35,
                0.05,
            );
        }
    }
}

/// The theme run as a sequence: its eighteen notes as sixteenths, sliding against the bar.
fn sequence(w: &mut W, c: &Ctx, k: &Key, tonic: f32, vel: f32, every: u32) {
    let notes: Vec<i32> = theme().map(|n| n.2).collect();
    let len = notes.len().max(1) as u32;
    for step in (0..16u32).step_by(every.max(1) as usize) {
        let i = c.b * 16 + step;
        let d = notes.get((i % len) as usize).copied().unwrap_or(0);
        let up = if (i / len) % 2 == 1 { 7 } else { 0 };
        w.ev(
            c.at + f64::from(step) * 0.25,
            0.22,
            Kind::Arp,
            deg(&k.scale, tonic, d + up),
            vel,
            if step.is_multiple_of(2) { -0.35 } else { 0.35 },
            0.25,
        );
    }
}

fn rechnen(w: &mut W, c: &Ctx) {
    let k = key(Style::Rechnen);
    let lvl = (0.7 * c.e + 0.3 * c.rise()).min(1.0);
    let root = chord(&k, c.b);
    if lvl >= 0.25 {
        motorik(w, c, lvl, 1.0);
    } else {
        for beat in 0..4u32 {
            w.ev(
                c.at + f64::from(beat),
                0.5,
                Kind::Kick,
                36.0,
                0.5,
                0.0,
                0.05,
            );
        }
    }
    // Relays.
    for step in 0..16u32 {
        let h = hash((c.b % 2) * 16 + step);
        if h % 5 < 2 {
            w.ev(
                c.at + f64::from(step) * 0.25,
                0.1,
                Kind::Tick,
                if h.is_multiple_of(2) { 100.0 } else { 86.0 },
                0.18 + 0.15 * lvl,
                if h.is_multiple_of(3) { -0.6 } else { 0.6 },
                0.1,
            );
        }
    }
    sequence(
        w,
        c,
        &k,
        k.tonic + 12.0,
        0.28,
        if lvl >= 0.3 { 1 } else { 2 },
    );
    for step in 0..8u32 {
        let up = if step % 2 == 1 { 12.0 } else { 0.0 };
        w.ev(
            c.at + f64::from(step) * 0.5,
            0.4,
            Kind::Bass,
            deg(&k.scale, k.tonic - 24.0, root) + up,
            0.5,
            0.0,
            0.0,
        );
    }
    if lvl > 0.45 {
        for step in [3u32, 11, 14] {
            let d = [0, 2, 4].get((step % 3) as usize).copied().unwrap_or(0) + root;
            w.ev(
                c.at + f64::from(step) * 0.25,
                0.1,
                Kind::Bleep,
                deg(&k.scale, k.tonic + 24.0, d),
                0.18,
                0.5,
                0.3,
            );
        }
    }
    // The voice: the theme's bar, its notes as long syllables.
    if lvl > 0.55 {
        let from = (c.b % 4) as f32 * 4.0;
        let notes: Vec<(f32, f32, i32)> = theme()
            .filter(|n| n.0 >= from && n.0 < from + 4.0)
            .collect();
        for (t, len, d) in notes.into_iter().take(2) {
            w.ev(
                c.at + f64::from(t - from),
                len.max(1.0) * 1.8,
                Kind::Vox,
                deg(&k.scale, k.tonic, d),
                0.22,
                -0.1,
                0.4,
            );
        }
    }
    if c.lift {
        w.ev(c.at, 4.0, Kind::Riser, 60.0, 0.25, 0.0, 0.4);
        for i in 0..8 {
            w.ev(
                c.at + 2.0 + f64::from(i) * 0.25,
                0.25,
                Kind::Snare,
                52.0,
                0.2 + 0.08 * i as f32,
                0.0,
                0.2,
            );
        }
    } else if c.last {
        for i in 0..4 {
            w.ev(
                c.at + 3.0 + f64::from(i) * 0.25,
                0.1,
                Kind::Bleep,
                84.0 + 2.0 * i as f32,
                0.2,
                0.0,
                0.3,
            );
        }
    }
}

fn rueckkehr(w: &mut W, c: &Ctx) {
    use orchestra::{BRASS, HORN, LOW, STRINGS, TIMP};
    let k = key(Style::Rueckkehr);
    let e = c.e;
    let root = chord(&k, c.b);
    // In the score's last shot everything thins back to the music box and one tick.
    let left = c.n.saturating_sub(c.s);
    let p = if c.end {
        c.s as f32 / c.n.max(1) as f32
    } else {
        0.0
    };
    if c.end && left == 1 {
        w.ev(c.at, 0.1, Kind::Tick, 98.0, 0.6, 0.0, 0.6);
        return;
    }
    if c.end && left == 2 {
        theme_bar(
            w,
            c.at,
            3,
            1.0,
            &k,
            k.tonic + 24.0,
            Kind::MusicBox,
            0.4,
            0.0,
            0.6,
        );
        return;
    }
    let beat = !c.end || p < 0.4;
    let orch = !c.end || p < 0.65;
    music_box(w, c, &k, 0.3, if c.end && p >= 0.65 { 1 } else { 2 });
    ticks(w, c, 0.3, false);
    if orch {
        let loud = 0.3 + 0.3 * e;
        for d in [0, 4, 9, 14] {
            w.orch(STRINGS, c.at, 4.0, deg(&k.scale, k.tonic, root + d), loud);
        }
        w.orch(LOW, c.at, 4.0, deg(&k.scale, k.tonic - 24.0, root), 0.5);
        let tbar = c.b % 4;
        let from = tbar as f32 * 4.0;
        for (t, len, d) in theme() {
            if t >= from && t < from + 4.0 {
                let at = c.at + f64::from(t - from);
                w.orch(HORN, at, len, deg(&k.scale, k.tonic, d), 0.55);
                if e >= 0.45 {
                    w.orch(
                        BRASS,
                        at,
                        len,
                        deg(&k.scale, k.tonic + 12.0, d),
                        0.4 + 0.2 * e,
                    );
                }
            }
        }
        w.orch(TIMP, c.at, 1.0, 38.0, 0.4);
    } else if c.end {
        // The last chord, held.
        for d in [0, 4, 7] {
            w.orch(
                STRINGS,
                c.at,
                4.0,
                deg(&k.scale, k.tonic, d),
                0.25 * (1.0 - p),
            );
        }
    }
    if beat && e >= 0.45 {
        motorik(w, c, e, 0.8);
        sequence(w, c, &k, k.tonic + 12.0, 0.18, 2);
    }
    if c.lift {
        w.ev(c.at, 4.0, Kind::Riser, 60.0, 0.22, 0.0, 0.5);
    }
}

fn bar(w: &mut W, c: &Ctx) {
    match c.style {
        Style::Uhrwerk => uhrwerk(w, c),
        Style::Dampf => dampf(w, c),
        Style::Himmel => himmel(w, c),
        Style::Krieg => krieg(w, c),
        Style::Null => null(w, c),
        Style::Rechnen => rechnen(w, c),
        Style::Rueckkehr => rueckkehr(w, c),
    }
}

/// Every event of the score, and the orchestra's parts.
fn compose(shots: &[Shot]) -> (Vec<Ev>, orchestra::Parts, u32) {
    let styles: Vec<Style> = shots.iter().map(|s| Style::of(&s.style)).collect();
    let mut w = W {
        evs: Vec::new(),
        orch: orchestra::Parts::default(),
        start: 0.0,
        end: 0.0,
        fade_in: false,
    };
    let mut bar0 = 0u32;
    let mut i = 0usize;
    // Act by act: a run of shots of one style.
    while let Some(&style) = styles.get(i) {
        let mut j = i;
        while styles.get(j) == Some(&style) {
            j += 1;
        }
        let act: &[Shot] = shots.get(i..j).unwrap_or(&[]);
        let bars: u32 = act.iter().map(|s| s.bars).sum();
        w.start = f64::from(bar0 * 4);
        w.end = f64::from((bar0 + bars) * 4);
        w.fade_in = i > 0;
        let more = j < shots.len();
        let mut b = 0u32;
        for (si, shot) in act.iter().enumerate() {
            let next = act.get(si + 1);
            let lift = match next {
                Some(n) => energy(n.mood) > energy(shot.mood) + 0.2,
                None => more,
            };
            for s in 0..shot.bars {
                let final_bar = s + 1 == shot.bars;
                let c = Ctx {
                    style,
                    mood: shot.mood,
                    at: f64::from((bar0 + b) * 4),
                    b,
                    s,
                    n: shot.bars,
                    e: energy(shot.mood),
                    lift: final_bar && lift,
                    last: final_bar && next.is_some(),
                    end: !more && next.is_none(),
                };
                bar(&mut w, &c);
                b += 1;
            }
        }
        // Two bars past the act's end, fading under the next act.
        if more && let Some(shot) = act.last() {
            for x in 0..2 {
                let c = Ctx {
                    style,
                    mood: shot.mood,
                    at: f64::from((bar0 + b + x) * 4),
                    b: b + x,
                    s: shot.bars + x,
                    n: shot.bars + 2,
                    e: energy(shot.mood),
                    lift: false,
                    last: false,
                    end: false,
                };
                bar(&mut w, &c);
            }
        }
        bar0 += bars;
        i = j;
    }
    (w.evs, w.orch, bar0)
}

/// The whole score, rendering.
pub struct Werk {
    synth: Synth,
    orch: Option<::synth::score::Deck>,
    buf: Vec<f32>,
}

/// The orchestra's level against the synth's.
const ORCH: f32 = 1.0;
/// The whole mix's level before the soft clip.
const MASTER: f32 = 0.55;

impl Werk {
    pub fn new(bpm: f32, shots: &[Shot]) -> Werk {
        let (evs, parts, bars) = compose(shots);
        let orch = if parts.is_empty() {
            None
        } else {
            match parts.song(bpm, bars.max(1) + 2) {
                Ok(song) => match ::synth::score::Deck::of(&song) {
                    Ok(deck) => Some(deck),
                    Err(e) => {
                        eprintln!("das werk: no orchestra: {e}");
                        None
                    }
                },
                Err(e) => {
                    eprintln!("das werk: no orchestra: {e}");
                    None
                }
            }
        };
        Werk {
            synth: Synth::new(bpm, evs),
            orch,
            buf: Vec::new(),
        }
    }
}

impl ::synth::play::Render for Werk {
    fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if let Some(seq) = &mut self.orch {
            self.buf.resize(out.len(), 0.0);
            ::synth::play::Render::render(seq, &mut self.buf);
            for (o, x) in out.iter_mut().zip(&self.buf) {
                *o += x * ORCH;
            }
        }
        self.synth.add(out);
        for o in out.iter_mut() {
            let x = *o * MASTER;
            *o = if x.is_finite() { ::synth::play::soft(x) } else { 0.0 };
        }
    }
}

#[cfg(test)]
mod tests;
