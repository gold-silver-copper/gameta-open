//! The harpsichord ([`dsp::Harpsichord`]) as a node: one instrument, its keys,
//! strings and soundboard shared by all its notes.
//!
//! **Hit:** a [`Keyed`] note: a MIDI pitch on its keys
//! ([`dsp::harpsichord::RANGE`], refused at build outside it) and how the key is
//! played ([`Touch`]: a note, or staccato). It has no pedals: refused.
//!
//! **Ownership:** a key holds its note's occurrence. A note's `Off` lets its key
//! up: its damper falls and its jack is heard. A key plucked again is its last
//! note's, and the one before it changes nothing more.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (-1 dark ..
//! 1 bright); read at each pluck the registers `EIGHT`, `SECOND`, `FOUR` and
//! `BUFF`, and `QUILL`, `TOUCH`, `AGE`; for the whole instrument `RING`,
//! `RELEASE` and `KNOCK`.
//!
//! **Outputs:** one stereo pair, the same on both sides.

use super::sounds::Draw;
use super::whole::{Instrument, On, Whole, shade};
use super::{Keyed, Listed};
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::harpsichord::{KEYS, Pluck, RANGE, Stand, Stops};
use dsp::piano::Touch;

/// A harpsichord, its strings' small differences from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harpsichord {
    pub seed: u32,
}

impl Harpsichord {
    pub const NAME: &'static str = "harpsichord";
    pub const SAYS: &'static str = "plucked keys: quills on wire, one register or all three";

    pub const fn new() -> Harpsichord {
        Harpsichord { seed: 0x15_47 }
    }
}

impl Default for Harpsichord {
    fn default() -> Harpsichord {
        Harpsichord::new()
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "harpsichord",
    &[
        Draw::Of(&[
            (
                "one choir, as it was made",
                &[("quill", 0.9, 1.2), ("level", 0.0, 0.0)],
            ),
            (
                "two choirs",
                &[
                    ("eight", 0.55, 0.65),
                    ("second", 0.6, 0.7),
                    ("level", -0.7, -0.7),
                ],
            ),
            (
                "with the octave over it",
                &[
                    ("eight", 0.35, 0.5),
                    ("four", 0.9, 1.0),
                    ("level", 1.4, 1.4),
                ],
            ),
            (
                "under the buff",
                &[
                    ("buff", 0.5, 0.8),
                    ("quill", 0.4, 0.55),
                    ("level", 0.9, 0.9),
                ],
            ),
            (
                "the further choir alone",
                &[
                    ("eight", 0.0, 0.0),
                    ("second", 0.6, 0.7),
                    ("strike", 0.6, 1.0),
                    ("level", -1.2, -1.2),
                ],
            ),
            (
                "plucked by leather",
                &[
                    ("quill", 0.25, 0.3),
                    ("strike", 0.4, 0.7),
                    ("bright", -0.6, -0.3),
                    ("level", -2.0, -2.0),
                ],
            ),
        ]),
        Draw::Word("ring", 0.7, 1.3),
    ],
)];

crate::song::kind!(Harpsichord {
    hit: Keyed,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        EIGHT: Ratio = Strike(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
        SECOND: Ratio = Strike(0.0, 1.0, 0.0) [Timbre] as "second": "a second string at the same pitch, rounder: 0 in, 1 drawn",
        FOUR: Ratio = Strike(0.0, 1.0, 0.0) [Timbre] as "four": "what sounds an octave up: 0 in, 1 drawn",
        BUFF: Ratio = Strike(0.0, 1.0, 0.0) [Timbre] as "buff": "leather laid on the strings: 0 none, 1 all of it",
        QUILL: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "quill": "how hard what plucks is, times its own: 0.25 is leather, 4 metal",
        TOUCH: Ratio = Strike(0.0, 1.0, 0.15) [Timbre] as "touch": "how much a finger's force is heard: 0 none, 1 as on a piano",
        AGE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "age",
        STRIKE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "strike",
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 32.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        WOOD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "wood": "how loud its wooden case rings, times its own",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 12 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |h, prep| {
        Whole::new(dsp::Harpsichord::new(prep.rate as f32, h.seed), prep.pool)
    },
    playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
    plays: |_, k| {
        (RANGE.0..=RANGE.1).contains(&k.pitch) && matches!(k.touch, Touch::Note | Touch::Staccato)
    },
});

impl Listed for Harpsichord {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Keyed)> {
        let at = |touch| Keyed { pitch, touch };
        vec![("note", at(Touch::Note)), ("staccato", at(Touch::Staccato))]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    /// Its key: plucked again, the same strings.
    fn string(&self, hit: &Keyed) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn shape_name(&self) -> &'static str {
        "harpsichord: keys on one soundboard, up to three strings each"
    }
}

impl Instrument for dsp::Harpsichord {
    type Hit = Keyed;

    fn most(&self) -> usize {
        KEYS
    }

    fn key(&self, hit: &Self::Hit) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        let at = |port: Port<Harpsichord, Ratio>| cx.value(port).at(0);
        self.stand(Stand {
            ring: at(Harpsichord::RING),
            release: at(Harpsichord::RELEASE),
            knock: at(Harpsichord::KNOCK),
            wood: at(Harpsichord::WOOD),
        });
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Keyed, on: On) {
        let at = |port: Port<Harpsichord, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let how = Pluck {
            stops: Stops {
                eight: at(Harpsichord::EIGHT),
                second: at(Harpsichord::SECOND),
                four: at(Harpsichord::FOUR),
                buff: at(Harpsichord::BUFF),
            },
            quill: at(Harpsichord::QUILL),
            touch: at(Harpsichord::TOUCH),
            age: at(Harpsichord::AGE),
            place: at(Harpsichord::STRIKE),
        };
        let short = hit.touch == Touch::Staccato;
        self.play(hit.pitch, on.velocity, short, Some(on.occ.0), how);
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.express_one(occ.0, shade::<Harpsichord>(cx, occ, at));
        self.let_go(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.express(|owner| shade::<Harpsichord>(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        let y = self.run();
        (y, y)
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}
