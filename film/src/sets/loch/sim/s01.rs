//! Scene 01 (linse): a galaxy 300 M behind the hole (the eye 40 M in front)
//! drifts across the line of sight, as the shader moves it. This Sim
//! measures the lens: the Einstein radius theta_E = sqrt(4 M D_ls / (D_l
//! D_s)), the source's offset u = beta / theta_E, the two point-lens images
//! at theta = (u +- sqrt(u^2 + 4)) / 2 theta_E and the total magnification
//! mu = (u^2 + 2) / (u sqrt(u^2 + 4)), which runs away as the ring forms.
//!
//! metrics: loss u, accuracy 1 / (1 + u) (how ring-like), step the beat,
//! event a pulse on it, extra [mu, theta_E in degrees, outer image,
//! inner image (in theta_E)].

const D_L: f32 = 40.0;
const D_LS: f32 = 300.0;

pub struct Lens {
    t: f32,
    u: f32,
}

/// The galaxy's offset in its plane from the line through the hole.
pub fn sweep(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let x = s - 0.5;
    x * (0.55 + 4.0 * x * x) * 520.0 * (1.0f32 + 0.18 * 0.18).sqrt()
}

pub fn theta_e() -> f32 {
    (4.0 * D_LS / (D_L * (D_L + D_LS))).sqrt()
}

impl super::Sim for Lens {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        let beta = (sweep(t, len).abs() / (D_L + D_LS)).atan();
        self.u = (beta / theta_e()).max(1e-4);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let u = self.u;
        let q = (u * u + 4.0).sqrt();
        let mu = ((u * u + 2.0) / (u * q)).min(1e4);
        let beat = self.t * 2.0;
        super::Metrics {
            loss: u,
            accuracy: 1.0 / (1.0 + u),
            step: beat.floor(),
            event: 1.0 - beat.fract(),
            extra: [mu, theta_e().to_degrees(), (u + q) * 0.5, (q - u) * 0.5],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Lens { t: 0.0, u: 10.0 })
}

/// The shader traces every pixel itself; no Compute.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_ring_forms_when_the_galaxy_lines_up() {
        let mut a = super::new();
        a.step_to(1.0, 20.0);
        let early = a.metrics();
        a.step_to(10.0, 20.0);
        let mid = a.metrics();
        assert!(mid.extra[0] > early.extra[0] * 10.0, "{early:?} {mid:?}");
        assert!(mid.loss < 0.01 && early.loss > 1.0);
        assert!(mid.extra.iter().chain(early.extra.iter()).all(|v| v.is_finite()));
        let mut b = super::new();
        b.step_to(10.0, 20.0);
        assert_eq!(b.metrics(), mid);
    }
}
