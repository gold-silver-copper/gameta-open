//! Where a frame goes, when asked (`FRACTAL_SURF_PROF`): the time the
//! CPU spends in each named part of a frame and the GPU in each pass (the
//! engine's `gpu::FrameClock`), their p50, p95 and worst printed every 300
//! frames (`gpu::Times`), and every frame the GPU took over 20 ms, pass by
//! pass. Off, it costs a check of a flag.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

/// Whether the profile is asked for.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("FRACTAL_SURF_PROF").is_some())
}

/// The frames counted since the last print, and their numbers.
struct Prof {
    frames: u32,
    /// This frame's sum under each name added so far (a name not added in
    /// a frame counts 0 for it).
    now: Vec<(&'static str, f64)>,
    times: gpu::Times,
}

impl Prof {
    fn new() -> Prof {
        Prof {
            frames: 0,
            now: Vec::new(),
            times: gpu::Times::new(300),
        }
    }

    fn add(&mut self, name: &'static str, value: f64) {
        match self.now.iter_mut().find(|(n, _)| *n == name) {
            Some((_, sum)) => *sum += value,
            None => self.now.push((name, value)),
        }
    }

    /// A frame is over: each name's sum is its number for the frame, and
    /// every 300 frames, the line of their numbers.
    fn frame(&mut self) -> Option<String> {
        for (name, sum) in &mut self.now {
            self.times.push(name, *sum as f32);
            *sum = 0.0;
        }
        self.frames += 1;
        (self.frames >= 300).then(|| {
            let line = self.times.line();
            self.frames = 0;
            self.times.clear();
            line
        })
    }
}

static PROF: Mutex<Option<Prof>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Prof) -> R) -> Option<R> {
    if !on() {
        return None;
    }
    let mut prof = PROF.lock().unwrap_or_else(PoisonError::into_inner);
    Some(f(prof.get_or_insert_with(Prof::new)))
}

/// Adds `value` (milliseconds, or a count) to `name`'s sum for this frame.
pub fn add(name: &'static str, value: f64) {
    with(|p| p.add(name, value));
}

/// The GPU's times of the frame `clock` last read back, and a line for a
/// slow one.
pub fn gpu(clock: &gpu::FrameClock) {
    with(|p| p.times.gpu(clock));
    if on() && clock.frame_ms().is_some_and(|ms| ms > 20.0) {
        let passes: Vec<String> = clock
            .spans_ms()
            .iter()
            .map(|(name, ms)| format!("{name} {ms:.1}"))
            .collect();
        eprintln!(
            "prof: a frame of {:.1} ms on the GPU: {}",
            clock.frame_ms().unwrap_or(0.0),
            passes.join(" ")
        );
    }
}

/// A part of the frame on the CPU: timed from here until it is dropped,
/// added to its name's sum for the frame.
pub struct Span(&'static str, Option<Instant>);

pub fn span(name: &'static str) -> Span {
    Span(name, on().then(Instant::now))
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(t) = self.1 {
            add(self.0, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

/// A frame is over: every 300, the numbers.
pub fn frame() {
    if let Some(Some(line)) = with(Prof::frame) {
        eprintln!("prof {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name added twice in a frame counts the sum for that frame, and a
    /// frame it is not added in counts nothing.
    #[test]
    fn a_frame_counts_the_sum_of_its_adds() {
        let mut p = Prof::new();
        p.add("n", 1.0);
        p.add("n", 1.0);
        for _ in 0..3 {
            p.frame();
        }
        let s = p.times.stat("n");
        assert_eq!(s.map(|s| (s.p50, s.worst)), Some((0.0, 2.0)), "{s:?}");
    }
}
