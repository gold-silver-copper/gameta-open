//! The pipe organ as nodes: one persistent [`dsp::Organ`] per node — ranks
//! of pipes sharing one wind chest, one tremulant, and one swell box — a
//! kind per registration so each exposes a stop port per stop it draws:
//! the full organ ([`Pipes`]), its pads ([`PipePads`]) and its pedal
//! ([`PipePedal`]).
//!
//! **Hit:** a [`Key`]: a pitch and how the key is pressed ([`Press`]: a
//! note, staccato, the swell box opening, the tremulant).
//!
//! **Ownership:** a key is its occurrence's. A key sounds until its `Off`,
//! then its pallet closes and its pipes speak no more while other held keys
//! continue on the same wind chest. Notes past the song's pool steal the
//! oldest held key (counted). Pitches outside the registration's keys are
//! refused when the song is built.
//!
//! **Ports:** per note `PITCH` (semitones: two at most each way), `GAIN`
//! (dB) and `TIMBRE` (a tilt: -1 dark, 1 bright); for the node a port a stop,
//! by its name: how far it is drawn (0 in, 1 out, in the registration's
//! order); and what is set for the whole organ ([`Loft`]): `SWELL`, `TREMOLO`,
//! `TREMOLO_SPEED`, `CHIFF`, `SAG`, `AIR`, `KNOCK`.
//!
//! **Outputs:** one stereo pair.

use super::Listed;
use super::sounds::Draw;
use super::whole::{Instrument, On, Whole, shade};
use crate::instruments::Kind as Role;
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::{Loft, Press, Registration};

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "pipes",
        &[Draw::Of(&[
            ("the chorus", &[("swell", 0.95, 1.0), ("trim", 0.0, 0.0)]),
            (
                "plain, let in softly",
                &[
                    ("two", 0.0, 0.0),
                    ("quint", 0.0, 0.0),
                    ("one", 0.0, 0.0),
                    ("four", 0.8, 1.0),
                    ("flute", 1.0, 1.0),
                    ("attack", -0.8, -0.4),
                    ("trim", 0.9, 0.9),
                ],
            ),
            (
                "flutes",
                &[
                    ("eight", 0.0, 0.0),
                    ("four", 0.0, 0.0),
                    ("quint", 0.0, 0.0),
                    ("one", 0.0, 0.0),
                    ("flute", 1.0, 1.0),
                    ("sixteen", 0.2, 0.3),
                    ("two", 0.7, 0.9),
                    ("chiff", 1.2, 2.0),
                    ("trim", 3.6, 3.6),
                ],
            ),
            (
                "a reed over them",
                &[
                    ("two", 0.0, 0.0),
                    ("quint", 0.0, 0.0),
                    ("one", 0.0, 0.0),
                    ("trumpet", 0.9, 1.0),
                    ("four", 0.6, 0.8),
                    ("flute", 0.6, 1.0),
                    ("trim", 3.7, 3.7),
                ],
            ),
            (
                "deep",
                &[
                    ("sixteen", 0.8, 1.0),
                    ("flute", 0.8, 1.0),
                    ("eight", 0.4, 0.7),
                    ("four", 0.0, 0.0),
                    ("two", 0.0, 0.0),
                    ("quint", 0.0, 0.0),
                    ("one", 0.0, 0.0),
                    ("trim", 1.3, 1.3),
                ],
            ),
            (
                "a gap in the middle",
                &[
                    ("eight", 0.0, 0.0),
                    ("four", 0.0, 0.0),
                    ("two", 0.0, 0.0),
                    ("flute", 1.0, 1.0),
                    ("quint", 0.8, 1.0),
                    ("one", 0.5, 0.8),
                    ("trumpet", 0.25, 0.35),
                    ("trim", 4.3, 4.3),
                ],
            ),
            (
                "shaken",
                &[
                    ("tremolo", 0.25, 0.4),
                    ("flute", 1.0, 1.0),
                    ("eight", 0.2, 0.4),
                    ("four", 0.8, 1.0),
                    ("quint", 0.0, 0.0),
                    ("one", 0.0, 0.0),
                    ("two", 0.3, 0.5),
                    ("trim", 3.1, 3.1),
                ],
            ),
            (
                "broad",
                &[
                    ("sixteen", 0.3, 0.45),
                    ("trumpet", 0.5, 0.8),
                    ("spread", 3.0, 6.0),
                    ("trim", -0.1, -0.1),
                ],
            ),
        ])],
    ),
    (
        "pipe pad",
        &[
            Draw::Of(&[
                ("both stops", &[("flute", 0.95, 1.0), ("trim", 0.1, 0.1)]),
                (
                    "the flute alone",
                    &[
                        ("gamba", 0.0, 0.05),
                        ("chiff", 0.6, 1.2),
                        ("trim", 2.3, 2.3),
                    ],
                ),
                (
                    "a celeste",
                    &[
                        ("spread", 6.0, 8.0),
                        ("flute", 0.5, 0.6),
                        ("gamba", 1.0, 1.0),
                        ("bright", 0.2, 0.4),
                        ("trim", 4.4, 4.4),
                    ],
                ),
                (
                    "keen, quick to speak",
                    &[
                        ("flute", 0.5, 0.6),
                        ("bright", 0.8, 1.0),
                        ("chiff", 2.5, 3.5),
                        ("attack", 0.6, 1.0),
                        ("trim", 4.4, 4.4),
                    ],
                ),
                (
                    "dark",
                    &[
                        ("gamba", 0.35, 0.5),
                        ("bright", -1.0, -0.8),
                        ("trim", 1.5, 1.5),
                    ],
                ),
                (
                    "let in softly, all breath",
                    &[
                        ("gamba", 0.15, 0.25),
                        ("bright", 0.3, 0.5),
                        ("attack", -1.0, -0.7),
                        ("air", 1.5, 2.5),
                        ("spread", 3.0, 5.0),
                        ("trim", 2.1, 2.1),
                    ],
                ),
            ]),
            Draw::Word("tremolo", 0.0, 0.15),
        ],
    ),
];

/// An organ's row: its name, band role, description and registration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrganPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub registration: Registration,
}

pub const ORGAN: OrganPreset = OrganPreset {
    name: "organ",
    kind: Role::Chords,
    says: "principal pipes at four pitches and a mixture: a chorus",
    registration: Registration::ORGAN,
};
pub const ORGAN_PADS: OrganPreset = OrganPreset {
    name: "organ pads",
    kind: Role::Pad,
    says: "soft pipes for held chords: a stopped flute and a string",
    registration: Registration::PADS,
};
pub const ORGAN_PEDAL: OrganPreset = OrganPreset {
    name: "organ pedal",
    kind: Role::Bass,
    says: "foot keys: deep 16' pipes and a low reed under them",
    registration: Registration::PEDAL,
};

/// A key of an organ: a pitch (MIDI) and how it is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub pitch: f32,
    pub press: Press,
}

impl Key {
    pub const fn at(pitch: f32) -> Key {
        Key {
            pitch,
            press: Press::Note,
        }
    }

    pub const fn press(self, press: Press) -> Key {
        Key { press, ..self }
    }
}

/// What a key held until its `Off` is pressed as: longer than any song.
const HELD: u64 = u64::MAX / 4;

/// The four ways a key is pressed, at `pitch`.
fn keys(pitch: f32) -> Vec<(&'static str, Key)> {
    let k = Key::at(pitch);
    vec![
        ("note", k),
        ("staccato", k.press(Press::Staccato)),
        ("swell", k.press(Press::Swell)),
        ("tremulant", k.press(Press::Tremulant)),
    ]
}

macro_rules! organ_kind {
    ($kind:ident, $row:ident, $doc:literal, { $($stops:tt)* }) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $kind {
            pub preset: OrganPreset,
        }

        impl $kind {
            pub fn new() -> $kind {
                $kind { preset: $row }
            }
        }

        impl Default for $kind {
            fn default() -> $kind {
                $kind::new()
            }
        }

        crate::song::kind!($kind {
            hit: Key,
            ports: {
                PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
                GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain] as "trim",
                TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
                SWELL: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "swell": "the box the pipes stand in: 0 shut, 1 open",
                TREMOLO: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "tremolo",
                TREMOLO_SPEED: Ratio = Block(0.1, 4.0, 1.0) [Timbre] as "tremolo-speed",
                CHIFF: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "chiff": "how rough each pipe's first breath is, times its own",
                SAG: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "sag": "how far a full chord takes the wind down, times its own",
                AIR: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "air",
                KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
                ATTACK: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "attack",
                SPREAD: Ratio = Block(0.0, 8.0, 1.0) [Timbre] as "spread",
                $($stops)*
            },
            shape: |_| Shape {
                audio_out: 2,
                // (A pallet shut, a pipe and the swell box ringing down.)
                tail: 96_000,
                class: Class::Voice,
                ..Shape::default()
            },
            make: |p, prep| {
                let organ = dsp::Organ::keyed(prep.rate as f32, p.preset.registration, prep.pool);
                Whole::new(organ, prep.pool)
            },
            playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
            plays: |p, k| (p.preset.registration.low..=p.preset.registration.top).contains(&k.pitch),
        });

        impl Listed for $kind {
            fn hits(&self, pitch: f32) -> Vec<(&'static str, Key)> {
                keys(pitch)
            }

            fn range(&self) -> (f32, f32) {
                (self.preset.registration.low, self.preset.registration.top)
            }

            fn lasts(&self) -> bool {
                true
            }

            fn shape_name(&self) -> &'static str {
                "pipes: ranks on one wind, a stop a drawbar"
            }
        }
    };
}

organ_kind!(Pipes, ORGAN, "The full organ ([`ORGAN`]): eight stops, five of them drawn.", {
    EIGHT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
    FOUR: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "four": "what sounds an octave up: 0 in, 1 drawn",
    TWO: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "two": "what sounds two octaves up: 0 in, 1 drawn",
    QUINT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "quint": "what sounds two octaves and a fifth up: 0 in, 1 drawn",
    ONE: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "one": "what sounds three octaves up: 0 in, 1 drawn",
    FLUTE: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "flute": "a stopped flute at the written pitch: 0 in, 1 drawn",
    SIXTEEN: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "sixteen": "what sounds an octave down: 0 in, 1 drawn",
    TRUMPET: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "trumpet": "a reed at the written pitch: 0 in, 1 drawn",
});

organ_kind!(PipePads, ORGAN_PADS, "The organ's pads ([`ORGAN_PADS`]): two stops.", {
    FLUTE: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "flute": "a stopped flute at the written pitch: 0 in, 1 drawn",
    GAMBA: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "gamba": "narrow pipes at the written pitch, keen as strings: 0 in, 1 drawn",
});

organ_kind!(PipePedal, ORGAN_PEDAL, "The organ's pedal ([`ORGAN_PEDAL`]): three stops.", {
    SIXTEEN: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "sixteen": "what sounds an octave down: 0 in, 1 drawn",
    EIGHT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
    REED: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "reed": "a deep reed under them: 0 in, 1 drawn",
});

/// (The three kinds have their first ports alike, so one's names are all's.)
impl Instrument for dsp::Organ {
    type Hit = Key;

    fn most(&self) -> usize {
        (self.registration().top - self.registration().low) as usize + 1
    }

    fn key(&self, hit: &Self::Hit) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        let at = |port: Port<Pipes, Ratio>| cx.value(port).at(0);
        self.loft(Loft {
            swell: at(Pipes::SWELL),
            tremulant: at(Pipes::TREMOLO),
            speed: at(Pipes::TREMOLO_SPEED),
            chiff: at(Pipes::CHIFF),
            sag: at(Pipes::SAG),
            air: at(Pipes::AIR),
            knock: at(Pipes::KNOCK),
            attack: at(Pipes::ATTACK),
            spread: at(Pipes::SPREAD),
        });
        let count = self.registration().stops.len();
        let mut stops = [1.0; dsp::organ::STOPS];
        for (port, stop) in (Pipes::EIGHT.index()..).zip(stops.iter_mut().take(count)) {
            *stop = at(Port::new(port));
        }
        self.draw(&stops);
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Key, on: On) {
        let (pitch, level, tilt) = shade::<Pipes>(cx, on.occ, on.at);
        self.play_owned(
            hit.press,
            dsp::hz(hit.pitch),
            (HELD, on.span, on.elapsed),
            Some(on.occ.0),
            (level, tilt, pitch),
        );
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        let (pitch, level, tilt) = shade::<Pipes>(cx, occ, at);
        self.express_note(occ.0, pitch, level, tilt);
        self.release_note(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.express_held(|owner| shade::<Pipes>(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        let y = self.run();
        (y, y)
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}
