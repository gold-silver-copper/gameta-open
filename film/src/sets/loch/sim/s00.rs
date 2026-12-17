//! Scene 00 (titel): the fall towards the hole from 2000 M to 14 M. The
//! shader traces every pixel's photon; this Sim follows the same fall and
//! measures what the shader shows: the shadow's angular radius seen by a
//! static observer at r (sin a = 3 sqrt(3) M / r * sqrt(1 - 2M/r)) and the
//! bending of a reference ray grazing at three shadow radii, integrated
//! from the photon orbit equation u'' = -u + 3 M u^2.
//!
//! This file also holds SCHWARZES LOCH's shared photon-orbit integrator.
//!
//! metrics: loss r / 2000, accuracy how much of the view the shadow fills,
//! step the beat, event a pulse on it, extra [r in M, shadow radius in
//! degrees, deflection of the reference ray in degrees, 0].

/// The critical impact parameter of a Schwarzschild hole, 3 sqrt(3) M.
pub const B_CRIT: f64 = 5.196_152_422_706_632;

/// A photon of impact parameter `b` (M = 1) coming in from infinity:
/// Some(total deflection in radians) if it escapes, None if it falls in.
/// RK4 on u'' = -u + 3u^2 in phi, from u = 0, u' = 1/b.
pub fn deflection(b: f64) -> Option<f64> {
    let (esc, phi) = orbit(b, 1e-3, 200_000);
    esc.then_some(phi - std::f64::consts::PI)
}

/// Integrates the orbit of impact parameter `b` with step `h` in phi:
/// (escaped, total phi turned).
pub fn orbit(b: f64, h: f64, max: usize) -> (bool, f64) {
    let f = |u: f64, w: f64| (w, -u + 3.0 * u * u);
    let (mut u, mut w) = (0.0f64, 1.0 / b);
    let mut phi = 0.0;
    for _ in 0..max {
        let (a1, b1) = f(u, w);
        let (a2, b2) = f(u + 0.5 * h * a1, w + 0.5 * h * b1);
        let (a3, b3) = f(u + 0.5 * h * a2, w + 0.5 * h * b2);
        let (a4, b4) = f(u + h * a3, w + h * b3);
        let un = u + h / 6.0 * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
        let wn = w + h / 6.0 * (b1 + 2.0 * b2 + 2.0 * b3 + b4);
        if un <= 0.0 && phi > 0.0 {
            return (true, phi + h * u / (u - un));
        }
        if un >= 0.5 {
            return (false, phi);
        }
        u = un;
        w = wn;
        phi += h;
    }
    (false, phi)
}

/// The camera's distance, as the shader flies it.
pub fn dist(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let k = 1.0 - (1.0 - s).powf(1.6);
    2000.0 * (-k * (2000.0f32 / 14.0).ln()).exp()
}

pub struct Fall {
    t: f32,
    r: f32,
    shadow: f32,
    bend: f32,
}

impl Fall {
    fn fresh() -> Fall {
        Fall { t: 0.0, r: 2000.0, shadow: 0.0, bend: 0.0 }
    }
}

impl super::Sim for Fall {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Fall::fresh();
        }
        self.t = t;
        self.r = dist(t, len);
        let r = self.r as f64;
        self.shadow = (B_CRIT / r * (1.0 - 2.0 / r).sqrt()).clamp(-1.0, 1.0).asin().to_degrees() as f32;
        if self.bend == 0.0 {
            self.bend = deflection(3.0 * B_CRIT).map_or(0.0, |d| d.to_degrees() as f32);
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let beat = self.t * 2.0;
        super::Metrics {
            loss: self.r / 2000.0,
            accuracy: (self.shadow / 30.0).clamp(0.0, 1.0),
            step: beat.floor(),
            event: 1.0 - beat.fract(),
            extra: [self.r, self.shadow, self.bend, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Fall::fresh())
}

/// The shader traces every pixel itself; no Compute.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn light_bends_as_einstein_said_and_the_fall_is_deterministic() {
        // weak field: 4M/b
        let d = super::deflection(400.0).unwrap_or(0.0);
        assert!((d - 0.01).abs() < 2e-4, "{d}");
        // inside the critical impact parameter light falls in
        assert!(super::deflection(super::B_CRIT * 0.999).is_none());
        assert!(super::deflection(super::B_CRIT * 1.001).is_some());
        let mut a = super::new();
        a.step_to(3.0, 16.0);
        a.step_to(12.0, 16.0);
        let m = a.metrics();
        assert!(m.extra.iter().all(|v| v.is_finite()));
        assert!(m.extra[0] < 100.0 && m.extra[1] > 1.0, "{m:?}");
        let mut b = super::new();
        b.step_to(12.0, 16.0);
        assert_eq!(b.metrics(), m);
        b.step_to(1.0, 16.0);
        assert!(b.metrics().extra[0] > m.extra[0]);
    }
}
