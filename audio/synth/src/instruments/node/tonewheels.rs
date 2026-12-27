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

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tone};
use super::{Listed, Outs, gain};
use crate::instruments::Kind as Role;
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::tonewheels::{BARS, KEYS, RANGE};
use dsp::{Drawbars, Restore};

/// The tonewheel organ, its wheels as they stood when it was switched on from
/// `seed`. As made, drawn to jazz's 888000000, the speaker slow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonewheels {
    pub seed: u32,
}

impl Tonewheels {
    pub const NAME: &'static str = "hammond";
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
        CHORUS: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "chorus": "how deep its own chorus swirls: 0 not at all, 1 all of it",
        SPIN: Ratio = Block(0.0, 1.0, 0.0) [Vibrato] as "spin": "how fast its speaker turns: 0 slow, 1 fast",
        AUTO: Ratio = Block(0.0, 1.0, 0.0) [Vibrato],
        DRIVE: Db = Block(0.0, 36.0, 0.0) [Drive] as "drive",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A key's release and the speaker's travel.)
        tail: 2 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |t, prep| Wheels::new(t, prep),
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

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn mono(&self) -> bool {
        false
    }

    fn legato(&self, hit: &Tone) -> bool {
        hit.legato
    }

    fn shape_name(&self) -> &'static str {
        "tonewheels: keys on one generator, a turning speaker"
    }
}

/// The node of a tonewheel organ.
pub struct Wheels {
    organ: dsp::Tonewheels,
    made: dsp::Tonewheels,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl Wheels {
    fn new(t: &Tonewheels, prep: Prepare) -> Wheels {
        let organ = dsp::Tonewheels::keyed(prep.rate as f32, t.seed, prep.pool);
        Wheels {
            made: organ.clone(),
            organ,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

/// A note's own bend (semitones), level (a factor) and tilt at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    let pitch = cx.note_value(occ, Tonewheels::PITCH).at(at);
    let level = gain(cx.note_value(occ, Tonewheels::GAIN).at(at));
    let tilt = cx.note_value(occ, Port::<Tonewheels, Ratio>::new(2)).at(at);
    (pitch, level, tilt)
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
        chorus: at(Tonewheels::CHORUS),
        spin: at(Tonewheels::SPIN),
        auto: at(Tonewheels::AUTO) >= 0.5,
        drive: cx.value(Tonewheels::DRIVE).at(0),
        knock: at(Tonewheels::KNOCK),
        age: at(Tonewheels::AGE),
    }
}

impl Node for Wheels {
    fn reset(&mut self) {
        self.organ.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let set = drawn(cx);
        self.organ.draw(set);
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        elapsed,
                        ..
                    } => {
                        let Some(t) = cx.hit::<Tone>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let slurred = self.organ.newest().filter(|_| t.legato);
                        self.organ.play(t.pitch, velocity, e.occ.0, elapsed > 0);
                        if let Some(before) = slurred {
                            self.organ.let_go(before);
                        }
                    }
                    What::Off => {
                        // (It fades as it was on its last frame.)
                        self.organ.express_one(e.occ.0, shade(cx, e.occ, i));
                        self.organ.let_go(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            let (mut l, mut r) = (0.0, 0.0);
            if !self.settled {
                self.organ.express(|owner| shade(cx, Occurrence(owner), i));
                (l, r) = self.organ.run();
                let quiet = l.abs().max(r.abs()) < SETTLE_LEVEL && self.organ.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.organ.restore(&self.made);
                    self.organ.draw(set);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        for _ in 0..self.organ.steals() {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
