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
//! darker); the sustain `PEDAL` (block rate: down from 0.5). No `PITCH`: a
//! piano's strings are not bent.
//!
//! **Outputs:** one stereo pair (the board heard by two microphones).

use super::{Listed, Outs};
use dsp::Restore as _;
use dsp::piano::{KEYS, Piano, Pressed, RANGE, Touch};
use crate::song::{Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Shape, What};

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
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        PEDAL: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "pedal": "the right pedal: 0 up, 1 down, all strings free to ring",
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
pub struct Grands {
    piano: Piano,
    made: Piano,
    /// Frames it has been silent with no key held, and whether it is put
    /// back as made.
    silent: u32,
    settled: bool,
    pedal: Option<bool>,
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
            pedal: None,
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
    fn reset(&mut self) {
        self.piano.restore(&self.made);
        (self.silent, self.settled, self.pedal) = (0, true, None);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let down = cx.value(Grand::PEDAL).at(0) >= 0.5;
        if self.pedal != Some(down) {
            self.pedal = Some(down);
            self.piano.pedal(down);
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
                            match self
                                .piano
                                .play(k.touch, hz, velocity, u64::MAX, Some(e.occ.0))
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
                    self.piano.pedal(down);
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
