//! The door's own composer: a form, its harmony and a theme, then the parts
//! that play them, for three genres that are nothing but numbers.
//! Separate named streams keep every choice local: other chords never redraw
//! the drums. A draw nothing hangs on any more is still made where the draws
//! after it are the songs' (`rng.unit()`).
use super::write::Scale;
use crate::pattern::form::Placed;
use crate::pattern::line::{Intent, Line, Note, Voice};
use crate::pattern::score::{Bpm, Role, Section, Struck, Vel};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::{Arrangement, Plan, Track};
use seed::Rng;
use synth::instruments::{
    Kind,
    node::Drum::{self, *},
};

/// A genre: its form, its chords and who plays what of them.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    /// Quarter notes a minute, and the key's pitch class.
    pub tempo: (f32, f32),
    pub key: (i32, i32),
    /// The forms it draws from; the first says how long its songs are.
    pub forms: &'static [&'static [Scene]],
    pub scales: &'static [Scale],
    /// Rows of chords by their degree, and how many bars a chord may last.
    rows: &'static [&'static [i32]],
    holds: &'static [u8],
    /// Successive chords' notes, in degrees over the root.
    shapes: &'static [&'static [i32]],
    /// How often a phrase's last chord is another.
    borrow: f32,
    beat: Beat,
    pub bass: Part,
    chords: Part,
    lead: Part,
    pad: Part,
    /// How long a theme's notes may be, in sixteenths, and its shapes.
    lengths: &'static [u8],
    idioms: &'static [Idiom],
    /// Seconds the room rings.
    pub decay: f32,
}

/// Who plays in a section, a bit a role.
type Roles = u8;
const DRUMS: Roles = 1 << Kind::Drums as u8;
const BASS: Roles = 1 << Kind::Bass as u8;
const CHORDS: Roles = 1 << Kind::Chords as u8;
const LEAD: Roles = 1 << Kind::Lead as u8;
const PAD: Roles = 1 << Kind::Pad as u8;
const FULL: Roles = DRUMS | BASS | CHORDS | LEAD | PAD;
const AIR: Roles = PAD | LEAD;
const TRIO: Roles = BASS | LEAD | CHORDS;
const RIFF: Roles = BASS | DRUMS | CHORDS;

/// A section of a form: its name, what it is for, how many bars, how hard,
/// and who plays.
type Scene = (&'static str, Role, i64, f32, Roles);

/// What the drums do.
#[derive(Clone, Copy, Debug)]
struct Beat {
    /// Steps a bar.
    grid: i64,
    /// A snare between every two beats, and a roll through a rise.
    blast: bool,
    grooves: &'static [&'static [Pulse]],
    fills: &'static [Fill],
    fill: f32,
    /// How much of the groove is played in the sections that hold back.
    density: &'static [(Role, f32)],
}

/// A drum of a groove: its strokes in even bars and in odd ones (bits from the
/// downbeat, one a step), and how hard.
type Pulse = (Drum, u32, u32, f32);

/// What the drums do where a phrase turns.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fill {
    None,
    TomRun,
    SnareRush,
    DropOut,
    DoubleKick,
    Cadence,
}

/// How a theme goes.
#[derive(Clone, Copy, Debug)]
enum Idiom {
    /// Steps and small leaps, with rests to breathe in.
    Lyric,
    /// Low repeated roots and stabs, with tight rests.
    Chug,
    /// Rapid strokes against a pedal tone.
    Tremolo,
    /// A subject with a leap at its head, restated a step away.
    Fugue,
    /// Slow, with long held notes.
    ModalDrone,
    /// Broken chords over wide octaves.
    ArpCascade,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Figure {
    Root,
    Stack,
    Arpeggio,
    Motif,
    Sustain,
}
use Figure::*;

#[derive(Clone, Copy, Debug)]
pub struct Part {
    figure: Figure,
    /// Lowest and highest pitch.
    range: (i32, i32),
    /// The sixteenths it strikes, in even bars and in odd ones.
    pub masks: [u16; 2],
    /// The same strokes throughout, but for one more where a phrase turns.
    pub locked: bool,
    density: f32,
    octave: f32,
    short: f32,
    accent: f32,
    joined: f32,
}

const ROOT: Part = Part {
    figure: Root,
    range: (26, 49),
    masks: [0x1111, 0x1151],
    locked: false,
    density: 1.0,
    octave: 0.08,
    short: 0.0,
    accent: 0.42,
    joined: 0.2,
};
const KEYS: Part = Part {
    figure: Arpeggio,
    range: (46, 69),
    masks: [0x5555, 0x5155],
    density: 0.94,
    short: 0.18,
    joined: 0.0,
    octave: 0.0,
    ..ROOT
};
const THEME: Part = Part {
    figure: Motif,
    range: (61, 84),
    density: 0.89,
    octave: 0.0,
    joined: 0.48,
    accent: 0.3,
    ..ROOT
};
const HELD: Part = Part {
    figure: Sustain,
    range: (48, 71),
    octave: 0.0,
    joined: 0.0,
    ..ROOT
};
const MARCH: &[(Role, f32)] = &[
    (Role::Open, 0.6),
    (Role::Quiet, 0.55),
    (Role::Lift, 0.85),
    (Role::Close, 0.5),
];

pub const DUNGEON_SYNTH: Spec = Spec {
    name: "dungeon synth",
    tempo: (64.0, 108.0),
    key: (0, 11),
    forms: &[
        &[
            ("threshold", Role::Open, 4, 0.30, AIR),
            ("theme", Role::Quiet, 8, 0.55, TRIO | PAD),
            ("march", Role::Hard, 8, 0.82, FULL),
            ("interlude", Role::Quiet, 4, 0.36, AIR),
            ("procession", Role::Lift, 2, 0.73, FULL),
            ("march", Role::Hard, 8, 0.92, FULL),
            ("outro", Role::Close, 4, 0.30, AIR),
        ],
        &[
            ("mist", Role::Open, 4, 0.30, AIR),
            ("ballad", Role::Hard, 10, 0.76, FULL),
            ("hearth", Role::Quiet, 6, 0.45, AIR | CHORDS),
            ("ballad", Role::Hard, 10, 0.88, FULL),
            ("outro", Role::Close, 4, 0.30, AIR),
        ],
        &[
            ("gate", Role::Open, 2, 0.34, AIR | CHORDS),
            ("keep", Role::Hard, 8, 0.82, FULL),
            ("crypt", Role::Quiet, 6, 0.40, AIR),
            ("climb", Role::Lift, 2, 0.74, FULL),
            ("citadel", Role::Hard, 10, 0.94, FULL),
            ("dusk", Role::Close, 4, 0.32, AIR),
        ],
    ],
    scales: &[
        Scale::AEOLIAN,
        Scale::DORIAN,
        Scale::PHRYGIAN,
        Scale::LYDIAN,
        Scale::MAJOR,
    ],
    rows: &[
        &[0, 5, 2, 6],
        &[0, 3, 4, 0],
        &[0, 6, 5, 4],
        &[0, 2, 3, 4],
        &[0, 6, 5, 6],
        &[0, 5, 6, 3, 0, 4, 5, 0],
        &[0, 3, 6, 2, 5, 1, 4, 0],
    ],
    holds: &[1, 2, 4],
    shapes: &[&[0, 2, 4], &[0, 4]],
    borrow: 0.28,
    beat: Beat {
        grid: 8,
        blast: false,
        grooves: &[
            &[
                (Timpani, 0x11, 0x51, 0.82),
                (FloorTom, 0x04, 0x44, 0.68),
                (Ride, 0x55, 0x55, 0.44),
            ],
            &[(Timpani, 0x01, 0x11, 0.78), (FloorTom, 0x10, 0x50, 0.62)],
            &[
                (Timpani, 0x11, 0x15, 0.80),
                (FloorTom, 0x44, 0x44, 0.64),
                (Ride, 0x11, 0x51, 0.40),
            ],
        ],
        fills: &[Fill::Cadence, Fill::None, Fill::TomRun],
        fill: 0.35,
        density: MARCH,
    },
    bass: Part {
        masks: [0x0101, 0x1101],
        range: (32, 55),
        ..ROOT
    },
    chords: KEYS,
    lead: Part {
        range: (58, 81),
        joined: 0.74,
        ..THEME
    },
    pad: HELD,
    lengths: &[4, 6, 8, 12],
    idioms: &[
        Idiom::ModalDrone,
        Idiom::Lyric,
        Idiom::ArpCascade,
        Idiom::Fugue,
    ],
    decay: 3.4,
};

pub const BLACK_METAL: Spec = Spec {
    name: "black metal",
    tempo: (118.0, 192.0),
    key: (0, 11),
    forms: &[
        &[
            ("intro", Role::Open, 4, 0.45, AIR),
            ("verse", Role::Hard, 16, 0.84, RIFF | LEAD),
            ("chorus", Role::Hard, 16, 1.0, FULL),
            ("open", Role::Quiet, 8, 0.36, AIR | BASS),
            ("rally", Role::Lift, 4, 0.77, FULL),
            ("verse", Role::Hard, 16, 0.88, RIFF | LEAD),
            ("chorus", Role::Hard, 16, 1.0, FULL),
            ("outro", Role::Close, 4, 0.48, AIR),
        ],
        &[
            ("frost", Role::Open, 8, 0.38, AIR | CHORDS),
            ("storm", Role::Hard, 20, 0.92, FULL),
            ("clearing", Role::Quiet, 10, 0.36, AIR | BASS),
            ("ascent", Role::Lift, 4, 0.80, FULL),
            ("blizzard", Role::Hard, 24, 1.0, FULL),
            ("ash", Role::Close, 8, 0.42, AIR),
        ],
        &[
            ("intro", Role::Open, 2, 0.55, RIFF),
            ("assault", Role::Hard, 16, 0.94, RIFF | LEAD),
            ("chorus", Role::Hard, 12, 1.0, FULL),
            ("dirge", Role::Quiet, 6, 0.42, AIR | BASS),
            ("assault", Role::Hard, 16, 1.0, FULL),
            ("outro", Role::Close, 4, 0.50, RIFF),
        ],
        &[
            ("prelude", Role::Open, 6, 0.40, AIR | CHORDS),
            ("part1", Role::Hard, 16, 0.90, FULL),
            ("interlude", Role::Quiet, 8, 0.34, AIR),
            ("part2", Role::Hard, 16, 0.96, RIFF | LEAD),
            ("finale", Role::Hard, 16, 1.0, FULL),
            ("coda", Role::Close, 6, 0.42, AIR),
        ],
    ],
    scales: &[
        Scale::AEOLIAN,
        Scale::PHRYGIAN,
        Scale::HARMONIC_MINOR,
        Scale::DORIAN,
        Scale::LYDIAN,
        Scale::LOCRIAN,
    ],
    rows: &[
        &[0, 5, 6, 4],
        &[0, 2, 5, 4],
        &[0, 6, 5, 6],
        &[0, 3, 5, 4],
        &[0, 1, 5, 6],
        &[0, 5, 2, 6],
        &[0, 4, 5, 3],
        &[0, 6, 3, 5, 0, 6, 4, 5],
        &[0, 1, 0, 6, 0, 5, 1, 0],
    ],
    holds: &[1, 2],
    shapes: &[&[0, 4], &[0, 2, 4], &[0, 2]],
    borrow: 0.28,
    beat: Beat {
        grid: 32,
        blast: true,
        // Five contrasting grooves, so that songs do not share one blast.
        grooves: &[
            &[
                (Kick, 0x1111_1111, 0x1511_1111, 0.97),
                (Crash, 0x0101_0101, 0x0100_0100, 0.78),
                (Ride, 0x1010_1010, 0x1111_1111, 0.62),
                (Snare, 0x2222_2222, 0x2222_2222, 0.76),
            ],
            &[
                (Kick, 0x0105_0105, 0x1105_0105, 0.98),
                (Crash, 0x0101_0101, 0x0101_0101, 0.80),
                (Snare, 0x0010_0010, 0x1010_0010, 0.88),
                (FloorTom, 0x0000_0000, 0x4000_0000, 0.72),
            ],
            &[
                (Kick, 0x0001_0001, 0x0101_0001, 0.98),
                (Ride, 0x0101_0101, 0x0101_0101, 0.66),
                (Crash, 0x0000_0001, 0x0001_0000, 0.80),
                (FloorTom, 0x0000_0100, 0x0100_0100, 0.74),
            ],
            &[
                (Kick, 0x1151_1151, 0x5151_1151, 0.97),
                (Ride, 0x1111_1111, 0x1111_1111, 0.64),
                (Crash, 0x0001_0001, 0x0100_0001, 0.78),
                (Snare, 0x0100_0100, 0x0100_0100, 0.84),
            ],
            &[
                (Kick, 0x5555_5555, 0x5555_5555, 0.94),
                (Crash, 0x0001_0001, 0x0001_0101, 0.76),
                (Snare, 0x0010_0010, 0x0110_0010, 0.82),
                (Ride, 0x0101_0101, 0x1101_0101, 0.58),
            ],
        ],
        fills: &[
            Fill::DoubleKick,
            Fill::TomRun,
            Fill::SnareRush,
            Fill::DropOut,
        ],
        fill: 0.65,
        density: MARCH,
    },
    bass: Part {
        masks: [0x5555, 0x5555],
        ..ROOT
    },
    chords: Part {
        figure: Stack,
        masks: [0xffff, 0xefff],
        density: 1.0,
        joined: 0.92,
        short: 0.0,
        range: (40, 63),
        ..KEYS
    },
    lead: Part {
        density: 0.92,
        joined: 0.78,
        ..THEME
    },
    pad: Part {
        range: (60, 83),
        ..HELD
    },
    lengths: &[2, 4, 6, 8],
    idioms: &[
        Idiom::Tremolo,
        Idiom::ModalDrone,
        Idiom::Lyric,
        Idiom::Fugue,
        Idiom::Chug,
    ],
    decay: 2.6,
};

pub const BAROQUE: Spec = Spec {
    name: "baroque",
    tempo: (76.0, 134.0),
    key: (0, 11),
    // Terraced: a loud ritornello against a quiet episode.
    forms: &[
        &[
            ("ritornello", Role::Hard, 8, 0.90, FULL),
            ("episode", Role::Quiet, 8, 0.36, TRIO),
            ("ritornello", Role::Hard, 8, 0.94, FULL),
            ("episode", Role::Quiet, 8, 0.38, TRIO | PAD),
            ("sequence", Role::Lift, 2, 0.74, TRIO | PAD),
            ("ritornello", Role::Hard, 8, 1.00, FULL),
            ("cadence", Role::Close, 2, 0.56, TRIO | PAD),
        ],
        &[
            ("subject", Role::Open, 4, 0.36, TRIO),
            ("exposition", Role::Hard, 8, 0.90, FULL),
            ("episode", Role::Quiet, 8, 0.38, TRIO),
            ("stretto", Role::Hard, 10, 0.96, FULL),
            ("episode", Role::Quiet, 6, 0.38, TRIO | PAD),
            ("finale", Role::Hard, 8, 1.00, FULL),
            ("cadence", Role::Close, 2, 0.58, TRIO | PAD),
        ],
        &[
            ("prelude", Role::Open, 4, 0.36, AIR | CHORDS),
            ("allemande", Role::Hard, 12, 0.90, FULL),
            ("sarabande", Role::Quiet, 8, 0.36, TRIO | PAD),
            ("gigue", Role::Hard, 12, 0.98, FULL),
            ("cadence", Role::Close, 4, 0.54, TRIO | PAD),
        ],
        &[
            ("ground", Role::Open, 4, 0.36, TRIO),
            ("var1", Role::Hard, 8, 0.88, TRIO | DRUMS),
            ("var2", Role::Quiet, 8, 0.38, TRIO | PAD),
            ("var3", Role::Hard, 8, 0.94, FULL),
            ("var4", Role::Hard, 8, 1.00, FULL),
            ("cadence", Role::Close, 4, 0.56, TRIO | PAD),
        ],
    ],
    scales: &[
        Scale::HARMONIC_MINOR,
        Scale::MAJOR,
        Scale::DORIAN,
        Scale::AEOLIAN,
    ],
    rows: &[
        &[0, 3, 4, 0],
        &[0, 6, 5, 4],
        &[0, 5, 1, 4],
        &[0, 3, 6, 2, 5, 1, 4, 0],
        &[0, 4, 5, 2, 3, 0, 3, 4],
        &[0, 4, 5, 3, 0, 3, 4, 0],
        &[0, 4, 0, 3, 4, 0],
        &[0, 1, 4, 0, 5, 1, 4, 0],
    ],
    holds: &[1, 2],
    shapes: &[&[0, 2, 4], &[0, 2, 4, 6]],
    borrow: 0.14,
    beat: Beat {
        grid: 8,
        blast: false,
        // Timpani on strong beats, and nothing else.
        grooves: &[
            &[(Timpani, 0x01, 0x11, 0.36)],
            &[(Timpani, 0x11, 0x15, 0.40)],
            &[(Timpani, 0x01, 0x51, 0.38)],
        ],
        fills: &[Fill::None, Fill::Cadence],
        fill: 0.18,
        density: &[
            (Role::Open, 0.35),
            (Role::Quiet, 0.0),
            (Role::Lift, 0.5),
            (Role::Close, 0.55),
        ],
    },
    bass: Part {
        figure: Arpeggio,
        masks: [0x1111, 0x5111],
        range: (36, 55),
        octave: 0.0,
        short: 0.08,
        joined: 0.55,
        ..ROOT
    },
    chords: Part {
        range: (48, 69),
        density: 0.92,
        short: 0.16,
        joined: 0.35,
        ..KEYS
    },
    lead: Part {
        density: 0.95,
        joined: 0.72,
        range: (62, 81),
        ..THEME
    },
    pad: Part {
        range: (48, 67),
        density: 0.85,
        ..HELD
    },
    lengths: &[2, 2, 4, 4],
    idioms: &[Idiom::Fugue, Idiom::ArpCascade, Idiom::Lyric],
    decay: 1.9,
};

/// A song before it is given to anyone: its plan and who plays when, its
/// chords, a bar each, and its theme.
pub struct Song {
    pub plan: Plan,
    active: Vec<Roles>,
    pub scale: Scale,
    pub chords: Vec<Chord>,
    theme: Vec<Cell>,
}

impl Song {
    /// The sections with drums in them.
    pub fn drummed(&self) -> impl Iterator<Item = &Section> {
        let all = self.plan.sections.iter().zip(&self.active);
        all.filter(|s| s.1 & DRUMS != 0).map(|s| s.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    root: i32,
    /// Its pitch classes, a bit each.
    pub classes: u16,
}

/// A note of the theme: its sixteenth in four bars, how many it lasts, and
/// its degree.
type Cell = (i64, i64, i32);

fn pick<T: Copy>(rng: &mut Rng, choices: &[T]) -> Result<T, Refused> {
    (rng.pick(choices).copied()).ok_or_else(|| Refused("nothing to draw from".into()))
}

fn class(key: i32, scale: Scale, degree: i32) -> i32 {
    let rank = degree.rem_euclid(7) as usize;
    (key + scale.steps.get(rank).copied().unwrap_or(0)).rem_euclid(12)
}

/// A scale degree as a pitch, counted from the tonic nearest `home`, moved by
/// octaves into `lo..=hi`.
fn diatonic(key: i32, scale: Scale, home: i32, degree: i32, (lo, hi): (i32, i32)) -> i32 {
    let below = home - (home - key).rem_euclid(12);
    let tonic = if 12 - (home - below) < home - below {
        below + 12
    } else {
        below
    };
    let step = class(0, scale, degree);
    let mut pitch = tonic + 12 * degree.div_euclid(7) + step;
    while pitch < lo {
        pitch += 12;
    }
    while pitch > hi {
        pitch -= 12;
    }
    pitch.clamp(lo, hi)
}

/// The scale degree nearest `near` that is in the chord.
fn chord_degree(key: i32, scale: Scale, chord: Chord, near: i32) -> i32 {
    (near - 7..=near + 7)
        .filter(|d| chord.classes & (1 << class(key, scale, *d)) != 0)
        .min_by_key(|d| (d - near).abs())
        .unwrap_or(chord.root)
}

/// Four bars of a theme.
fn theme(idiom: Idiom, lengths: &[u8], rng: &mut Rng) -> Result<Vec<Cell>, Refused> {
    let mut out: Vec<Cell> = Vec::new();
    match idiom {
        Idiom::Lyric => {
            // Two bars of call and two that answer, with rests to breathe in.
            let mut deg = pick(rng, &[0, 0, 2, 4])?;
            let up = rng.chance(0.55);
            for bar in 0..2i64 {
                let mut step = if bar == 0 && rng.chance(0.35) { 2 } else { 0 };
                let end = if bar == 0 { 14 } else { 12 };
                while step < end {
                    let len = i64::from(pick(rng, lengths)?).max(2).min(end - step);
                    out.push((16 * bar + step, len, deg));
                    step += len;
                    if step < end && rng.chance(0.22) {
                        step = (step + 2).min(end);
                    }
                    let by = if up && bar == 0 {
                        [-1, 1, 1, 2, 2]
                    } else {
                        [-2, -1, -1, 1, 2]
                    };
                    deg = (deg + pick(rng, &by)?).clamp(-3, 7);
                }
            }
            // The answer keeps the rhythm, and comes home.
            let shift = pick(rng, &[-1, 1, 2])?;
            let invert = rng.chance(0.4);
            let n = out.len();
            for i in 0..n {
                let Some(&(at, len, d)) = out.get(i) else {
                    break;
                };
                let deg = if i + 1 == n {
                    0
                } else if i + 2 == n {
                    if d >= 0 { 1 } else { -1 }
                } else if invert {
                    (2 - d).clamp(-3, 7)
                } else {
                    (d + shift).clamp(-3, 8)
                };
                out.push((at + 32, len, deg));
            }
        }
        Idiom::Chug => {
            let patterns: [&[Cell]; 5] = [
                &[
                    (0, 2, 0),
                    (2, 1, 0),
                    (4, 2, 1),
                    (8, 2, 0),
                    (11, 2, 0),
                    (14, 2, 3),
                ],
                &[
                    (0, 1, 0),
                    (1, 1, 0),
                    (3, 2, 1),
                    (6, 2, 0),
                    (10, 2, 4),
                    (13, 2, 1),
                ],
                &[
                    (0, 2, 0),
                    (3, 1, 0),
                    (5, 2, 0),
                    (8, 3, 1),
                    (12, 2, 0),
                    (14, 2, -1),
                ],
                &[
                    (0, 2, 0),
                    (2, 2, 0),
                    (6, 1, 1),
                    (8, 2, 0),
                    (11, 1, 0),
                    (12, 3, 3),
                ],
                &[
                    (0, 3, 0),
                    (4, 1, 0),
                    (6, 2, 1),
                    (9, 2, 0),
                    (12, 2, 4),
                    (15, 1, 1),
                ],
            ];
            let (a, b) = (pick(rng, &patterns)?, pick(rng, &patterns)?);
            let stab = pick(rng, &[1, 3, 4])?;
            for bar in 0..4i64 {
                for &(step, len, d) in if bar % 2 == 0 { a } else { b } {
                    let deg = if d > 0 && bar == 3 { stab } else { d };
                    out.push((16 * bar + step, len, deg));
                }
            }
        }
        Idiom::Tremolo => {
            let len = if rng.chance(0.55) { 1i64 } else { 2 };
            let pedal = pick(rng, &[0, 4])?;
            let contour = pick(
                rng,
                &[
                    [0, 2, 4, 5, 4, 2, 1, 0],
                    [4, 5, 7, 5, 4, 2, 1, 0],
                    [0, 1, 3, 4, 5, 4, 2, 1],
                    [7, 5, 4, 3, 2, 4, 2, 0],
                    [0, 4, 2, 5, 4, 7, 5, 4],
                ],
            )?;
            let alternate = rng.chance(0.5);
            for (half, target) in (0i64..).zip(contour) {
                for k in 0..8 / len {
                    let deg = if alternate && k % 2 == 1 {
                        pedal
                    } else {
                        target - i32::from(half == 7 && k * len >= 4)
                    };
                    out.push((8 * half + k * len, len, deg));
                }
            }
        }
        Idiom::Fugue => {
            let leap = pick(rng, &[3, 4, -3, 2])?;
            let head: [Cell; 6] = pick(
                rng,
                &[
                    [
                        (0, 4, 0),
                        (4, 4, leap),
                        (8, 2, leap - 1),
                        (10, 2, leap - 2),
                        (12, 2, leap - 1),
                        (14, 2, leap),
                    ],
                    [
                        (0, 2, 0),
                        (2, 2, 2),
                        (4, 4, leap),
                        (8, 2, leap + 1),
                        (10, 2, leap),
                        (12, 4, leap - 1),
                    ],
                    [
                        (2, 2, 0),
                        (4, 2, leap),
                        (6, 2, leap - 1),
                        (8, 2, leap - 2),
                        (10, 2, leap - 3),
                        (12, 4, leap - 2),
                    ],
                    [
                        (0, 4, 0),
                        (4, 2, 1),
                        (6, 2, 2),
                        (8, 4, leap),
                        (12, 2, leap - 1),
                        (14, 2, leap - 2),
                    ],
                ],
            )?;
            out.extend(head);
            let [.., (_, _, mut deg)] = head;
            // It runs on by steps into a half cadence.
            let mut s = 0i64;
            while s < 14 {
                let len = pick(rng, &[2, 2, 4])?.min(14 - s);
                deg = (deg + pick(rng, &[-1, -1, 1, 1, -2])?).clamp(-2, 7);
                out.push((16 + s, len, deg));
                s += len;
            }
            // The head again, a step or two away, and home.
            let by = pick(rng, &[1, -1, 2])?;
            for (at, len, d) in head {
                deg = (d + by).clamp(-2, 8);
                out.push((32 + at, len, deg));
            }
            out.extend([
                (48, 4, (deg - 1).clamp(1, 4)),
                (52, 2, 2),
                (54, 2, 1),
                (56, 2, -1),
                (58, 6, 0),
            ]);
        }
        Idiom::ModalDrone => {
            let shapes: [&[Cell]; 4] = [
                &[
                    (0, 12, 0),
                    (12, 4, 2),
                    (16, 14, 4),
                    (32, 10, 2),
                    (42, 6, 1),
                    (48, 16, 0),
                ],
                &[
                    (0, 16, 0),
                    (16, 8, 4),
                    (24, 8, 3),
                    (32, 12, 2),
                    (44, 4, 1),
                    (48, 12, 0),
                ],
                &[
                    (0, 8, 4),
                    (8, 8, 2),
                    (16, 12, 0),
                    (32, 8, 5),
                    (40, 8, 4),
                    (48, 8, 2),
                    (56, 8, 0),
                ],
                &[
                    (0, 10, 0),
                    (10, 6, 1),
                    (16, 10, 2),
                    (26, 6, 4),
                    (32, 14, 3),
                    (48, 14, 0),
                ],
            ];
            out.extend(pick(rng, &shapes)?);
            let shift = pick(rng, &[0, 0, 2])?;
            for (_, _, deg) in out.iter_mut().rev().skip(1) {
                *deg += shift;
            }
        }
        Idiom::ArpCascade => {
            let len = pick(rng, &[2i64, 2, 4])?;
            let pattern = pick(
                rng,
                &[
                    [0, 2, 4, 7, 9, 7, 4, 2],
                    [0, 4, 7, 4, 2, 4, 7, 9],
                    [7, 4, 2, 0, 2, 4, 7, 4],
                    [0, 2, 4, 6, 7, 6, 4, 2],
                    [4, 7, 9, 7, 4, 2, 1, 0],
                ],
            )?;
            for bar in 0..4i64 {
                let end = if bar % 2 == 1 { 14 } else { 16 };
                let round = pattern.iter().cycle().skip(bar as usize);
                for (s, &base) in (0..end).step_by(len as usize).zip(round) {
                    let deg = match bar {
                        3 if s + len >= end => 0,
                        2 => base + 2,
                        _ => base,
                    };
                    out.push((16 * bar + s, len.min(end - s), deg));
                }
            }
        }
    }
    Ok(out)
}

/// Song `seed` of `spec`: as many bars as the first of its forms, whichever is
/// drawn, each section but the shortest a little longer or shorter.
pub fn song(spec: &Spec, scales: &[Scale], seed: u64) -> Result<Song, Refused> {
    let mut rng = Rng::stream(seed, seed::from_text("form"), 0);
    let bpm = Bpm::whole(rng.range(spec.tempo.0, spec.tempo.1).round() as u32)?;
    let (a, b) = spec.key;
    let key = a + rng.below((b - a + 1) as usize) as i32;
    let total: i64 = (spec.forms.iter().take(1).copied().flatten())
        .map(|s| s.2)
        .sum();
    let form = pick(&mut rng, spec.forms)?;
    let weights: Vec<i64> = form
        .iter()
        .map(|s| {
            if s.2 >= 4 {
                ((s.2 as f32 * rng.range(0.84, 1.18)).round() as i64).max(2)
            } else {
                s.2
            }
        })
        .collect();
    let weight: i64 = weights.iter().sum();
    rng.unit();
    // (The first hard section is held back a little, for the last to bloom.)
    let no_pad = rng.chance(0.35);
    let hards = form.iter().filter(|s| s.1 == Role::Hard).count();
    let (mut from, mut written, mut hard) = (0, 0, 0);
    let (mut sections, mut active) = (Vec::new(), Vec::new());
    for (k, (&(name, role, _, mut energy, mut plays), w)) in form.iter().zip(&weights).enumerate() {
        written += w;
        // (On two-bar phrases where there is room, a bar at least for each.)
        let left = (form.len() - k - 1) as i64;
        let to = if left == 0 {
            total
        } else {
            (2 * ((written * total + weight) / (2 * weight))).clamp(from + 1, total - left)
        };
        if role == Role::Hard {
            hard += 1;
            if hard == 1 {
                if no_pad {
                    plays &= !PAD;
                }
                energy = (energy * 0.92).clamp(0.45, 1.0);
            } else if hard == hards {
                energy = (energy * 1.04).clamp(0.5, 1.0);
            }
        }
        sections.push(Section {
            name,
            role,
            span: Span::new(Q::bars(from), Q::bars(to))?,
            energy,
        });
        active.push(plays);
        from = to;
    }

    let mut rng = Rng::stream(seed, seed::from_text("harmony"), 0);
    let scale = pick(&mut rng, scales)?;
    rng.below(scales.iter().filter(|s| **s != scale).count());
    let hold = usize::from(pick(&mut rng, spec.holds)?);
    let call = pick(&mut rng, spec.rows)?;
    let others: Vec<_> = spec.rows.iter().copied().filter(|r| *r != call).collect();
    let reply = pick(&mut rng, &others)?;
    let mut chords = Vec::new();
    for (k, s) in sections.iter().enumerate() {
        let count = s.span.len()?.floor() as usize;
        for bar in 0..count {
            let i = bar / hold;
            let row = if (k + i / call.len()) % 2 == 0 {
                call
            } else {
                reply
            };
            let last = (i + 1) * hold >= count;
            let mut root = if last && k + 1 == sections.len() {
                0
            } else {
                row.get(i % row.len()).copied().unwrap_or(0)
            };
            if !last && i % 4 == 3 && rng.chance(spec.borrow) {
                root = pick(&mut rng, &[3, 4, 5, 6])?;
            }
            let shape = spec.shapes.get(i % spec.shapes.len());
            let classes = (shape.copied().unwrap_or_default().iter())
                .fold(0u16, |bits, up| bits | 1 << class(key, scale, root + up));
            chords.push(Chord { root, classes });
        }
    }

    let mut rng = Rng::stream(seed, seed::from_text("motif"), 0);
    let idiom = pick(&mut rng, spec.idioms)?;
    let theme = theme(idiom, spec.lengths, &mut rng)?;
    Ok(Song {
        plan: Plan::new(bpm, key, Q::bars(total), sections)?,
        active,
        scale,
        chords,
        theme,
    })
}

/// Where a bar is: which time its section comes, and the bar in it.
#[derive(Clone, Copy)]
struct Position {
    pass: usize,
    local: usize,
}

impl Position {
    fn turn(self) -> bool {
        self.local % 4 == 3
    }
    fn answer(self) -> bool {
        !(self.local / 4 + self.pass).is_multiple_of(2)
    }

    /// The sixteenths a part strikes here: the downbeat is kept for the root.
    fn strikes(self, role: Kind, part: &Part) -> u16 {
        let [call, reply] = part.masks;
        let mask = if self.local.is_multiple_of(2) {
            call
        } else {
            reply
        };
        let (turn, answer) = (self.turn(), self.answer());
        match role {
            Kind::Bass if part.locked => mask | if turn && answer { 0x4000 } else { 0 },
            Kind::Bass if turn => (mask & 0x0fff) | if answer { 0x5000 } else { 0x2000 },
            Kind::Bass if answer => mask ^ 0x0040,
            Kind::Chords if turn => (mask & 0x0fff) | 0x0800,
            Kind::Chords if answer => mask.rotate_left(2),
            _ => mask,
        }
    }
}

fn intensity(s: &Section, bar: i64) -> f32 {
    let length = (s.span.to().to_f64() - s.span.from().to_f64()).max(1.0);
    let progress = ((bar as f64 + 0.5 - s.span.from().to_f64()) / length).clamp(0.0, 1.0) as f32;
    s.energy
        * match s.role {
            Role::Lift => 0.55 + 0.45 * progress,
            Role::Close => 1.0 - 0.6 * progress,
            _ => 1.0,
        }
}

fn drums(r: &Beat, song: &Song, seed: u64) -> Result<Line, Refused> {
    let mut rng = Rng::stream(seed, seed::from_text("groove"), 0);
    let first = rng.below(r.grooves.len());
    let other = rng.below(r.grooves.len() - 1);
    let other = other + usize::from(other >= first);
    let (grid, beat) = (r.grid, r.grid / 4);
    let unit = Q::BAR.over(Q::bars(grid))?;
    let mut notes = Vec::new();
    for ((pass, s), active) in song.plan.passes().zip(&song.active) {
        if active & DRUMS == 0 {
            continue;
        }
        let hard = s.role == Role::Hard;
        let groove = if pass > 0 && hard { other } else { first };
        let groove = r.grooves.get(groove).copied().unwrap_or_default();
        let density = r
            .density
            .iter()
            .find(|a| a.0 == s.role)
            .map_or(1.0, |a| a.1);
        let rising = s.role == Role::Lift && r.blast;
        for b in s.span.from().floor()..s.span.to().floor() {
            let mut rng = Rng::stream(seed, seed::from_text("drums"), b as u64);
            let local = (b - s.span.from().floor()) as usize;
            let heat = intensity(s, b);
            let pos = Position { pass, local };
            let closing = Q::bars(b + 1) >= s.span.to();
            let style = pick(&mut rng, r.fills)?;
            let fill = style != Fill::None
                && (pos.turn() || closing)
                && (hard || rng.chance(r.fill))
                && !rising;
            let long = (local % 8 == 7 || closing) && rng.chance(0.5 + 0.5 * r.fill);
            let filled = beat * if long { 2 } else { 1 };
            for step in 0..grid {
                let at = Q::bars(b).plus(unit.times(step)?)?;
                if rising && step % beat == 0 {
                    let v = Struck {
                        drum: Snare,
                        vel: Vel::new(0.28 + 0.62 * f64::from(heat))?,
                        tune: 8.0 * heat - 3.0,
                    };
                    let len = Q::ratio::<1, 4>();
                    notes.push(Placed { at, len, v });
                }
                let mut strike = |drum, velocity: f32| -> Result<(), Refused> {
                    let vel = (velocity * (0.5 + 0.5 * heat)).clamp(0.05, 1.0);
                    let v = Struck {
                        drum,
                        vel: Vel::new(f64::from(vel))?,
                        tune: 0.0,
                    };
                    notes.push(Placed { at, len: unit, v });
                    Ok(())
                };
                let left = grid - step;
                if fill && left <= filled {
                    let stroke = match style {
                        Fill::DropOut => (left == filled).then_some((Snare, 0.88)),
                        Fill::SnareRush if left == 1 && local % 8 == 7 => None,
                        Fill::SnareRush if left % 2 == 0 || left <= 2 => {
                            Some((Snare, 0.68 + 0.24 * (1.0 / left as f32)))
                        }
                        Fill::SnareRush => Some((Ghost, 0.42)),
                        Fill::DoubleKick if left == 1 => Some((Snare, 0.90)),
                        Fill::DoubleKick => Some((Kick, 0.88)),
                        Fill::Cadence => (left == beat).then_some((Timpani, 0.72)),
                        Fill::TomRun if left == 1 && local % 16 == 15 => None,
                        Fill::TomRun => Some(match (pos.answer(), left) {
                            (true, 1) => (Kick, 0.83),
                            (true, _) if left % 2 == 0 => (Snare, 0.83),
                            (true, _) => (Ghost, 0.44),
                            (false, 1) => (FloorTom, 0.83),
                            (false, 2) => (MidTom, 0.83),
                            (false, _) => (HighTom, 0.83),
                        }),
                        Fill::None => None,
                    };
                    if let Some((drum, velocity)) = stroke {
                        strike(drum, velocity)?;
                    }
                    continue;
                }
                let off = step % beat == beat / 2;
                if r.blast && off && !rising && rng.chance(density) {
                    strike(Snare, 0.94)?;
                }
                for &(drum, call, reply, velocity) in groove {
                    if drum == Snare && (rising || r.blast && off) {
                        continue;
                    }
                    let mask = if local.is_multiple_of(2) { call } else { reply };
                    // (A hard answer pushes some strokes of the reply half a
                    // beat on.)
                    let shifted = (step + grid - beat / 2) % grid;
                    let hit = mask & (1u32 << step) != 0
                        || hard
                            && pos.answer()
                            && matches!(drum, Kick | Ride)
                            && reply & (1u32 << shifted) != 0
                            && rng.chance(0.28);
                    if hit && (step == 0 || rng.chance(density)) {
                        strike(drum, velocity * if step % beat == 0 { 1.0 } else { 0.88 })?;
                    }
                }
            }
        }
    }
    Ok(Line::Drums(notes))
}

/// A chord's pitch classes, up from its root.
fn tones(song: &Song, c: Chord) -> Vec<i32> {
    let root = class(song.plan.key, song.scale, c.root);
    (root..root + 12)
        .filter(|pc| c.classes & (1 << (pc % 12)) != 0)
        .collect()
}

/// The notes of a chord as near as they come to those of the last, or round
/// the middle of `lo..=hi` where there was none.
fn voice(tones: &[i32], last: &[i32], (lo, hi): (i32, i32), invert: bool) -> Vec<i32> {
    let mut out = Vec::with_capacity(tones.len());
    for (idx, pc) in (0i32..).zip(tones) {
        let target = match last.get(idx as usize).or(last.last()) {
            Some(near) => *near,
            None if invert && idx == 0 => (lo + hi) / 2 + 7,
            None => (lo + hi) / 2 + idx * 3 - 3,
        };
        let lowest = lo + (pc - lo).rem_euclid(12);
        let all = (lowest..=hi.max(lowest)).step_by(12);
        let best = all.min_by_key(|p| (p - target).abs()).unwrap_or(lowest);
        if !out.contains(&best) {
            out.push(best);
        }
    }
    out.sort_unstable();
    out
}

/// What a part strikes in bar `b`: when in it and for how long, in
/// sixteenths, and which note of its figure.
fn events(v: &Part, song: &Song, b: usize, pos: Position, role: Kind) -> Vec<Cell> {
    let local = pos.local;
    let mut events = Vec::new();
    match v.figure {
        Motif => {
            let cycle = song.theme.iter().map(|m| m.0 / 16).max().unwrap_or(0) + 1;
            let bar = local as i64 % cycle;
            for &(at, len, degree) in song.theme.iter().filter(|m| m.0 / 16 == bar) {
                let at = at % 16;
                // (Come back, a held note turns to its neighbour as it ends.)
                if pos.answer() && local % 2 == 1 && len >= 4 {
                    let by = if pos.turn() { -1 } else { 1 };
                    events.push((at, len - 2, degree));
                    events.push((at + len - 2, 2, degree + by));
                } else {
                    events.push((at, len, degree));
                }
            }
        }
        Sustain => {
            let c = song.chords.get(b);
            if local.is_multiple_of(4) || b.checked_sub(1).and_then(|i| song.chords.get(i)) != c {
                let same = song.chords.iter().skip(b).take(4 - local % 4);
                let bars = same.take_while(|x| Some(*x) == c).count();
                events.push((0, 16 * bars as i64, 0));
            }
        }
        _ => {
            let mask = pos.strikes(role, v);
            let mut steps = (0..16i64).filter(|i| mask & (1u16 << *i) != 0).peekable();
            while let Some(step) = steps.next() {
                let until = steps.peek().copied().unwrap_or(16);
                events.push((step, until - step, events.len() as i32));
            }
        }
    }
    events
}

fn part(v: &Part, role: Kind, song: &Song, seed: u64) -> Result<Line, Refused> {
    let (lo, hi) = v.range;
    let (key, scale) = (song.plan.key, song.scale);
    let mut notes = Voice::new();
    let mut last: Vec<i32> = Vec::new();
    for ((pass, s), active) in song.plan.passes().zip(&song.active) {
        if active & (1u8 << role as u8) == 0 {
            last.clear();
            continue;
        }
        let from = s.span.from().floor();
        for b in from..s.span.to().floor() {
            let Some(&c) = song.chords.get(b as usize) else {
                break;
            };
            let bar = Q::bars(b);
            let local = (b - from) as usize;
            let pos = Position { pass, local };
            let heat = intensity(s, b);
            let stream = seed::from_text("pitch").wrapping_add(role as u64);
            let mut rng = Rng::stream(seed, stream, b as u64);
            let tones = tones(song, c);
            let anchor = chord_degree(key, scale, c, 0);
            for (step, sixteenths, degree) in events(v, song, b as usize, pos, role) {
                if !rng.chance(v.density) {
                    continue;
                }
                let at = bar.plus(Q::sixteenths(step))?;
                let short = rng.chance(v.short)
                    || (role == Kind::Chords && pos.answer() && local % 2 == 1 && v.short > 0.05);
                let accent = step == 0 || rng.chance(v.accent);
                let joined = !short && rng.chance(v.joined);
                let jump = rng.chance(v.octave);
                rng.unit();
                let mut len = Q::sixteenths(sixteenths).min(s.span.to().minus(at)?);
                if short {
                    len = len.min(Q::ratio::<3, 64>());
                }
                let lowest = |tone: i32| lo + (tone - lo).rem_euclid(12);
                let mut pitches = match v.figure {
                    Root => vec![lowest(class(key, scale, c.root))],
                    Stack | Sustain => {
                        last = voice(&tones, &last, v.range, pos.answer());
                        last.clone()
                    }
                    Arpeggio => {
                        let idx = (degree as usize + local + pass + local / 4) % tones.len();
                        let mut pitch = lowest(tones.get(idx).copied().unwrap_or(0));
                        // (The higher notes of a chord open up an octave.)
                        if idx >= 2 && pitch + 12 <= hi && (local + idx).is_multiple_of(2) {
                            pitch += 12;
                        }
                        vec![pitch]
                    }
                    Motif => {
                        let turned = if pos.answer() && !pos.turn() {
                            if pass > 0 { degree + 2 } else { 2 - degree }
                        } else if pass > 1 {
                            degree + 1
                        } else {
                            degree
                        };
                        let mut to = anchor + turned;
                        // (On the downbeat, and where it is held, it is on the
                        // chord.)
                        if step == 0 || sixteenths >= 8 {
                            to = chord_degree(key, scale, c, to);
                        }
                        vec![diatonic(key, scale, (lo + hi) / 2, to, v.range)]
                    }
                };
                for pitch in &mut pitches {
                    if jump && *pitch + 12 <= hi {
                        *pitch += 12;
                    }
                }
                let vel = (0.4 + 0.55 * heat) * if accent { 1.0 } else { 0.8 };
                let vel = Vel::new(f64::from(vel.clamp(0.05, 1.0)))?;
                notes.extend(pitches.into_iter().map(|pitch| Placed {
                    at,
                    len,
                    v: Note {
                        pitch: pitch as f32,
                        vel,
                        intent: Intent {
                            short,
                            accent,
                            joined,
                            ..Intent::default()
                        },
                    },
                }));
            }
        }
    }
    // (A bass and a lead play one note at a time.)
    if matches!(role, Kind::Bass | Kind::Lead) {
        let mut one = Voice::with_capacity(notes.len());
        notes.sort_by_key(|n| n.at);
        for note in notes {
            if let Some(prev) = one.last_mut() {
                if prev.at == note.at {
                    *prev = note;
                    continue;
                }
                prev.len = prev.len.min(note.at.minus(prev.at)?);
            }
            one.push(note);
        }
        notes = one;
    }
    // (Joined to the one before only where that one lasts to it.)
    let mut end = None;
    for n in &mut notes {
        n.v.intent.joined &= end == Some(n.at);
        end = Some(n.at.plus(n.len)?);
    }
    Line::pitched(role, notes)
}

/// The song's parts, one a chair. Those with nothing to play are left out.
pub fn arrange(spec: &Spec, song: &Song, seed: u64) -> Result<Arrangement, Refused> {
    let mut tracks = vec![Track {
        name: "kit",
        music: drums(&spec.beat, song, seed)?,
    }];
    for (role, name, line) in [
        (Kind::Bass, "bass", &spec.bass),
        (Kind::Chords, "chords", &spec.chords),
        (Kind::Lead, "lead", &spec.lead),
        (Kind::Pad, "pad", &spec.pad),
    ] {
        let music = part(line, role, song, seed)?;
        if music.count() > 0 {
            tracks.push(Track { name, music });
        }
    }
    Ok(Arrangement {
        plan: song.plan.clone(),
        tracks,
    })
}
