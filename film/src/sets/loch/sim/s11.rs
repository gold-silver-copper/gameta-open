//! Scene 11 (finale): the merged hole (0.952 M, spin 0.686) at rest with its
//! disc while the camera pulls back from 22 M to 200 000 M, settling on the
//! last downbeat. The CPU keeps the clock and the numbers the score hears:
//! the distance, the disc's flux falling as 1/d^2 and the hole's angular
//! size.
//!
//! metrics: loss the hole's apparent size (shadow diameter / distance, rad),
//! accuracy how far out (0..1 in log distance), step bars, event a pulse each
//! bar, extra [distance in M, relative flux 1/d^2, spin, mass].

const D0: f32 = 22.0;
const D1: f32 = 200_000.0;

/// The camera's distance at `t` of a shot `len` long (look_11 follows it).
pub fn distance(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let k = ((s - 0.08) / 0.92).clamp(0.0, 1.0);
    let e = k * k * (3.0 - 2.0 * k);
    D0 * ((D1 / D0).ln() * e).exp()
}

pub struct Finale {
    t: f32,
    len: f32,
}

impl super::Sim for Finale {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len.max(1.0);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let d = distance(self.t, self.len);
        let bars = self.t / 2.0;
        super::Metrics {
            loss: 2.0 * 5.0 * 0.952 / d,
            accuracy: (d / D0).ln() / (D1 / D0).ln(),
            step: bars.floor(),
            event: 1.0 - bars.fract(),
            extra: [d, (D0 / d).powi(2), 0.686, 0.952],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Finale { t: 0.0, len: 28.0 })
}

/// One ray tracer in the shader; the CPU keeps the clock.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_camera_pulls_back_and_settles() {
        let mut a = super::new();
        a.step_to(1.0, 28.0);
        let early = a.metrics();
        a.step_to(27.9, 28.0);
        let late = a.metrics();
        let mut b = super::new();
        b.step_to(27.9, 28.0);
        assert_eq!(late, b.metrics());
        assert!(late.extra[0] > 1000.0 * early.extra[0]);
        assert!(late.loss.is_finite() && late.loss < early.loss);
        assert!((super::distance(28.0, 28.0) - super::distance(27.8, 28.0)).abs() / super::distance(28.0, 28.0) < 0.01, "settled");
    }
}
