//! Recorded sound and the places in it: a reel's own clock, never the song's.

use std::sync::OnceLock;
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
///
/// One can be waited for ([`Reel::awaited`]): how long it is is known, so a
/// song is built with it, and what is on it arrives once, while the song
/// already plays. Until then it is silent, and a play that reads it is on
/// record ([`Reel::missed`]).
#[derive(Debug, Clone)]
pub struct Reel {
    sound: OnceLock<[Vec<f32>; 2]>,
    frames: u64,
    rate: u32,
    missed: OnceLock<()>,
}

impl PartialEq for Reel {
    fn eq(&self, o: &Reel) -> bool {
        (self.frames, self.rate) == (o.frames, o.rate) && self.sound == o.sound
    }
}

impl Reel {
    /// A reel of interleaved stereo frames at `rate` Hz: refused if it is
    /// empty, odd, at no rate, or holds a value that is no number.
    pub fn stereo(rate: u32, interleaved: &[f32]) -> Result<Reel, TapeError> {
        if rate == 0 || interleaved.is_empty() || !interleaved.len().is_multiple_of(2) {
            return Err(TapeError::BadReel);
        }
        let reel = Reel::awaited(rate, interleaved.len() as u64 / 2);
        reel.arrive(interleaved)?;
        Ok(reel)
    }

    /// A reel of `frames` at `rate` Hz whose sound is still to come.
    pub fn awaited(rate: u32, frames: u64) -> Reel {
        Reel {
            sound: OnceLock::new(),
            frames,
            rate,
            missed: OnceLock::new(),
        }
    }

    /// Its sound (interleaved stereo frames), once: refused if it is not as
    /// long as was said, holds a value that is no number, or is there already.
    pub fn arrive(&self, interleaved: &[f32]) -> Result<(), TapeError> {
        let (frames, odd) = interleaved.as_chunks::<2>();
        let whole = odd.is_empty() && frames.len() as u64 == self.frames;
        if !whole || !interleaved.iter().all(|x| x.is_finite()) {
            return Err(TapeError::BadReel);
        }
        let (left, right) = frames.iter().map(|[l, r]| (*l, *r)).unzip();
        let sound = self.sound.set([left, right]);
        sound.map_err(|_| TapeError::BadReel)
    }

    /// Whether its sound is there.
    pub fn arrived(&self) -> bool {
        self.sound.get().is_some()
    }

    /// Whether a play has read it before its sound was there.
    pub fn missed(&self) -> bool {
        self.missed.get().is_some()
    }

    /// Puts it on record that a play reads it, if its sound is not there.
    pub(crate) fn read(&self) {
        if !self.arrived() {
            let _ = self.missed.set(());
        }
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Its two channels (empty until its sound is there).
    pub fn channels(&self) -> [&[f32]; 2] {
        match self.sound.get() {
            Some([left, right]) => [left, right],
            None => [&[], &[]],
        }
    }

    /// The stretch `from..to` of it, or refused (outside it, or empty).
    pub fn span(&self, from: TapeFrame, to: TapeFrame) -> Result<Span, TapeError> {
        Span::within(from, to, self.frames())
    }
}
