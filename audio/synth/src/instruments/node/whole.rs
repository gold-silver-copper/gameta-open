//! The whole instrument as a node: one of it under all its notes (keys on one
//! soundboard, pipes on one wind). A family says how a note meets it
//! ([`Instrument`]); this node does the rest, the same way for all of them.
//!
//! - **Order:** its settings at each slice's start; at each frame the frame's
//!   events as the engine orders them, then every held note's own values, then
//!   the sound.
//! - **Off:** a note's values on its last frame are its release's.
//! - **Hands:** as many notes are held as the song's pool has, and never more
//!   than the instrument can ([`Instrument::most`]): one more, and the oldest
//!   is let go (a steal, counted). A note on a key that is held
//!   takes that key over (no steal), and the one before it is no one's; one
//!   of another pitch on its string cuts it short, which is a steal too.
//! - **No velocity, no note:** nothing is touched.
//! - **No number, no sound:** an instrument that gives what is no number is
//!   put back as made.
//! - **Honest dormancy, reset in place:** silent under [`SETTLE_LEVEL`] for
//!   [`SETTLE_FRAMES`], it is put back as made and sleeps till a note or a
//!   setting (a pedal) wakes it.

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Outs, gain};
use crate::song::{Activity, Db, Node, Occurrence, Port, Ratio, Run, Semitones, What};
use dsp::Restore;

/// How much of the way to a new trim is gone in a frame.
const TRIMS: f32 = 0.002;

/// Notes struck on one frame there is room for over the hands, before they are
/// counted.
const CHORD: usize = 16;

/// A note's start: whose, on which frame, how hard, how long it is written
/// and how far into it this is.
#[derive(Clone, Copy)]
pub(crate) struct On {
    pub occ: Occurrence,
    pub at: usize,
    pub velocity: f32,
    pub span: u64,
    pub elapsed: u64,
}

/// One instrument that all of a node's notes sound on.
pub(crate) trait Instrument: Restore + Clone + Send + 'static {
    type Hit: 'static;
    /// The most notes it can hold at once.
    fn most(&self) -> usize;
    /// Whether `hit` would go on from a note it holds (a voice led on): it needs
    /// no hand of its own.
    fn goes_on(&self, _hit: &Self::Hit) -> bool {
        false
    }
    /// Whether a frame's notes are given their strings together, once all are
    /// known: its hands are counted then.
    const TOGETHER: bool = false;
    /// The notes it lost since last asked, though it could have held more: cut
    /// short while held by one on their string, or left with no string or singer.
    fn lost(&mut self) -> u32 {
        0
    }
    /// Whether it still holds `occ`'s note, which it was given and has not been
    /// told to let go: a later one may have gone on with it, or have its string.
    fn holds(&self, _occ: Occurrence) -> bool {
        true
    }
    /// What is set on all of it, sounding or not.
    fn turn(&mut self, _cx: &Run<'_>) {}
    fn strike(&mut self, cx: &Run<'_>, hit: &Self::Hit, on: On);
    /// The key (its pipes, its strings) `hit` is played on, where a note of the
    /// same key is the same thing sounding.
    fn key(&self, _hit: &Self::Hit) -> Option<i32> {
        None
    }
    /// `occ`'s own values at frame `at` given it, and then let go.
    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize);
    /// Every held note's own values at frame `at`.
    fn hold(&mut self, cx: &Run<'_>, at: usize);
    fn frame(&mut self) -> (f32, f32);
    /// How loud all of it is, after everything else (a factor).
    fn trim(&self, _cx: &Run<'_>) -> f32 {
        1.0
    }
    /// Whether nothing of it sounds, is held or could be heard to begin.
    fn silent(&self) -> bool;
}

/// A note's own bend (semitones), level (a factor) and tilt at frame `at`, of
/// a kind whose first three ports are `PITCH`, `GAIN` and `TIMBRE`.
pub(crate) fn shade<K>(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    (
        cx.note_value(occ, Port::<K, Semitones>::new(0)).at(at),
        gain(cx.note_value(occ, Port::<K, Db>::new(1)).at(at)),
        cx.note_value(occ, Port::<K, Ratio>::new(2)).at(at),
    )
}

pub(crate) struct Whole<I> {
    it: I,
    made: I,
    /// The notes held, oldest first, and their keys; at most so many.
    held: Vec<(Occurrence, Option<i32>)>,
    hands: usize,
    /// Frames it has been silent, and whether it is as made.
    silent: u32,
    settled: bool,
    /// How loud it is trimmed, on its way.
    trim: f32,
    out: Outs<2>,
}

impl<I: Instrument> Whole<I> {
    pub(crate) fn new(it: I, hands: usize) -> Whole<I> {
        let hands = hands.min(it.most()).max(1);
        Whole {
            made: it.clone(),
            it,
            held: Vec::with_capacity(hands + CHORD),
            hands,
            silent: 0,
            settled: true,
            trim: 1.0,
            out: Outs::new(),
        }
    }

    /// Those it holds no more are no one's, and the oldest of the rest are let
    /// go till `most` are held.
    fn let_go(&mut self, cx: &mut Run<'_>, at: usize, most: usize) {
        if self.held.len() > most {
            self.held.retain(|h| self.it.holds(h.0));
        }
        while self.held.len() > most {
            let (oldest, _) = self.held.remove(0);
            self.it.release(cx, oldest, at);
            cx.steal();
        }
    }
}

impl<I: Instrument> Node for Whole<I> {
    fn reset(&mut self) {
        self.it.restore(&self.made);
        self.held.clear();
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        self.it.turn(cx);
        self.settled &= self.it.silent();
        let trim = self.it.trim(cx);
        if self.settled {
            self.trim = trim;
        }
        let mut events = cx.events().iter().peekable();
        for at in 0..cx.frames() {
            while let Some(e) = events.next_if(|e| e.at as usize <= at) {
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        elapsed,
                        span,
                    } if velocity > 0.0 => {
                        if let Some(hit) = cx.hit::<I::Hit>(hit) {
                            let on = On {
                                occ: e.occ,
                                at,
                                velocity,
                                span,
                                elapsed,
                            };
                            let key = self.it.key(hit);
                            self.held.retain(|h| key.is_none() || h.1 != key);
                            if !I::TOGETHER || self.held.len() == self.held.capacity() {
                                let room = usize::from(!self.it.goes_on(hit));
                                self.let_go(cx, at, self.hands - room);
                            }
                            self.held.push((e.occ, key));
                            self.it.strike(cx, hit, on);
                            self.settled = false;
                        }
                    }
                    What::Off => {
                        if let Some(k) = self.held.iter().position(|h| h.0 == e.occ) {
                            self.held.remove(k);
                            self.it.release(cx, e.occ, at);
                        }
                    }
                    What::On { .. } | What::Onset { .. } => {}
                }
            }
            if !self.settled {
                (0..self.it.lost()).for_each(|_| cx.steal());
                if I::TOGETHER {
                    self.let_go(cx, at, self.hands);
                }
            }
            let (mut l, mut r) = (0.0, 0.0);
            if !self.settled {
                self.it.hold(cx, at);
                (l, r) = self.it.frame();
                self.trim += TRIMS * (trim - self.trim);
                (l, r) = (self.trim * l, self.trim * r);
                if !(l.is_finite() && r.is_finite()) {
                    self.reset();
                    self.it.turn(cx);
                    (l, r) = (0.0, 0.0);
                }
                let quiet = l.abs().max(r.abs()) < SETTLE_LEVEL && self.it.silent();
                self.silent = if quiet { self.silent + 1 } else { 0 };
                if self.silent >= SETTLE_FRAMES {
                    self.reset();
                    self.it.turn(cx);
                }
            }
            self.out.put(0, at, l);
            self.out.put(1, at, r);
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
