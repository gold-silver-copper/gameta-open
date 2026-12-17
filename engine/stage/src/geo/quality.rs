//! How much a frame costs: MSAA, the scene's share of the window, wind
//! particles, the surface mesh, the terrain's detail and bloom, by level;
//! set by hand or steered by frame timing ([`Governor`]) to hold a laptop's
//! frame rate: the resolution first, a little at a time, then the level.

/// A quality level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Low,
    Medium,
    High,
}

/// The settings a level stands for, and whether the governor may change it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    pub level: Level,
    /// Steered by frame timing ([`Governor`]); false holds `level`.
    pub auto: bool,
    /// The resolution's share within the level ([`MIN_SCALE`]..1), steered
    /// a little at a time while `auto`.
    pub scale: f32,
}

/// The smallest share of a level's resolution the governor goes to before
/// it lowers the level.
pub const MIN_SCALE: f32 = 0.7;
/// How much the governor changes the resolution's share in a step.
const SCALE_STEP: f32 = 0.05;

impl Default for Quality {
    fn default() -> Quality {
        Quality {
            level: Level::High,
            auto: true,
            scale: 1.0,
        }
    }
}

impl Quality {
    pub fn fixed(level: Level) -> Quality {
        Quality {
            level,
            auto: false,
            scale: 1.0,
        }
    }

    /// MSAA samples (the GPU's device takes it when a scene is built:
    /// [`crate::gfx::Gpu::with_samples`]).
    pub fn msaa(&self) -> u32 {
        match self.level {
            Level::Low => 1,
            Level::Medium | Level::High => 4,
        }
    }

    /// The scene's share of the window, each way.
    pub fn res_scale(&self) -> f32 {
        level_res(self.level) * self.scale.clamp(MIN_SCALE, 1.0)
    }

    /// Wind particles.
    pub fn particles(&self) -> u32 {
        match self.level {
            Level::Low => 8_192,
            Level::Medium => 24_576,
            Level::High => 65_536,
        }
    }

    /// Surface mesh cells (across, down).
    pub fn mesh(&self) -> (u32, u32) {
        match self.level {
            Level::Low => (240, 120),
            Level::Medium => (360, 180),
            Level::High => (720, 360),
        }
    }

    /// The terrain's share of its full detail (cells across a ring).
    pub fn terrain(&self) -> f32 {
        match self.level {
            Level::Low => 0.5,
            Level::Medium => 0.75,
            Level::High => 1.0,
        }
    }

    /// Bloom on.
    pub fn bloom(&self) -> bool {
        self.level != Level::Low
    }

    /// A level down or up, keeping the resolution about where it was (the
    /// governor moves it on from there a step at a time).
    fn shift(&mut self, up: bool) -> bool {
        let res = self.res_scale();
        let changed = if up { self.up() } else { self.down() };
        self.scale = (res / level_res(self.level)).clamp(MIN_SCALE, 1.0);
        changed
    }

    pub fn down(&mut self) -> bool {
        let next = match self.level {
            Level::High => Level::Medium,
            _ => Level::Low,
        };
        let changed = next != self.level;
        self.level = next;
        changed
    }

    pub fn up(&mut self) -> bool {
        let next = match self.level {
            Level::Low => Level::Medium,
            _ => Level::High,
        };
        let changed = next != self.level;
        self.level = next;
        changed
    }
}

/// A level's share of the window, each way.
fn level_res(l: Level) -> f32 {
    match l {
        Level::Low => 0.6,
        Level::Medium => 0.8,
        Level::High => 1.0,
    }
}

/// Steers an automatic [`Quality`] by frame times. Over budget, the
/// resolution comes down a step every half second, and once it is at
/// [`MIN_SCALE`] the level comes down; well inside it, the resolution goes
/// back up a step every two seconds, and the level after ten at full
/// resolution. A level it fell from is not tried again for a while, twice
/// as long each time it fails (30 s, then a minute, ... up to a quarter of
/// an hour), so a machine between two levels settles instead of switching
/// every few seconds.
#[derive(Clone, Debug)]
pub struct Governor {
    /// The frame budget, milliseconds (16.7 for 60 fps).
    pub budget_ms: f32,
    avg_ms: f32,
    over_s: f32,
    under_s: f32,
    /// Seconds of frames seen.
    clock: f32,
    /// Each level (low, medium, high): not tried again before this clock,
    /// and how long the next wait is.
    hold: [(f32, f32); 3],
}

/// The first wait before a level that failed is tried again, and the
/// longest, seconds.
const HOLD_S: (f32, f32) = (30.0, 900.0);

fn index(l: Level) -> usize {
    match l {
        Level::Low => 0,
        Level::Medium => 1,
        Level::High => 2,
    }
}

impl Governor {
    pub fn new(budget_ms: f32) -> Governor {
        Governor {
            budget_ms,
            avg_ms: budget_ms,
            over_s: 0.0,
            under_s: 0.0,
            clock: 0.0,
            hold: [(0.0, HOLD_S.0); 3],
        }
    }

    /// A frame took `ms` (the GPU's time where it has one, else the wall
    /// clock's) after `dt` seconds: true when `q` changed.
    pub fn frame(&mut self, q: &mut Quality, ms: f32, dt: f32) -> bool {
        self.avg_ms += (ms - self.avg_ms) * 0.1;
        self.clock += dt;
        if !q.auto {
            return false;
        }
        if self.avg_ms > self.budget_ms * 1.1 {
            self.over_s += dt;
            self.under_s = 0.0;
        } else if self.avg_ms < self.budget_ms * 0.6 {
            self.under_s += dt;
            self.over_s = 0.0;
        } else {
            self.over_s = 0.0;
            self.under_s = 0.0;
        }
        let was = q.level;
        let at_min = q.scale <= MIN_SCALE + 1e-3;
        let at_full = q.scale >= 1.0 - 1e-3;
        let changed = if self.over_s > 0.5 && !at_min {
            q.scale = (q.scale - SCALE_STEP).max(MIN_SCALE);
            true
        } else if self.over_s > 2.0 {
            let changed = q.shift(false);
            if changed && let Some(h) = self.hold.get_mut(index(was)) {
                *h = (self.clock + h.1, (h.1 * 2.0).min(HOLD_S.1));
            }
            changed
        } else if self.under_s > 2.0 && !at_full {
            q.scale = (q.scale + SCALE_STEP).min(1.0);
            true
        } else if self.under_s > 10.0 {
            let mut up = *q;
            up.shift(true);
            let free = self
                .hold
                .get(index(up.level))
                .is_none_or(|h| self.clock >= h.0);
            if free {
                *q = up;
            } else {
                self.under_s = 0.0;
            }
            free && up.level != was
        } else {
            false
        };
        if changed {
            self.over_s = 0.0;
            self.under_s = 0.0;
            // The next judgement starts from the budget, not from frames
            // that ran at the old settings.
            self.avg_ms = self.budget_ms;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_frames_step_down_and_fast_ones_back_up() {
        let mut q = Quality::default();
        let mut g = Governor::new(16.7);
        for _ in 0..600 {
            g.frame(&mut q, 40.0, 1.0 / 25.0);
        }
        assert_eq!(q.level, Level::Low);
        for _ in 0..6000 {
            g.frame(&mut q, 5.0, 1.0 / 60.0);
        }
        assert_eq!(q.level, Level::High);
        assert_eq!(q.res_scale(), 1.0);
        let mut fixed = Quality::fixed(Level::Medium);
        for _ in 0..300 {
            g.frame(&mut fixed, 40.0, 1.0 / 25.0);
        }
        assert_eq!(fixed.level, Level::Medium, "a fixed level holds");
    }

    /// A machine fast enough at low but not at medium settles at low: the
    /// level it fell from is tried again ever more rarely, not every few
    /// seconds.
    #[test]
    fn a_level_that_failed_is_not_retried_every_few_seconds() {
        let cost = |l: Level| match l {
            Level::High => 40.0,
            Level::Medium => 25.0,
            Level::Low => 8.0,
        };
        let mut q = Quality::default();
        let mut g = Governor::new(16.7);
        let mut changes = 0;
        let mut t = 0.0;
        while t < 1800.0 {
            let ms = cost(q.level);
            let dt = (ms / 1000.0f32).max(1.0 / 60.0);
            let was = q.level;
            g.frame(&mut q, ms, dt);
            if q.level != was {
                changes += 1;
            }
            t += dt;
        }
        assert_eq!(q.level, Level::Low);
        assert!(changes <= 12, "{changes} changes in half an hour");
    }

    /// A machine a little too slow loses some resolution, a step at a time,
    /// and keeps its level; frames come in on budget and the resolution
    /// holds there instead of swinging.
    #[test]
    fn a_little_too_slow_lowers_the_resolution_not_the_level() {
        // The GPU's time follows the pixels: 20 ms at full resolution.
        let cost = |q: &Quality| 20.0 * q.res_scale() * q.res_scale();
        let mut q = Quality::default();
        let mut g = Governor::new(16.7);
        let mut scales = Vec::new();
        let mut t = 0.0;
        while t < 120.0 {
            let ms = cost(&q);
            g.frame(&mut q, ms, 1.0 / 60.0);
            t += 1.0 / 60.0;
            if t > 60.0 {
                scales.push(q.scale);
            }
        }
        assert_eq!(q.level, Level::High);
        assert!(q.scale < 1.0 && q.scale > MIN_SCALE, "{}", q.scale);
        assert!(cost(&q) <= 16.7 * 1.1, "{} ms", cost(&q));
        let (lo, hi) = scales
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(*s), b.max(*s)));
        assert!(hi - lo <= SCALE_STEP + 1e-4, "it swings from {lo} to {hi}");
    }

    /// A level change keeps the resolution where it was; a fixed quality
    /// keeps its full resolution.
    #[test]
    fn a_level_step_keeps_the_resolution() {
        let mut q = Quality {
            scale: MIN_SCALE,
            ..Quality::default()
        };
        let res = q.res_scale();
        q.shift(false);
        assert_eq!(q.level, Level::Medium);
        assert!((q.res_scale() - res).abs() < 1e-6 || q.scale == 1.0);
        assert_eq!(Quality::fixed(Level::Low).res_scale(), 0.6);
    }
}
