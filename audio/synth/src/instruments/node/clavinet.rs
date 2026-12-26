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

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tone};
use super::{Listed, Outs};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::Restore as _;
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
        MUTE: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "mute",
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 32.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        DRIVE: Db = Block(0.0, 36.0, 0.0) [Drive] as "drive",
        BASS: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "bass": "how much bottom its amplifier gives, from its own",
        TREBLE: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "treble": "how much top its amplifier gives, from its own",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 6 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| ClavinetNode::new(c, prep),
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

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn mono(&self) -> bool {
        false
    }

    /// Its key: struck again, the same string.
    fn string(&self, hit: &Tone) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn shape_name(&self) -> &'static str {
        "clavinet: a string a key, two pickups over them"
    }
}

/// The node of a clavinet.
pub struct ClavinetNode {
    it: dsp::Clavinet,
    made: dsp::Clavinet,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl ClavinetNode {
    fn new(c: &Clavinet, prep: Prepare) -> ClavinetNode {
        let it = dsp::Clavinet::handed(prep.rate as f32, c.seed, prep.pool);
        ClavinetNode {
            made: it.clone(),
            it,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

/// A note's own bend, level (a factor) and brightness at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    (
        cx.note_value(occ, Clavinet::PITCH).at(at),
        super::gain(cx.note_value(occ, Clavinet::GAIN).at(at)),
        cx.note_value(occ, Clavinet::TIMBRE).at(at),
    )
}

impl Node for ClavinetNode {
    fn reset(&mut self) {
        self.it.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let at = |port: Port<Clavinet, Ratio>| cx.value(port).at(0);
        let db = |port: Port<Clavinet, Db>| cx.value(port).at(0);
        let panel = Panel {
            thin: at(Clavinet::THIN),
            round: at(Clavinet::ROUND),
            mute: at(Clavinet::MUTE),
            ring: at(Clavinet::RING),
            release: at(Clavinet::RELEASE),
            knock: at(Clavinet::KNOCK),
            drive: db(Clavinet::DRIVE),
            bass: db(Clavinet::BASS),
            treble: db(Clavinet::TREBLE),
        };
        self.it.set(panel);
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(t) = cx.hit::<Tone>(hit) else {
                            continue;
                        };
                        let at = |port: Port<Clavinet, Ratio>| cx.note_value(e.occ, port).at(i);
                        let how = Blow {
                            hammer: at(Clavinet::HAMMER),
                            age: at(Clavinet::AGE),
                        };
                        if self.it.play(t.pitch, velocity, e.occ.0, how) {
                            self.it.express_one(e.occ.0, shade(cx, e.occ, i));
                            self.settled = false;
                        }
                    }
                    What::Off => {
                        // (Its values on its last frame are its release's.)
                        self.it.express_one(e.occ.0, shade(cx, e.occ, i));
                        self.it.let_go(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            self.it.express(|owner| shade(cx, Occurrence(owner), i));
            let y = if self.settled { 0.0 } else { self.it.run() };
            if !self.settled {
                self.silent = if self.it.quiet() && y.abs() < SETTLE_LEVEL {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.it.restore(&self.made);
                    self.it.set(panel);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        for _ in 0..self.it.steals() {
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
