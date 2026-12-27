//! The clavinet ([`dsp::Clavinet`]) as a node: one instrument, a string a
//! key, its pickups and its amplifier shared by all its notes.
//!
//! **Hit:** a [`Tone`] (MIDI pitch) on its keys
//! ([`dsp::clavinet::RANGE`], refused at build outside it).
//!
//! **Ownership:** a key holds its note's occurrence. A note's `Off` lets its
//! key up, into the yarn. A key struck again is its last note's, and the one
//! before it changes nothing more.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (-1 dark ..
//! 1 bright); read at each stroke `HAMMER` and `AGE`; for the whole instrument
//! its pickups `THIN` and `ROUND`, the `MUTE` bar, `RING`, `RELEASE`, `KNOCK`,
//! and its amplifier's `DRIVE`, `BASS` and `TREBLE`.
//!
//! **Outputs:** one stereo pair, the same on both sides.

use super::Listed;
use super::sounds::Draw;
use super::voices::Tone;
use super::whole::{Instrument, On, Whole, shade};
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::clavinet::{Blow, KEYS, Panel, RANGE};

/// A clavinet, its strings' small differences from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clavinet {
    pub seed: u32,
}

impl Clavinet {
    pub const NAME: &'static str = "clavinet";
    pub const SAYS: &'static str = "a funky electric keyboard: struck strings, snappy, damped";

    pub const fn new() -> Clavinet {
        Clavinet { seed: 0xD6 }
    }
}

impl Default for Clavinet {
    fn default() -> Clavinet {
        Clavinet::new()
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "clavinet",
    &[Draw::Of(&[
        (
            "as it was made",
            &[("round-pickup", 0.4, 0.6), ("trim", 0.0, 0.0)],
        ),
        (
            "its pickups against each other",
            &[
                ("round-pickup", -1.0, -0.7),
                ("bass", 2.0, 5.0),
                ("trim", -0.3, -0.3),
            ],
        ),
        (
            "under the mute",
            &[
                ("mute", 0.5, 0.7),
                ("hammer", 1.2, 1.6),
                ("bass", -4.0, -2.0),
                ("trim", 1.4, 1.4),
            ],
        ),
        (
            "torn by its amplifier",
            &[
                ("drive", 15.0, 20.0),
                ("round-pickup", 0.2, 0.4),
                ("bass", 3.0, 6.0),
                ("treble", -3.0, 0.0),
                ("trim", -1.9, -1.9),
            ],
        ),
        (
            "struck hard",
            &[
                ("hammer", 2.2, 2.8),
                ("treble", 3.0, 6.0),
                ("trim", -0.4, -0.4),
            ],
        ),
        (
            "heard at the bridge",
            &[
                ("pickup-place", 0.55, 0.65),
                ("round-pickup", 0.25, 0.4),
                ("hammer", 1.1, 1.5),
                ("bass", -8.0, -5.0),
                ("trim", 2.9, 2.9),
            ],
        ),
        (
            "heard far in, deep",
            &[
                ("pickup-place", 1.35, 1.5),
                ("thin-pickup", 0.3, 0.5),
                ("round-pickup", 0.7, 0.8),
                ("bass", 3.0, 5.0),
                ("treble", -6.0, -2.0),
                ("trim", -1.5, -1.5),
            ],
        ),
    ])],
)];

crate::song::kind!(Clavinet {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        HAMMER: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "hammer",
        AGE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "age",
        THIN: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "thin-pickup": "the pickup by the bridge, thin and sharp: 0 off, 1 on",
        ROUND: Ratio = Block(-1.0, 1.0, 0.5) [Timbre] as "round-pickup": "the pickup further in, round: 0 off, 1 on, -1 on and against the other",
        PLACE: Ratio = Block(0.5, 1.5, 1.0) [Timbre] as "pickup-place": "how far from the bridge its pickups are, times their own",
        MUTE: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "mute",
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 32.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        DRIVE: Db = Block(0.0, 36.0, 0.0) [Drive] as "drive",
        BASS: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "bass": "how much bottom its amplifier gives, from its own",
        TREBLE: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "treble": "how much top its amplifier gives, from its own",
        TRIM: Db = Block(-60.0, 12.0, 0.0) [Gain] as "trim",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 6 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| Whole::new(dsp::Clavinet::new(prep.rate as f32, c.seed), prep.pool),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |_, t| (RANGE.0..=RANGE.1).contains(&t.pitch),
});

impl Listed for Clavinet {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![("note", Tone::at(pitch))]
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

    /// Its key: struck again, the same string.
    fn string(&self, hit: &Tone) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn shape_name(&self) -> &'static str {
        "clavinet: a string a key, two pickups over them"
    }
}

impl Instrument for dsp::Clavinet {
    type Hit = Tone;

    /// (After its amplifier, which a note's own level drives.)
    fn trim(&self, cx: &Run<'_>) -> f32 {
        super::gain(cx.value(Clavinet::TRIM).at(0))
    }

    fn most(&self) -> usize {
        KEYS
    }

    fn key(&self, hit: &Self::Hit) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        let at = |port: Port<Clavinet, Ratio>| cx.value(port).at(0);
        let db = |port: Port<Clavinet, Db>| cx.value(port).at(0);
        self.set(Panel {
            thin: at(Clavinet::THIN),
            round: at(Clavinet::ROUND),
            place: at(Clavinet::PLACE),
            mute: at(Clavinet::MUTE),
            ring: at(Clavinet::RING),
            release: at(Clavinet::RELEASE),
            knock: at(Clavinet::KNOCK),
            drive: db(Clavinet::DRIVE),
            bass: db(Clavinet::BASS),
            treble: db(Clavinet::TREBLE),
        });
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Tone, on: On) {
        let at = |port: Port<Clavinet, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let how = Blow {
            hammer: at(Clavinet::HAMMER),
            age: at(Clavinet::AGE),
        };
        self.play(hit.pitch, on.velocity, on.occ.0, how);
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.express_one(occ.0, shade::<Clavinet>(cx, occ, at));
        self.let_go(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.express(|owner| shade::<Clavinet>(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        let y = self.run();
        (y, y)
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}
