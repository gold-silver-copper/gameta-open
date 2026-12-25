//! The lane of edit moves: what a deck part publishes it does to its tape
//! (each move with its span and its numbers), and the answers the rest of
//! the band makes to it, as plain functions over their notes. A writer that
//! answers takes the lane as an argument: what it answers exists before it.

use crate::pattern::form::Placed;
use crate::pattern::time::{Refused, Span};

/// What a move does to the tape, as the band hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// A slice struck again `strokes` times, evenly.
    Stutter { strokes: u16 },
    /// A slice struck `strokes` times, faster and faster.
    Roll { strokes: u16 },
    /// Read backwards.
    Reverse,
    /// The tape braked to a stop.
    Stop,
    /// Cut by a gate of `cells` equal cells, open where `mask` has a bit.
    Gate { cells: u8, mask: u32 },
    /// The tape cut to silence.
    Cut,
    /// A piece of tape of three sixteenths struck every three.
    Threes,
    /// The span's first sixteenths round and round.
    Loop,
    /// A piece of two sixteenths on every eighth, a step further each time.
    Staircase,
    /// Played so many semitones off.
    Repitch { by: f32 },
    /// One drum stretched in grains.
    Smear,
    /// Bit-crushed.
    Crush,
    /// The other break's chop.
    Swap,
    /// The tape out, the kick alone in sixteenths doubling.
    Barrage,
}

impl Gesture {
    /// Whether the band stops with it.
    pub fn stops(self) -> bool {
        matches!(self, Gesture::Stop | Gesture::Cut)
    }

    /// Whether the band makes room for it (the tape out under a kick
    /// barrage).
    pub fn clears(self) -> bool {
        self.stops() || self == Gesture::Barrage
    }

    /// Whether it strikes the drums again and again.
    pub fn retriggers(self) -> bool {
        matches!(
            self,
            Gesture::Stutter { .. }
                | Gesture::Roll { .. }
                | Gesture::Threes
                | Gesture::Loop
                | Gesture::Smear
        )
    }
}

/// A move on the lane: when, and what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub span: Span,
    pub what: Gesture,
}

/// The notes of a part with `span` punched out of them: a note starting in
/// it is gone, one sounding into it ends at its start; with `again`, what a
/// note would have sounded past the span's end is struck again there.
pub fn punch<T: Clone>(notes: &mut Vec<Placed<T>>, span: Span, again: bool) -> Result<(), Refused> {
    let mut out = Vec::with_capacity(notes.len());
    for n in notes.drain(..) {
        let end = n.at.plus(n.len)?;
        if end <= span.from() || n.at >= span.to() {
            out.push(n);
            continue;
        }
        if n.at < span.from() {
            out.push(Placed {
                at: n.at,
                len: span.from().minus(n.at)?,
                v: n.v.clone(),
            });
        }
        if again && end > span.to() {
            out.push(Placed {
                at: span.to(),
                len: end.minus(span.to())?,
                v: n.v,
            });
        }
    }
    out.sort_by_key(|n| n.at);
    *notes = out;
    Ok(())
}

/// The spans of the cues that `which` picks.
pub fn spans(cues: &[Cue], which: impl Fn(Gesture) -> bool) -> Vec<Span> {
    cues.iter()
        .filter(|c| which(c.what))
        .map(|c| c.span)
        .collect()
}
