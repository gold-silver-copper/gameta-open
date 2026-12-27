//! The whole instrument as a node: one of it under all its notes (keys on one
//! soundboard, pipes on one wind). A family says how a note meets it
//! ([`Instrument`]); this node does the rest, the same way for all of them.
//!
//! - **Order:** its settings at each slice's start; at each frame the frame's
//!   events as the engine orders them, then every held note's own values, then
//!   the sound.
//! - **Off:** a note's values on its last frame are its release's.
//! - **Honest dormancy, reset in place:** silent under [`SETTLE_LEVEL`] for
//!   [`SETTLE_FRAMES`], it is put back as made and sleeps till a note or a
//!   setting (a pedal) wakes it.

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Outs, gain};
use crate::song::{Activity, Db, Node, Occurrence, Port, Ratio, Run, Semitones, What};
use dsp::Restore;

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
    /// What is set on all of it, sounding or not.
    fn turn(&mut self, _cx: &Run<'_>) {}
    fn strike(&mut self, cx: &Run<'_>, hit: &Self::Hit, on: On);
    /// `occ`'s own values at frame `at` given it, and then let go.
    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize);
    /// Every held note's own values at frame `at`.
    fn hold(&mut self, cx: &Run<'_>, at: usize);
    fn frame(&mut self) -> (f32, f32);
    /// Whether nothing of it sounds, is held or could be heard to begin.
    fn silent(&self) -> bool;
    /// Notes taken from under a hand since the last call.
    fn stolen(&mut self) -> usize {
        0
    }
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
    /// Frames it has been silent, and whether it is as made.
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl<I: Instrument> Whole<I> {
    pub(crate) fn new(it: I) -> Whole<I> {
        Whole {
            made: it.clone(),
            it,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

impl<I: Instrument> Node for Whole<I> {
    fn reset(&mut self) {
        self.it.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        self.it.turn(cx);
        self.settled &= self.it.silent();
        let mut events = cx.events().iter().peekable();
        for at in 0..cx.frames() {
            while let Some(e) = events.next_if(|e| e.at as usize <= at) {
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        elapsed,
                        span,
                    } => {
                        if let Some(hit) = cx.hit::<I::Hit>(hit) {
                            let on = On {
                                occ: e.occ,
                                at,
                                velocity,
                                span,
                                elapsed,
                            };
                            self.it.strike(cx, hit, on);
                            self.settled = false;
                        }
                    }
                    What::Off => self.it.release(cx, e.occ, at),
                    What::Onset { .. } => {}
                }
            }
            let (mut l, mut r) = (0.0, 0.0);
            if !self.settled {
                self.it.hold(cx, at);
                (l, r) = self.it.frame();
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
        for _ in 0..self.it.stolen() {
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
