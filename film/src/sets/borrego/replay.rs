//! The crash replay: every body's pose over the last `SECONDS`, recorded as the simulation runs,
//! and played back slowed down. Drawing reads these poses and the replay's time, so things are
//! drawn as they were then, whole before they broke (`Part::wear` keeps when). Trails and dust
//! are not recorded: they show as they are now.

use crate::sets::borrego::look::Poses;
use std::collections::VecDeque;

/// How much is kept.
pub const SECONDS: f64 = 10.0;
/// Recorded this often (s): drawing blends between records, so 60 a second is smooth even
/// slowed down four times.
const EVERY: f64 = 1.0 / 60.0;
/// Playback speed: a quarter of real time.
pub const SLOW: f64 = 0.25;

#[derive(Debug, Default)]
pub struct Recorder {
    /// (simulation time, poses), oldest first.
    frames: VecDeque<(f64, Poses)>,
}

impl Recorder {
    /// Takes `poses` at simulation time `time` if one is due.
    pub fn record(&mut self, time: f64, poses: &Poses) {
        if self
            .frames
            .back()
            .is_some_and(|(last, _)| time - last < EVERY - 1e-9)
        {
            return;
        }
        self.frames.push_back((time, poses.clone()));
        while self
            .frames
            .front()
            .is_some_and(|(first, _)| time - first > SECONDS)
        {
            self.frames.pop_front();
        }
    }

    /// The span recorded, (first, last) simulation time.
    pub fn span(&self) -> Option<(f64, f64)> {
        Some((self.frames.front()?.0, self.frames.back()?.0))
    }

    /// The poses at simulation time `t`, blended between the records either side.
    pub fn at(&self, t: f64) -> Option<Poses> {
        let after = self.frames.partition_point(|(time, _)| *time <= t);
        let (t1, p1) = self
            .frames
            .get(after.min(self.frames.len().saturating_sub(1)))?;
        let Some((t0, p0)) = after.checked_sub(1).and_then(|i| self.frames.get(i)) else {
            return Some(p1.clone());
        };
        if t1 <= t0 {
            return Some(p0.clone());
        }
        Some(p0.blend(p1, ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)))
    }
}

/// A replay running: where it is in the recording.
#[derive(Clone, Copy, Debug)]
pub struct Playback {
    pub time: f64,
}

impl Playback {
    pub fn start(rec: &Recorder) -> Option<Playback> {
        rec.span().map(|(first, _)| Playback { time: first })
    }

    /// Moves on by `real` seconds of real time, slowed; starts over at the end.
    pub fn advance(&mut self, rec: &Recorder, real: f64) {
        let Some((first, last)) = rec.span() else {
            return;
        };
        self.time += real * SLOW;
        if self.time > last {
            self.time = first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use xpbd::{Body, Settings, Sim};

    #[test]
    fn it_keeps_the_last_ten_seconds_and_blends_between_records() {
        let mut sim = Sim::new(Settings::default());
        let id = Body::particle(DVec3::ZERO, 1.0)
            .and_then(|b| sim.add_body(b))
            .unwrap();
        let mut rec = Recorder::default();
        // 30 s at 300 Hz, the body moving along x at 1 m/s.
        for step in 0..9000 {
            let t = step as f64 / 300.0;
            if let Some(b) = sim.body_mut(id) {
                b.position = DVec3::X * t;
            }
            rec.record(t, &Poses::capture(&sim));
        }
        let Some((first, last)) = rec.span() else {
            panic!("nothing recorded");
        };
        assert!((last - first - SECONDS).abs() < 0.05, "{first}..{last}");
        for t in [first + 0.001, first + 3.3337, last - 0.01] {
            let x = rec.at(t).and_then(|p| p.get(id)).map(|p| p.pos.x);
            assert!(x.is_some_and(|x| (x - t).abs() < 1e-6), "{t}: {x:?}");
        }
    }
}
