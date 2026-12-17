//! Scene 08 (jets): a spinning hole (a = 0.9) with a magnetised disc
//! launches two jets along its axis at 0.99 c (Lorentz factor 7.1). Plasma
//! knots leave every beat, each with its own strength; the renderer places
//! each at its retarded position (where it was when the light now reaching
//! the camera left it), which is what makes a knot coming at us appear to
//! move faster than light, and beams every bit of jet by its Doppler factor
//! delta = 1 / (Gamma (1 - beta cos theta)) to the power 2 + alpha
//! (synchrotron, alpha = 0.7). The camera swings toward the axis: the jet
//! becomes a blazar.
//!
//! data: [t_eject, strength, twist phase, 0] x KNOTS from 0 (t in M).
//! metrics: loss the camera's angle to the jet (rad), accuracy the
//! approaching jet's Doppler boost relative to its peak, step knots
//! launched, event a pulse at each launch, extra [delta, apparent speed of
//! a knot in c, counter-jet delta, Lorentz factor].

use seed::Rng;

pub const KNOTS: usize = 48;
/// Time in M a second of film.
pub const RATE: f32 = 9.0;
const BETA: f32 = 0.99;

/// The camera's angle to the jet's axis at `t` of a shot `len` long (the
/// shader's look_08 follows the same curve).
pub fn incl(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let k = s * s * (3.0 - 2.0 * s);
    1.25 - 1.03 * k
}

pub struct Jets {
    knots: Vec<[f32; 3]>,
    t: f32,
    len: f32,
}

impl Jets {
    fn fresh() -> Jets {
        let mut r = Rng::new(0x4a45_5453);
        let knots = (0..KNOTS).map(|i| [i as f32 * 0.5 * RATE - 40.0, 0.4 + 1.2 * r.unit().powi(2), r.range(0.0, std::f32::consts::TAU)]).collect();
        Jets { knots, t: 0.0, len: 20.0 }
    }
}

impl super::Sim for Jets {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Jets::fresh();
        }
        self.t = t;
        self.len = len.max(1.0);
    }
    fn data(&self, out: &mut [f32]) {
        for (k, o) in self.knots.iter().zip(out.chunks_exact_mut(4)) {
            o.copy_from_slice(&[k[0], k[1], k[2], 0.0]);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let th = incl(self.t, self.len);
        let gamma = 1.0 / (1.0 - BETA * BETA).sqrt();
        let delta = 1.0 / (gamma * (1.0 - BETA * th.cos()));
        let counter = 1.0 / (gamma * (1.0 + BETA * th.cos()));
        let peak = 1.0 / (gamma * (1.0 - BETA * incl(self.len, self.len).cos()));
        let app = BETA * th.sin() / (1.0 - BETA * th.cos());
        let tm = self.t * RATE;
        let launched = self.knots.iter().filter(|k| k[0] <= tm).count() as f32;
        let since = self.knots.iter().filter(|k| k[0] <= tm).map(|k| tm - k[0]).fold(f32::MAX, f32::min);
        super::Metrics {
            loss: th,
            accuracy: (delta / peak).clamp(0.0, 1.0),
            step: launched,
            event: (1.0 - since / (0.5 * RATE)).clamp(0.0, 1.0),
            extra: [delta, app, counter, gamma],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Jets::fresh())
}

/// The jets are drawn from the knots the CPU launches.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_jet_swings_into_line_and_is_beamed() {
        let mut a = super::new();
        let mut b = super::new();
        a.step_to(1.0, 20.0);
        let early = a.metrics();
        a.step_to(19.0, 20.0);
        b.step_to(19.0, 20.0);
        let late = a.metrics();
        assert_eq!(late, b.metrics());
        assert!(late.step > early.step, "knots launched");
        assert!(late.extra[0] > 3.0 * early.extra[0], "beamed: {} -> {}", early.extra[0], late.extra[0]);
        assert!(late.extra[1] > 1.0, "superluminal: {}", late.extra[1]);
        let mut d = vec![0.0; 256];
        a.data(&mut d);
        assert!(d.iter().all(|v| v.is_finite()));
    }
}
