//! Recorded sound and the places in it: a reel's own clock, never the song's.

use crate::tape::TapeError;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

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

/// Frames a reel's pieces lie apart (0.7 s).
pub(super) const PIECE: usize = 1 << 15;
/// Frames a head reads to either side of where it is, at the most.
const REACH: usize = (dsp::read::WINGS as f64 * dsp::read::MOST_SPEED) as usize + 2;

/// Recorded stereo sound at a rate, stored a channel at a time and in pieces: each
/// holds the reach of a head past both its ends, so every read of a run of frames is
/// one slice. A piece never changes once it is there, and is there whole or not at
/// all: so a reel may be played while its end is still being recorded
/// ([`crate::tape::Recording::taken`]), from any thread.
#[derive(Debug)]
pub struct Reel {
    pieces: Vec<OnceLock<[Vec<f32>; 2]>>,
    frames: usize,
    rate: u32,
    /// Reads of what was not recorded yet.
    missed: AtomicU64,
}

/// Two reels hold the same sound, all of it: one still being recorded is only itself.
impl PartialEq for Reel {
    fn eq(&self, o: &Reel) -> bool {
        let whole = |r: &Reel| r.recorded() == r.frames();
        std::ptr::eq(self, o)
            || (self.rate == o.rate && whole(self) && whole(o) && self.pieces == o.pieces)
    }
}

impl Reel {
    /// A reel of interleaved stereo frames at `rate` Hz: refused if it is
    /// empty, odd, at no rate, or holds a value that is no number.
    pub fn stereo(rate: u32, interleaved: &[f32]) -> Result<Reel, TapeError> {
        let (frames, odd) = interleaved.as_chunks::<2>();
        if !odd.is_empty() {
            return Err(TapeError::BadReel);
        }
        let reel = Reel::blank(rate, frames.len())?;
        let mut onto = Onto::default();
        for f in frames {
            onto.put(&reel, *f);
        }
        if onto.bad {
            Err(TapeError::BadReel)
        } else {
            Ok(reel)
        }
    }

    /// A reel to be recorded on.
    pub(crate) fn blank(rate: u32, frames: usize) -> Result<Reel, TapeError> {
        if rate == 0 || frames == 0 {
            return Err(TapeError::BadReel);
        }
        Ok(Reel {
            pieces: (0..frames.div_ceil(PIECE))
                .map(|_| OnceLock::new())
                .collect(),
            frames,
            rate,
            missed: AtomicU64::new(0),
        })
    }

    pub fn frames(&self) -> u64 {
        self.frames as u64
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// How much of it is there to be read, from its beginning.
    pub fn recorded(&self) -> u64 {
        let there = self.pieces.iter().take_while(|p| p.get().is_some()).count();
        (there * PIECE).min(self.frames) as u64
    }

    /// How often it was read where nothing was recorded yet (heard as silence).
    pub fn missed(&self) -> u64 {
        self.missed.load(Ordering::Relaxed)
    }

    /// Its two channels about `pos`, as far as a head there reads, and the frame they
    /// start at; none where it is not recorded yet.
    pub(crate) fn around(&self, pos: f64) -> Option<([&[f32]; 2], f64)> {
        let last = self.pieces.len().saturating_sub(1);
        let k = (pos.max(0.0) as usize / PIECE).min(last);
        let Some([l, r]) = self.pieces.get(k).and_then(OnceLock::get) else {
            self.missed.fetch_add(1, Ordering::Relaxed);
            return None;
        };
        Some(([l, r], starts(k) as f64))
    }

    /// Frame `i` of both channels (silence off the reel).
    pub(crate) fn at(&self, i: i64) -> [f32; 2] {
        let Some(i) = usize::try_from(i).ok().filter(|i| *i < self.frames) else {
            return [0.0; 2];
        };
        let Some((ch, from)) = self.around(i as f64) else {
            return [0.0; 2];
        };
        ch.map(|c| c.get(i - from as usize).copied().unwrap_or(0.0))
    }

    /// Its two channels, as far as they are recorded.
    pub fn channels(&self) -> [Vec<f32>; 2] {
        let all = 0..self.recorded() as i64;
        all.map(|i| self.at(i))
            .map(|[l, r]| (l, r))
            .unzip::<_, _, Vec<_>, Vec<_>>()
            .into()
    }

    /// The stretch `from..to` of it, or refused (outside it, or empty).
    pub fn span(&self, from: TapeFrame, to: TapeFrame) -> Result<Span, TapeError> {
        Span::within(from, to, self.frames())
    }
}

/// The frame piece `k` starts at.
fn starts(k: usize) -> usize {
    (k * PIECE).saturating_sub(REACH)
}

/// Sound on its way onto a reel, frame by frame: what the next piece has of it.
#[derive(Default)]
pub(crate) struct Onto {
    next: usize,
    held: [Vec<f32>; 2],
    /// Something was no number (and is silence on the reel).
    pub bad: bool,
}

impl Onto {
    pub fn put(&mut self, reel: &Reel, frame: [f32; 2]) {
        self.bad |= frame.iter().any(|x| !x.is_finite());
        for (held, x) in self.held.iter_mut().zip(frame) {
            held.push(if x.is_finite() { x } else { 0.0 });
        }
        // (The last two pieces may be whole with one frame.)
        while let Some(piece) = reel.pieces.get(self.next) {
            let from = starts(self.next);
            let to = ((self.next + 1) * PIECE + REACH).min(reel.frames);
            if from + self.held[0].len() < to {
                return;
            }
            // (Nobody else records on it: the piece was not there.)
            let _ = piece.set(self.held.clone());
            self.next += 1;
            let over = starts(self.next) - from;
            for held in &mut self.held {
                held.drain(..over.min(held.len()));
            }
        }
    }
}
