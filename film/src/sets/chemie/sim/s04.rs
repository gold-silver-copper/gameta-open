//! Scene 04 (kristall): 400 Lennard-Jones atoms in 2D (reduced units,
//! cut at 2.5 sigma, periodic box at density 0.85), velocity Verlet with a
//! Berendsen thermostat that cools the melt from kT 1.4 to 0.3. A seed
//! crystal of 19 pinned atoms sits in the middle; the triangular lattice
//! grows from it. Each atom's order is the bond-orientational parameter
//! |psi6| over its neighbours (1 in a perfect triangular lattice).
//!
//! Data: grid at 0 (stride 3, kind 1 + 0.99 |psi6|, 3 for seed atoms);
//! 2400 kT; 2401 crystalline fraction.

use super::s00::{addf, bin, gauss, pairs, pulse, put};
use seed::Rng;

const N: usize = 400;
const RHO: f32 = 0.85;
const DT: f32 = 0.005;
const RATE: f32 = 0.9;
const RC: f32 = 2.5;

pub struct Melt {
    t: f32,
    n: u64,
    l: f32,
    pos: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    frc: Vec<[f32; 2]>,
    pinned: Vec<bool>,
    psi: Vec<f32>,
    epot: f32,
    kt: f32,
    cryst: f32,
    marks: f32,
    last: f32,
    pairs: Vec<(usize, usize, f32, f32)>,
}

impl Melt {
    fn fresh() -> Melt {
        let l = (N as f32 / RHO).sqrt();
        let mut rng = Rng::new(404);
        let mut pos: Vec<[f32; 2]> = Vec::with_capacity(N);
        let mut pinned = Vec::with_capacity(N);
        // the seed: a hexagon of 19 at the lattice spacing of the solid
        let a = 1.1f32;
        let c = l * 0.5;
        for q in -2i32..=2 {
            for r in -2i32..=2 {
                if (q + r).abs() > 2 {
                    continue;
                }
                pos.push([c + a * (q as f32 + 0.5 * r as f32), c + a * 0.866 * r as f32]);
                pinned.push(true);
            }
        }
        // the rest on a jittered square grid (no triangular order to start)
        let side = 21;
        let s = l / side as f32;
        'fill: for gy in 0..side {
            for gx in 0..side {
                if pos.len() >= N {
                    break 'fill;
                }
                let p = [(gx as f32 + 0.5) * s, (gy as f32 + 0.5) * s];
                if (p[0] - c).hypot(p[1] - c) < 3.4 {
                    continue;
                }
                pos.push(p);
                pinned.push(false);
            }
        }
        while pos.len() < N {
            let p = [rng.range(0.0, l), rng.range(0.0, l)];
            if pos.iter().all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 0.8) {
                pos.push(p);
                pinned.push(false);
            }
        }
        let vel = pinned.iter().map(|&pn| if pn { [0.0, 0.0] } else { [gauss(&mut rng), gauss(&mut rng)] }).collect();
        let mut m = Melt { t: 0.0, n: 0, l, pos, vel, frc: vec![[0.0; 2]; N], pinned, psi: vec![0.0; N], epot: 0.0, kt: 1.0, cryst: 0.0, marks: 0.0, last: -10.0, pairs: Vec::new() };
        m.forces();
        m
    }
    fn forces(&mut self) {
        pairs(&self.pos, self.l, RC, true, &mut self.pairs);
        let mut f = vec![[0.0f32; 2]; N];
        let mut e = 0.0;
        for &(i, j, dx, dy) in &self.pairs {
            let r2 = (dx * dx + dy * dy).max(0.5);
            let s6 = 1.0 / (r2 * r2 * r2);
            e += 4.0 * (s6 * s6 - s6) + 0.0163;
            let g = 24.0 * (2.0 * s6 * s6 - s6) / r2;
            addf(&mut f, i, -g * dx, -g * dy);
            addf(&mut f, j, g * dx, g * dy);
        }
        self.frc = f;
        self.epot = e / N as f32;
    }
    fn order(&mut self) {
        let mut re = vec![0.0f32; N];
        let mut im = vec![0.0f32; N];
        let mut nb = vec![0u32; N];
        for &(i, j, dx, dy) in &self.pairs {
            if dx * dx + dy * dy < 1.5 * 1.5 {
                let a = 6.0 * dy.atan2(dx);
                for (k, s) in [(i, 1.0), (j, 1.0)] {
                    if let (Some(r), Some(m), Some(n)) = (re.get_mut(k), im.get_mut(k), nb.get_mut(k)) {
                        *r += s * a.cos();
                        *m += s * a.sin();
                        *n += 1;
                    }
                }
            }
        }
        let mut c = 0usize;
        for (k, p) in self.psi.iter_mut().enumerate() {
            let n = nb.get(k).copied().unwrap_or(0).max(1) as f32;
            let v = re.get(k).copied().unwrap_or(0.0).hypot(im.get(k).copied().unwrap_or(0.0)) / n;
            *p = v;
            if v > 0.75 && n >= 5.0 {
                c += 1;
            }
        }
        self.cryst = c as f32 / N as f32;
    }
    fn target(&self, len: f32) -> f32 {
        let x = (self.t / (0.75 * len.max(1.0))).clamp(0.0, 1.0);
        1.4 - 1.1 * x
    }
    fn tick(&mut self, len: f32) {
        for ((v, f), pn) in self.vel.iter_mut().zip(self.frc.iter()).zip(self.pinned.iter()) {
            if !pn {
                v[0] += 0.5 * DT * f[0];
                v[1] += 0.5 * DT * f[1];
            }
        }
        let l = self.l;
        for (p, v) in self.pos.iter_mut().zip(self.vel.iter()) {
            p[0] = (p[0] + DT * v[0]).rem_euclid(l);
            p[1] = (p[1] + DT * v[1]).rem_euclid(l);
        }
        self.forces();
        let mut ke = 0.0;
        for ((v, f), pn) in self.vel.iter_mut().zip(self.frc.iter()).zip(self.pinned.iter()) {
            if !pn {
                v[0] += 0.5 * DT * f[0];
                v[1] += 0.5 * DT * f[1];
                ke += 0.5 * (v[0] * v[0] + v[1] * v[1]);
            }
        }
        let free = (N - 19) as f32;
        self.kt = ke / free;
        // Berendsen: relax toward the bath's temperature with time constant 0.5
        let lam = (1.0 + DT / 0.5 * (self.target(len) / self.kt.max(1e-4) - 1.0)).max(0.0).sqrt();
        for v in self.vel.iter_mut() {
            v[0] *= lam;
            v[1] *= lam;
        }
        self.t += DT / RATE;
    }
}

impl super::Sim for Melt {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Melt::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick(len);
            self.n += 1;
            let k = self.n;
            if k % 10 == 0 {
                self.order();
                let m = (self.cryst * 20.0).floor();
                if m > self.marks {
                    self.marks = m;
                    self.last = self.t;
                }
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        let l = self.l;
        bin(
            out,
            0,
            3,
            self.pos.iter().zip(self.psi.iter()).zip(self.pinned.iter()).map(|((p, s), pn)| {
                [p[0] / l * 2.0 - 1.0, p[1] / l * 2.0 - 1.0, if *pn { 3.0 } else { 1.0 + s.min(1.0) * 0.99 }, 0.0, 0.0]
            }),
        );
        put(out, 2400, self.kt);
        put(out, 2401, self.cryst);
    }
    fn metrics(&self) -> super::Metrics {
        super::Metrics {
            loss: ((self.epot + 3.2) / 3.0).clamp(0.0, 1.0),
            accuracy: self.cryst,
            step: self.marks,
            event: pulse(self.t - self.last),
            extra: [self.kt, self.epot, self.cryst, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Melt::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
