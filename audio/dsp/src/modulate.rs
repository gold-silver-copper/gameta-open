//! Modulation: a delayed vibrato, and a player's as it goes.

use crate::osc::sin_turns;

/// A delayed vibrato, as a player's: `depth` semitones either way at `rate`
/// Hz, reached `delay` seconds into the note. The voice keeps its own
/// phase (turns) and time, and asks [`Vibrato::ratio`] for its pitch.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vibrato {
    pub rate: f32,
    pub depth: f32,
    pub delay: f32,
}

impl Vibrato {
    /// The pitch ratio `t` seconds into the note, at `phase` (turns) of
    /// the vibrato's cycle: 1 with no depth.
    pub fn ratio(&self, t: f32, phase: f32) -> f32 {
        if self.depth <= 0.0 {
            return 1.0;
        }
        let ramp = (t / self.delay.max(0.01)).min(1.0);
        let semis = self.depth * ramp * sin_turns(phase);
        2f32.powf(semis / 12.0)
    }
}

/// A player's vibrato as it goes (a finger's, a breath's, the lips'):
/// where it is in its turn and how fast it turns (turns a sample), how
/// wide it is, the speed and the width it is on its way to, and the
/// samples it waits before it sets off for them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rock {
    pub phase: f32,
    pub rate: f32,
    pub rate_to: f32,
    pub depth: f32,
    pub depth_to: f32,
    pub wait: u32,
}

impl Rock {
    /// As it is `age` samples into a note: its wait past, it is as wide
    /// and as quick as it grows (a note entered late).
    pub fn grown(&mut self, age: u64) {
        let wait = u64::from(self.wait);
        if age >= wait {
            (self.wait, self.depth, self.rate) = (0, self.depth_to, self.rate_to);
        } else {
            self.wait = u32::try_from(wait - age).unwrap_or(u32::MAX);
        }
    }

    /// One sample on: what the note is rocked by now, from `-depth` to
    /// `depth` (0 with no vibrato). Its wait over, it widens and
    /// quickens by `swell` a sample.
    pub fn step(&mut self, swell: f32) -> f32 {
        if !(self.depth_to > 0.0 || self.depth > 1e-4) {
            return 0.0;
        }
        if self.wait > 0 {
            self.wait -= 1;
        } else {
            self.depth += (self.depth_to - self.depth) * swell;
            self.rate += (self.rate_to - self.rate) * swell;
        }
        self.phase = (self.phase + self.rate).fract();
        self.depth * sin_turns(self.phase)
    }
}
crate::restore_copy!(Rock);
