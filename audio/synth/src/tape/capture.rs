//! A song rendered into a reel, off the audio thread: material that is part
//! of the song value, so a seek, a swap or a loop finds it whole (a deck's
//! own recording is history: a seek past it finds a deck that has heard
//! nothing, as a fresh one would).
//!
//! A capture is of a song already built, so no song can capture itself: a
//! capture cycle cannot be written.

use crate::mixer::{Config, Host, Render};
use crate::song::{Beat, EngineFrame, Pair, Song, SongFrame};
use crate::tape::TapeError;
use crate::tape::cut::Captured;
use crate::tape::reel::Reel;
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

/// Frames rendered and dropped at a time on the way to a capture.
const CHUNK: usize = 4_096;

/// `capture` of `song`, as a reel at its rate with its clock (the song's own
/// map: a tempo change in it is cut where it was). No normalising: what it
/// played, as loud as it played it. A song with decks in it is rendered with
/// them, so a capture of a capture is a recording of a recording. Refused
/// for an empty span, a tap on a node the song does not have, or a span
/// whose frames do not fit this machine. The song is rendered with its loop
/// left out: the capture is of its score, beat for beat, as its clock says.
pub fn capture(song: &Song, capture: Capture) -> Result<Captured, TapeError> {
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
    let room = keep
        .checked_mul(2)
        .ok_or(TapeError::TooLong { frames: z - a })?;
    let config = Config {
        rate: song.rate(),
        channels: u16::try_from(width).map_err(|_| TapeError::Tap)?,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&config).map_err(|_| TapeError::Render)?;
    host.seek_at(&song, EngineFrame(0), SongFrame(0))
        .map_err(|_| TapeError::Render)?;
    let mut render = Render::new(engine);
    let mut chunk = vec![0.0f32; CHUNK * width];
    let mut kept = Vec::with_capacity(room);
    let mut at = 0usize;
    while kept.len() < room {
        render.pull(&mut chunk, width);
        for frame in chunk.chunks(width) {
            if at >= skip && kept.len() < room {
                kept.push(frame.get(left).copied().unwrap_or(0.0));
                kept.push(frame.get(left + 1).copied().unwrap_or(0.0));
            }
            at += 1;
        }
    }
    let reel = Reel::stereo(song.rate(), &kept)?;
    Ok(Captured {
        reel: Arc::new(reel),
        clock: map.clone(),
        origin: from,
        length: b - a,
    })
}
