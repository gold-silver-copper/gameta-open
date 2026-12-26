//! Tape in the song engine.
//!
//! - A [`Deck`] is a node that plays a reel: one given when the song is
//!   built ([`Reel`], or a [`capture`] of a song rendered off the audio
//!   thread), or one it records inside the song from its two inputs. A play
//!   is a note on it, its hit a [`Take`]: a stretch of the reel read at any
//!   speed and either way, struck again (a stutter, a drill), braked to a
//!   stop, bent, glided in pitch, gated, or crossed in a grain cloud, by a
//!   sinc whose cut-off follows the speed or by the one cubic. See [`deck`]
//!   for its rules.
//! - [`Material`] is a reel on a deck with its own clock and strokes: cut
//!   into [`Slice`]s on its own grid or by hand, worked into
//!   a [`Phrase`] of plays addressed by the step each starts on, and written
//!   into a song, fitted to its tempo, saying what each play sounds
//!   ([`Heard`]).
//!
//! A hit is made only here, against its reel and the song's beats: every
//! part of one is made by a constructor that refuses what cannot play, and
//! writing refuses, by name ([`TapeError`]), a play of another material, of
//! material not yet recorded when it starts, or faster than a head reads. A
//! wrong-unit binding on a deck's port does not compile:
//!
//! ```compile_fail,E0308
//! use crate::song::{Beat, Curve, Hz, SongBuilder, SongFrame, Tempo, TempoMap};
//! use tape::{Material, Scale, TapeBeat};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let m = Material::<()>::record(&mut s, Beat::ZERO, Scale::SAME, TapeBeat::sixteenths(4), [])
//!     .unwrap();
//! s.bind(m.deck(), tape::Deck::GAIN, Curve::<Hz>::constant(440.0));
//! ```
//!
//! Nor can a hit, or a deck, be made outside this crate:
//!
//! ```compile_fail,E0423
//! let t = tape::Take(());
//! ```
//!
//! ```compile_fail,E0624
//! let d = tape::Deck::recording(48_000);
//! ```

mod capture;
mod cut;
pub mod deck;
mod path;
mod reel;
pub mod take;

pub use capture::{Capture, Recording, Tap, awaited, capture};
pub use cut::{Captured, Heard, Material, Move, Phrase, Reach, Scale, Slice, Sounded, TapeBeat};
pub use deck::Deck;
pub use reel::{Reel, Span, TapeFrame};
pub use take::{Bends, Brake, Cloud, Edges, Gate, Glide, Reader, Speed, Strokes, Take};

use crate::song::TimeError;

/// Why tape was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeError {
    /// A reel that is empty, odd, at no rate, or holds a value that is no number.
    BadReel,
    /// A stretch outside its reel (or empty), or a stroke past its end.
    Outside {
        from: TapeFrame,
        to: TapeFrame,
        frames: u64,
    },
    /// A speed bend with no points or more than [`take::MOST_BENDS`], out of
    /// order, or past [`take::MOST_BEND`].
    BadSpeed,
    /// A clock with no length, step or scale.
    BadClock,
    /// A cut of one material written as a play of another.
    OtherReel,
    /// A play starting at this song beat reads material its deck has not
    /// recorded by then.
    NotYetRecorded {
        at: crate::song::Beat,
    },
    /// A beat the song's map cannot place.
    Time(TimeError),
    /// A capture the song could not render.
    Render,
    /// A capture's tap on a node the song does not have.
    Tap,
    /// Material written into a builder of another song than its own.
    OtherSong,
    /// A take or a capture longer than a deck holds ([`deck::MOST_TAKE`]),
    /// or than this machine's memory.
    TooLong {
        frames: u64,
    },
    /// Strokes, a gate, edges, a cloud, a pitch or a level out of range.
    BadStrokes,
    BadGate,
    BadEdges,
    BadCloud,
    BadPitch,
    BadLevel,
    /// A grid so fine that two of its lines fall on one frame.
    GridTooFine,
    /// No play of the phrase starts on this step.
    NoPlayAt {
        step: u32,
    },
    /// No slice of the ground has this place.
    NoSlice {
        slice: usize,
    },
    /// A hold that would split a play, or pass the phrase's end.
    HoldSplits {
        step: u32,
    },
    /// A play whose strokes would fall on one frame, or one on its end.
    StrokesCollide {
        at: crate::song::Beat,
    },
    /// A play whose head would read faster than [`take::MOST_SPEED`].
    TooFast {
        at: crate::song::Beat,
    },
    /// A play of a choke group cut for good by a later one that ends first:
    /// a seek between their ends would bring it back.
    ChokedLonger {
        at: crate::song::Beat,
    },
}

impl From<TimeError> for TapeError {
    fn from(e: TimeError) -> TapeError {
        TapeError::Time(e)
    }
}

impl std::fmt::Display for TapeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TapeError {}

#[cfg(test)]
mod tests;
