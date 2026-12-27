//! The wobble basses as a node: dsp's one model of a synthesiser whose sound
//! a note moves ([`dsp::Wobble`]), in its settings.
//!
//! **Hit:** a [`Wub`]: a pitch and how its mouth moves over the note
//! ([`Mouth`]: once, opening, closing, open, shut, a swell, two wubs,
//! speeding up, slowing down).
//!
//! **Ownership:** one player, one note at a time. A note struck while another
//! sounds (held, or still dying away) takes over: its level carries on with
//! no new attack and its pitch glides there: legato, always. The note it took
//! over from is no longer this instrument's: its `Off` and values reach
//! nothing. From silence a note starts on its pitch. A note is held until its
//! `Off`, and only its `Off` ends it: its written span is a hint, the length
//! its mouth moves over (a note joined late starts its gesture where it
//! lands; one held past its span holds the gesture's end). A note let go
//! before its attack has spoken still sounds it: a note of one frame is
//! heard. Pitches the model cannot play (outside [`Patch::RANGE`]) are
//! refused when the song is built.
//!
//! **Ports:** per note `MOUTH` (-1 .. 1, added to the note's own gesture
//! and held between shut and open: sample-true, so a source on it means what
//! it says; 0, its default, the gesture alone), `PITCH` (semitones) and
//! `GAIN` (dB). A source bound to one of them ([`crate::song::SongBuilder::bind`])
//! drives it for every note that has no curve of its own on it: a beat
//! oscillator on `MOUTH` wubs whatever note sounds. A note let go keeps
//! moving as its values did: one that followed what is bound follows it
//! through its release, one that followed its own curve holds the curve's
//! value at its `Off`; where what drives the mouth changes (a note takes
//! over), the change is crossfaded ([`dsp::wobble::HANDOFF`]). For the node,
//! `VOICE` (whose sound it has: its preset's, or one of [`CHARACTERS`]), and
//! what is turned on that: `DRIVE` (dB), `FOLD` and `THROAT` (added), `ROUGH`,
//! `VOWEL`, `BITE`, `BRIGHT`, `SPREAD`, `CHEST` and `BREATH`. They may change
//! while it sounds: it sounds on.
//!
//! **Outputs:** one stereo pair (mono under its width corner).

use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::wobble::{Mouth, Patch};

use super::sounds::Draw;
use super::{Outs, Step, gain, steps};

/// A wobble's preset: its name and the model's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WobblePreset {
    pub name: &'static str,
    pub says: &'static str,
    pub patch: Patch,
}

/// Sawtooths through a low-pass that the note opens and shuts.
pub const WOBBLE: WobblePreset = WobblePreset {
    name: "wobble bass",
    says: "sawtooths through a resonant low-pass a note opens and shuts",
    patch: Patch::WOBBLE,
};

/// A modulated sine through a throat, folded.
pub const GROWL: WobblePreset = WobblePreset {
    name: "growl bass",
    says: "a modulated sine through a throat that talks, folded",
    patch: Patch::GROWL,
};

pub const PRESETS: &[WobblePreset] = &[WOBBLE, GROWL];

impl WobblePreset {
    pub fn named(name: &str) -> Option<&'static WobblePreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

const SAWS: Patch = Patch {
    throat: 0.0,
    talk: 0.0,
    level: 0.5,
    ..Patch::WOBBLE
};
const SINES: Patch = Patch {
    blend: 1.0,
    noise: 0.0,
    resonance: 0.8,
    after_q: 0.8,
    ..SAWS
};

/// Fourteen players of the one model, far from each other: each a preset of its
/// own, and what [`Wobble::VOICE`] makes of any other. All are smooth as they
/// are; `fold`, `rough` and `throat` bring the edge.
pub static CHARACTERS: [WobblePreset; 14] = [
    WobblePreset {
        name: "yoi bass",
        says: "a thin throat that says yoi as it opens",
        patch: Patch {
            blend: 0.2,
            index: (0.2, 1.5),
            cutoff: (300.0, 4_500.0),
            throat: 0.5,
            talk: 0.8,
            formants: ((460.0, 860.0), (290.0, 2_250.0)),
            drive: 2.0,
            body: 0.0,
            after: (500.0, 4_400.0),
            after_q: 0.9,
            open: 0.6,
            floor: 220.0,
            makeup: 5.19,
            ..SAWS
        },
    },
    WobblePreset {
        name: "talking bass",
        says: "a deep chest and a soft mouth that says wah",
        patch: Patch {
            detune: 9.0,
            cutoff: (220.0, 3_800.0),
            resonance: 1.2,
            throat: 0.6,
            talk: 0.9,
            formants: ((310.0, 700.0), (780.0, 1_240.0)),
            drive: 2.2,
            body: 0.3,
            after: (280.0, 4_200.0),
            after_q: 1.0,
            open: 0.6,
            makeup: 4.52,
            ..SAWS
        },
    },
    WobblePreset {
        name: "metallic bass",
        says: "sheet metal far off: partials wide apart, no warmth",
        patch: Patch {
            ratio: 3.5,
            feedback: 0.25,
            index: (0.6, 3.2),
            cutoff: (700.0, 6_000.0),
            drive: 1.6,
            body: 0.0,
            after: (900.0, 5_600.0),
            unison: 8.0,
            open: 0.6,
            sub: 0.9,
            floor: 160.0,
            makeup: 3.42,
            ..SINES
        },
    },
    WobblePreset {
        name: "hollow bass",
        says: "a hollow square of wood and air that rings as it opens",
        patch: Patch {
            ratio: 2.0,
            feedback: 0.0,
            index: (0.4, 1.3),
            cutoff: (320.0, 3_400.0),
            resonance: 4.0,
            drive: 1.3,
            body: 0.0,
            after: (360.0, 3_600.0),
            after_q: 2.2,
            unison: 2.0,
            open: 0.8,
            sub: 0.95,
            makeup: 3.50,
            ..SINES
        },
    },
    WobblePreset {
        name: "wide reese",
        says: "low saws far out of tune with each other, slow and wide",
        patch: Patch {
            octave: 0.0,
            detune: 38.0,
            unison: 48.0,
            cutoff: (600.0, 3_600.0),
            resonance: 0.9,
            drive: 2.6,
            body: 0.15,
            after: (800.0, 4_800.0),
            after_q: 0.7,
            open: 0.3,
            sub: 0.7,
            floor: 140.0,
            makeup: 9.12,
            ..SAWS
        },
    },
    WobblePreset {
        name: "torn bass",
        says: "torn cloth behind a door: driven hard, then shut in",
        patch: Patch {
            blend: 0.5,
            detune: 34.0,
            unison: 40.0,
            feedback: 1.8,
            index: (2.2, 5.0),
            noise: 0.06,
            cutoff: (650.0, 5_000.0),
            resonance: 1.0,
            drive: 10.0,
            body: 0.0,
            after: (460.0, 2_900.0),
            after_q: 1.4,
            open: 0.5,
            sub: 1.1,
            floor: 220.0,
            makeup: 3.63,
            ..SAWS
        },
    },
    WobblePreset {
        name: "bell bass",
        says: "a low bell over a clear sine, round and clean",
        patch: Patch {
            ratio: 7.0,
            feedback: 0.0,
            index: (0.15, 1.1),
            cutoff: (900.0, 5_000.0),
            drive: 1.1,
            body: 0.8,
            after: (900.0, 4_800.0),
            after_q: 0.7,
            unison: 9.0,
            open: 0.3,
            sub: 0.85,
            makeup: 5.44,
            ..SINES
        },
    },
    WobblePreset {
        name: "pluck bass",
        says: "one dry saw snapped shut by a filter that rings low",
        patch: Patch {
            detune: 3.0,
            unison: 3.0,
            noise: 0.0,
            cutoff: (90.0, 2_400.0),
            resonance: 5.0,
            drive: 1.5,
            body: 0.9,
            after: (110.0, 2_800.0),
            after_q: 0.9,
            open: 1.4,
            sub: 1.15,
            makeup: 3.73,
            ..SAWS
        },
    },
    WobblePreset {
        name: "underwater bass",
        says: "heard through deep water: dark, slow, round",
        patch: Patch {
            detune: 20.0,
            unison: 30.0,
            cutoff: (80.0, 700.0),
            resonance: 2.6,
            drive: 1.8,
            body: 0.2,
            after: (80.0, 420.0),
            after_q: 2.2,
            open: 0.8,
            sub: 1.3,
            octave: 0.0,
            warmth: 0.3,
            makeup: 3.80,
            ..SAWS
        },
    },
    WobblePreset {
        name: "broken radio",
        says: "a small broken speaker, and a sub that never went through it",
        patch: Patch {
            blend: 0.5,
            ratio: 1.5,
            feedback: 1.0,
            index: (1.0, 3.0),
            noise: 0.16,
            cutoff: (900.0, 3_000.0),
            resonance: 1.4,
            throat: 0.2,
            talk: 0.3,
            formants: ((780.0, 1_240.0), (520.0, 1_800.0)),
            drive: 5.0,
            body: 0.0,
            after: (1_000.0, 1_900.0),
            after_q: 1.6,
            unison: 3.0,
            open: 0.4,
            sub: 1.0,
            floor: 450.0,
            makeup: 3.67,
            ..SAWS
        },
    },
    WobblePreset {
        name: "grinder bass",
        says: "a gearbox turning over: a voice below the note in it",
        patch: Patch {
            octave: 0.0,
            ratio: 0.5,
            feedback: 1.1,
            index: (3.0, 9.0),
            cutoff: (500.0, 5_000.0),
            drive: 7.0,
            body: 0.25,
            after: (700.0, 4_400.0),
            after_q: 0.8,
            open: 0.4,
            sub: 0.9,
            makeup: 6.84,
            ..SINES
        },
    },
    WobblePreset {
        name: "horn bass",
        says: "a low brass section blowing one note, opening to ah",
        patch: Patch {
            detune: 9.0,
            unison: 12.0,
            cutoff: (420.0, 4_600.0),
            resonance: 0.7,
            throat: 0.5,
            talk: 0.5,
            formants: ((460.0, 860.0), (780.0, 1_240.0)),
            drive: 1.6,
            body: 0.2,
            after: (460.0, 5_000.0),
            after_q: 0.7,
            open: 0.5,
            floor: 170.0,
            makeup: 6.84,
            ..SAWS
        },
    },
    WobblePreset {
        name: "plain bass",
        says: "a sine and a little of what lies over it",
        patch: Patch {
            ratio: 1.0,
            feedback: 0.0,
            index: (0.1, 1.1),
            cutoff: (400.0, 2_600.0),
            drive: 1.0,
            body: 1.0,
            after: (500.0, 2_400.0),
            unison: 4.0,
            open: 0.3,
            sub: 1.0,
            warmth: 0.45,
            makeup: 3.27,
            ..SINES
        },
    },
    WobblePreset {
        name: "bright bass",
        says: "open saws two octaves up over a clean sine",
        patch: Patch {
            octave: 2.0,
            detune: 10.0,
            unison: 22.0,
            cutoff: (900.0, 6_500.0),
            resonance: 1.0,
            drive: 1.2,
            body: 0.0,
            after: (1_300.0, 6_500.0),
            after_q: 0.8,
            open: 0.5,
            sub: 0.5,
            floor: 200.0,
            makeup: 7.59,
            ..SAWS
        },
    },
];

/// A note of a wobble: a pitch (MIDI) and how its mouth moves over it (its
/// gesture). The gesture is writing, as the note is: a dry song keeps it.
/// A mouth a dry song is to hold shut is a shut gesture with its movement
/// bound to `MOUTH`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wub {
    pub pitch: f32,
    pub mouth: Mouth,
}

impl Wub {
    /// A note at `pitch` whose mouth is shut but for what drives it.
    pub fn at(pitch: f32) -> Wub {
        Wub {
            pitch,
            mouth: Mouth::Shut,
        }
    }

    /// The same note, its mouth moving as `mouth` says.
    pub fn mouth(self, mouth: Mouth) -> Wub {
        Wub { mouth, ..self }
    }
}

/// A wobble node: a preset of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wobble {
    pub preset: WobblePreset,
}

impl Wobble {
    pub fn new(preset: WobblePreset) -> Wobble {
        Wobble { preset }
    }

    pub fn named(name: &str) -> Option<Wobble> {
        WobblePreset::named(name).map(|p| Wobble::new(*p))
    }
}

/// Frames a let-go note takes to fall silent, at the highest rate a song is
/// made at.
const TAIL: u32 = 12_000;

/// What is drawn of a wobble that is hired ([`super::sounds`]): whose sound it
/// has, by [`Wobble::VOICE`], and how that one is set.
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "smooth growl",
        &[
            Draw::Of(&[
                (
                    "its own",
                    &[
                        ("voice", 0.0, 0.0),
                        ("bite", -0.80, -0.30),
                        ("bright", -0.90, -0.40),
                    ],
                ),
                (
                    "yoi",
                    &[
                        ("voice", 1.00, 1.00),
                        ("mouth-size", -0.50, 0.40),
                        ("throat", -0.10, 0.30),
                        ("bright", -0.10, 0.20),
                    ],
                ),
                (
                    "talking",
                    &[
                        ("voice", 2.0, 2.0),
                        ("mouth-size", 0.30, 0.70),
                        ("throat", -0.1, 0.3),
                        ("bite", 0.30, 0.60),
                        ("bright", -0.40, -0.10),
                    ],
                ),
                (
                    "metallic",
                    &[
                        ("voice", 3.0, 3.0),
                        ("rough", -0.40, 0.30),
                        ("bright", -0.70, -0.20),
                    ],
                ),
                (
                    "torn",
                    &[
                        ("voice", 6.0, 6.0),
                        ("rough", -0.50, 0.30),
                        ("bright", -0.60, -0.10),
                    ],
                ),
                (
                    "a broken radio",
                    &[
                        ("voice", 10.00, 10.00),
                        ("hiss", -0.15, 0.20),
                        ("mouth-size", -0.40, 0.40),
                    ],
                ),
                (
                    "a grinder",
                    &[
                        ("voice", 11.0, 11.0),
                        ("rough", -0.6, 0.4),
                        ("bright", -0.20, 0.10),
                        ("chest", 0.50, 0.90),
                    ],
                ),
                (
                    "a horn",
                    &[
                        ("voice", 12.0, 12.0),
                        ("mouth-size", -0.4, 0.3),
                        ("bright", -0.4, 0.3),
                    ],
                ),
                (
                    "wide",
                    &[
                        ("voice", 5.00, 5.00),
                        ("bite", 0.40, 0.80),
                        ("bright", 0.00, 0.40),
                    ],
                ),
                (
                    "hollow",
                    &[
                        ("voice", 4.00, 4.00),
                        ("bite", 0.10, 0.40),
                        ("rough", -0.10, 0.30),
                        ("bright", -0.60, -0.30),
                    ],
                ),
                (
                    "ringing metal",
                    &[
                        ("voice", 3.00, 3.00),
                        ("bite", 0.40, 0.70),
                        ("bright", -1.00, -0.70),
                    ],
                ),
            ]),
            Draw::Word("drive", -3.0, 4.0),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "wobble",
        &[
            Draw::Of(&[
                (
                    "its own",
                    &[
                        ("voice", 0.0, 0.0),
                        ("bite", -0.8, -0.2),
                        ("bright", -0.60, -0.10),
                    ],
                ),
                (
                    "talking",
                    &[
                        ("voice", 2.0, 2.0),
                        ("mouth-size", 0.30, 0.70),
                        ("bright", -0.40, -0.10),
                        ("bite", 0.30, 0.60),
                    ],
                ),
                (
                    "metallic",
                    &[
                        ("voice", 3.0, 3.0),
                        ("rough", -0.40, 0.30),
                        ("bright", -0.70, -0.20),
                    ],
                ),
                (
                    "torn",
                    &[
                        ("voice", 6.0, 6.0),
                        ("rough", -0.50, 0.30),
                        ("bright", -0.60, -0.10),
                    ],
                ),
                (
                    "a grinder",
                    &[
                        ("voice", 11.0, 11.0),
                        ("rough", -0.5, 0.3),
                        ("bright", -0.20, 0.10),
                        ("chest", 0.50, 0.90),
                    ],
                ),
                (
                    "wide",
                    &[
                        ("voice", 5.0, 5.0),
                        ("bite", 0.3, 0.8),
                        ("bright", 0.00, 0.40),
                    ],
                ),
                ("a pluck", &[("voice", 8.0, 8.0), ("bite", -0.4, 0.2)]),
                ("under water", &[("voice", 9.0, 9.0), ("bite", -0.4, 0.3)]),
            ]),
            Draw::Word("drive", -3.0, 4.0),
            Draw::Word("spread", 0.5, 1.6),
        ],
    ),
    (
        "smooth wobble",
        &[
            Draw::Of(&[
                ("its own", &[("voice", 0.0, 0.0), ("bite", -0.6, 0.3)]),
                ("hollow", &[("voice", 4.0, 4.0), ("bite", -0.80, -0.30)]),
                ("one dry saw", &[("voice", 8.0, 8.0), ("bite", -0.7, 0.3)]),
                ("a horn", &[("voice", 12.0, 12.0), ("bite", 0.40, 0.80)]),
                (
                    "plain",
                    &[
                        ("voice", 13.00, 13.00),
                        ("bite", -0.30, 0.30),
                        ("rough", -1.00, -0.60),
                    ],
                ),
                ("bright", &[("voice", 14.0, 14.0), ("bite", -0.80, -0.30)]),
                ("a bell", &[("voice", 7.0, 7.0), ("bite", -0.3, 0.3)]),
                (
                    "under water",
                    &[("voice", 9.00, 9.00), ("bite", -0.50, 0.30)],
                ),
                (
                    "far out of tune",
                    &[("voice", 5.00, 5.00), ("bite", -0.30, 0.50)],
                ),
                (
                    "through a throat",
                    &[("voice", 1.00, 1.00), ("bite", -0.40, 0.30)],
                ),
            ]),
            Draw::Word("bright", -0.6, -0.15),
            Draw::Word("drive", -3.0, 4.0),
            Draw::Word("chest", -0.2, 0.4),
        ],
    ),
    (
        "deep bass",
        &[
            Draw::Of(&[
                ("its own", &[("voice", 0.0, 0.0), ("bite", -0.5, 0.4)]),
                ("under water", &[("voice", 9.0, 9.0), ("bite", -0.5, 0.4)]),
                (
                    "far out of tune",
                    &[("voice", 5.0, 5.0), ("bite", -0.2, 0.6)],
                ),
                (
                    "plain",
                    &[
                        ("voice", 13.00, 13.00),
                        ("bite", -0.30, 0.30),
                        ("rough", -1.00, -0.60),
                    ],
                ),
                ("a bell", &[("voice", 7.0, 7.0), ("bite", -0.3, 0.3)]),
                ("hollow", &[("voice", 4.00, 4.00), ("bite", -0.80, 0.00)]),
                ("a horn", &[("voice", 12.00, 12.00), ("bite", -1.00, -0.60)]),
                (
                    "talking low",
                    &[("voice", 2.00, 2.00), ("bite", 0.50, 0.90)],
                ),
            ]),
            Draw::Word("bright", -0.5, 0.3),
            Draw::Word("spread", 0.5, 1.6),
            Draw::Word("drive", -3.0, 3.0),
        ],
    ),
    (
        "yoi bass",
        &[
            Draw::Of(&[
                (
                    "from far back",
                    &[
                        ("mouth-size", -0.9, -0.5),
                        ("bright", -0.8, -0.3),
                        ("bite", -0.4, 0.1),
                    ],
                ),
                (
                    "near and open",
                    &[
                        ("mouth-size", 0.2, 0.6),
                        ("bright", -0.20, 0.20),
                        ("throat", 0.1, 0.3),
                    ],
                ),
                (
                    "ringing",
                    &[
                        ("bite", 0.40, 0.70),
                        ("mouth-size", -0.3, 0.1),
                        ("bright", -1.00, -0.70),
                    ],
                ),
                (
                    "small and high",
                    &[
                        ("mouth-size", 0.70, 1.00),
                        ("bright", 0.30, 0.70),
                        ("bite", -0.50, -0.20),
                    ],
                ),
                (
                    "gargling",
                    &[
                        ("rough", 0.70, 1.00),
                        ("drive", 3.00, 7.00),
                        ("bright", -0.35, -0.15),
                        ("bite", -0.10, 0.10),
                        ("chest", -0.20, 0.00),
                    ],
                ),
                (
                    "breathing",
                    &[
                        ("hiss", 0.70, 1.00),
                        ("bright", 0.00, 0.25),
                        ("bite", -0.80, -0.40),
                        ("mouth-size", -0.60, -0.30),
                    ],
                ),
                (
                    "from the chest",
                    &[
                        ("chest", 0.50, 0.90),
                        ("throat", -0.40, -0.20),
                        ("bright", -0.60, -0.20),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "talking bass",
        &[
            Draw::Of(&[
                (
                    "a big mouth",
                    &[
                        ("mouth-size", -0.90, -0.50),
                        ("bright", 0.40, 0.70),
                        ("chest", 0.30, 0.60),
                        ("throat", 0.10, 0.30),
                    ],
                ),
                (
                    "a small one",
                    &[
                        ("mouth-size", 0.50, 0.90),
                        ("chest", -0.45, -0.20),
                        ("bright", 0.10, 0.40),
                    ],
                ),
                (
                    "ringing",
                    &[
                        ("bite", 0.50, 0.80),
                        ("bright", -0.90, -0.50),
                        ("throat", 0.0, 0.3),
                    ],
                ),
                (
                    "gruff",
                    &[
                        ("drive", 8.00, 12.00),
                        ("rough", 0.30, 0.80),
                        ("mouth-size", -0.40, 0.00),
                        ("bright", -0.90, -0.60),
                    ],
                ),
                (
                    "whispering",
                    &[
                        ("hiss", 0.80, 1.00),
                        ("bright", 0.40, 0.70),
                        ("bite", -0.90, -0.60),
                        ("mouth-size", 0.00, 0.30),
                        ("chest", -1.00, -0.70),
                        ("throat", -0.60, -0.40),
                    ],
                ),
                (
                    "mumbling",
                    &[
                        ("throat", -0.50, -0.30),
                        ("bright", -1.00, -0.80),
                        ("chest", 0.60, 1.00),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "metallic bass",
        &[
            Draw::Of(&[
                ("dull", &[("rough", -1.0, -0.6), ("bright", -0.7, -0.3)]),
                (
                    "bright sheet",
                    &[("rough", 0.00, 0.25), ("bright", -0.30, -0.05)],
                ),
                (
                    "ringing",
                    &[
                        ("bite", 0.50, 0.80),
                        ("rough", -0.3, 0.1),
                        ("bright", -1.00, -0.70),
                    ],
                ),
                (
                    "bowed",
                    &[
                        ("hiss", 0.70, 1.00),
                        ("rough", -1.00, -0.70),
                        ("bright", 0.20, 0.50),
                        ("bite", -0.80, -0.40),
                        ("chest", 0.20, 0.50),
                    ],
                ),
                (
                    "a struck tank",
                    &[
                        ("chest", 0.50, 0.90),
                        ("rough", -0.50, -0.10),
                        ("bright", -0.80, -0.50),
                        ("bite", 0.40, 0.80),
                    ],
                ),
                (
                    "driven scrap",
                    &[
                        ("drive", 7.00, 11.00),
                        ("rough", 0.50, 0.90),
                        ("bright", -0.80, -0.50),
                        ("chest", 0.30, 0.60),
                    ],
                ),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", 0.50, 0.90),
                        ("bright", -0.50, -0.20),
                        ("bite", 0.10, 0.40),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "hollow bass",
        &[
            Draw::Of(&[
                (
                    "soft wood",
                    &[
                        ("bite", -1.0, -0.6),
                        ("bright", -0.6, -0.2),
                        ("chest", 0.1, 0.4),
                    ],
                ),
                ("ringing air", &[("bite", 0.1, 0.4), ("bright", 0.1, 0.6)]),
                (
                    "rough reed",
                    &[
                        ("rough", 0.5, 1.0),
                        ("bite", -0.6, -0.2),
                        ("bright", 0.2, 0.7),
                    ],
                ),
                (
                    "blown across",
                    &[
                        ("hiss", 0.70, 1.00),
                        ("bright", 0.60, 1.00),
                        ("bite", -1.00, -0.70),
                    ],
                ),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", 0.50, 0.90),
                        ("bite", 0.20, 0.50),
                        ("bright", -1.00, -0.70),
                    ],
                ),
                (
                    "driven hard",
                    &[
                        ("drive", 5.00, 9.00),
                        ("bright", -0.30, 0.20),
                        ("bite", -0.30, 0.10),
                    ],
                ),
                (
                    "full and low",
                    &[
                        ("chest", 0.60, 1.00),
                        ("bright", -1.00, -0.70),
                        ("bite", -0.50, 0.00),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "wide reese",
        &[Draw::Of(&[
            (
                "close and dark",
                &[
                    ("spread", 0.4, 0.7),
                    ("bright", -1.0, -0.6),
                    ("chest", 0.2, 0.5),
                ],
            ),
            (
                "far apart",
                &[("spread", 1.20, 1.60), ("bright", 0.50, 0.90)],
            ),
            (
                "driven",
                &[
                    ("bright", 0.40, 0.70),
                    ("bite", 0.70, 1.00),
                    ("chest", -0.50, -0.20),
                ],
            ),
            (
                "breathing",
                &[
                    ("hiss", 0.70, 1.00),
                    ("bright", 0.00, 0.30),
                    ("bite", -0.90, -0.60),
                    ("spread", 0.30, 0.50),
                ],
            ),
            (
                "through a throat",
                &[
                    ("throat", 0.25, 0.35),
                    ("mouth-size", -0.80, -0.40),
                    ("bright", -0.50, -0.20),
                    ("bite", 0.80, 1.00),
                    ("spread", 0.50, 0.80),
                ],
            ),
            (
                "driven hard",
                &[
                    ("drive", 8.00, 12.00),
                    ("bright", -0.60, -0.30),
                    ("spread", 0.60, 0.90),
                    ("chest", 0.50, 0.90),
                ],
            ),
        ])],
    ),
    (
        "torn bass",
        &[
            Draw::Of(&[
                (
                    "behind a thick door",
                    &[("bright", -1.0, -0.6), ("rough", -0.5, 0.0)],
                ),
                (
                    "half open",
                    &[("bright", -0.25, -0.05), ("rough", -0.30, 0.00)],
                ),
                (
                    "ringing",
                    &[
                        ("bite", 0.40, 0.70),
                        ("bright", -0.70, -0.40),
                        ("hiss", -0.2, 0.0),
                    ],
                ),
                (
                    "hissing",
                    &[
                        ("hiss", 0.40, 0.70),
                        ("bright", 0.40, 0.60),
                        ("bite", -0.80, -0.50),
                    ],
                ),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", 0.60, 1.00),
                        ("bright", -0.30, -0.10),
                        ("bite", -0.60, -0.30),
                        ("chest", 0.60, 1.00),
                        ("rough", -0.60, -0.30),
                    ],
                ),
                (
                    "hardly torn",
                    &[
                        ("drive", -9.00, -5.00),
                        ("rough", -1.00, -0.70),
                        ("bright", -0.20, 0.30),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "bell bass",
        &[
            Draw::Of(&[
                ("a soft one", &[("rough", -1.0, -0.6), ("chest", 0.1, 0.4)]),
                (
                    "a hard one",
                    &[
                        ("rough", 0.5, 1.0),
                        ("chest", -0.5, -0.2),
                        ("bright", 0.0, 0.4),
                    ],
                ),
                ("a dull one", &[("bright", -1.0, -0.7), ("rough", 0.0, 0.4)]),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", -0.80, -0.40),
                        ("rough", -0.20, 0.30),
                        ("bright", -0.20, 0.10),
                    ],
                ),
                (
                    "a struck pipe",
                    &[
                        ("bite", 0.60, 1.00),
                        ("bright", -0.80, -0.50),
                        ("rough", -0.30, 0.20),
                    ],
                ),
                (
                    "cracked",
                    &[
                        ("drive", 6.00, 10.00),
                        ("rough", -0.10, 0.40),
                        ("bright", -0.20, 0.30),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "pluck bass",
        &[Draw::Of(&[
            (
                "round",
                &[
                    ("bite", -1.0, -0.6),
                    ("chest", 0.1, 0.4),
                    ("bright", -0.5, -0.1),
                ],
            ),
            (
                "ringing",
                &[
                    ("bite", 0.1, 0.35),
                    ("bright", -0.2, 0.3),
                    ("chest", -0.5, -0.2),
                ],
            ),
            (
                "two, a little apart",
                &[
                    ("spread", 2.5, 4.0),
                    ("bite", -0.7, -0.3),
                    ("bright", 0.3, 0.8),
                ],
            ),
            (
                "scraped",
                &[
                    ("hiss", 0.40, 0.80),
                    ("bright", -0.10, 0.30),
                    ("bite", -0.50, -0.10),
                ],
            ),
            (
                "through a throat",
                &[
                    ("throat", 0.20, 0.35),
                    ("mouth-size", -0.80, -0.40),
                    ("bite", -0.50, -0.10),
                    ("chest", 0.40, 0.80),
                    ("bright", -0.70, -0.40),
                ],
            ),
            (
                "driven hard",
                &[
                    ("drive", 5.00, 9.00),
                    ("bright", -0.30, 0.20),
                    ("bite", -0.60, -0.20),
                ],
            ),
        ])],
    ),
    (
        "underwater bass",
        &[
            Draw::Of(&[
                ("very deep", &[("bright", -1.0, -0.6), ("bite", -0.6, -0.2)]),
                ("near the top", &[("bright", 0.6, 1.0), ("bite", -0.4, 0.0)]),
                (
                    "ringing",
                    &[
                        ("bite", 0.3, 0.7),
                        ("chest", -0.5, -0.2),
                        ("bright", -0.2, 0.2),
                    ],
                ),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", -0.90, -0.50),
                        ("bright", -0.60, -0.30),
                        ("bite", -0.20, 0.10),
                    ],
                ),
                (
                    "a full belly",
                    &[
                        ("chest", 0.60, 1.00),
                        ("bright", 0.10, 0.40),
                        ("bite", -1.00, -0.70),
                    ],
                ),
                (
                    "driven hard",
                    &[
                        ("drive", 8.00, 12.00),
                        ("bright", 0.50, 0.80),
                        ("bite", -0.60, -0.30),
                        ("chest", 0.00, 0.30),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "broken radio",
        &[Draw::Of(&[
            (
                "a small speaker",
                &[
                    ("mouth-size", 0.4, 0.9),
                    ("bright", 0.2, 0.6),
                    ("hiss", -0.2, 0.1),
                ],
            ),
            (
                "a dull one",
                &[
                    ("mouth-size", -0.8, -0.4),
                    ("bright", -0.7, -0.3),
                    ("hiss", -0.4, -0.1),
                ],
            ),
            (
                "between stations",
                &[
                    ("hiss", 0.20, 0.50),
                    ("bite", 0.20, 0.60),
                    ("bright", -0.40, 0.10),
                ],
            ),
            (
                "clean for once",
                &[
                    ("drive", -12.00, -8.00),
                    ("hiss", -1.00, -0.60),
                    ("bright", 0.20, 0.50),
                    ("mouth-size", -0.40, 0.00),
                ],
            ),
            (
                "an old set in a box",
                &[
                    ("chest", 0.50, 0.90),
                    ("bright", -0.90, -0.50),
                    ("bite", 0.30, 0.70),
                ],
            ),
            (
                "overloaded",
                &[
                    ("drive", 5.00, 9.00),
                    ("rough", 0.50, 0.90),
                    ("bright", -0.30, 0.10),
                ],
            ),
        ])],
    ),
    (
        "grinder bass",
        &[
            Draw::Of(&[
                (
                    "slow and smooth",
                    &[("rough", -1.0, -0.6), ("bright", -0.4, 0.2)],
                ),
                (
                    "grinding",
                    &[
                        ("rough", 0.3, 0.7),
                        ("bright", 0.3, 0.9),
                        ("chest", -0.5, -0.2),
                    ],
                ),
                (
                    "ringing",
                    &[
                        ("bite", 0.6, 1.0),
                        ("bright", 0.0, 0.5),
                        ("rough", -0.3, 0.1),
                    ],
                ),
                (
                    "through a throat",
                    &[
                        ("throat", 0.25, 0.35),
                        ("mouth-size", 0.50, 0.90),
                        ("bright", -0.60, -0.30),
                        ("bite", 0.10, 0.40),
                    ],
                ),
                (
                    "dry gears",
                    &[
                        ("hiss", 0.50, 0.80),
                        ("bright", 0.80, 1.00),
                        ("rough", -0.20, 0.20),
                        ("bite", -0.70, -0.40),
                    ],
                ),
                (
                    "under the floor",
                    &[
                        ("chest", 0.50, 0.90),
                        ("bright", -1.00, -0.70),
                        ("rough", -0.30, 0.30),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "horn bass",
        &[
            Draw::Of(&[
                (
                    "a low section",
                    &[("mouth-size", -0.9, -0.5), ("bright", -0.8, -0.4)],
                ),
                (
                    "a bright one",
                    &[
                        ("mouth-size", 0.2, 0.6),
                        ("bright", 0.3, 0.8),
                        ("bite", 0.2, 0.6),
                    ],
                ),
                (
                    "one in a hand",
                    &[
                        ("bite", 0.5, 0.9),
                        ("mouth-size", -0.4, 0.0),
                        ("bright", -0.6, -0.2),
                    ],
                ),
                (
                    "breathy",
                    &[
                        ("hiss", 0.70, 1.00),
                        ("bright", 0.70, 1.00),
                        ("bite", -0.80, -0.40),
                        ("mouth-size", -0.20, 0.20),
                    ],
                ),
                (
                    "blaring",
                    &[
                        ("drive", 8.00, 12.00),
                        ("bright", 0.10, 0.40),
                        ("mouth-size", 0.60, 0.90),
                        ("chest", 0.30, 0.60),
                    ],
                ),
                (
                    "from the chest",
                    &[
                        ("chest", 0.60, 1.00),
                        ("throat", -0.50, -0.30),
                        ("bright", -0.30, 0.00),
                        ("bite", -1.00, -0.70),
                    ],
                ),
            ]),
            Draw::Word("spread", 0.5, 1.8),
        ],
    ),
    (
        "plain bass",
        &[Draw::Of(&[
            (
                "round",
                &[
                    ("chest", 0.20, 0.60),
                    ("rough", -1.00, -0.70),
                    ("bright", -1.00, -0.70),
                ],
            ),
            (
                "with a reed in it",
                &[
                    ("rough", 0.60, 1.00),
                    ("drive", 4.00, 8.00),
                    ("bright", 0.50, 1.00),
                ],
            ),
            (
                "thin",
                &[
                    ("chest", -1.00, -0.70),
                    ("bright", -0.70, -0.40),
                    ("bite", -0.50, 0.00),
                ],
            ),
            (
                "breathing",
                &[
                    ("hiss", 0.60, 0.90),
                    ("bright", 0.70, 1.00),
                    ("rough", -1.00, -0.70),
                ],
            ),
            (
                "through a throat",
                &[
                    ("throat", 0.25, 0.35),
                    ("mouth-size", 0.50, 0.90),
                    ("rough", 0.00, 0.30),
                    ("bright", 0.70, 1.00),
                    ("bite", 0.60, 1.00),
                ],
            ),
            (
                "far apart",
                &[
                    ("spread", 3.00, 4.00),
                    ("rough", -0.50, -0.20),
                    ("bright", -0.20, 0.10),
                ],
            ),
        ])],
    ),
    (
        "bright bass",
        &[Draw::Of(&[
            ("half shut", &[("bright", -1.0, -0.6), ("bite", -0.3, 0.2)]),
            ("open", &[("bright", -0.20, 0.10), ("spread", 1.0, 1.8)]),
            (
                "ringing",
                &[
                    ("bite", 0.40, 0.65),
                    ("bright", -1.00, -0.70),
                    ("spread", 0.4, 0.9),
                ],
            ),
            (
                "breathing",
                &[
                    ("hiss", 0.70, 1.00),
                    ("bright", 0.20, 0.60),
                    ("bite", -0.70, -0.30),
                ],
            ),
            (
                "through a throat",
                &[
                    ("throat", 0.25, 0.35),
                    ("mouth-size", 0.50, 0.90),
                    ("bright", -0.40, -0.20),
                    ("bite", -0.40, -0.10),
                    ("chest", 0.60, 1.00),
                ],
            ),
            (
                "driven hard",
                &[
                    ("drive", 8.00, 12.00),
                    ("bright", -0.50, -0.25),
                    ("spread", 0.60, 1.20),
                    ("chest", -0.40, -0.10),
                ],
            ),
        ])],
    ),
];

crate::song::kind!(Wobble {
    hit: Wub,
    ports: {
        MOUTH: Ratio = Release(-1.0, 1.0, 0.0) [Timbre],
        PITCH: Semitones = Release(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Release(-60.0, 12.0, 0.0) [Gain],
        DRIVE: Db = Block(-24.0, 24.0, 0.0) [Drive] as "drive",
        FOLD: Ratio = Block(-1.0, 1.0, 0.0) [Drive]
            as "fold": "how far it is torn: -1 only pressed, 0 its own, 1 folded over itself",
        THROAT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "throat": "how loud its throat speaks: -1 not at all, 0 its own, 1 most",
        VOICE: Ratio = Block(0.0, 14.0, 0.0) [Timbre]
            as "voice": "whose sound it has: 0 its own, 1 to 14 yoi, talking, metallic, hollow, reese, torn, bell, pluck, underwater, radio, grinder, horn, plain, bright",
        ROUGH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "rough": "how far its sine is pushed about: -1 smooth, 0 its own, 1 rough",
        VOWEL: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "mouth-size": "how big the mouth is that says it: -1 large and dark, 0 its own, 1 small",
        BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
        BRIGHT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "spread",
        CHEST: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "chest": "how much of it is left clean under what breaks it: -1 none, 0 its own, 1 most",
        BREATH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "hiss": "the hiss in it: -1 none, 0 its own, 1 as much as a radio's",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |w, prep| WobbleNode::new(w, prep),
    // (The pitches the model plays: one it cannot is refused, never played
    // at another.)
    playable: |w| w.pitch.is_finite() && (Patch::RANGE.0..=Patch::RANGE.1).contains(&w.pitch),
});

/// What the node's ports turn, the drive aside.
const TURNS: [Port<Wobble, Ratio>; 10] = [
    Wobble::FOLD,
    Wobble::THROAT,
    Wobble::VOICE,
    Wobble::ROUGH,
    Wobble::VOWEL,
    Wobble::BITE,
    Wobble::BRIGHT,
    Wobble::SPREAD,
    Wobble::CHEST,
    Wobble::BREATH,
];

/// The drive's port and [`TURNS`]', untouched.
const UNTURNED: (f32, [f32; 10]) = (0.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

/// `own` (or the character asked for) turned as the ports say.
fn turned(own: Patch, (db, turns): (f32, [f32; 10])) -> Patch {
    let [
        fold,
        throat,
        voice,
        rough,
        vowel,
        bite,
        bright,
        spread,
        chest,
        breath,
    ] = turns;
    let who = (voice.round() as usize).checked_sub(1);
    let p = who.and_then(|k| CHARACTERS.get(k)).map_or(own, |c| c.patch);
    let said = (0.5 * vowel).exp2();
    let (top, ring) = ((1.2 * bright).exp2(), (1.2 * bite).exp2());
    let ((a, b), (c, d)) = p.formants;
    // (Saws alone have no sine to push about: some of one comes in with it.)
    let (blend, index) = match p.blend {
        0.0 => (0.45 * rough.max(0.0), (0.6, 3.0)),
        own => (own, p.index),
    };
    Patch {
        blend,
        drive: (p.drive * gain(db)).clamp(0.0, 16.0),
        fold: (p.fold + fold).clamp(0.0, 1.0),
        throat: (p.throat + throat).clamp(0.0, 1.0),
        index: (index.0 * rough.exp2(), index.1 * rough.exp2()),
        feedback: p.feedback * rough.exp2(),
        formants: ((a * said, b * said), (c * said, d * said)),
        resonance: (p.resonance * ring).clamp(0.5, 9.0),
        after_q: (p.after_q * ring).clamp(0.5, 4.0),
        cutoff: (p.cutoff.0, p.cutoff.1 * top),
        after: (p.after.0, (p.after.1 * top).min(p.after.1.max(6_500.0))),
        detune: p.detune * spread,
        unison: p.unison * spread,
        body: (p.body + chest).max(0.0),
        noise: (p.noise + 0.6 * breath).max(0.0),
        // (As loud whatever is turned, near enough.)
        makeup: p.makeup * gain(-3.0 * bite - 0.28 * db - chest),
        ..p
    }
}

struct WobbleNode {
    wobble: dsp::Wobble,
    made: Patch,
    /// The note it plays, until its `Off` or a note takes over; and the note
    /// let go that still sounds.
    owner: Option<Occurrence>,
    released: Option<Released>,
    /// Its ports as last read ([`UNTURNED`]).
    said: (f32, [f32; 10]),
    out: Outs<2>,
}

/// A note let go that still sounds: for each of its values (mouth, pitch,
/// gain), whether it follows what is bound to the port, else the value it
/// held at its `Off`.
#[derive(Clone, Copy)]
struct Released {
    follows: [bool; 3],
    held: [f32; 3],
}

/// Note `occ`'s mouth, pitch and gain at frame `i`.
fn own(cx: &Run<'_>, occ: Occurrence, i: usize) -> [f32; 3] {
    [
        cx.note_value(occ, Wobble::MOUTH).at(i),
        cx.note_value(occ, Wobble::PITCH).at(i),
        cx.note_value(occ, Wobble::GAIN).at(i),
    ]
}

/// What is bound to the per-note ports for every note, at frame `i`.
fn bound(cx: &Run<'_>, i: usize) -> [f32; 3] {
    [
        cx.value(Wobble::MOUTH).at(i),
        cx.value(Wobble::PITCH).at(i),
        cx.value(Wobble::GAIN).at(i),
    ]
}

/// The voice played with a note's mouth, pitch and gain (dB).
fn play(wobble: &mut dsp::Wobble, [mouth, pitch, db]: [f32; 3]) {
    wobble.express(mouth, pitch, gain(db));
}

impl WobbleNode {
    fn new(w: &Wobble, prep: Prepare) -> WobbleNode {
        WobbleNode {
            wobble: dsp::Wobble::new(prep.rate as f32, w.preset.patch),
            made: w.preset.patch,
            owner: None,
            released: None,
            said: UNTURNED,
            out: Outs::new(),
        }
    }
}

impl Node for WobbleNode {
    fn reset(&mut self) {
        self.wobble.reset();
        (self.owner, self.released) = (None, None);
        self.said = UNTURNED;
        self.wobble.set(self.made);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let said = (
            cx.value(Wobble::DRIVE).at(0),
            TURNS.map(|port| cx.value(port).at(0)),
        );
        if said != self.said {
            self.said = said;
            self.wobble.set(turned(self.made, said));
        }
        let WobbleNode {
            wobble,
            owner,
            released,
            out,
            ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                for i in a..b {
                    // (The note held, else the note let go while it sounds:
                    // each value as it follows.)
                    match (*owner, *released) {
                        (Some(occ), _) => play(wobble, own(cx, occ, i)),
                        (None, Some(r)) if wobble.sounds() => {
                            let now = bound(cx, i);
                            let mut v = r.held;
                            for ((v, f), n) in v.iter_mut().zip(r.follows).zip(now) {
                                if f {
                                    *v = n;
                                }
                            }
                            play(wobble, v);
                        }
                        _ => {}
                    }
                    let (l, r) = wobble.run_stereo();
                    out.put(0, i, l);
                    out.put(1, i, r);
                }
            }
            Step::Event(e) => match e.what {
                What::On {
                    hit,
                    velocity,
                    span,
                    elapsed,
                } => {
                    if let Some(w) = cx.hit::<Wub>(hit) {
                        // (Taking over a sounding voice: what drives the
                        // mouth changes, crossfaded.)
                        if wobble.sounds() {
                            wobble.handoff();
                        }
                        let span = if span == 0 { u64::MAX / 4 } else { span };
                        wobble.start(w.mouth, dsp::hz(w.pitch), velocity, span, elapsed);
                        *owner = Some(e.occ);
                        *released = None;
                    }
                }
                What::Off => {
                    if *owner == Some(e.occ) {
                        // (Its values on this frame, and which of them came
                        // from what is bound, not from the note itself:
                        // those it keeps following.)
                        let held = own(cx, e.occ, e.at as usize);
                        let follows = [
                            !cx.note_overrides(e.occ, Wobble::MOUTH),
                            !cx.note_overrides(e.occ, Wobble::PITCH),
                            !cx.note_overrides(e.occ, Wobble::GAIN),
                        ];
                        play(wobble, held);
                        wobble.let_go();
                        *owner = None;
                        *released = Some(Released { follows, held });
                    }
                }
                What::Onset { .. } => {}
            },
        });
        self.out.send(cx);
        if self.owner.is_none() && self.wobble.quiet() {
            self.released = None;
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
