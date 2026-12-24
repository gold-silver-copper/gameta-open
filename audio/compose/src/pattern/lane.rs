//! Tape gestures published by a Vau score.

use crate::pattern::time::Span;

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
    /// Played so many semitones off.
    Repitch { by: f32 },
    /// One drum stretched in grains.
    Smear,
}

/// A move on the lane: when, and what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub span: Span,
    pub what: Gesture,
}
