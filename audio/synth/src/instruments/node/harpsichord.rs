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

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Keyed, Listed, Outs};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::Restore as _;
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
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 32.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 12 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |h, prep| HarpsichordNode::new(h, prep),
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

    fn mono(&self) -> bool {
        false
    }

    /// Its key: plucked again, the same strings.
    fn string(&self, hit: &Keyed) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn shape_name(&self) -> &'static str {
        "harpsichord: keys on one soundboard, up to three strings each"
    }
}

/// The node of a harpsichord.
#[derive(Debug)]
pub struct HarpsichordNode {
    it: dsp::Harpsichord,
    made: dsp::Harpsichord,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl HarpsichordNode {
    fn new(h: &Harpsichord, prep: Prepare) -> HarpsichordNode {
        let it = dsp::Harpsichord::new(prep.rate as f32, h.seed);
        HarpsichordNode {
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
        cx.note_value(occ, Harpsichord::PITCH).at(at),
        super::gain(cx.note_value(occ, Harpsichord::GAIN).at(at)),
        cx.note_value(occ, Harpsichord::TIMBRE).at(at),
    )
}

impl Node for HarpsichordNode {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.it.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let at = |port: Port<Harpsichord, Ratio>| cx.value(port).at(0);
        let stand = Stand {
            ring: at(Harpsichord::RING),
            release: at(Harpsichord::RELEASE),
            knock: at(Harpsichord::KNOCK),
        };
        self.it.stand(stand);
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(k) = cx.hit::<Keyed>(hit) else {
                            continue;
                        };
                        let at = |port: Port<Harpsichord, Ratio>| cx.note_value(e.occ, port).at(i);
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
                        };
                        let short = k.touch == Touch::Staccato;
                        if self.it.play(k.pitch, velocity, short, Some(e.occ.0), how) {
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
                    self.it.stand(stand);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
