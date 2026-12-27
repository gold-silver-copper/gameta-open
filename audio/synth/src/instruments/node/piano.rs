//! The concert grand ([`dsp::Piano`]) as a node: its own shape, one
//! instrument whose keys, sympathetic strings and soundboard ring together.
//!
//! **Hit:** a [`Keyed`] note: a MIDI pitch on its keys ([`dsp::piano::RANGE`],
//! refused at build outside it) and how the key is played ([`Touch`]: a
//! note, a note with the sustain pedal, una corda, staccato).
//!
//! **Ownership:** a key holds its note's occurrence (the one table of who
//! holds what is the keys). A note's `Off` lets its key up (its damper
//! falls unless a pedal holds it), taking that frame's values; a note whose
//! key was taken (by a struck key another held: a steal, counted) or struck
//! again (the same strings) is no one's, and its commands change nothing.
//! A strike the piano refuses (a velocity of nothing) touches no key.
//!
//! **Pool:** the song's, as keys (a note struck again is its own strings,
//! so a grand never needs more than its 88).
//!
//! **Ports:** per note `GAIN` (dB) and `TIMBRE` (its strings brighter or
//! darker); read at each stroke `HAMMER`, `STRIKE`, `MUTE`, `SPREAD` and `AGE`
//! ([`Blow`]); for the whole piano its `PEDAL` (between up and down the dampers
//! brush the strings), `RING`, `RELEASE`, `KNOCK` and `LID` ([`Stand`]). No
//! `PITCH`: a piano's strings are not bent.
//!
//! **Outputs:** one stereo pair (the board heard by two microphones).

use super::Listed;
use super::sounds::Draw;
use super::whole::{Instrument, On, Whole};
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Shape};
use dsp::piano::{Blow, KEYS, Piano, RANGE, Stand, Touch};

/// A note on the grand: its pitch (MIDI) and how its key is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyed {
    pub pitch: f32,
    pub touch: Touch,
}

/// The concert grand, its strings' small differences from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grand {
    pub seed: u32,
}

impl Grand {
    pub const fn new() -> Grand {
        Grand { seed: 0x9A_0D }
    }
}

impl Default for Grand {
    fn default() -> Grand {
        Grand::new()
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "grand",
    &[
        Draw::Of(&[
            (
                "as it was made",
                &[("hammer", 0.95, 1.1), ("trim", 0.0, 0.0)],
            ),
            (
                "an old upright, its lid shut",
                &[
                    ("hammer", 0.7, 0.95),
                    ("lid", 0.0, 0.15),
                    ("age", 0.4, 0.65),
                    ("knock", 1.4, 2.0),
                    ("ring", 0.6, 0.8),
                    ("trim", 0.9, 0.9),
                ],
            ),
            (
                "felt between hammer and string",
                &[
                    ("hammer", 0.28, 0.36),
                    ("knock", 1.8, 2.6),
                    ("bright", -0.6, -0.4),
                    ("trim", 1.9, 1.9),
                ],
            ),
            (
                "hard and close",
                &[
                    ("hammer", 2.4, 3.2),
                    ("strike", -0.9, -0.6),
                    ("bright", 0.4, 0.7),
                    ("trim", -0.8, -0.8),
                ],
            ),
            (
                "dark, struck far in",
                &[
                    ("strike", 0.8, 1.0),
                    ("hammer", 0.45, 0.6),
                    ("bright", -1.0, -0.7),
                    ("lid", 0.3, 0.5),
                    ("trim", -0.2, -0.2),
                ],
            ),
            (
                "tacks in its hammers",
                &[
                    ("hammer", 3.4, 4.0),
                    ("spread", 4.5, 6.0),
                    ("age", 0.25, 0.4),
                    ("bright", 0.2, 0.4),
                    ("lid", 0.0, 0.1),
                    ("trim", -0.2, -0.2),
                ],
            ),
            (
                "hollow and keen",
                &[
                    ("strike", 0.85, 1.0),
                    ("hammer", 1.3, 1.8),
                    ("bright", 0.7, 1.0),
                    ("trim", -1.5, -1.5),
                ],
            ),
        ]),
        Draw::Word("sympathy", 0.5, 2.5),
    ],
)];

crate::song::kind!(Grand {
    hit: Keyed,
    ports: {
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain] as "trim",
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        PEDAL: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "pedal",
        HAMMER: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "hammer",
        STRIKE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "strike",
        MUTE: Ratio = Strike(0.0, 1.0, 0.0) [Timbre] as "mute",
        SPREAD: Ratio = Strike(0.0, 8.0, 1.0) [Timbre] as "spread",
        AGE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "age",
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 16.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        LID: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "lid": "how far the lid is open: 0 shut, 1 all the way",
        SYMPATHY: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "sympathy": "how loud the strings nobody struck answer under the pedal, times their own",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (The lowest strings ring 25 s undamped.)
        tail: 30 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| Whole::new(Piano::keyed(prep.rate as f32, g.seed, prep.pool), prep.pool),
    playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
    plays: |_, k| (RANGE.0..=RANGE.1).contains(&k.pitch),
});

impl Listed for Grand {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Keyed)> {
        let at = |touch| Keyed { pitch, touch };
        vec![
            ("note", at(Touch::Note)),
            ("pedalled", at(Touch::Pedalled)),
            ("una corda", at(Touch::UnaCorda)),
            ("staccato", at(Touch::Staccato)),
        ]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn lasts(&self) -> bool {
        false
    }

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn shape_name(&self) -> &'static str {
        "grand: keys on one soundboard, a pedal over them"
    }
}

impl Instrument for Piano {
    type Hit = Keyed;

    fn most(&self) -> usize {
        KEYS
    }

    fn key(&self, hit: &Self::Hit) -> Option<i32> {
        // (Strings a hundredth of a semitone apart are not the same ones.)
        Some((hit.pitch * 100.0).round() as i32)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        let at = |port: Port<Grand, Ratio>| cx.value(port).at(0);
        self.stand(Stand {
            pedal: at(Grand::PEDAL),
            ring: at(Grand::RING),
            release: at(Grand::RELEASE),
            knock: at(Grand::KNOCK),
            lid: at(Grand::LID),
            sympathy: at(Grand::SYMPATHY),
        });
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Keyed, on: On) {
        let at = |port: Port<Grand, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let blow = Blow {
            hammer: at(Grand::HAMMER),
            place: at(Grand::STRIKE),
            mute: at(Grand::MUTE),
            spread: at(Grand::SPREAD),
            age: at(Grand::AGE),
        };
        let hz = dsp::hz(hit.pitch);
        self.play_with(hit.touch, hz, on.velocity, u64::MAX, Some(on.occ.0), blow);
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        let (g, t) = level(cx, occ, at);
        self.express_one(occ.0, g, t);
        self.let_go(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.express(|owner| level(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        self.run()
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}

/// A note's own level (a factor) and brightness at frame `at`.
fn level(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32) {
    (
        super::gain(cx.note_value(occ, Grand::GAIN).at(at)),
        cx.note_value(occ, Grand::TIMBRE).at(at),
    )
}
