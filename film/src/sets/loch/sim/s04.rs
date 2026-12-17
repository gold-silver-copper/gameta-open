//! Scene 04 (scheibe): the thin Novikov-Thorne disc (6 M to 24 M) seen from
//! the camera the shader flies. This Sim measures what the shader draws:
//! the disc's redshift g = sqrt(1 - 3/r) / (1 +- Omega r sin i) at its
//! inner edge on the approaching and the receding side (the Doppler
//! beaming, brightness g^4), the inclination, and how far the turbulence at
//! the ISCO has gone round (Keplerian, Omega = r^-1.5, 12 M a second).
//!
//! metrics: loss g on the receding side, accuracy g on the approaching
//! side, step the ISCO orbits done, event a pulse at each, extra
//! [inclination in degrees, beaming contrast g_a^4 / g_r^4, radiative
//! efficiency 1 - sqrt(8/9), Keplerian phase at the ISCO].

pub struct Disc {
    t: f32,
    el: f32,
}

/// The camera's elevation over the disc, degrees (as the shader flies it).
pub fn elevation(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let ss = |a: f32, b: f32, x: f32| {
        let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let a = 68.0 + (3.0 - 68.0) * ss(0.0, 0.32, s);
    let b = a + (-24.0 - a) * ss(0.55, 0.78, s);
    b + (9.0 - b) * ss(0.82, 1.0, s)
}

impl Disc {
    fn g(&self, side: f32) -> f32 {
        let r: f32 = 6.0;
        let om = r.powf(-1.5);
        let sin_i = self.el.to_radians().cos();
        // a photon leaving the edge tangentially towards a far eye: L_z = b sin i
        let b = r / (1.0 - 2.0 / r).sqrt();
        (1.0 - 3.0 / r).sqrt() / (1.0 - side * om * b * sin_i)
    }
}

impl super::Sim for Disc {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.el = elevation(t, len);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let phase = self.t * 12.0 * 6.0f32.powf(-1.5) / std::f32::consts::TAU;
        let (ga, gr) = (self.g(1.0), self.g(-1.0));
        super::Metrics {
            loss: gr,
            accuracy: ga,
            step: phase.floor(),
            event: 1.0 - phase.fract(),
            extra: [90.0 - self.el.abs(), (ga / gr).powi(4), 1.0 - (8.0f32 / 9.0).sqrt(), phase.fract()],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Disc { t: 0.0, el: 68.0 })
}

/// The shader traces every pixel itself; no Compute.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn edge_on_the_approaching_side_outshines_the_receding_one() {
        let mut a = super::new();
        a.step_to(0.0, 24.0);
        let face = a.metrics();
        a.step_to(10.0, 24.0);
        let edge = a.metrics();
        assert!(edge.extra[0] > 80.0 && face.extra[0] < 30.0, "{face:?} {edge:?}");
        assert!(edge.accuracy > 1.0 && edge.loss < 1.0 && edge.extra[1] > face.extra[1]);
        assert!(edge.extra.iter().all(|v| v.is_finite()));
        let mut b = super::new();
        b.step_to(10.0, 24.0);
        assert_eq!(b.metrics(), edge);
        assert!(edge.step >= 1.0);
    }
}
