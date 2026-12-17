//! Scene 07 (katalyse): A + B -> AB over a catalyst. 240 hard disks fly in
//! a box whose floor is a row of 24 adsorption sites. A molecule striking
//! a free site sticks with probability 0.5 (otherwise the floor sends it
//! back at the surface's temperature). Adsorbed A and B on neighbouring
//! sites react with the Arrhenius rate nu exp(-EA_CAT / kT_s); adsorbates
//! leave again at nu exp(-ED / kT_s). In the gas the same reaction needs
//! EA_GAS along the line of centres, and almost never happens. The surface
//! is heated slowly, and the turnover rises. It is a flow reactor: AB
//! leaves through the top and fresh A or B comes in there.
//!
//! Data: grid at 0 (stride 3: kind 1 A, 2 B, 3 AB, +0.5 adsorbed); 2400 kT
//! of the surface; 2401 rate (per time unit); 2402 EA_GAS; 2403 EA_CAT;
//! 2404 x of the last surface reaction (0..1), 2405 its age; 2410..2434
//! site occupancy (0 free, 1 A, 2 B); 2440..2504 the rate's history;
//! 2510 samples.

use super::s00::{bin, gauss, pairs, pulse, put};
use seed::Rng;

const N: usize = 240;
const L: f32 = 36.0;
const R: f32 = 0.45;
const DT: f32 = 0.02;
const RATE: f32 = 3.0;
const SITES: usize = 24;
const NU: f32 = 40.0;
const EA_CAT: f32 = 3.5;
const ED: f32 = 9.0;
const EA_GAS: f32 = 6.0;
const SAMPLES: usize = 64;

pub struct Cat {
    t: f32,
    pos: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    kind: Vec<u8>,
    /// the site a molecule sits on, if adsorbed
    on: Vec<Option<usize>>,
    site: [Option<usize>; SITES],
    rng: Rng,
    made: f32,
    rate: f32,
    hist: Vec<f32>,
    rx: f32,
    rt: f32,
    kts: f32,
    pairs: Vec<(usize, usize, f32, f32)>,
}

impl Cat {
    fn fresh() -> Cat {
        let mut rng = Rng::new(707);
        let mut pos = Vec::new();
        let mut vel = Vec::new();
        let mut kind = Vec::new();
        let side = 16;
        for i in 0..N {
            let (gx, gy) = ((i % side) as f32, (i / side) as f32);
            pos.push([1.0 + gx * (L - 2.0) / side as f32 + rng.range(0.0, 0.6), 3.0 + gy * (L - 4.0) / 15.0 + rng.range(0.0, 0.6)]);
            vel.push([gauss(&mut rng) * 0.9, gauss(&mut rng) * 0.9]);
            kind.push(if i % 2 == 0 { 1 } else { 2 });
        }
        Cat { t: 0.0, pos, vel, kind, on: vec![None; N], site: [None; SITES], rng, made: 0.0, rate: 0.0, hist: Vec::new(), rx: 0.5, rt: -10.0, kts: 0.55, pairs: Vec::new() }
    }
    fn ts(&self, len: f32) -> f32 {
        let x = (self.t / (0.8 * len.max(1.0))).clamp(0.0, 1.0);
        0.55 + 1.0 * x
    }
    fn thermal(&mut self, kt: f32) -> [f32; 2] {
        let up = (-2.0 * kt * self.rng.unit().max(1e-7).ln()).sqrt();
        [gauss(&mut self.rng) * kt.sqrt(), up]
    }
    /// Takes molecule i off the surface into the gas.
    fn release(&mut self, i: usize, kt: f32) {
        if let Some(Some(s)) = self.on.get(i).copied() {
            if let Some(x) = self.site.get_mut(s) {
                *x = None;
            }
        }
        if let Some(o) = self.on.get_mut(i) {
            *o = None;
        }
        let v = self.thermal(kt);
        if let Some(w) = self.vel.get_mut(i) {
            *w = v;
        }
        if let Some(p) = self.pos.get_mut(i) {
            p[1] = R + 0.05;
        }
    }
    /// Feed: molecule i comes in at the top as whichever reactant is short.
    fn feed(&mut self, i: usize) {
        let na = self.kind.iter().filter(|&&k| k == 1).count();
        let nb = self.kind.iter().filter(|&&k| k == 2).count();
        let x = self.rng.range(1.0, L - 1.0);
        let v = [gauss(&mut self.rng) * 0.8, -(gauss(&mut self.rng).abs() * 0.8 + 0.2)];
        if let Some(k) = self.kind.get_mut(i) {
            *k = if na <= nb { 1 } else { 2 };
        }
        if let Some(p) = self.pos.get_mut(i) {
            *p = [x, L - R - 0.05];
        }
        if let Some(w) = self.vel.get_mut(i) {
            *w = v;
        }
    }
    fn tick(&mut self, len: f32) {
        let kt = self.ts(len);
        self.kts = kt;
        let mut hits = Vec::new();
        let mut tops = Vec::new();
        for (i, ((p, v), on)) in self.pos.iter_mut().zip(self.vel.iter_mut()).zip(self.on.iter()).enumerate() {
            if on.is_some() {
                continue;
            }
            p[0] += v[0] * DT;
            p[1] += v[1] * DT;
            if (p[0] < R && v[0] < 0.0) || (p[0] > L - R && v[0] > 0.0) {
                v[0] = -v[0];
            }
            if p[1] > L - R && v[1] > 0.0 {
                v[1] = -v[1];
                tops.push(i);
            }
            if p[1] < R && v[1] < 0.0 {
                hits.push(i);
            }
        }
        for i in tops {
            if self.kind.get(i).copied() == Some(3) {
                self.feed(i);
            }
        }
        for i in hits {
            let x = self.pos.get(i).map_or(0.0, |p| p[0]);
            let s = ((x / L * SITES as f32) as usize).min(SITES - 1);
            let k = self.kind.get(i).copied().unwrap_or(0);
            let free = self.site.get(s).is_some_and(|o| o.is_none());
            if k != 3 && free && self.rng.chance(0.5) {
                if let Some(o) = self.site.get_mut(s) {
                    *o = Some(i);
                }
                if let Some(o) = self.on.get_mut(i) {
                    *o = Some(s);
                }
                if let Some(p) = self.pos.get_mut(i) {
                    *p = [(s as f32 + 0.5) * L / SITES as f32, R];
                }
                if let Some(v) = self.vel.get_mut(i) {
                    *v = [0.0, 0.0];
                }
            } else {
                let v = self.thermal(kt);
                if let Some(w) = self.vel.get_mut(i) {
                    *w = v;
                }
            }
        }
        // the surface: reaction between neighbours, and desorption
        let p_rx = NU * (-EA_CAT / kt).exp() * DT;
        let p_de = NU * (-ED / kt).exp() * DT;
        for s in 0..SITES - 1 {
            let (Some(Some(a)), Some(Some(b))) = (self.site.get(s).copied(), self.site.get(s + 1).copied()) else { continue };
            let (ka, kb) = (self.kind.get(a).copied().unwrap_or(0), self.kind.get(b).copied().unwrap_or(0));
            if ka != kb && self.rng.chance(p_rx) {
                self.release(a, kt);
                self.release(b, kt);
                if let Some(k) = self.kind.get_mut(a) {
                    *k = 3;
                }
                if let Some(p) = self.pos.get_mut(a) {
                    p[0] = (s as f32 + 1.0) * L / SITES as f32;
                }
                self.feed(b);
                self.made += 1.0;
                self.rate += 1.0 / 4.0;
                self.rx = (s as f32 + 1.0) / SITES as f32;
                self.rt = self.t;
            }
        }
        for s in 0..SITES {
            if let Some(Some(a)) = self.site.get(s).copied() {
                if self.rng.chance(p_de) {
                    self.release(a, kt);
                }
            }
        }
        // the gas: the same reaction, over its high barrier
        let free: Vec<[f32; 2]> = self.pos.clone();
        pairs(&free, L, 2.0 * R, false, &mut self.pairs);
        let mut feeds = Vec::new();
        for &(i, j, dx, dy) in &self.pairs {
            if self.on.get(i).is_some_and(|o| o.is_some()) || self.on.get(j).is_some_and(|o| o.is_some()) {
                continue;
            }
            let (Some(&vi), Some(&vj)) = (self.vel.get(i), self.vel.get(j)) else { continue };
            let r2 = dx * dx + dy * dy;
            let dvn = (vj[0] - vi[0]) * dx + (vj[1] - vi[1]) * dy;
            if dvn >= 0.0 || r2 < 1e-8 {
                continue;
            }
            let r = r2.sqrt();
            let vn = dvn / r;
            let (ki, kj) = (self.kind.get(i).copied().unwrap_or(0), self.kind.get(j).copied().unwrap_or(0));
            if ki + kj == 3 && ki != kj && 0.25 * vn * vn > EA_GAS {
                if let Some(k) = self.kind.get_mut(i) {
                    *k = 3;
                }
                feeds.push(j);
                self.made += 1.0;
                self.rate += 1.0 / 4.0;
            }
            let (ux, uy) = (dx / r, dy / r);
            if let Some(v) = self.vel.get_mut(i) {
                v[0] += vn * ux;
                v[1] += vn * uy;
            }
            if let Some(v) = self.vel.get_mut(j) {
                v[0] -= vn * ux;
                v[1] -= vn * uy;
            }
        }
        for j in feeds {
            self.feed(j);
        }
        // the rate: products per time unit, averaged over about 4 units
        self.rate *= 1.0 - DT / 4.0;
        self.t += DT / RATE;
    }
}

impl super::Sim for Cat {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Cat::fresh();
        }
        let every = len.max(1.0) / SAMPLES as f32;
        while self.t + DT / RATE <= t {
            self.tick(len);
            if self.t >= self.hist.len() as f32 * every && self.hist.len() < SAMPLES {
                self.hist.push(self.rate);
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(
            out,
            0,
            3,
            self.pos.iter().zip(self.kind.iter()).zip(self.on.iter()).map(|((p, k), o)| {
                [p[0] / L * 2.0 - 1.0, p[1] / L * 2.0 - 1.0, *k as f32 + if o.is_some() { 0.5 } else { 0.0 }, 0.0, 0.0]
            }),
        );
        put(out, 2400, self.kts);
        put(out, 2401, self.rate);
        put(out, 2402, EA_GAS);
        put(out, 2403, EA_CAT);
        put(out, 2404, self.rx);
        put(out, 2405, self.t - self.rt);
        for (s, o) in self.site.iter().enumerate() {
            put(out, 2410 + s, o.and_then(|i| self.kind.get(i).copied()).unwrap_or(0) as f32);
        }
        for (i, r) in self.hist.iter().enumerate() {
            put(out, 2440 + i, *r);
        }
        put(out, 2510, self.hist.len() as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let cover = self.site.iter().filter(|o| o.is_some()).count() as f32 / SITES as f32;
        let a = (self.rate / 6.0).clamp(0.0, 1.0);
        super::Metrics { loss: 1.0 - a, accuracy: a, step: self.made, event: pulse(self.t - self.rt), extra: [self.rate, cover, self.made, self.kts] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Cat::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
