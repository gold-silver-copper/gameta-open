//! Offline rendering: a loop of `step` into a buffer of any length.

use crate::mixer::engine::Engine;
use crate::mixer::host::{Config, Host, Refusal};
use crate::song::{EngineFrame, Q, Song, SongFrame};

/// Hands out any number of frames from whole quanta, keeping the partial one.
pub struct Render {
    engine: Engine,
    pos: usize,
}

impl Render {
    pub fn new(engine: Engine) -> Render {
        Render { engine, pos: Q }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Fill `out` with frames of `channels` interleaved samples; a channel the song lacks is silent.
    pub fn pull(&mut self, out: &mut [f32], channels: usize) {
        for frame in out.chunks_mut(channels.max(1)) {
            if self.pos == Q {
                self.engine.step();
                self.pos = 0;
            }
            let block = self.engine.block();
            for (c, x) in frame.iter_mut().enumerate() {
                *x = block
                    .get(c)
                    .and_then(|b| b.get(self.pos))
                    .map_or(0.0, |&v| v);
            }
            self.pos += 1;
        }
    }
}

/// Render the first `frames` frames of a song from its start, interleaved over
/// `channels` channels (at least the song's own).
pub fn render(song: &Song, frames: usize, channels: usize) -> Result<Vec<f32>, Refusal> {
    let channels = channels.max(usize::from(song.channels()));
    let cfg = Config {
        rate: song.rate(),
        channels: u16::try_from(channels).map_err(|_| Refusal::Channels)?,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&cfg)?;
    host.seek_at(song, EngineFrame(0), SongFrame(0))?;
    let mut out = vec![0.0; frames * channels];
    Render::new(engine).pull(&mut out, channels);
    Ok(out)
}
