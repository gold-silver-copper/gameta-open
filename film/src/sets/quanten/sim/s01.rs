//! Scene 01 (doppelspalt): the double slit. A plane wave (wavelength 1)
//! meets a wall with two slits (8 apart, 1.5 wide); behind it the field is
//! the Huygens sum of 2 x 12 point sources on the slits, exp(ikr)/sqrt(r)
//! (the 2D Green's function far from each), computed once. The screen 40
//! away gets |psi|^2 from the same sum. Then single particles arrive, each
//! at a position drawn from |psi|^2 on the screen (Born's rule, inverse
//! CDF), slowly at first, faster and faster: the fringes build dot by dot.
//!
//! data: psi re 96 (z) x 48 (x) at 0, im at 4608, normalised; the screen's
//! |psi|^2 256 bins (x -16..16) at 9216 (peak 1); hits per cell 128 (x) x
//! 32 (height) at 9472; the last hit (x -16..16, height 0..1) at 13600;
//! the histogram over 128 bins (peak 1) at 13700.
//! metrics: loss the L1 distance from the histogram to |psi|^2, accuracy
//! 1 - loss / 2, step the hits, event a pulse on a hit (on every 64th once
//! they are many); extra [hits / 1000, latest x, latest height, 0].

use super::s00::{at, bump, pulse, set, C};
use seed::Rng;

const GZ: usize = 96;
const GX: usize = 48;
const ZL: f32 = 40.0;
const XL: f32 = 16.0;
const SLIT: f32 = 4.0;
const WIDTH: f32 = 1.5;
const K: f32 = std::f32::consts::TAU;
const NS: usize = 256;

fn field(z: f32, x: f32) -> C {
    let mut s = C::default();
    for side in [-1.0f32, 1.0] {
        for j in 0..12 {
            let xs = side * SLIT + (j as f32 + 0.5) / 12.0 * WIDTH - WIDTH * 0.5;
            let r = (z * z + (x - xs) * (x - xs)).sqrt().max(0.4);
            s = s + C::expi(K * r).scale(1.0 / r.sqrt());
        }
    }
    s
}

/// Hits by film time t: one every second or so, then a flood.
fn count(t: f32) -> usize {
    (1.2 * t.max(0.0) + 25.0 * (t - 3.0).max(0.0).powf(1.7)) as usize
}

pub struct Spalt {
    psi: Vec<C>,
    screen: Vec<f32>,
    cdf: Vec<f32>,
    cells: Vec<f32>,
    hist: Vec<f32>,
    rng: Rng,
    hits: usize,
    last: (f32, f32),
    last_t: f32,
    t: f32,
}

impl Spalt {
    fn fresh() -> Spalt {
        let mut psi = vec![C::default(); GZ * GX];
        let mut peak = 1e-9f32;
        for ix in 0..GX {
            for iz in 0..GZ {
                let z = (iz as f32 + 0.5) / GZ as f32 * ZL;
                let x = ((ix as f32 + 0.5) / GX as f32 * 2.0 - 1.0) * XL;
                let f = field(z, x);
                if z > 6.0 {
                    peak = peak.max(f.norm2().sqrt());
                }
                set(&mut psi, ix * GZ + iz, f);
            }
        }
        for c in psi.iter_mut() {
            *c = c.scale(1.0 / peak);
        }
        let screen: Vec<f32> = (0..NS).map(|i| field(ZL, ((i as f32 + 0.5) / NS as f32 * 2.0 - 1.0) * XL).norm2()).collect();
        let total: f32 = screen.iter().sum();
        let mut acc = 0.0;
        let cdf = screen
            .iter()
            .map(|v| {
                acc += v / total;
                acc
            })
            .collect();
        let peak = screen.iter().fold(1e-9f32, |m, v| m.max(*v));
        let screen = screen.iter().map(|v| v / peak).collect();
        Spalt { psi, screen, cdf, cells: vec![0.0; 128 * 32], hist: vec![0.0; 128], rng: Rng::new(0x5350_4c54), hits: 0, last: (0.0, 0.0), last_t: -1.0, t: -1.0 }
    }

    fn hit(&mut self) {
        let u = self.rng.unit();
        let i = self.cdf.partition_point(|c| *c < u).min(NS - 1);
        let x = ((i as f32 + self.rng.unit()) / NS as f32 * 2.0 - 1.0) * XL;
        // the height on the screen: the slits' own spread, a soft band
        let h = (0.5 + 0.17 * (self.rng.bipolar() + self.rng.bipolar() + self.rng.bipolar())).clamp(0.02, 0.98);
        let cx = (((x / XL) * 0.5 + 0.5) * 128.0) as usize;
        let cy = (h * 32.0) as usize;
        let k = cy.min(31) * 128 + cx.min(127);
        bump(&mut self.cells, k, 1.0);
        bump(&mut self.hist, cx.min(127), 1.0);
        self.hits += 1;
        self.last = (x, h);
    }

    fn loss(&self) -> f32 {
        if self.hits == 0 {
            return 2.0;
        }
        let total: f32 = self.screen.iter().sum();
        let mut l = 0.0;
        for b in 0..128 {
            let p = (at(&self.screen, 2 * b) + at(&self.screen, 2 * b + 1)) / total;
            l += (at(&self.hist, b) / self.hits as f32 - p).abs();
        }
        l
    }
}

impl super::Sim for Spalt {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Spalt::fresh();
        }
        self.t = t;
        let want = count(t - 0.8);
        while self.hits < want {
            self.hit();
            if self.hits < 40 || self.hits.is_multiple_of(64) {
                self.last_t = t;
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        for (i, c) in self.psi.iter().enumerate() {
            set(out, i, c.re);
            set(out, GZ * GX + i, c.im);
        }
        super::s00::put(out, 9216, &self.screen);
        let cmax = 1.0f32;
        for (i, c) in self.cells.iter().enumerate() {
            set(out, 9472 + i, c / cmax);
        }
        set(out, 13600, self.last.0);
        set(out, 13601, self.last.1);
        let hmax = self.hist.iter().fold(1.0f32, |m, v| m.max(*v));
        for (i, h) in self.hist.iter().enumerate() {
            set(out, 13700 + i, h / hmax);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let l = self.loss();
        super::Metrics {
            loss: l,
            accuracy: (1.0 - l / 2.0).clamp(0.0, 1.0),
            step: self.hits as f32,
            event: pulse(self.t, self.last_t),
            extra: [self.hits as f32 / 1000.0, self.last.0, self.last.1, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Spalt::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_fringes_build_from_single_hits() {
        let mut a = super::Spalt::fresh();
        a.step_to(3.0, 20.0);
        let early = a.metrics();
        a.step_to(20.0, 20.0);
        let late = a.metrics();
        assert!(late.loss.is_finite() && late.step > 2000.0);
        assert!(late.loss < early.loss * 0.4, "{early:?} {late:?}");
        // the centre is bright, the first dark fringe (x = 2.5 at 40 away) dark
        let c = super::at(&a.screen, 128);
        let dark = super::at(&a.screen, 128 + 20);
        assert!(c > 0.8 && dark < 0.15, "{c} {dark}");
        let mut b = super::Spalt::fresh();
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), late);
    }
}

// ---------- the GPU: the full 2D wave through the slits ----------
//
// psi on 512 x 512 cells by split-step Fourier (s00's engine, s01_slit.wgsl):
// a steady beam (a monochromatic line source) of wavelength 8 cells meets a wall with two slits 52 cells
// apart, 10 wide, and runs on 250 cells to an absorbing screen; single
// detections are drawn from what the screen absorbed (Born's rule). The
// CPU Spalt above is the score's stand-in.
// metrics: loss the probability still in flight, accuracy what the screen
// absorbed, step the detections, event a pulse on a detection, extra
// [detections / 1000, latest x, latest height, absorbed].

/// The sim time the wave runs to by film time t, and the step.
const DT: f32 = 0.6;
const TAU_END: f32 = 1500.0;
/// When the first detection can come (the beam's front is at the screen).
const TAU_HIT: f32 = 560.0;

fn tau(t: f32, len: f32) -> f32 {
    TAU_END * ((t - 0.4) / (0.9 * len.max(4.0))).clamp(0.0, 1.0)
}

/// Detections by film time t: a few, one at a time, then a flood.
pub fn detections(t: f32, len: f32) -> (f32, f32) {
    let th = 0.4 + 0.9 * len.max(4.0) * TAU_HIT / TAU_END;
    let s = (t - th).max(0.0);
    let n = 1.4 * s + 420.0 * (s - 2.2).max(0.0).powi(2);
    // a pulse on each of the first ones, then a steady rain
    let ev = if n < 1.0 {
        0.0
    } else if n < 12.0 {
        (-(s - n.floor() / 1.4) * 5.0).exp()
    } else {
        0.35
    };
    (n.min(90000.0), ev)
}

fn plan(t: f32, len: f32) -> super::s00::Plan {
    let (n, ev) = detections(t, len);
    let tau = tau(t, len);
    // the picture's gain: the slits pass a fraction, the fan thins out
    let gain = 80.0 + 0.0 * ramp(tau, 0.0, 1.0);
    super::s00::Plan { steps: (tau / DT) as u32, h: DT, p: [n, gain, ev, tau, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }
}

fn ramp(x: f32, a: f32, b: f32) -> f32 {
    super::s00::smooth(x, a, b)
}

pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    super::s00::Wave::boxed(super::s00::WaveCfg {
        label: "quanten doppelspalt",
        lx: 9,
        ly: 9,
        wgsl: include_str!("s01_slit.wgsl"),
        extra: 66048 + 64,
        aux: 1024 + 65536,
        title: false,
        plan,
        per_step: &[("tick", 1)],
        post: &[("hits", 1), ("cells", 256)],
        budget: 24,
    })
}

#[cfg(test)]
mod gpu_tests {
    #[test]
    fn the_plan_runs_forward_and_detections_grow() {
        let a = super::plan(2.0, 20.0);
        let b = super::plan(19.0, 20.0);
        assert!(b.steps > a.steps && b.p[0] > 10000.0 && a.p[0] == 0.0, "{} {}", a.steps, b.p[0]);
        assert!(b.p.iter().all(|v| v.is_finite()));
    }
}
