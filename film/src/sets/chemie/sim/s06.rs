//! Scene 06 (reaktion): A + B -> C + D among 320 hard disks. A collision
//! of A with B reacts only when the kinetic energy along the line of
//! centres, (1/2) mu v_n^2, is over the activation energy EA; the products
//! leave with that energy plus the heat of reaction Q (exothermic, momentum
//! conserved). The released heat warms the gas, and the rate climbs. Beside
//! the particles the rate law d[A]/dt = -k(T)[A][B] is integrated with the
//! collision-theory k(T) of hard disks at the measured temperature,
//! k(T) = 2d * integral f(v) v sqrt(1 - EA/E) dv: the counted and the
//! predicted concentrations are drawn together.
//!
//! Data: grid at 0 (stride 3, kind 1 A, 2 B, 3 C, 4 D); 2400 kT; 2401 EA;
//! 2402 Q; 2403 the latest collision's energy; 2404 whether it reacted;
//! 2405 its age; 2410..2474 [A]/[A]0 counted; 2480..2544 predicted;
//! 2550 samples so far.

use super::s00::{bin, pairs, pulse, put};
use seed::Rng;

const N: usize = 320;
const L: f32 = 36.0;
const R: f32 = 0.45;
const DT: f32 = 0.02;
const RATE: f32 = 3.0;
const EA: f32 = 1.7;
const Q: f32 = 1.5;
const SAMPLES: usize = 64;

pub struct React {
    t: f32,
    pos: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    kind: Vec<u8>,
    na: f32,
    pred: f32,
    hist: Vec<f32>,
    phist: Vec<f32>,
    coll_e: f32,
    coll_ok: bool,
    coll_t: f32,
    reacted: f32,
    last: f32,
    pairs: Vec<(usize, usize, f32, f32)>,
}

/// The collision-theory rate constant for hard disks in 2D (per area per
/// time, for unit number densities), at temperature kt.
fn k_of(kt: f32) -> f32 {
    let mu = 0.5;
    let d = 2.0 * R;
    // relative speeds: 2D Maxwell with mass mu
    let vmax = 8.0 * (kt / mu).sqrt();
    let n = 200;
    let dv = vmax / n as f32;
    let mut s = 0.0;
    for i in 0..n {
        let v = (i as f32 + 0.5) * dv;
        let f = mu / kt * v * (-mu * v * v / (2.0 * kt)).exp();
        let e = 0.5 * mu * v * v;
        if e > EA {
            s += f * v * 2.0 * d * (1.0 - EA / e).sqrt() * dv;
        }
    }
    s
}

impl React {
    fn fresh() -> React {
        let mut rng = Rng::new(606);
        let mut pos = Vec::new();
        let mut vel = Vec::new();
        let mut kind = Vec::new();
        let side = 18;
        for i in 0..N {
            let (gx, gy) = ((i % side) as f32, (i / side) as f32);
            pos.push([1.0 + gx * (L - 2.0) / side as f32 + rng.range(0.0, 0.6), 1.0 + gy * (L - 2.0) / side as f32 + rng.range(0.0, 0.6)]);
            let a = rng.range(0.0, std::f32::consts::TAU);
            let s = super::s00::gauss(&mut rng).abs() * 0.7 + 0.4;
            vel.push([a.cos() * s, a.sin() * s]);
            kind.push(if rng.chance(0.5) { 1 } else { 2 });
        }
        let na = kind.iter().filter(|&&k| k == 1).count() as f32;
        React { t: 0.0, pos, vel, kind, na, pred: na, hist: Vec::new(), phist: Vec::new(), coll_e: 0.0, coll_ok: false, coll_t: -10.0, reacted: 0.0, last: -10.0, pairs: Vec::new() }
    }
    fn kt(&self) -> f32 {
        // equal masses of 1: kT is the mean kinetic energy in 2D
        self.vel.iter().map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1])).sum::<f32>() / N as f32
    }
    fn count(&self, k: u8) -> f32 {
        self.kind.iter().filter(|&&x| x == k).count() as f32
    }
    fn tick(&mut self) {
        for (p, v) in self.pos.iter_mut().zip(self.vel.iter_mut()) {
            p[0] += v[0] * DT;
            p[1] += v[1] * DT;
            for (&pa, va) in p.iter().zip(v.iter_mut()) {
                if (pa < R && *va < 0.0) || (pa > L - R && *va > 0.0) {
                    *va = -*va;
                }
            }
        }
        pairs(&self.pos, L, 2.0 * R, false, &mut self.pairs);
        for &(i, j, dx, dy) in &self.pairs {
            let (Some(&vi), Some(&vj)) = (self.vel.get(i), self.vel.get(j)) else { continue };
            let r2 = dx * dx + dy * dy;
            let dvn = (vj[0] - vi[0]) * dx + (vj[1] - vi[1]) * dy;
            if dvn >= 0.0 || r2 < 1e-8 {
                continue;
            }
            let r = r2.sqrt();
            let vn = dvn / r;
            let en = 0.25 * vn * vn;
            let (ki, kj) = (self.kind.get(i).copied().unwrap_or(0), self.kind.get(j).copied().unwrap_or(0));
            let ab = (ki == 1 && kj == 2) || (ki == 2 && kj == 1);
            let mut vn_out = -vn;
            if ab {
                self.coll_e = en;
                self.coll_t = self.t;
                self.coll_ok = en > EA;
                if en > EA {
                    // react: the energy along the line of centres grows by Q
                    vn_out = ((en + Q) / 0.25).sqrt();
                    if let Some(k) = self.kind.get_mut(i) { *k = 3; }
                    if let Some(k) = self.kind.get_mut(j) { *k = 4; }
                    self.reacted += 1.0;
                    self.last = self.t;
                }
            }
            // the change of the relative normal speed, shared by both
            let dn = (vn_out - vn) * 0.5;
            let (ux, uy) = (dx / r, dy / r);
            if let Some(v) = self.vel.get_mut(i) {
                v[0] -= dn * ux;
                v[1] -= dn * uy;
            }
            if let Some(v) = self.vel.get_mut(j) {
                v[0] += dn * ux;
                v[1] += dn * uy;
            }
        }
        // the rate law, at the measured temperature
        let kt = self.kt();
        let area = L * L;
        let pa = self.pred;
        let pb = pa + (self.na0_b() - self.na0());
        self.pred -= k_of(kt) * pa * pb / area * DT;
        self.t += DT / RATE;
    }
    fn na0(&self) -> f32 {
        self.na
    }
    fn na0_b(&self) -> f32 {
        N as f32 - self.na
    }
}

impl super::Sim for React {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = React::fresh();
        }
        let every = len.max(1.0) / SAMPLES as f32;
        while self.t + DT / RATE <= t {
            self.tick();
            if self.t >= self.hist.len() as f32 * every && self.hist.len() < SAMPLES {
                self.hist.push(self.count(1) / self.na);
                self.phist.push(self.pred / self.na);
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(out, 0, 3, self.pos.iter().zip(self.kind.iter()).map(|(p, k)| [p[0] / L * 2.0 - 1.0, p[1] / L * 2.0 - 1.0, *k as f32, 0.0, 0.0]));
        put(out, 2400, self.kt());
        put(out, 2401, EA);
        put(out, 2402, Q);
        put(out, 2403, self.coll_e);
        put(out, 2404, if self.coll_ok { 1.0 } else { 0.0 });
        put(out, 2405, self.t - self.coll_t);
        for (i, (a, b)) in self.hist.iter().zip(self.phist.iter()).enumerate() {
            put(out, 2410 + i, *a);
            put(out, 2480 + i, *b);
        }
        put(out, 2550, self.hist.len() as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let a = self.count(1) / self.na;
        super::Metrics { loss: a, accuracy: 1.0 - a, step: self.reacted, event: pulse(self.t - self.last), extra: [self.kt(), a, self.pred / self.na, self.coll_e / EA] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(React::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
