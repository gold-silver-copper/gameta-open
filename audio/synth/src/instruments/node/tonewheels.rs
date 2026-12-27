//! The tonewheel organ as a node ([`dsp::Tonewheels`]): one generator, one
//! percussion, one scanner and one turning speaker under all its keys.
//!
//! **Hit:** a [`Tone`] (MIDI pitch, legato or not), refused at build outside
//! its sixty-one keys. A legato tone lets the newest key go as it comes down.
//!
//! **Ownership:** a key is its occurrence's, down until its `Off`. Notes past
//! the keys it holds take the oldest (counted).
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (a tilt);
//! for the node its nine drawbars (0 in, 1 all the way out: eight steps of
//! 3 dB), `PING` (the percussion), `CHORUS` (the scanner), `SPIN` (where the
//! speaker's rotors are sent: they take their time getting there), `AUTO` (1:
//! fast once three keys have been held half a second, whatever `SPIN` says),
//! `DRIVE`, `KNOCK` (its keys' click) and `AGE`.
//!
//! **Outputs:** one stereo pair.

use super::Listed;
use super::sounds::Draw;
use super::voices::Tone;
use super::whole::{Instrument, On, Whole, shade};
use crate::instruments::Kind as Role;
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::Drawbars;
use dsp::tonewheels::{BARS, KEYS, RANGE};

/// The tonewheel organ, its wheels as they stood when it was switched on from
/// `seed`. As made, drawn to jazz's 888000000, the speaker slow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonewheels {
    pub seed: u32,
}

impl Tonewheels {
    pub const NAME: &'static str = "tonewheels";
    pub const SAYS: &'static str = "a tonewheel organ through a spinning speaker: warm, swirling";
    pub const ROLE: Role = Role::Chords;

    pub const fn new() -> Tonewheels {
        Tonewheels { seed: 0xB3_0B }
    }
}

impl Default for Tonewheels {
    fn default() -> Tonewheels {
        Tonewheels::new()
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "tonewheels",
    &[
        Draw::Of(&[
            (
                "three drawbars and the stroke",
                &[
                    ("sixteen", 0.95, 1.0),
                    ("fifth", 0.9, 1.0),
                    ("eight", 1.0, 1.0),
                    ("ping", 0.8, 1.3),
                    ("trim", 0.4, 0.4),
                ],
            ),
            (
                "soft, across the room",
                &[
                    ("sixteen", 0.9, 1.0),
                    ("fifth", 0.0, 0.0),
                    ("eight", 1.0, 1.0),
                    ("chorus", 0.5, 0.9),
                    ("distance", 0.4, 0.8),
                    ("ping", 0.0, 0.0),
                    ("trim", 2.6, 2.6),
                ],
            ),
            (
                "bottom and whistle",
                &[
                    ("sixteen", 1.0, 1.0),
                    ("fifth", 0.0, 0.0),
                    ("eight", 0.8, 0.9),
                    ("one", 0.8, 1.0),
                    ("ping", 0.0, 0.3),
                    ("trim", 0.6, 0.6),
                ],
            ),
            (
                "hollow",
                &[
                    ("sixteen", 0.0, 0.1),
                    ("fifth", 0.0, 0.0),
                    ("eight", 1.0, 1.0),
                    ("twelfth", 0.8, 1.0),
                    ("tierce", 0.5, 0.7),
                    ("quint", 0.3, 0.5),
                    ("trim", 2.0, 2.0),
                ],
            ),
            (
                "all out, turning fast",
                &[
                    ("sixteen", 0.95, 1.0),
                    ("fifth", 0.8, 1.0),
                    ("eight", 1.0, 1.0),
                    ("four", 0.7, 0.9),
                    ("twelfth", 0.4, 0.7),
                    ("two", 0.5, 0.8),
                    ("one", 0.6, 0.9),
                    ("spin", 0.8, 1.0),
                    ("trim", -0.3, -0.3),
                ],
            ),
            (
                "torn, turning fast",
                &[
                    ("sixteen", 0.9, 1.0),
                    ("fifth", 0.9, 1.0),
                    ("eight", 1.0, 1.0),
                    ("four", 0.3, 0.6),
                    ("drive", 12.0, 18.0),
                    ("spin", 0.7, 1.0),
                    ("trim", -1.1, -1.1),
                ],
            ),
            (
                "octaves",
                &[
                    ("sixteen", 0.2, 0.3),
                    ("fifth", 0.0, 0.0),
                    ("eight", 1.0, 1.0),
                    ("four", 1.0, 1.0),
                    ("two", 0.8, 1.0),
                    ("ping", 0.0, 0.2),
                    ("distance", 0.2, 0.7),
                    ("trim", 1.9, 1.9),
                ],
            ),
            (
                "clicking, short of stroke",
                &[
                    ("ping", 1.5, 2.0),
                    ("ping-length", 0.25, 0.45),
                    ("knock", 2.0, 3.0),
                    ("sixteen", 0.4, 0.6),
                    ("fifth", 0.4, 0.6),
                    ("eight", 1.0, 1.0),
                    ("four", 0.9, 1.0),
                    ("trim", 2.0, 2.0),
                ],
            ),
        ]),
        Draw::Word("spin-speed", 0.8, 1.25),
        Draw::Word("chorus-speed", 0.7, 1.4),
    ],
)];

crate::song::kind!(Tonewheels {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        BAR_16: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "sixteen": "what sounds an octave down: 0 in, 1 drawn",
        BAR_5_1_3: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "fifth": "what sounds a fifth up: 0 in, 1 drawn",
        BAR_8: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
        BAR_4: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "four": "what sounds an octave up: 0 in, 1 drawn",
        BAR_2_2_3: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "twelfth": "what sounds an octave and a fifth up: 0 in, 1 drawn",
        BAR_2: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "two": "what sounds two octaves up: 0 in, 1 drawn",
        BAR_1_3_5: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "tierce": "what sounds two octaves and a third up: 0 in, 1 drawn",
        BAR_1_1_3: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "quint": "what sounds two octaves and a fifth up: 0 in, 1 drawn",
        BAR_1: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "one": "what sounds three octaves up: 0 in, 1 drawn",
        PING: Ratio = Block(0.0, 2.0, 1.0) [Timbre] as "ping": "how loud the stroke on a key struck alone is, times its own",
        PING_LENGTH: Ratio = Block(0.2, 4.0, 1.0) [Timbre] as "ping-length": "how long the stroke on a key struck alone rings, times its own",
        CHORUS: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "chorus": "how deep its own chorus swirls: 0 not at all, 1 all of it",
        CHORUS_SPEED: Ratio = Block(0.25, 3.0, 1.0) [Vibrato] as "chorus-speed": "how quick its own chorus swirls, times its own",
        SPIN: Ratio = Block(0.0, 1.0, 0.0) [Vibrato] as "spin": "how fast its speaker turns: 0 slow, 1 fast",
        SPIN_SPEED: Ratio = Block(0.4, 2.0, 1.0) [Vibrato] as "spin-speed": "how quick its speaker is, slow and fast, times its own",
        AUTO: Ratio = Block(0.0, 1.0, 0.0) [Vibrato],
        FAR: Ratio = Block(0.0, 1.0, 0.0) [Vibrato] as "distance": "how far from its speaker it is heard: 0 near, swinging from side to side, 1 across the room",
        DRIVE: Db = Block(0.0, 36.0, 0.0) [Drive] as "drive",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
        TRIM: Db = Block(-60.0, 12.0, 0.0) [Gain] as "trim",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A key's release and the speaker's travel.)
        tail: 2 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |t, prep| {
        Whole::new(dsp::Tonewheels::new(prep.rate as f32, t.seed), prep.pool)
    },
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |_, t| (RANGE.0..=RANGE.1).contains(&t.pitch),
});

impl Listed for Tonewheels {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![("note", Tone::at(pitch))]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn lasts(&self) -> bool {
        true
    }

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn legato(&self, hit: &Tone) -> bool {
        hit.legato
    }

    fn shape_name(&self) -> &'static str {
        "tonewheels: keys on one generator, a turning speaker"
    }
}

/// What is set on the whole organ now.
fn drawn(cx: &Run<'_>) -> Drawbars {
    let at = |port| cx.value(port).at(0);
    let first = 3;
    let mut bars = [0.0; BARS];
    for (k, bar) in (0u16..).zip(&mut bars) {
        *bar = at(Port::<Tonewheels, Ratio>::new(first + k));
    }
    Drawbars {
        bars,
        ping: at(Tonewheels::PING),
        rings: at(Tonewheels::PING_LENGTH),
        swirls: at(Tonewheels::CHORUS_SPEED),
        turns: at(Tonewheels::SPIN_SPEED),
        chorus: at(Tonewheels::CHORUS),
        spin: at(Tonewheels::SPIN),
        auto: at(Tonewheels::AUTO) >= 0.5,
        far: at(Tonewheels::FAR),
        drive: cx.value(Tonewheels::DRIVE).at(0),
        knock: at(Tonewheels::KNOCK),
        age: at(Tonewheels::AGE),
    }
}

impl Instrument for dsp::Tonewheels {
    type Hit = Tone;

    /// (After its amplifier, which a note's own level drives.)
    fn trim(&self, cx: &Run<'_>) -> f32 {
        super::gain(cx.value(Tonewheels::TRIM).at(0))
    }

    fn most(&self) -> usize {
        KEYS
    }

    fn holds(&self, occ: Occurrence) -> bool {
        self.holds(occ.0)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        self.draw(drawn(cx));
    }

    fn strike(&mut self, _cx: &Run<'_>, hit: &Tone, on: On) {
        let slurred = self.newest().filter(|_| hit.legato);
        self.play(hit.pitch, on.velocity, on.occ.0, on.elapsed > 0);
        if let Some(before) = slurred {
            self.let_go(before);
        }
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.express_one(occ.0, shade::<Tonewheels>(cx, occ, at));
        self.let_go(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.express(|owner| shade::<Tonewheels>(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        self.run()
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}
