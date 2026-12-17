//! Scene 10 (verschmelzung): two equal black holes (0.5 M each) spiralling
//! together by gravitational radiation. The separation follows Peters'
//! quadrupole law, da/dt = -(64/5) mu M^2 / a^3 (a^4 = a0^4 - 12.8 t), the
//! orbit turns at Kepler's rate sqrt(M / a^3), and when they touch (a = 2.2)
//! they merge into one hole of 0.952 M and spin 0.686 (the numerical
//! relativity result for this case) that rings down in its l = m = 2
//! quasinormal mode: M w = 0.529, quality factor 3.2 (damped in 11.6 M).
//! Film time runs a quarter as fast after the merger, to see the ringing.
//!
//! data: [x1, y1, z1, m1, x2, y2, z2, m2, ring amplitude, ring phase,
//! merged, remnant mass, remnant spin, time (M), orbital phase, 0].
//! metrics: loss the separation, accuracy 1 when merged, step orbits, event
//! a pulse each orbit (and the merger), extra [gravitational-wave frequency
//! (2 w, per M), strain amplitude (relative), orbital phase, ring amplitude].

const A0: f64 = 9.0;
const TOUCH: f64 = 2.2;
const MU: f64 = 0.25;
pub const MF: f32 = 0.952;
pub const AF: f32 = 0.686;
const QNM_W: f64 = 0.5294 / 0.952;
const QNM_TAU: f64 = 11.6;
/// The merger comes at this fraction of the shot.
const AT: f32 = 0.62;

/// The inspiral's length in M.
fn t_merge() -> f64 {
    (A0.powi(4) - TOUCH.powi(4)) / (256.0 / 5.0 * MU)
}

/// Shot time to M.
pub fn clock(t: f32, len: f32) -> f64 {
    let tm = f64::from(AT * len.max(1.0));
    let rate = t_merge() / tm;
    let t = f64::from(t);
    if t < tm { t * rate } else { t_merge() + (t - tm) * rate * 0.25 }
}

pub struct Merger {
    tm: f64,
    phase: f64,
    a: f64,
    t: f32,
}

impl Merger {
    fn fresh() -> Merger {
        Merger { tm: 0.0, phase: 0.0, a: A0, t: 0.0 }
    }
    fn merged(&self) -> bool {
        self.tm >= t_merge()
    }
    fn ring(&self) -> f64 {
        if !self.merged() {
            return 0.0;
        }
        let dt = self.tm - t_merge();
        0.35 * (-dt / QNM_TAU).exp() * (QNM_W * dt).cos()
    }
}

impl super::Sim for Merger {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Merger::fresh();
        }
        self.t = t;
        let target = clock(t, len);
        // closed form: a^4 = a0^4 - k t, phase = 8 / (5k) (a0^5/2 - a^5/2)
        let k = 256.0 / 5.0 * MU;
        self.tm = target;
        let ti = target.min(t_merge());
        self.a = (A0.powi(4) - k * ti).max(TOUCH.powi(4)).powf(0.25);
        self.phase = 8.0 / (5.0 * k) * (A0.powf(2.5) - self.a.powf(2.5));
        if self.merged() {
            // the remnant turns on at the ringdown's pattern speed
            self.phase += QNM_W * 0.5 * (target - t_merge());
        }
    }
    fn data(&self, out: &mut [f32]) {
        let (s, c) = self.phase.sin_cos();
        let h = if self.merged() { 0.0 } else { self.a * 0.5 };
        let v = [
            (h * c) as f32, 0.0, (-h * s) as f32, 0.5,
            (-h * c) as f32, 0.0, (h * s) as f32, 0.5,
            self.ring() as f32, self.phase as f32,
            if self.merged() { 1.0 } else { 0.0 }, MF, AF, self.tm as f32, self.phase as f32, 0.0,
        ];
        for (o, x) in out.iter_mut().zip(v) {
            *o = x;
        }
    }
    fn metrics(&self) -> super::Metrics {
        let w = if self.merged() { QNM_W * 0.5 } else { (1.0 / self.a.powi(3)).sqrt() };
        let orbits = self.phase / std::f64::consts::TAU;
        let pulse = 1.0 - orbits.fract();
        let strain = if self.merged() { self.ring().abs() } else { MU / self.a };
        super::Metrics {
            loss: if self.merged() { 0.0 } else { self.a as f32 },
            accuracy: if self.merged() { 1.0 } else { 0.0 },
            step: orbits.floor() as f32,
            event: (pulse.powi(3)) as f32,
            extra: [(2.0 * w) as f32, strain as f32, self.phase as f32, self.ring() as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Merger::fresh())
}

/// The orbit is a few numbers a frame; the shader traces the light.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn they_spiral_in_and_merge() {
        let mut a = super::new();
        a.step_to(2.0, 24.0);
        let early = a.metrics();
        a.step_to(12.0, 24.0);
        let mid = a.metrics();
        a.step_to(23.0, 24.0);
        let late = a.metrics();
        let mut b = super::new();
        b.step_to(23.0, 24.0);
        assert_eq!(late, b.metrics());
        assert!(mid.loss < early.loss, "closer");
        assert!(mid.extra[0] > early.extra[0], "chirp");
        assert_eq!(late.accuracy, 1.0, "merged");
        assert!(late.step > 4.0, "orbits {}", late.step);
        let mut d = vec![0.0; 32];
        a.data(&mut d);
        assert!(d.iter().all(|v| v.is_finite()));
    }
}
