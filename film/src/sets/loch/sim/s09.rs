//! Scene 09 (sturz): a raindrop's fall (from rest at infinity) into a
//! Schwarzschild hole, M = 1. In Painleve-Gullstrand coordinates its clock
//! is the coordinate time and it moves at dr/dtau = -sqrt(2/r), so
//! tau(r) = (r0^1.5 - r^1.5) / (1.5 sqrt 2); the shot walks r down a fixed
//! curve (the shader's h09_r) from 30 M through the horizon to 0.58 M.
//!
//! metrics: loss r, accuracy how far down (1 - r / 30), step the proper
//! time fallen (M), event a pulse at the horizon crossing, extra [local
//! infall speed in c relative to a static observer (1 at the horizon),
//! inside the horizon (0 or 1), proper time left to the singularity, the
//! blueshift of the sky straight ahead].

const R0: f32 = 30.0;

pub fn radius(s: f32) -> f32 {
    R0 * (-(15.0f32.ln()) * (s.clamp(0.0, 1.0) / 0.72).powf(1.15)).exp()
}

fn tau(r: f32) -> f32 {
    (R0.powf(1.5) - r.powf(1.5)) / (1.5 * 2.0f32.sqrt())
}

pub struct Fall {
    t: f32,
    len: f32,
}

impl super::Sim for Fall {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len.max(1.0);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let s = self.t / self.len;
        let r = radius(s);
        let v = (2.0 / r).sqrt();
        let cross = (s - 0.72).abs();
        // looking straight in: E = 1 - sqrt(2/r), the sky ahead shifted by 1/E
        let ahead = if v < 1.0 { 1.0 / (1.0 - v) } else { 0.0 };
        super::Metrics {
            loss: r,
            accuracy: 1.0 - r / R0,
            step: tau(r),
            event: (1.0 - cross * 20.0).max(0.0),
            extra: [v.min(1.0), if r < 2.0 { 1.0 } else { 0.0 }, tau(0.0) - tau(r), ahead],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Fall { t: 0.0, len: 24.0 })
}

/// The fall is one ray tracer in the shader; the CPU keeps the clock.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_fall_crosses_the_horizon() {
        let mut a = super::new();
        a.step_to(2.0, 24.0);
        let early = a.metrics();
        a.step_to(23.0, 24.0);
        let late = a.metrics();
        let mut b = super::new();
        b.step_to(23.0, 24.0);
        assert_eq!(late, b.metrics());
        assert!(early.loss > 2.0 && late.loss < 2.0, "{} -> {}", early.loss, late.loss);
        assert!(late.step > early.step && late.step.is_finite());
        assert_eq!(late.extra[1], 1.0);
    }
}
