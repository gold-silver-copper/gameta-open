//! The brass and the woodwinds as nodes, on the voices shape
//! ([`super::voices`]): dsp's lips on a tube with a bell ([`dsp::Brass`]:
//! horn, trumpet, trombone, tuba) and its reed or jet on a tube with tone
//! holes ([`dsp::Wind`]: clarinet, oboe, flute, bansuri, ney, the gaida's
//! chanter). One player blows each: mono.
//!
//! **Hit:** a [`Blow`]: a pitch and its breath (long, staccato, a slur).
//!
//! **Ownership:** the shape's, mono: a new note takes the player over. A
//! slurred note is legato: it carries on the breath and the tube moves to
//! the new note (the old note is no longer its own); any other is tongued
//! afresh. A note sounds until its `Off`, then the breath ends. Pitches
//! outside what the instrument's tubes can sound are refused when the song
//! is built.
//!
//! **Ports:** per note `PITCH` (semitones: a lipped bend, two at most each
//! way), `GAIN` (dB), `TIMBRE` (a tilt: -1 dark, 1 bright), `BREATH` (times
//! the breath its stroke asks: a quarter is a whisper, twice a blare),
//! `EMBOUCHURE` (the lips or the jet set off the note: -1 a semitone flat,
//! 1 sharp: what the tube's resonance answers is the colour and the
//! pitch's lean) and `VIBRATO` (times the player's depth), and, read as it
//! starts, `ATTACK` (how it begins) and, on a woodwind, `SCOOP` (from how far under
//! it is come to). A brass note has besides:
//! `FLUTTER` (the tongue rolled), `GROWL` (the throat's rattle), `SING` (the
//! voice into it) and, read as it starts, `SLIDE` (the seconds to it from the
//! note it is slurred from). The instrument has `AIR`, `UNSTEADY` and
//! `VIBRATO_SPEED`, a brass one also `HAND` (in the bell, or a plunger),
//! `MUTE`, `CUP` and `HARMON` (how far each mute is in), `AWAY` (the bell
//! turned from the listener) and `SUNG_AT` (the voice over the note), a
//! woodwind `LIP` (how the lips are set) and `COVERED` (the holes).
//!
//! **Outputs:** one stereo pair (the instrument in the middle).

use super::sounds::Draw;
use super::voices::{Family, Player, Tilt, Voices};
use crate::instruments::Kind as Role;
use crate::song::{Class, Db, Ratio, Seconds, Semitones, Shape};
use dsp::{BrassPatch, BrassTurns, Breath, Restore, WindPatch, WindTurns};

/// What a note of a brass or woodwind is: a pitch (MIDI) and its breath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub pitch: f32,
    pub breath: Breath,
}

impl Blow {
    /// The strokes a player has.
    fn strokes(pitch: f32) -> Vec<(&'static str, Blow)> {
        [
            ("long", Breath::Long),
            ("staccato", Breath::Staccato),
            ("slur", Breath::Slur),
        ]
        .map(|(name, breath)| (name, Blow { pitch, breath }))
        .to_vec()
    }
}

/// What both models are to a player.
pub trait Tube: Restore + Send + 'static {
    /// A note held `hold` samples (or until `let_go`), entered `age` samples
    /// in.
    fn play(&mut self, breath: Breath, hz: f32, vel: f32, gate: (u64, u64));
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32);
    /// What its player does besides: the note's own values past those four,
    /// and the instrument's, each in its ports' order.
    fn turn(&mut self, _note: &[f32], _node: &[f32]) {}
    fn let_go(&mut self);
    fn run(&mut self) -> f32;
}

impl Tube for dsp::Brass {
    fn play(&mut self, breath: Breath, hz: f32, vel: f32, gate: (u64, u64)) {
        dsp::Brass::play_from(self, breath, hz, vel, gate);
    }
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        dsp::Brass::express(self, breath, embouchure, vibrato, ratio);
    }
    fn turn(&mut self, note: &[f32], node: &[f32]) {
        let own = BrassTurns::default();
        let mut turns = own;
        if let [flutter, growl, sing, attack, slide] = *note {
            turns = BrassTurns {
                flutter,
                growl,
                sing,
                attack,
                slide,
                ..turns
            };
        }
        if let [hand, mute, cup, harmon, away, air, unsteady, sung_at, rock] = *node {
            turns = BrassTurns {
                hand,
                mute,
                cup,
                harmon,
                away,
                air,
                unsteady,
                sung_at,
                rock,
                ..turns
            };
        }
        dsp::Brass::turn(self, turns);
    }
    fn let_go(&mut self) {
        dsp::Brass::let_go(self);
    }
    fn run(&mut self) -> f32 {
        dsp::Brass::run(self)
    }
}

impl Tube for dsp::Wind {
    fn play(&mut self, breath: Breath, hz: f32, vel: f32, gate: (u64, u64)) {
        dsp::Wind::play_from(self, breath, hz, vel, gate);
    }
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        dsp::Wind::express(self, breath, embouchure, vibrato, ratio);
    }
    fn turn(&mut self, note: &[f32], node: &[f32]) {
        if let ([attack, scoop], [air, unsteady, rock, lip, covered]) = (note, node) {
            dsp::Wind::turn(
                self,
                WindTurns {
                    attack: *attack,
                    air: *air,
                    unsteady: *unsteady,
                    rock: *rock,
                    lip: *lip,
                    covered: *covered,
                    scoop: *scoop,
                },
            );
        }
    }
    fn let_go(&mut self) {
        dsp::Wind::let_go(self);
    }
    fn run(&mut self) -> f32 {
        dsp::Wind::run(self)
    }
}

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;

/// One player of a brass or a woodwind.
pub struct BlowPlayer<T: Tube> {
    tube: T,
    tilt: Tilt,
    /// The note's own pitch offset, breath, embouchure and vibrato now, what
    /// its player does besides, and the instrument's settings.
    felt: [f32; 4],
    besides: [f32; BESIDES],
    besides_count: usize,
    settings: [f32; SETTINGS],
    settings_count: usize,
    /// A note given and not yet blown: how it is tongued or slid to is its
    /// own, and known only with its first frame's values.
    given: Option<(Blow, f32, u64)>,
}

/// The most values a note has past the first four, and an instrument.
const BESIDES: usize = 5;
const SETTINGS: usize = 9;

impl<T: Tube> BlowPlayer<T> {
    /// The note given, if any, blown now.
    fn blow(&mut self) {
        let Some((hit, vel, elapsed)) = self.given.take() else {
            return;
        };
        // One breath, even if the written gates overlap. Letting go does
        // not advance the tube: a slur can still take that breath over.
        self.tube.let_go();
        self.tube
            .play(hit.breath, dsp::hz(hit.pitch), vel, (HELD, elapsed));
    }

    /// Its tube told what its player does besides the notes.
    fn turn(&mut self) {
        self.tube.turn(
            self.besides.get(..self.besides_count).unwrap_or(&[]),
            self.settings.get(..self.settings_count).unwrap_or(&[]),
        );
    }
}

/// `new` kept in `old`, and how many: whether anything is other.
fn kept(new: &[f32], old: &mut [f32], count: &mut usize) -> bool {
    let n = new.len().min(old.len());
    let same = n == *count && (new.iter().zip(old.iter())).all(|(a, b)| a.to_bits() == b.to_bits());
    for (to, x) in old.iter_mut().zip(new) {
        *to = *x;
    }
    *count = n;
    !same
}

impl<T: Tube> Player for BlowPlayer<T> {
    type Hit = Blow;

    fn start(&mut self, hit: &Blow, vel: f32, _span: u64, elapsed: u64) {
        self.given = Some((*hit, vel, elapsed));
    }

    fn release(&mut self) {
        self.blow();
        self.tube.let_go();
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let at = |i: usize, or: f32| extras.get(i).copied().unwrap_or(or);
        let felt = [pitch, at(0, 1.0), at(1, 0.0), at(2, 1.0)];
        if felt.map(f32::to_bits) != self.felt.map(f32::to_bits) {
            self.felt = felt;
            let pitch = if pitch.is_finite() { pitch } else { 0.0 };
            let ratio = 2f32.powf(pitch.clamp(-2.0, 2.0) / 12.0);
            self.tube.express(felt[1], felt[2], felt[3], ratio);
        }
        let own = extras.get(3..).unwrap_or(&[]);
        if kept(own, &mut self.besides, &mut self.besides_count) {
            self.turn();
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        if kept(settings, &mut self.settings, &mut self.settings_count) {
            self.turn();
        }
    }

    fn run(&mut self) -> [f32; 2] {
        self.blow();
        let y = self.tube.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &Self) {
        self.tube.restore(&made.tube);
        self.tilt = made.tilt;
        self.felt = made.felt;
        (self.besides, self.besides_count) = (made.besides, made.besides_count);
        (self.settings, self.settings_count) = (made.settings, made.settings_count);
        self.given = made.given;
    }
}

/// A brass row: its name, band role, description and instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrassPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub patch: BrassPatch,
}

pub const HORN: BrassPreset = BrassPreset {
    name: "horn",
    kind: Role::Lead,
    says: "lips on a long coiled tube: round, far off, noble",
    patch: BrassPatch::HORN,
};
pub const TRUMPET: BrassPreset = BrassPreset {
    name: "trumpet",
    kind: Role::Lead,
    says: "the highest brass: bright, and it blares played hard",
    patch: BrassPatch::TRUMPET,
};
pub const TROMBONE: BrassPreset = BrassPreset {
    name: "trombone",
    kind: Role::Lead,
    says: "a slide of brass an octave under the trumpet: broad",
    patch: BrassPatch::TROMBONE,
};
pub const TUBA: BrassPreset = BrassPreset {
    name: "tuba",
    kind: Role::Bass,
    says: "the largest brass: a deep, wide, soft-edged bass",
    patch: BrassPatch::TUBA,
};

pub const BRASS_PRESETS: &[BrassPreset] = &[HORN, TRUMPET, TROMBONE, TUBA];

/// A woodwind row: its name, band role, description and
/// instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub patch: WindPatch,
}

pub const CLARINET: WoodPreset = WoodPreset {
    name: "clarinet",
    kind: Role::Lead,
    says: "one reed on a straight tube: hollow and dark low down",
    patch: WindPatch::CLARINET,
};
pub const OBOE: WoodPreset = WoodPreset {
    name: "oboe",
    kind: Role::Lead,
    says: "two reeds on a narrow cone: nasal, bright, it carries",
    patch: WindPatch::OBOE,
};
pub const FLUTE: WoodPreset = WoodPreset {
    name: "flute",
    kind: Role::Lead,
    says: "breath across a hole: pure and soft low, bright high",
    patch: WindPatch::FLUTE,
};
pub const BANSURI: WoodPreset = WoodPreset {
    name: "bansuri",
    kind: Role::Lead,
    says: "an Indian bamboo flute blown across: warm and breathy",
    patch: WindPatch::BANSURI,
};
pub const NEY: WoodPreset = WoodPreset {
    name: "ney",
    kind: Role::Lead,
    says: "a Middle Eastern cane flute blown over its rim: mostly air",
    patch: WindPatch::NEY,
};
pub const SHAKUHACHI: WoodPreset = WoodPreset {
    name: "shakuhachi",
    kind: Role::Lead,
    says: "a Japanese bamboo flute: breathy, bending up into notes",
    patch: WindPatch::SHAKUHACHI,
};
pub const GAIDA: WoodPreset = WoodPreset {
    name: "gaida",
    kind: Role::Lead,
    says: "a Balkan bagpipe's chanter: nasal, never stops for breath",
    patch: WindPatch::CHANTER,
};

pub const WOOD_PRESETS: &[WoodPreset] = &[CLARINET, OBOE, FLUTE, BANSURI, NEY, SHAKUHACHI, GAIDA];

/// A brass node: a row, its breath's noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brass {
    pub preset: BrassPreset,
    pub seed: u32,
}

impl Brass {
    pub fn new(preset: BrassPreset) -> Brass {
        Brass {
            preset,
            seed: 0xB2A5,
        }
    }
}

/// A woodwind node: a row, its breath's noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Woodwind {
    pub preset: WoodPreset,
    pub seed: u32,
}

impl Woodwind {
    pub fn new(preset: WoodPreset) -> Woodwind {
        Woodwind { preset, seed: 0x3D }
    }
}

/// A breath ending, a tube ringing out: what a note sounds after its `Off`.
const TAIL: u32 = 96_000;

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "horn",
        &[
            Draw::Of(&[
                (
                    "open",
                    &[
                        ("away", 0.3, 0.0),
                        ("hand", -0.3, 0.0),
                        ("bright", -0.3, 0.15),
                    ],
                ),
                (
                    "far off",
                    &[
                        ("away", 0.4, 0.65),
                        ("hand", 0.18, 0.3),
                        ("bright", -0.35, 0.2),
                    ],
                ),
                ("bells up", &[("hand", -1.0, -0.7), ("bright", 0.1, 0.55)]),
                (
                    "muted",
                    &[
                        ("mute", 1.0, 1.0),
                        ("away", 0.3, 0.0),
                        ("bright", -0.4, 0.35),
                    ],
                ),
                ("stopped", &[("hand", 0.53, 0.58), ("bright", -0.2, 0.35)]),
                (
                    "dark",
                    &[
                        ("away", 0.85, 1.0),
                        ("bright", -0.6, -0.4),
                        ("hand", -0.2, 0.0),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.88, 1.2),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 3.2),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "trumpet",
        &[
            Draw::Of(&[
                ("open", &[("away", 0.3, 0.0), ("bright", -0.2, 0.2)]),
                (
                    "into the stand",
                    &[("away", 0.6, 0.8), ("bright", -0.4, -0.1)],
                ),
                (
                    "straight mute",
                    &[("mute", 1.0, 1.0), ("bright", -0.33, 0.05)],
                ),
                ("cup mute", &[("cup", 1.0, 1.0), ("bright", -0.8, -0.6)]),
                (
                    "harmon mute",
                    &[("harmon", 1.0, 1.0), ("bright", -0.5, 0.1)],
                ),
                ("plunger", &[("hand", 0.44, 0.34), ("bright", -0.2, 0.3)]),
            ]),
            Draw::Word("breath", 0.88, 1.2),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 3.2),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "trombone",
        &[
            Draw::Of(&[
                ("edged", &[("bright", 0.3, 0.6), ("away", 0.0, 0.2)]),
                ("turned away", &[("away", 0.7, 1.0), ("bright", -0.4, -0.1)]),
                (
                    "straight mute",
                    &[("mute", 1.0, 1.0), ("bright", -0.4, 0.4)],
                ),
                (
                    "harmon mute",
                    &[("harmon", 1.0, 1.0), ("bright", -0.4, 0.4)],
                ),
                ("plunger", &[("hand", 0.55, 0.4), ("bright", -0.3, 0.3)]),
                ("rough", &[("growl", 0.4, 0.65), ("bright", -0.4, 0.1)]),
            ]),
            Draw::Word("breath", 0.88, 1.2),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 3.2),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "tuba",
        &[
            Draw::Of(&[
                ("round", &[("bright", -0.9, -0.25), ("away", 0.8, 0.1)]),
                ("edged", &[("bright", 0.2, 0.9)]),
                ("muted", &[("mute", 1.0, 1.0), ("bright", -0.45, 0.5)]),
                (
                    "harmon mute",
                    &[("harmon", 1.0, 1.0), ("bright", -0.2, 0.6)],
                ),
            ]),
            Draw::Word("breath", 0.88, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 3.2),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "clarinet",
        &[
            Draw::Of(&[
                (
                    "breathy",
                    &[
                        ("air", 4.0, 5.5),
                        ("bright", -0.45, 0.0),
                        ("lip", -0.4, 0.0),
                    ],
                ),
                (
                    "veiled",
                    &[
                        ("covered", 0.6, 1.0),
                        ("bright", -0.5, -0.2),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -1.0, -0.6),
                        ("bright", 0.1, 0.3),
                        ("air", 0.4, 0.9),
                        ("lip", 0.0, 0.4),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.95, -0.45),
                    ],
                ),
                (
                    "firm",
                    &[("lip", 0.8, 1.0), ("bright", 0.6, 0.85), ("air", 0.3, 0.6)],
                ),
                (
                    "half covered",
                    &[
                        ("covered", 0.6, 1.0),
                        ("bright", 0.4, 0.6),
                        ("air", 4.0, 5.5),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.93, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "oboe",
        &[
            Draw::Of(&[
                (
                    "veiled",
                    &[
                        ("covered", 1.0, 0.4),
                        ("bright", -0.7, -0.05),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -0.8, -0.5),
                        ("bright", -0.05, 0.25),
                        ("air", 0.4, 0.9),
                        ("lip", 0.0, 0.4),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.85, -0.35),
                    ],
                ),
                (
                    "half covered",
                    &[
                        ("covered", 0.6, 1.0),
                        ("bright", 0.05, 0.5),
                        ("air", 4.0, 5.5),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.85, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "flute",
        &[
            Draw::Of(&[
                (
                    "breathy",
                    &[
                        ("covered", -0.4, -0.2),
                        ("air", 2.3, 2.9),
                        ("bright", -0.1, 0.1),
                        ("lip", -0.4, 0.0),
                    ],
                ),
                (
                    "veiled",
                    &[
                        ("covered", 0.6, 1.0),
                        ("bright", -0.5, -0.2),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -1.0, -0.6),
                        ("bright", 0.1, 0.3),
                        ("air", 0.4, 0.9),
                        ("lip", 0.0, 0.4),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.7, -0.5),
                    ],
                ),
                (
                    "firm",
                    &[("lip", 0.8, 1.0), ("bright", 0.4, 0.6), ("air", 0.3, 0.6)],
                ),
                (
                    "half covered",
                    &[
                        ("covered", 0.8, 1.0),
                        ("bright", 0.4, 0.6),
                        ("air", 1.5, 2.0),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.82, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "bansuri",
        &[
            Draw::Of(&[
                (
                    "breathy",
                    &[
                        ("covered", -0.5, -0.3),
                        ("air", 1.5, 2.1),
                        ("bright", -0.1, 0.1),
                        ("lip", -0.4, 0.0),
                    ],
                ),
                (
                    "veiled",
                    &[
                        ("covered", 0.4, 0.7),
                        ("bright", -0.5, -0.2),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -1.0, -0.6),
                        ("bright", 0.1, 0.3),
                        ("air", 0.4, 0.9),
                        ("lip", 0.0, 0.4),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.7, -0.5),
                    ],
                ),
                (
                    "firm",
                    &[("lip", 0.8, 1.0), ("bright", 0.2, 0.35), ("air", 0.3, 0.6)],
                ),
                (
                    "half covered",
                    &[
                        ("covered", 0.5, 0.7),
                        ("bright", 0.2, 0.35),
                        ("air", 1.3, 1.9),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.82, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "shakuhachi",
        &[
            Draw::Of(&[
                (
                    "breathy",
                    &[
                        ("covered", -0.3, -0.1),
                        ("air", 1.9, 2.3),
                        ("bright", -0.1, 0.1),
                        ("lip", -0.3, 0.0),
                    ],
                ),
                (
                    "veiled",
                    &[
                        ("covered", 0.4, 0.7),
                        ("bright", -0.5, -0.2),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -1.0, -0.6),
                        ("bright", 0.1, 0.25),
                        ("air", 0.4, 0.6),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.7, -0.5),
                    ],
                ),
                (
                    "firm",
                    &[("lip", 0.8, 0.95), ("bright", 0.05, 0.2), ("air", 0.3, 0.5)],
                ),
                (
                    "half covered",
                    &[
                        ("covered", 0.8, 1.0),
                        ("bright", -0.7, -0.55),
                        ("air", 1.9, 2.3),
                    ],
                ),
            ]),
            Draw::Word("scoop", 0.4, 1.7),
            Draw::Word("breath", 0.82, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "ney",
        &[
            Draw::Of(&[
                (
                    "breathy",
                    &[
                        ("air", 1.8, 2.1),
                        ("bright", -0.1, 0.05),
                        ("lip", -0.4, 0.0),
                    ],
                ),
                (
                    "veiled",
                    &[
                        ("covered", 0.6, 1.0),
                        ("bright", -0.5, -0.2),
                        ("air", 0.5, 0.8),
                    ],
                ),
                (
                    "forward",
                    &[
                        ("covered", -1.0, -0.6),
                        ("bright", 0.1, 0.3),
                        ("air", 0.4, 0.9),
                        ("lip", 0.0, 0.4),
                    ],
                ),
                (
                    "pure",
                    &[
                        ("lip", -1.0, -0.8),
                        ("air", 0.2, 0.4),
                        ("bright", -0.7, -0.5),
                    ],
                ),
            ]),
            Draw::Word("breath", 0.82, 1.25),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
    (
        "gaida",
        &[
            Draw::Of(&[
                ("veiled", &[("covered", 0.8, 0.35), ("bright", -0.6, -0.15)]),
                (
                    "forward",
                    &[("covered", -0.4, -0.85), ("bright", -0.1, 0.18)],
                ),
            ]),
            Draw::Word("breath", 0.85, 1.2),
            Draw::Word("attack", -0.5, 0.6),
            Draw::Word("vibrato", 1.0, 4.0),
            Draw::Word("vibrato-speed", 0.8, 1.25),
            Draw::Word("unsteady", 0.6, 2.0),
        ],
    ),
];

crate::song::kind!(Brass {
    hit: Blow,
    ports: {
        PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        BREATH: Ratio = Held(0.25, 2.0, 1.0) [Drive, Timbre] as "breath",
        EMBOUCHURE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "embouchure",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        FLUTTER: Ratio = Held(0.0, 1.0, 0.0) [Timbre] as "flutter": "how much the tongue is rolled in it: 0 not at all, 1 all of it",
        GROWL: Ratio = Held(0.0, 1.0, 0.0) [Timbre] as "growl",
        SING: Ratio = Held(0.0, 1.0, 0.0) [Timbre] as "sing": "how loud the player sings into it: 0 silent, 1 as loud as a voice goes",
        ATTACK: Ratio = Strike(-1.0, 1.0, 0.0) [Drive] as "attack",
        SLIDE: Seconds = Strike(0.005, 2.0, 0.03) [Pitch] as "slide",
        HAND: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "hand": "the hand in the bell, or a plunger before it: -1 out, 0 the player's own, 1 shut",
        MUTE: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "mute",
        CUP: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "cup": "how far a cup mute is in: 0 out, 1 in",
        HARMON: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "harmon": "how far a harmon mute is in: 0 out, 1 in",
        AWAY: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "away",
        AIR: Ratio = Block(0.0, 6.0, 1.0) [Timbre] as "air",
        UNSTEADY: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "unsteady",
        SUNG_AT: Semitones = Block(-12.0, 24.0, 7.0) [Timbre] as "sung-at": "how many half steps over the note the player sings, where `sing` is turned up",
        VIBRATO_SPEED: Ratio = Block(0.25, 2.5, 1.0) [Vibrato] as "vibrato-speed",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |b, h| {
        let (lo, hi) = b.preset.patch.range();
        (lo..=hi).contains(&h.pitch)
    },
});

crate::song::kind!(Woodwind {
    hit: Blow,
    ports: {
        PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        BREATH: Ratio = Held(0.25, 2.0, 1.0) [Drive, Timbre] as "breath",
        EMBOUCHURE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "embouchure",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        ATTACK: Ratio = Strike(-1.0, 1.0, 0.0) [Drive] as "attack",
        SCOOP: Ratio = Strike(0.0, 4.0, 1.0) [Pitch] as "scoop",
        AIR: Ratio = Block(0.0, 6.0, 1.0) [Timbre] as "air",
        UNSTEADY: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "unsteady",
        VIBRATO_SPEED: Ratio = Block(0.25, 2.5, 1.0) [Vibrato] as "vibrato-speed",
        LIP: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "lip": "how the lips are set: -1 loose and open, 0 the player's own way, 1 firm",
        COVERED: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "covered": "how covered the open holes are: -1 wide open and bright, 0 its own, 1 half covered, veiled",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |w, prep| Voices::new(w, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |w, h| {
        let (lo, hi) = w.preset.patch.range();
        (lo..=hi).contains(&h.pitch)
    },
});

/// The player of a model, as made.
fn player<T: Tube>(tube: T, rate: f32) -> BlowPlayer<T> {
    BlowPlayer {
        tube,
        tilt: Tilt::new(rate, 1_500.0),
        felt: [0.0, 1.0, 0.0, 1.0],
        besides: [0.0; BESIDES],
        besides_count: 0,
        settings: [0.0; SETTINGS],
        settings_count: 0,
        given: None,
    }
}

impl Family for Brass {
    type Player = BlowPlayer<dsp::Brass>;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> Self::Player {
        player(dsp::Brass::new(rate, self.preset.patch, self.seed), rate)
    }

    fn legato(&self, hit: &Blow) -> bool {
        hit.breath == Breath::Slur
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Blow)> {
        Blow::strokes(pitch)
    }

    fn range(&self) -> (f32, f32) {
        self.preset.patch.range()
    }

    fn lasts(&self) -> bool {
        true
    }
}

impl Family for Woodwind {
    type Player = BlowPlayer<dsp::Wind>;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> Self::Player {
        player(dsp::Wind::new(rate, self.preset.patch, self.seed), rate)
    }

    fn legato(&self, hit: &Blow) -> bool {
        hit.breath == Breath::Slur
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Blow)> {
        Blow::strokes(pitch)
    }

    fn range(&self) -> (f32, f32) {
        self.preset.patch.range()
    }

    fn lasts(&self) -> bool {
        true
    }
}
