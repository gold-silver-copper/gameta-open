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

use super::{Listed, Outs};
use crate::song::{Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Shape, What};
use dsp::Restore as _;
use dsp::piano::{Blow, KEYS, Piano, Pressed, RANGE, Stand, Touch};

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

crate::song::kind!(Grand {
    hit: Keyed,
    ports: {
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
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
    },
    shape: |_| Shape {
        audio_out: 2,
        // (The lowest strings ring 25 s undamped.)
        tail: 30 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| Grands::new(g, prep),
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

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn mono(&self) -> bool {
        false
    }

    fn shape_name(&self) -> &'static str {
        "grand: keys on one soundboard, a pedal over them"
    }
}

// (A grand let go and under [`SETTLE_LEVEL`] for [`SETTLE_FRAMES`] has rung
// out: put back as made.)
use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};

/// The node of a grand.
#[derive(Debug)]
pub struct Grands {
    piano: Piano,
    made: Piano,
    /// Frames it has been silent with no key held, and whether it is put
    /// back as made.
    silent: u32,
    settled: bool,
    stand: Option<Stand>,
    out: Outs<2>,
}

impl Grands {
    fn new(g: &Grand, prep: Prepare) -> Grands {
        let keys = prep.pool.clamp(1, KEYS);
        let piano = Piano::keyed(prep.rate as f32, g.seed, keys);
        Grands {
            made: piano.clone(),
            piano,
            silent: 0,
            settled: true,
            stand: None,
            out: Outs::new(),
        }
    }
}

/// A note's own level (a factor) and brightness at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32) {
    let g = super::gain(cx.note_value(occ, Grand::GAIN).at(at));
    let t = cx.note_value(occ, Port::<Grand, Ratio>::new(1)).at(at);
    (g, t)
}

impl Node for Grands {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.piano.restore(&self.made);
        (self.silent, self.settled, self.stand) = (0, true, None);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let at = |port: Port<Grand, Ratio>| cx.value(port).at(0);
        let stand = Stand {
            pedal: at(Grand::PEDAL),
            ring: at(Grand::RING),
            release: at(Grand::RELEASE),
            knock: at(Grand::KNOCK),
            lid: at(Grand::LID),
        };
        let down = stand.pedal > 0.0;
        if self.stand != Some(stand) {
            self.stand = Some(stand);
            self.piano.stand(stand);
            if down {
                self.settled = false;
            }
        }
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        if let Some(k) = cx.hit::<Keyed>(hit) {
                            let hz = dsp::hz(k.pitch);
                            let at = |port: Port<Grand, Ratio>| cx.note_value(e.occ, port).at(i);
                            let blow = Blow {
                                hammer: at(Grand::HAMMER),
                                place: at(Grand::STRIKE),
                                mute: at(Grand::MUTE),
                                spread: at(Grand::SPREAD),
                                age: at(Grand::AGE),
                            };
                            let (hold, owner) = (u64::MAX, Some(e.occ.0));
                            match self
                                .piano
                                .play_with(k.touch, hz, velocity, hold, owner, blow)
                            {
                                Pressed::Refused => {}
                                Pressed::Took { from_held } => {
                                    steals += u32::from(from_held);
                                    self.settled = false;
                                }
                            }
                        }
                    }
                    What::Off => {
                        // (Its values on its last frame are its release's.)
                        let (g, t) = shade(cx, e.occ, i);
                        self.piano.express_one(e.occ.0, g, t);
                        self.piano.let_go(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            self.piano.express(|owner| shade(cx, Occurrence(owner), i));
            let (l, r) = if self.settled {
                (0.0, 0.0)
            } else {
                self.piano.run()
            };
            if !self.settled {
                let quiet = !self.piano.held()
                    && !down
                    && l.abs() < SETTLE_LEVEL
                    && r.abs() < SETTLE_LEVEL
                    && self.piano.level() < SETTLE_LEVEL;
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.piano.restore(&self.made);
                    self.piano.stand(stand);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        for _ in 0..steals {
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
