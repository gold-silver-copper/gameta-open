//! Scene 05 (loesung): a 6x6 rock-salt crystal of Na+ and Cl- in 2D water,
//! molecular dynamics in reduced units. Ions carry charge +-1, each water
//! is a rigid dipole (charges +-0.5 at +-0.3 along its axis: the H side
//! positive, the O side negative) with mass and moment of inertia, and
//! everything repels at close range (WCA). Coulomb forces act between all
//! charge sites (screened past 4 sigma); a Langevin thermostat holds kT.
//! Waters turn their O to Na+ and their H to Cl-, crowd the corners and
//! edges, and pull ions off one by one.
//!
//! Data: grid at 0 (stride 4: x, y, kind, angle; kind 1 water, 2 Na+, 3
//! Cl-, + 0.5 for a dissolved ion); 3000 dissolved count.

use super::s00::{addf, bin, gauss, pairs, pulse, put};
use seed::Rng;

const L: f32 = 22.0;
const NW: usize = 290;
const NI: usize = 36;
const DT: f32 = 0.003;
const RATE: f32 = 0.6;
const KC: f32 = 3.0;
const QW: f32 = 0.7;
const DW: f32 = 0.3;
const KT: f32 = 1.8;
const RC: f32 = 4.0;

pub struct Salt {
    t: f32,
    n: u64,
    pos: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    /// charge of each ion, 0 for water
    q: Vec<f32>,
    ang: Vec<f32>,
    om: Vec<f32>,
    rng: Rng,
    free: Vec<bool>,
    dissolved: usize,
    last: f32,
    pairs: Vec<(usize, usize, f32, f32)>,
}

impl Salt {
    fn fresh() -> Salt {
        let mut rng = Rng::new(505);
        let mut pos = Vec::new();
        let mut q = Vec::new();
        let a = 1.12;
        let c = L * 0.5 - 2.5 * a;
        for y in 0..6 {
            for x in 0..6 {
                pos.push([c + x as f32 * a, c + y as f32 * a]);
                q.push(if (x + y) % 2 == 0 { 1.0 } else { -1.0 });
            }
        }
        let side = 19;
        let s = L / side as f32;
        'fill: for gy in 0..side {
            for gx in 0..side {
                if pos.len() >= NI + NW {
                    break 'fill;
                }
                let p = [(gx as f32 + 0.5) * s, (gy as f32 + 0.5) * s];
                if (p[0] - L * 0.5).abs() < 3.6 && (p[1] - L * 0.5).abs() < 3.6 {
                    continue;
                }
                pos.push(p);
                q.push(0.0);
            }
        }
        let n = pos.len();
        let vel = (0..n).map(|_| [gauss(&mut rng) * KT.sqrt(), gauss(&mut rng) * KT.sqrt()]).collect();
        let ang = (0..n).map(|_| rng.range(0.0, std::f32::consts::TAU)).collect();
        Salt { t: 0.0, n: 0, pos, vel, q, ang, om: vec![0.0; n], rng, free: vec![false; n], dissolved: 0, last: -10.0, pairs: Vec::new() }
    }
    /// The charge sites of particle i: up to two (offset, charge).
    fn sites(&self, i: usize) -> [([f32; 2], f32); 2] {
        let q = self.q.get(i).copied().unwrap_or(0.0);
        if q != 0.0 {
            return [([0.0, 0.0], q), ([0.0, 0.0], 0.0)];
        }
        let a = self.ang.get(i).copied().unwrap_or(0.0);
        let u = [a.cos() * DW, a.sin() * DW];
        [(u, QW), ([-u[0], -u[1]], -QW)]
    }
    fn tick(&mut self) {
        pairs(&self.pos, L, RC, true, &mut self.pairs);
        let n = self.pos.len();
        let mut f = vec![[0.0f32; 2]; n];
        let mut tq = vec![0.0f32; n];
        for &(i, j, dx, dy) in &self.pairs {
            let r2 = dx * dx + dy * dy;
            // repulsion: WCA at sigma 1 (ions 0.9 between unlike charges)
            let qi = self.q.get(i).copied().unwrap_or(0.0);
            let qj = self.q.get(j).copied().unwrap_or(0.0);
            let sg = if qi * qj < 0.0 { 0.9 } else { 1.0 };
            let s2 = sg * sg;
            if r2 < 1.2599 * s2 {
                let x = s2 / r2.max(0.3 * s2);
                let s6 = x * x * x;
                let g = 24.0 * (2.0 * s6 * s6 - s6) / r2.max(0.3 * s2);
                addf(&mut f, i, -g * dx, -g * dy);
                addf(&mut f, j, g * dx, g * dy);
            }
            let si = self.sites(i);
            let sj = self.sites(j);
            for (oi, ca) in si {
                if ca == 0.0 {
                    continue;
                }
                for (oj, cb) in sj {
                    if cb == 0.0 {
                        continue;
                    }
                    let ex = dx + oj[0] - oi[0];
                    let ey = dy + oj[1] - oi[1];
                    let r2s = (ex * ex + ey * ey).max(0.25);
                    let r = r2s.sqrt();
                    // screened Coulomb, shifted to zero force at RC
                    let g = KC * ca * cb * (1.0 / (r2s * r) - 1.0 / (RC * RC * r));
                    let (fx, fy) = (g * ex, g * ey);
                    addf(&mut f, i, -fx, -fy);
                    addf(&mut f, j, fx, fy);
                    if let Some(t) = tq.get_mut(i) {
                        *t += oi[0] * -fy - oi[1] * -fx;
                    }
                    if let Some(t) = tq.get_mut(j) {
                        *t += oj[0] * fy - oj[1] * fx;
                    }
                }
            }
        }
        let gamma = 1.0;
        let kick = (2.0 * gamma * KT * DT).sqrt();
        let inertia = 2.0 * 0.5 * DW * DW;
        for k in 0..n {
            let (fk, tk) = (f.get(k).copied().unwrap_or([0.0; 2]), tq.get(k).copied().unwrap_or(0.0));
            let m = if self.q.get(k).copied().unwrap_or(0.0) != 0.0 { 1.5 } else { 1.0 };
            let (g1, g2) = (gauss(&mut self.rng), gauss(&mut self.rng));
            let g3 = gauss(&mut self.rng);
            if let Some(v) = self.vel.get_mut(k) {
                v[0] += (fk[0] / m - gamma * v[0]) * DT + kick * g1 / m.sqrt();
                v[1] += (fk[1] / m - gamma * v[1]) * DT + kick * g2 / m.sqrt();
                let vmax = 8.0;
                v[0] = v[0].clamp(-vmax, vmax);
                v[1] = v[1].clamp(-vmax, vmax);
                if let Some(p) = self.pos.get_mut(k) {
                    p[0] = (p[0] + v[0] * DT).rem_euclid(L);
                    p[1] = (p[1] + v[1] * DT).rem_euclid(L);
                }
            }
            if let Some(w) = self.om.get_mut(k) {
                *w += (tk / inertia - 4.0 * gamma * *w) * DT + (2.0 * 4.0 * gamma * KT * DT / inertia).sqrt() * g3;
                *w = w.clamp(-60.0, 60.0);
                if let Some(a) = self.ang.get_mut(k) {
                    *a += *w * DT;
                }
            }
        }
        self.t += DT / RATE;
    }
    /// An ion is dissolved when no counter-ion is within 1.5.
    fn census(&mut self) {
        let mut near = vec![false; self.pos.len()];
        for &(i, j, dx, dy) in &self.pairs {
            let qi = self.q.get(i).copied().unwrap_or(0.0);
            let qj = self.q.get(j).copied().unwrap_or(0.0);
            if qi * qj < 0.0 && dx * dx + dy * dy < 2.25 {
                if let Some(v) = near.get_mut(i) { *v = true; }
                if let Some(v) = near.get_mut(j) { *v = true; }
            }
        }
        let mut c = 0;
        for (k, nf) in near.iter().enumerate() {
            if self.q.get(k).copied().unwrap_or(0.0) != 0.0 {
                let free = !nf;
                if let Some(v) = self.free.get_mut(k) {
                    *v = free;
                }
                if free {
                    c += 1;
                }
            }
        }
        if c > self.dissolved {
            self.last = self.t;
        }
        self.dissolved = c;
    }
}

impl super::Sim for Salt {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Salt::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick();
            self.n += 1;
            let k = self.n;
            if k % 8 == 0 {
                self.census();
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(
            out,
            0,
            4,
            self.pos.iter().enumerate().map(|(k, p)| {
                let q = self.q.get(k).copied().unwrap_or(0.0);
                let kind = if q > 0.0 { 2.0 } else if q < 0.0 { 3.0 } else { 1.0 };
                let fr = if q != 0.0 && self.free.get(k).copied().unwrap_or(false) { 0.5 } else { 0.0 };
                [p[0] / L * 2.0 - 1.0, p[1] / L * 2.0 - 1.0, kind + fr, self.ang.get(k).copied().unwrap_or(0.0), 0.0]
            }),
        );
        put(out, 3000, self.dissolved as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let d = self.dissolved as f32 / NI as f32;
        super::Metrics { loss: 1.0 - d, accuracy: d, step: self.dissolved as f32, event: pulse(self.t - self.last), extra: [self.dissolved as f32, NI as f32, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Salt::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
