//! The graph's delay: a node whose output is its input `frames` frames ago.
//! It is what lets a graph feed back on itself: every cycle must pass through
//! one. The engine keeps its history, so a feedback loop is read before it
//! runs and written after, in slices no longer than its shortest delay.

use crate::song::node::{Activity, Class, Node, Run, Shape};
use crate::song::typed::NoNotes;

/// A delay of `frames` frames (at least 1), one audio input and one output.
/// Its frames are the echo it makes, not latency: the graph does not align
/// other paths to it (`Song::latency` leaves it out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delay {
    pub frames: u32,
}

/// What a delay's box is: never run, since the engine keeps its history.
struct Inert;

impl Node for Inert {
    fn reset(&mut self) {}

    fn run(&mut self, _: &mut Run<'_>) -> Activity {
        Activity::Dormant
    }
}

/// One input and one output, nothing else: what the history replaces is the
/// whole of a delay.
const ONE_IN_ONE_OUT: Shape = Shape {
    audio_in: 1,
    audio_out: 1,
    ports: &[],
    mods: &[],
    latency: 0,
    tail: 0,
    fixed_pool: 0,
    // (A delay of the graph's own: it moves what it is given in time.)
    class: Class::Effect,
};

crate::kind!(Delay {
    hit: NoNotes,
    ports: {},
    shape: |_| ONE_IN_ONE_OUT,
    make: |_, _| Inert,
    playable: |_| true,
});
