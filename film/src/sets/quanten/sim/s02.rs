//! Scene 02 (wellenpaket): a free Gaussian wave packet (hbar = m = 1,
//! sigma0 2.5, k0 1.2) by the exact solution of the free Schrodinger
//! equation:
//! psi = (2 pi s0^2)^-1/4 (1 + i tau/2s0^2)^-1/2
//!       exp(-(x - x0 - k0 tau)^2 / (4 s0^2 (1 + i tau/2s0^2)) + i k0 (x - x0 - k0 tau/2)).
//! The envelope moves at the group velocity k0, the crests at the phase
//! velocity k0/2, so crests slip back through the packet; it spreads as
//! sigma = s0 sqrt(1 + (tau/2s0^2)^2).
//!
//! data: re 512 samples (x -15..65) at 0, im at 512 (both over the first
//! peak |psi|), |psi|^2 at 1024 (over its first peak).
//! metrics: loss the peak density now over the first, accuracy tau over
//! its end, step the crests the centre has overtaken, event a pulse on
//! each; extra [group x, crest x (both in x units), sigma, tau].

use super::s00::{pulse, set, C};
use std::f32::consts::{PI, TAU};

pub const N: usize = 512;
pub const X0: f32 = -15.0;
pub const X1: f32 = 65.0;
const S0: f32 = 2.5;
const K0: f32 = 1.2;
const XC: f32 = 0.0;
const TAU_END: f32 = 42.0;

fn tau_at(t: f32) -> f32 {
    (t - 1.0).max(0.0) * 2.1
}

pub fn psi(x: f32, tau: f32) -> C {
    let a = C::new(1.0, tau / (2.0 * S0 * S0));
    let norm = (TAU * S0 * S0).powf(-0.25);
    // 1/sqrt(a): the principal root
    let r = a.norm2().sqrt().sqrt();
    let th = a.arg() * 0.5;
    let inv_sqrt = C::new(th.cos(), -th.sin()).scale(1.0 / r);
    let u = x - XC - K0 * tau;
    let e = C::new(-u * u / (4.0 * S0 * S0), 0.0) / a + C::new(0.0, K0 * (x - XC - K0 * tau * 0.5));
    let mag = e.re.exp();
    inv_sqrt * C::expi(e.im).scale(mag * norm)
}

pub struct Paket {
    t: f32,
    tau: f32,
    crossed: f32,
    last: f32,
}

impl Paket {
    fn fresh() -> Paket {
        Paket { t: -1.0, tau: 0.0, crossed: 0.0, last: -1.0 }
    }
    fn centre_phase(&self) -> f32 {
        // arg psi at the group centre: k0^2 tau / 2 - atan(tau / 2 s0^2) / 2
        K0 * K0 * self.tau * 0.5 - 0.5 * (self.tau / (2.0 * S0 * S0)).atan()
    }
    fn sigma(&self) -> f32 {
        S0 * (1.0 + (self.tau / (2.0 * S0 * S0)).powi(2)).sqrt()
    }
}

impl super::Sim for Paket {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Paket::fresh();
        }
        self.t = t;
        self.tau = tau_at(t);
        let c = (self.centre_phase() / TAU).floor();
        if c > self.crossed {
            self.crossed = c;
            self.last = t;
        }
    }
    fn data(&self, out: &mut [f32]) {
        let peak = (TAU * S0 * S0).powf(-0.25);
        for i in 0..N {
            let x = X0 + (X1 - X0) * i as f32 / (N - 1) as f32;
            let p = psi(x, self.tau).scale(1.0 / peak);
            set(out, i, p.re);
            set(out, N + i, p.im);
            set(out, 2 * N + i, p.norm2());
        }
    }
    fn metrics(&self) -> super::Metrics {
        let g = XC + K0 * self.tau;
        let th = self.centre_phase();
        let wrapped = th - TAU * (th / TAU).round();
        let crest = g - wrapped / K0;
        let _ = PI;
        super::Metrics {
            loss: S0 / self.sigma(),
            accuracy: (self.tau / TAU_END).clamp(0.0, 1.0),
            step: self.crossed,
            event: pulse(self.t, self.last),
            extra: [g, crest, self.sigma(), self.tau],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Paket::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_packet_moves_spreads_and_stays_normalised() {
        let mut a = super::Paket::fresh();
        a.step_to(1.0, 20.0);
        let s = a.metrics();
        a.step_to(20.0, 20.0);
        let e = a.metrics();
        assert!(e.loss < s.loss * 0.5 && e.extra[0] > 20.0, "{s:?} {e:?}");
        // the norm stays 1 and the centre is the group's
        let dx = 0.05;
        let (mut n, mut m) = (0.0, 0.0);
        for i in 0..4000 {
            let x = -60.0 + i as f32 * dx;
            let p = super::psi(x, 20.0).norm2();
            n += p * dx;
            m += p * x * dx;
        }
        assert!((n - 1.0).abs() < 1e-3, "{n}");
        assert!((m / n - 24.0).abs() < 1e-2, "{m}");
        let mut b = super::Paket::fresh();
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), e);
    }
}

// ---------- the GPU: a packet spreading, then branching ----------
//
// psi on 512 x 512 cells by split-step Fourier (s00's engine,
// s02_flow.wgsl): a narrow packet fans out by its own momentum spread and
// then runs into a weak random landscape, where it breaks into branches;
// the time integral of |psi|^2 keeps the branches. The CPU Paket above (the
// exact free packet) is the score's stand-in.
// metrics: loss the start width over the width now, accuracy the way run,
// step the steps, event a pulse as it enters the landscape, extra [<y>,
// width, norm, sim time].

const DT: f32 = 0.5;
const GPU_TAU_END: f32 = 470.0;

fn tau(t: f32, len: f32) -> f32 {
    GPU_TAU_END * ((t - 0.5) / (0.86 * len.max(4.0))).clamp(0.0, 1.0)
}

fn plan(t: f32, len: f32) -> super::s00::Plan {
    let tau = tau(t, len);
    // the picture's gain rises as the packet thins out (it spreads 20-fold)
    let gain = 45.0 * (1.0 + 7.0 * super::s00::smooth(tau, 20.0, 260.0));
    let ev = super::s00::pulse(tau / 40.0, 100.0 / 40.0);
    super::s00::Plan { steps: (tau / DT) as u32, h: DT, p: [0.0, gain, ev, tau, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }
}

pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    super::s00::Wave::boxed(super::s00::WaveCfg {
        label: "quanten wellenpaket",
        lx: 9,
        ly: 9,
        wgsl: include_str!("s02_flow.wgsl"),
        extra: 2 * 512 * 512,
        aux: 4,
        title: false,
        plan,
        per_step: &[],
        post: &[],
        budget: 24,
    })
}

#[cfg(test)]
mod gpu_tests {
    #[test]
    fn the_plan_runs_forward() {
        let a = super::plan(1.0, 20.0);
        let b = super::plan(18.0, 20.0);
        assert!(b.steps > a.steps && b.p[1] > a.p[1] && b.p.iter().all(|v| v.is_finite()));
    }
}
