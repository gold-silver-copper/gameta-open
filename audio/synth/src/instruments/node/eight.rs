//! The 808 as a bass, as a node on the voices shape ([`super::voices`]): one
//! model ([`dsp::Bass808`]: the drum machine's own circuit, tuned, slid and
//! driven) and its tones, one a row.
//!
//! **Hit:** a [`Tone`]: a pitch, joined to the one before or not.
//!
//! **Ownership:** the shape's; mono. A new note strikes it again; a joined
//! one slides there while it rings, in the seconds `SLIDE` says, and is not
//! struck.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB), `BRIGHT` (its top:
//! an octave and a half down to as much up) and what a player turns while it
//! sounds: `DRIVE` (dB into the clip), `HOLD` (how long the dirt lasts),
//! `OCTAVE` (the octave above); and what is read where a note begins: `SLIDE`
//! (seconds the way to it takes where it is joined; under 0 its own), `DROP`
//! (semitones more it falls from),
//! `PUNCH` and `SIGH` (times its own). For the node `RING`, `RELEASE`,
//! `CLICK`, `UNSTEADY` and `FALL` (each times its own), `KNEE` and `UNEVEN`
//! (added to its own), `WEIGHT` (dB under 90 Hz) and `TUNE` (semitones).
//! Every one at its default is the row as it stands.
//!
//! **Outputs:** one stereo pair, the same on both sides.

use super::sounds::Draw;
use super::voices::{Family, Player, Tone, Voices};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Ratio, Seconds, Semitones, Shape};
use dsp::{Bass808, Tone808};

/// An 808: its name, what it is, and how the one model is set for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EightPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub tone: Tone808,
}

impl EightPreset {
    pub const FAMILY: Group = Group::Synth;
    pub const KIND: Role = Role::Bass;

    pub fn named(name: &str) -> Option<&'static EightPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

pub const PLAIN: EightPreset = EightPreset {
    name: "808 bass",
    says: "the drum machine's plain drum, tuned: a clean, round hum",
    // (Hardly driven and hardly falling onto its note: what tells it from the
    // long one. The little there is of both is under hearing beside its own
    // sigh, and is what `edge`, `dirt` and `drop-time` turn. It rings as long
    // as a held riff needs it, no longer.)
    tone: Tone808 {
        ring: 7.2,
        drop: 0.1,
        click: 0.8,
        drive: 3.0,
        bias: 0.0,
        tone: 900.0,
        level: 0.49,
        ..Tone808::PLAIN
    },
};
pub const LONG: EightPreset = EightPreset {
    name: "long 808",
    says: "a clean 808 that rings on, its bite gone in half a second",
    tone: Tone808 {
        ring: 30.0,
        drop: 5.0,
        drive: 14.0,
        bias: 0.3,
        tone: 1_800.0,
        level: 0.242,
        ..Tone808::PLAIN
    },
};
pub const SPINZ: EightPreset = EightPreset {
    name: "808 spinz",
    says: "a tight driven 808 with a little grit and a click",
    tone: Tone808 {
        ring: 9.0,
        drop: 12.0,
        click: 0.8,
        drive: 22.0,
        knee: 0.3,
        bias: 0.17,
        hold: 0.2,
        tone: 3_500.0,
        weight: 2.0,
        level: 0.164,
        ..Tone808::PLAIN
    },
};
pub const ZAY: EightPreset = EightPreset {
    name: "808 zay",
    says: "a long, warm, distorted 808",
    tone: Tone808 {
        ring: 14.0,
        slide: 0.2,
        drop: 7.0,
        drop_time: 0.05,
        drive: 25.0,
        bias: 0.27,
        hold: 0.3,
        tone: 2_000.0,
        weight: 3.0,
        level: 0.165,
        ..Tone808::PLAIN
    },
};
pub const GLIDE: EightPreset = EightPreset {
    name: "808 glide",
    says: "a smooth 808 made to slide",
    tone: Tone808 {
        ring: 12.0,
        slide: 0.35,
        drop: 5.0,
        click: 0.2,
        drive: 21.0,
        bias: 0.15,
        hold: 0.2,
        tone: 2_200.0,
        weight: 1.5,
        level: 0.181,
        ..Tone808::PLAIN
    },
};
pub const BLOWN: EightPreset = EightPreset {
    name: "808 blown",
    says: "an 808 blown out nearly to a square",
    tone: Tone808 {
        ring: 8.0,
        drop: 12.0,
        click: 1.0,
        drive: 29.0,
        knee: 0.6,
        bias: 0.45,
        hold: 0.5,
        tone: 4_000.0,
        weight: 1.0,
        level: 0.222,
        ..Tone808::PLAIN
    },
};
pub const SCREW: EightPreset = EightPreset {
    name: "808 screw",
    says: "a slow, low, very long 808",
    tone: Tone808 {
        ring: 22.0,
        slide: 0.9,
        drop: 9.0,
        drop_time: 0.12,
        click: 0.1,
        drive: 23.0,
        bias: 0.22,
        hold: 0.35,
        tone: 1_000.0,
        weight: 4.5,
        level: 0.166,
        ..Tone808::PLAIN
    },
};

/// The rows of [`Eights`].
pub const PRESETS: &[EightPreset] = &[PLAIN, LONG, SPINZ, ZAY, GLIDE, BLOWN, SCREW];

/// An 808 bass node: a row, its notes' unsteadiness from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eights {
    pub preset: EightPreset,
    pub seed: u32,
}

impl Eights {
    pub fn new(preset: EightPreset) -> Eights {
        Eights {
            preset,
            seed: 0x808,
        }
    }

    pub fn named(name: &str) -> Option<Eights> {
        EightPreset::named(name).map(|p| Eights::new(*p))
    }
}

/// What the driven 808s may each be, all round their own drive: how it breaks,
/// how dark it is and how it is struck.
const DRIVEN: &[Draw] = &[
    Draw::Of(&[
        (
            "hardly broken",
            &[
                ("drive", -13.00, -9.00),
                ("edge", -0.40, 0.00),
                ("bright", -0.20, 0.20),
                ("deep", 1.00, 3.00),
            ],
        ),
        (
            "dark",
            &[
                ("bright", -1.00, -0.80),
                ("deep", 2.00, 4.00),
                ("drive", 0.00, 4.00),
            ],
        ),
        (
            "nearly a square",
            &[
                ("drive", 4.00, 9.00),
                ("edge", 0.40, 0.80),
                ("dirt", 0.50, 0.90),
                ("bright", 0.00, 0.30),
            ],
        ),
        (
            "leaning one way",
            &[
                ("uneven", 0.40, 0.70),
                ("dirt", 0.20, 0.50),
                ("bright", 0.10, 0.30),
                ("deep", -6.00, -4.00),
            ],
        ),
        (
            "its octave with it",
            &[
                ("octave", 0.70, 1.00),
                ("drive", -7.00, -3.00),
                ("bright", -0.30, 0.10),
            ],
        ),
        (
            "a hard blow, then round",
            &[
                ("knock", 3.00, 4.00),
                ("drop", 10.00, 18.00),
                ("drive", -15.00, -11.00),
                ("bright", 0.10, 0.30),
                ("deep", -3.00, -1.00),
            ],
        ),
    ]),
    Draw::Word("punch", 0.3, 1.0),
    Draw::Word("sigh", 0.4, 1.4),
];

/// What is drawn of an 808 that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    ("808 spinz", DRIVEN),
    ("808 zay", DRIVEN),
    ("808 glide", DRIVEN),
    ("808 screw", DRIVEN),
    (
        "808 bass",
        &[
            Draw::Of(&[
                (
                    "a clean sine",
                    &[
                        ("drive", -3.00, -1.00),
                        ("deep", 2.00, 5.00),
                        ("bright", -1.00, -0.60),
                    ],
                ),
                (
                    "its octave with it",
                    &[
                        ("octave", 0.60, 1.00),
                        ("drive", 2.00, 6.00),
                        ("bright", 0.20, 0.60),
                        ("deep", -4.00, -2.00),
                    ],
                ),
                (
                    "warm",
                    &[
                        ("drive", 9.00, 13.00),
                        ("dirt", 0.40, 0.80),
                        ("bright", -0.80, -0.40),
                        ("deep", 0.00, 2.00),
                    ],
                ),
                (
                    "leaning one way",
                    &[
                        ("drive", 14.00, 19.00),
                        ("uneven", 0.40, 0.70),
                        ("dirt", 0.40, 0.70),
                        ("bright", 0.40, 0.80),
                        ("deep", -6.00, -4.00),
                    ],
                ),
                (
                    "a hard blow, then round",
                    &[
                        ("knock", 2.20, 3.00),
                        ("drop", 10.00, 18.00),
                        ("bright", -0.20, 0.10),
                        ("deep", -1.00, 1.00),
                    ],
                ),
                (
                    "nearly a square",
                    &[
                        ("drive", 19.00, 24.00),
                        ("edge", 0.50, 0.90),
                        ("dirt", 0.70, 1.00),
                        ("bright", 0.60, 1.00),
                    ],
                ),
            ]),
            Draw::Word("punch", 0.3, 1.0),
            Draw::Word("sigh", 0.4, 1.4),
        ],
    ),
    (
        "808 blown",
        &[
            Draw::Of(&[
                (
                    "behind a wall",
                    &[
                        ("bright", -1.00, -0.80),
                        ("deep", 4.00, 6.00),
                        ("drive", -4.00, 0.00),
                    ],
                ),
                (
                    "a hard square",
                    &[
                        ("edge", 0.20, 0.40),
                        ("uneven", -0.45, -0.30),
                        ("dirt", 0.60, 1.00),
                        ("bright", -0.10, 0.20),
                    ],
                ),
                (
                    "torn to one side",
                    &[
                        ("uneven", 0.30, 0.50),
                        ("bright", 0.10, 0.30),
                        ("edge", -0.90, -0.60),
                        ("deep", -4.00, -2.00),
                    ],
                ),
                (
                    "half blown",
                    &[
                        ("drive", -20.00, -15.00),
                        ("edge", -0.60, -0.30),
                        ("bright", -0.30, 0.10),
                    ],
                ),
                (
                    "its octave with it",
                    &[
                        ("octave", 0.5, 0.9),
                        ("drive", -8.0, -4.0),
                        ("bright", -0.5, -0.1),
                    ],
                ),
                (
                    "a hard blow, then round",
                    &[
                        ("knock", 2.4, 3.6),
                        ("drive", -14.0, -10.0),
                        ("drop", 4.0, 10.0),
                        ("bright", -0.9, -0.5),
                        ("deep", 1.0, 3.0),
                    ],
                ),
                (
                    "thin and torn",
                    &[
                        ("deep", -11.00, -8.00),
                        ("bright", 0.20, 0.40),
                        ("drive", -9.00, -5.00),
                    ],
                ),
            ]),
            Draw::Word("punch", 0.3, 1.0),
            Draw::Word("sigh", 0.4, 1.4),
        ],
    ),
    (
        "long 808",
        &[
            Draw::Of(&[
                (
                    "a clean sine",
                    &[
                        ("drive", -9.00, -6.00),
                        ("deep", -3.00, -1.00),
                        ("bright", 0.00, 0.30),
                    ],
                ),
                (
                    "its octave with it",
                    &[
                        ("octave", 0.35, 0.7),
                        ("drive", -8.0, -4.0),
                        ("deep", -2.0, 0.0),
                    ],
                ),
                (
                    "warm and even",
                    &[
                        ("drive", 1.00, 5.00),
                        ("dirt", 0.50, 0.90),
                        ("edge", -0.80, -0.30),
                        ("bright", -0.10, 0.20),
                        ("deep", -2.00, 0.00),
                    ],
                ),
                (
                    "driven to a square",
                    &[
                        ("drive", 9.0, 14.0),
                        ("edge", 0.4, 0.9),
                        ("dirt", 0.6, 0.9),
                        ("bright", 0.0, 0.4),
                    ],
                ),
                (
                    "leaning one way",
                    &[
                        ("drive", 8.00, 12.00),
                        ("uneven", 0.40, 0.70),
                        ("dirt", 0.20, 0.50),
                        ("bright", 0.20, 0.50),
                        ("deep", -6.00, -4.00),
                    ],
                ),
                (
                    "a hard blow, then round",
                    &[
                        ("knock", 2.2, 3.6),
                        ("drive", -6.0, -2.0),
                        ("drop", 6.0, 14.0),
                        ("deep", 1.0, 3.0),
                    ],
                ),
                (
                    "deep and dark",
                    &[
                        ("deep", 7.00, 10.00),
                        ("bright", -1.00, -0.80),
                        ("drive", -1.00, 3.00),
                    ],
                ),
            ]),
            Draw::Word("punch", 0.3, 1.0),
            Draw::Word("sigh", 0.4, 1.4),
        ],
    ),
];

crate::song::kind!(Eights {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        BRIGHT: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        DRIVE: Db = Held(-24.0, 24.0, 0.0) [Drive] as "drive",
        HOLD: Ratio = Held(0.0, 1.0, 0.0) [Drive]
            as "dirt": "how long its dirt lasts: 0 gone before the note is, 1 as long as it rings",
        OCTAVE: Ratio = Held(0.0, 1.0, 0.0) [Timbre]
            as "octave": "how much of the octave above is heard with it: 0 none, 1 as much as the note",
        SLIDE: Seconds = Strike(-1.0, 10.0, -1.0) [Pitch]
            as "slide" own 0.0 "each 808 slides as fast as it is made to",
        DROP: Semitones = Strike(0.0, 36.0, 0.0) [Pitch]
            as "drop": "how many half steps higher it is struck, to fall onto its note, besides its own",
        PUNCH: Ratio = Strike(0.0, 1.0, 1.0) [Timbre]
            as "punch": "how far the blow throws its pitch up for a moment, times its own",
        SIGH: Ratio = Strike(0.0, 2.0, 1.0) [Pitch]
            as "sigh": "how far over its note it hangs as it begins, times its own",
        RING: Ratio = Block(0.02, 4.0, 1.0) [Gain] as "ring",
        RELEASE: Ratio = Block(0.1, 50.0, 1.0) [Gain] as "release",
        CLICK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        UNSTEADY: Ratio = Block(0.0, 10.0, 1.0) [Pitch] as "unsteady",
        FALL: Ratio = Block(0.1, 10.0, 1.0) [Pitch]
            as "drop-time": "how long it falls onto its note, times its own",
        KNEE: Ratio = Block(-1.0, 1.0, 0.0) [Drive]
            as "edge": "how sharply it breaks when driven: rounder at -1, 0 its own, harder at 1",
        UNEVEN: Ratio = Block(-1.0, 1.0, 0.0) [Drive]
            as "uneven": "how much further it breaks one way than the other: 0 its own",
        WEIGHT: Db = Block(-12.0, 12.0, 0.0) [Timbre]
            as "deep": "how much more there is of it under 90 Hz, from its own",
        TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "tune",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 10 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
});

impl Family for Eights {
    type Player = EightPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, index: usize) -> EightPlayer {
        let seed = self.seed.wrapping_add(index as u32);
        EightPlayer {
            bass: Bass808::new(rate, self.preset.tone, seed),
            own: self.preset.tone,
            played: PLAYED,
            built: BUILT,
            pitch: 0.0,
            blow: 1.0,
            eased: 1.0,
            ease: dsp::coef(rate, 0.004),
            struck: None,
        }
    }

    fn legato(&self, hit: &Tone) -> bool {
        hit.legato
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![
            ("note", Tone::at(pitch)),
            ("legato", Tone::at(pitch).legato()),
        ]
    }

    fn range(&self) -> (f32, f32) {
        (24.0, 60.0)
    }

    fn lasts(&self) -> bool {
        false
    }
}

/// What a player turns, as it is with nobody turning it: the top, then
/// `DRIVE`, `HOLD`, `OCTAVE`, `SLIDE`, `DROP`, `PUNCH`, `SIGH`; and what the
/// node is set to: `RING`, `RELEASE`, `CLICK`, `UNSTEADY`, `FALL`, `KNEE`,
/// `UNEVEN`, `WEIGHT`, `TUNE`.
const PLAYED: [f32; 8] = [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 1.0];
const BUILT: [f32; 9] = [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
/// The drive (dB) from which on more of it makes an 808 no louder.
const FULL: f32 = 25.0;
/// Octaves the top moves at the most.
const BRIGHTER: f32 = 1.5;

/// The one player of an 808 bass.
pub struct EightPlayer {
    bass: Bass808,
    own: Tone808,
    played: [f32; 8],
    built: [f32; 9],
    pitch: f32,
    /// What is taken back of the `PUNCH` its note was struck with (a level),
    /// where that is now, how it gets there (what rings on from the note before
    /// is not to jump), and whether a strike is yet to say it.
    blow: f32,
    eased: f32,
    ease: f32,
    struck: Option<bool>,
}

impl EightPlayer {
    /// The row as it is turned now.
    fn turn(&mut self) {
        let own = self.own;
        let [bright, drive, hold, octave, slide, drop, punch, sigh] = self.played;
        let [
            ring,
            release,
            click,
            unsteady,
            fall,
            knee,
            uneven,
            weight,
            tune,
        ] = self.built;
        self.bass.push(self.pitch + tune);
        // (What each makes it louder by, measured over all seven rows: taken
        // back, so that a sound may be drawn and the mix stands.)
        // (Driven as far as that it is full: further is squarer and no louder.)
        let driven = (own.drive + drive).min(FULL) - own.drive.min(FULL);
        let louder = 0.36 * driven + 0.5 * weight - 0.9 * bright + 3.2 * octave
            - 1.6 * hold
            - 2.0 * knee
            - 0.1 * (click - 1.0);
        self.bass.set(Tone808 {
            ring: own.ring * ring,
            stop: own.stop * release,
            slide: if slide < 0.0 { own.slide } else { slide },
            drop: own.drop + drop,
            drop_time: own.drop_time * fall,
            punch: own.punch * punch,
            sigh: own.sigh * sigh,
            // (Up to its own the pulse; over it a blow beside it.)
            click: own.click * click.min(1.0),
            knock: own.knock + (click - 1.0).max(0.0) / 3.0,
            drive: own.drive + drive,
            knee: own.knee + knee,
            bias: own.bias + uneven,
            hold: own.hold + hold * (1.0 - own.hold),
            octave: own.octave + octave,
            tone: own.tone * (BRIGHTER * bright).exp2(),
            weight: own.weight + weight,
            unsteady: own.unsteady * unsteady,
            level: own.level * super::gain(-louder),
        });
    }
}

/// `given` put in the place of `kept`: whether any of it is new.
fn news(kept: &mut [f32], given: &[f32]) -> bool {
    let mut new = false;
    for (k, g) in kept.iter_mut().zip(given) {
        if g.is_finite() && k.to_bits() != g.to_bits() {
            (*k, new) = (*g, true);
        }
    }
    new
}

impl Player for EightPlayer {
    type Hit = Tone;

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, elapsed: u64) {
        self.struck = Some(self.bass.quiet());
        self.bass.note(hit.pitch, vel, elapsed);
    }

    fn slide(&mut self, hit: &Tone, vel: f32, _span: u64) {
        self.bass.slide(hit.pitch, vel);
    }

    fn release(&mut self) {
        self.bass.release();
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let [bright, rest @ ..] = &mut self.played;
        let turned = news(std::slice::from_mut(bright), &[timbre]) | news(rest, extras);
        let bent = news(std::slice::from_mut(&mut self.pitch), &[pitch]);
        if turned {
            self.turn();
        } else if bent {
            // (A bend moves the pitch alone, every sample of it.)
            let [.., tune] = self.built;
            self.bass.push(self.pitch + tune);
        }
    }

    fn set(&mut self, settings: &[f32]) {
        if news(&mut self.built, settings) {
            self.turn();
        }
    }

    fn run(&mut self) -> [f32; 2] {
        if let Some(alone) = self.struck.take() {
            let [.., punch, _] = self.played;
            self.blow = super::gain(-4.2 * (punch - 1.0));
            if alone {
                self.eased = self.blow;
            }
        }
        dsp::glide(&mut self.eased, self.blow, self.ease);
        [self.bass.run() * self.eased; 2]
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &EightPlayer) {
        (self.bass, self.own) = (made.bass, made.own);
        (self.played, self.built, self.pitch) = (made.played, made.built, made.pitch);
        (self.blow, self.eased, self.struck) = (made.blow, made.eased, made.struck);
    }
}
