//! Unified audio engine: immutable songs, effects, real-time mixer,
//! instruments, tape decks, audio output, and declarative scores.

pub mod song;
pub mod fx;
pub mod mixer;
pub mod instruments;
pub mod tape;
pub mod play;
pub mod score;
pub mod sheet;

#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[cfg(test)]
pub(crate) mod test_support {
    use crate::song::{Beat, SongFrame, Tempo, TempoMap};

    pub const RATE: u32 = 48_000;
    /// Frames in one beat at 120 bpm.
    pub const BEAT: u64 = 24_000;

    pub fn b(n: i64, d: u32) -> Beat {
        Beat::ratio(n, d).unwrap()
    }

    pub fn map_at(shift: u64) -> TempoMap {
        TempoMap::anchored(
            RATE,
            (Beat::ZERO, SongFrame(shift)),
            &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
        )
        .unwrap()
    }

    pub fn map() -> TempoMap {
        map_at(0)
    }

    /// `n` frames as beats at 120 bpm / 48 kHz.
    pub fn frames(n: i64) -> Beat {
        b(n, BEAT as u32)
    }

    pub fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    pub fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }
}
