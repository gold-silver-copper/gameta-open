//! A song rendered into a reel, off the audio thread: material that is part
//! of the song value, so a seek, a swap or a loop finds it whole (a deck's
//! own recording is history: a seek past it finds a deck that has heard
//! nothing, as a fresh one would).
//!
//! A capture is of a song already built, so no song can capture itself: a
//! capture cycle cannot be written.

use crate::mixer::{Config, Engine, Host};
use crate::song::{Beat, EngineFrame, Pair, Song, SongFrame, TempoMap};
use crate::tape::TapeError;
use crate::tape::cut::Captured;
use crate::tape::reel::{Onto, Reel};
use std::sync::Arc;

/// Where a capture listens: the song's channels 0 and 1 (after its
/// master), or the two outputs of any node in it (a strip, a bus, a take
/// before the master).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    Master,
    Node(Pair),
}

/// What to capture: song beats `from..to` of material, `tail` beats more of
/// what rings on after it, heard at `tap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capture {
    pub from: Beat,
    pub to: Beat,
    pub tail: Beat,
    pub tap: Tap,
}

/// A capture in progress. What it takes may be played before it is through
/// ([`Recording::taken`]); dropping one cancels it. The same engine runs straight through every turn, keeping
/// room tails, voices, alignments and the state of any other decks intact.
pub struct Recording {
    engine: Engine,
    left: usize,
    skip: usize,
    remaining: usize,
    reel: Arc<Reel>,
    onto: Onto,
    clock: TempoMap,
    origin: Beat,
    length: u64,
}

/// `capture` of `song`, as a reel at its rate with its clock (the song's own
/// map: a tempo change in it is cut where it was). No normalising: what it
/// played, as loud as it played it. A song with decks in it is rendered with
/// them, so a capture of a capture is a recording of a recording. Refused
/// for an empty span, a tap on a node the song does not have, or a span
/// whose frames do not fit this machine. The song is rendered with its loop
/// left out: the capture is of its score, beat for beat, as its clock says.
pub fn capture(song: &Song, capture: Capture) -> Result<Captured, TapeError> {
    Recording::new(song, capture)?.finish()
}

impl Recording {
    /// Prepare the off-line engine without rendering any samples yet.
    pub fn new(song: &Song, capture: Capture) -> Result<Self, TapeError> {
        let Capture {
            from,
            to,
            tail,
            tap,
        } = capture;
        let map = song.map();
        let end = to.checked_add(tail)?;
        let (a, b, z) = (map.frame(from)?.0, map.frame(to)?.0, map.frame(end)?.0);
        if b <= a || tail < Beat::ZERO {
            return Err(TapeError::BadClock);
        }
        let channels = usize::from(song.channels()).max(2);
        // (Its score straight through, its loop left out: what a capture's clock
        // says is what it holds. A node's outputs on two channels of their own,
        // past the song's.)
        let mut s = song.edit();
        s.unloop();
        let left = match tap {
            Tap::Master => 0,
            Tap::Node(pair) => {
                let c = u16::try_from(channels).map_err(|_| TapeError::Tap)?;
                s.output_pair(pair, [c, c + 1]);
                channels
            }
        };
        let song = s.build().map_err(|_| TapeError::Tap)?;
        let width = usize::from(song.channels()).max(left + 2);
        let late = song.latency();
        let skip = usize::try_from(a + late).map_err(|_| TapeError::TooLong { frames: a })?;
        let keep = usize::try_from(z - a).map_err(|_| TapeError::TooLong { frames: z - a })?;
        let reel = Arc::new(Reel::blank(map.rate(), keep)?);
        let config = Config {
            rate: song.rate(),
            channels: u16::try_from(width).map_err(|_| TapeError::Tap)?,
            ..Config::default()
        };
        let (mut host, engine) = Host::new(&config).map_err(|_| TapeError::Render)?;
        host.seek_at(&song, EngineFrame(0), SongFrame(0))
            .map_err(|_| TapeError::Render)?;
        Ok(Self {
            engine,
            left,
            skip,
            remaining: keep,
            reel,
            onto: Onto::default(),
            clock: map.clone(),
            origin: from,
            length: b - a,
        })
    }

    /// The same, onto the reel of what it takes, given beforehand
    /// ([`Captured::to_be`]).
    pub fn onto(song: &Song, capture: Capture, taken: &Captured) -> Result<Self, TapeError> {
        let mut recording = Recording::new(song, capture)?;
        let own = &recording.reel;
        if own.frames() != taken.reel.frames() || own.rate() != taken.reel.rate() {
            return Err(TapeError::OtherReel);
        }
        recording.reel = taken.reel.clone();
        Ok(recording)
    }

    /// Run at most sixteen engine quanta. True once the full span and tail
    /// have been recorded. An event loop can yield between these calls.
    pub fn advance(&mut self) -> bool {
        for _ in 0..16 {
            if self.remaining == 0 {
                break;
            }
            let block = self.engine.step();
            let start = self.skip.min(crate::song::Q);
            self.skip -= start;
            let n = self.remaining.min(crate::song::Q - start);
            let l = block.get(self.left);
            let r = block.get(self.left + 1);
            for i in start..start + n {
                let frame = [l, r].map(|x| x.and_then(|x| x.get(i)).copied().unwrap_or(0.0));
                self.onto.put(&self.reel, frame);
            }
            self.remaining -= n;
        }
        self.remaining == 0
    }

    /// What it takes, for a song to be built on now: its reel is as long as it will
    /// be, and there as far as it is recorded ([`Reel::recorded`]). Whoever plays it
    /// sees to it that no head comes further.
    pub fn taken(&self) -> Captured {
        Captured {
            reel: self.reel.clone(),
            clock: self.clock.clone(),
            origin: self.origin,
            length: self.length,
        }
    }

    /// Complete the capture if necessary, then publish its reel and clock.
    pub fn finish(mut self) -> Result<Captured, TapeError> {
        while !self.advance() {}
        if self.onto.bad {
            return Err(TapeError::BadReel);
        }
        Ok(self.taken())
    }
}
