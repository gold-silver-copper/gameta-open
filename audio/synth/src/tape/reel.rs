//! Recorded sound and the places in it: a reel's own clock, never the song's.

use crate::tape::TapeError;

/// A frame of a reel: where in the recorded sound, on the reel's own clock.
/// Not a song frame and not a beat: a play is placed in the song by its
/// note, and reads its reel by these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TapeFrame(pub u64);

/// A stretch of a reel, `from` up to `to` (not included), never empty. Made
/// only against a reel's length ([`Reel::span`], [`crate::tape::Material`]), and
/// checked again when the song is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    from: TapeFrame,
    to: TapeFrame,
}

impl Span {
    /// `from..to` inside a reel of `frames` frames, or refused.
    pub(crate) fn within(from: TapeFrame, to: TapeFrame, frames: u64) -> Result<Span, TapeError> {
        if from < to && to.0 <= frames {
            Ok(Span { from, to })
        } else {
            Err(TapeError::Outside { from, to, frames })
        }
    }

    pub fn from(self) -> TapeFrame {
        self.from
    }

    pub fn to(self) -> TapeFrame {
        self.to
    }

    pub fn frames(self) -> u64 {
        self.to.0 - self.from.0
    }
}

/// Recorded stereo sound at a rate, stored a channel at a time (every read
/// of a run of frames is one slice). Immutable once made; shared by `Arc`.
#[derive(Debug, Clone, PartialEq)]
pub struct Reel {
    left: Vec<f32>,
    right: Vec<f32>,
    rate: u32,
}

impl Reel {
    /// A reel of interleaved stereo frames at `rate` Hz: refused if it is
    /// empty, odd, at no rate, or holds a value that is no number.
    pub fn stereo(rate: u32, interleaved: &[f32]) -> Result<Reel, TapeError> {
        if rate == 0 || interleaved.is_empty() || !interleaved.len().is_multiple_of(2) {
            return Err(TapeError::BadReel);
        }
        if !interleaved.iter().all(|x| x.is_finite()) {
            return Err(TapeError::BadReel);
        }
        let (left, right) = interleaved
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[l, r]| (*l, *r))
            .unzip();
        Ok(Reel { left, right, rate })
    }

    pub fn frames(&self) -> u64 {
        self.left.len() as u64
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub(crate) fn channels_mut(&mut self) -> [&mut [f32]; 2] {
        [&mut self.left, &mut self.right]
    }

    /// Its two channels.
    pub fn channels(&self) -> [&[f32]; 2] {
        [&self.left, &self.right]
    }

    /// The stretch `from..to` of it, or refused (outside it, or empty).
    pub fn span(&self, from: TapeFrame, to: TapeFrame) -> Result<Span, TapeError> {
        Span::within(from, to, self.frames())
    }
}
