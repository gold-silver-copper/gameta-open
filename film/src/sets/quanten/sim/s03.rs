//! Scene 03 (kasten): a particle in a box of width 1 (hbar = m = 1 scaled so
//! E1 = pi/3 per second): psi_n = sqrt2 sin(n pi x), E_n = n^2 E1. First the
//! eigenstates n = 1..5 light up one by one on their levels, each turning
//! at its own e^{-i E_n t}. At 6 s the state is prepared in (psi_1 + psi_2)
//! / sqrt2: |psi|^2 sloshes at the beat E2 - E1 (a 2 s period). At 12 s a
//! narrow packet, expanded in 32 eigenstates, runs and smears out, and
//! revives whole at t = 2 pi / E1 = 6 s later (all n^2 phases whole turns).
//!
//! data: Re psi_n e^{-iE_n t} for n = 1..5, 128 samples each at 0 (n - 1
//! times 128); their visibility 0..1 at 640; |Psi|^2 / 8 256 samples at
//! 1000, Re Psi / sqrt8 at 1256, Im at 1512.
//! metrics: loss |<x> - 1/2| * 2, accuracy the shot's progress, step the
//! turning points, event a pulse on each (and on each preparation);
//! extra [stage 0..2, <x>, seconds since preparation, overlap with the
//! first packet (the revival)].

use super::s00::{pulse, set, C};
use std::f32::consts::{PI, SQRT_2};

const E1: f32 = PI / 3.0;
const NP: usize = 32;
const NG: usize = 256;

fn eig(n: usize, x: f32) -> f32 {
    SQRT_2 * (n as f32 * PI * x).sin()
}

pub struct Kasten {
    t: f32,
    stage: usize,
    packet: Vec<C>,
    coef: Vec<C>,
    psi: Vec<C>,
    mean: f32,
    dir: f32,
    turns: f32,
    last: f32,
    overlap: f32,
}

fn stage_of(t: f32) -> usize {
    if t < 6.0 {
        0
    } else if t < 12.0 {
        1
    } else {
        2
    }
}

impl Kasten {
    fn fresh() -> Kasten {
        // the packet: centre 0.3, width 0.05, momentum 40
        let g: Vec<C> = (0..NG)
            .map(|i| {
                let x = (i as f32 + 0.5) / NG as f32;
                C::expi(40.0 * x).scale((-(x - 0.3).powi(2) / (4.0 * 0.05 * 0.05)).exp())
            })
            .collect();
        let mut packet: Vec<C> = (1..=NP).map(|n| g.iter().enumerate().fold(C::default(), |a, (i, v)| a + v.scale(eig(n, (i as f32 + 0.5) / NG as f32) / NG as f32))).collect();
        let norm = packet.iter().map(|c| c.norm2()).sum::<f32>().sqrt().max(1e-9);
        for c in packet.iter_mut() {
            *c = c.scale(1.0 / norm);
        }
        let mut me = Kasten { t: -1.0, stage: 0, packet, coef: vec![], psi: vec![C::default(); NG], mean: 0.5, dir: 0.0, turns: 0.0, last: -1.0, overlap: 0.0 };
        me.evolve(0.0);
        me
    }

    fn evolve(&mut self, t: f32) {
        let stage = stage_of(t);
        let t0 = [0.0, 6.0, 12.0].get(stage).copied().unwrap_or(0.0);
        let s = t - t0;
        self.coef = match stage {
            0 => vec![C::default(); NP],
            1 => (1..=NP).map(|n| if n <= 2 { C::new(1.0 / SQRT_2, 0.0) } else { C::default() }).collect(),
            _ => self.packet.clone(),
        };
        for (i, c) in self.coef.iter_mut().enumerate() {
            let n = (i + 1) as f32;
            *c = *c * C::expi(-n * n * E1 * s);
        }
        let mut mean = 0.0;
        let mut tot = 0.0;
        for (i, p) in self.psi.iter_mut().enumerate() {
            let x = (i as f32 + 0.5) / NG as f32;
            *p = self.coef.iter().enumerate().fold(C::default(), |a, (n, c)| a + c.scale(eig(n + 1, x)));
            mean += p.norm2() * x;
            tot += p.norm2();
        }
        let mean = if tot > 0.0 { mean / tot } else { 0.5 };
        self.overlap = if stage == 2 { self.packet.iter().zip(&self.coef).fold(C::default(), |a, (p, c)| a + p.conj() * *c).norm2() } else { 0.0 };
        if stage != self.stage {
            self.stage = stage;
            self.last = t;
            self.dir = 0.0;
        } else {
            let d = (mean - self.mean).signum();
            if self.dir != 0.0 && d != self.dir && stage > 0 {
                self.turns += 1.0;
                self.last = t;
            }
            self.dir = d;
        }
        self.mean = mean;
    }
}

impl super::Sim for Kasten {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Kasten::fresh();
        }
        self.t = t;
        self.evolve(t);
    }
    fn data(&self, out: &mut [f32]) {
        for n in 1..=5usize {
            let e = n as f32 * n as f32 * E1 * self.t;
            for i in 0..128 {
                let x = i as f32 / 127.0;
                set(out, (n - 1) * 128 + i, eig(n, x) * e.cos());
            }
            let on = 0.4 + n as f32 * 0.9;
            let vis = super::s00::smooth(self.t, on, on + 0.6) * (1.0 - 0.85 * super::s00::smooth(self.t, 5.6, 6.4));
            set(out, 640 + n - 1, vis);
        }
        let s8 = 8.0f32.sqrt();
        for (i, p) in self.psi.iter().enumerate() {
            set(out, 1000 + i, p.norm2() / 8.0);
            set(out, 1256 + i, p.re / s8);
            set(out, 1512 + i, p.im / s8);
        }
    }
    fn metrics(&self) -> super::Metrics {
        super::Metrics {
            loss: if self.stage == 0 { 0.0 } else { (self.mean - 0.5).abs() * 2.0 },
            accuracy: (self.t / 20.0).clamp(0.0, 1.0),
            step: self.turns,
            event: pulse(self.t, self.last),
            extra: [self.stage as f32, self.mean, self.t - [0.0, 6.0, 12.0].get(self.stage).copied().unwrap_or(0.0), self.overlap],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Kasten::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_box_sloshes_and_revives() {
        let mut a = super::Kasten::fresh();
        let mut t = 0.0;
        while t < 20.0 {
            a.step_to(t, 20.0);
            t += 1.0 / 30.0;
        }
        let m = a.metrics();
        assert!(m.loss.is_finite() && m.step >= 5.0, "{m:?}");
        // the revival: 6 s after the packet, it is itself again
        a.step_to(18.0, 20.0);
        assert!(a.metrics().extra[3] > 0.999, "{:?}", a.metrics());
        a.step_to(15.0, 20.0);
        assert!(a.metrics().extra[3] < 0.5);
        let mut b = super::Kasten::fresh();
        b.step_to(15.0, 20.0);
        assert_eq!(b.metrics().loss, a.metrics().loss);
    }
}

// ---------- the GPU: a quantum stadium ----------
//
// psi in Bunimovich's stadium on 512 x 256 cells by split-step Fourier
// (s00's engine, s03_stadium.wgsl): a packet bounces chaotically; the
// autocorrelation's running Fourier transform shows the allowed energies
// as lines sharpening with time; at 45 % of the shot the strongest line is
// picked and the motion filtered at its energy shows that stationary
// state. The CPU Kasten above (the 1D box, exact) is the score's stand-in.
// metrics: loss 1 - |C|^2, accuracy how sharp the spectrum is, step the
// steps, event a pulse at the pick, extra [picked, E*, norm, |C|^2].

const DT: f32 = 4.0;

fn plan(t: f32, len: f32) -> super::s00::Plan {
    let len = len.max(4.0);
    let steps = (t.max(0.0) * 60.0 * 14.0) as u32;
    let pick = if t > 0.45 * len { 1.0 } else { 0.0 };
    let ev = super::s00::pulse(t, 0.45 * len);
    let show = super::s00::smooth(t, 0.55 * len, 0.7 * len);
    super::s00::Plan { steps, h: DT, p: [0.0, 0.4, pick, show, 100.0, ev, 0.0, 0.0, 0.0, 0.0] }
}

pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    super::s00::Wave::boxed(super::s00::WaveCfg {
        label: "quanten kasten",
        lx: 9,
        ly: 8,
        wgsl: include_str!("s03_stadium.wgsl"),
        extra: 1536,
        aux: 1024,
        title: false,
        plan,
        per_step: &[("corr", 1)],
        post: &[("spec", 1)],
        budget: 16,
    })
}

#[cfg(test)]
mod gpu_tests {
    #[test]
    fn the_plan_picks_once_and_runs_forward() {
        let a = super::plan(2.0, 20.0);
        let b = super::plan(15.0, 20.0);
        assert!(a.p[2] == 0.0 && b.p[2] == 1.0 && b.steps > a.steps && b.p.iter().all(|v| v.is_finite()));
    }
}
