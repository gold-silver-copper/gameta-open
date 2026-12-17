//! Scene 10 (polymer): radical chain-growth polymerisation in 2D. 384
//! monomers and 6 initiator radicals move by Brownian dynamics (overdamped
//! Langevin, kT 1, a repulsive WCA core). A radical chain end that meets a
//! free monomer adds it with probability 0.025 a step of contact: the bond
//! is a harmonic spring of length 1.05 and the radical moves on to the new
//! end. Two radical ends that meet combine and the chains stop (termination).
//! The growing chains are free to wriggle into random coils; their radius
//! of gyration is measured against the self-avoiding walk's N^0.75.
//!
//! Data: grid at 0 (stride 5: x, y, kind, px, py; kind 1 monomer, 2 + the
//! chain for a link, + 0.5 on a radical end; p the bonded neighbour);
//! 11600 conversion; 11601 mean chain length.

use super::s00::{addf, bin, gauss, pairs, pulse, put};
use seed::Rng;

const NM: usize = 384;
const NR: usize = 6;
const L: f32 = 34.0;
const DT: f32 = 0.004;
const RATE: f32 = 0.9;
const B0: f32 = 1.05;
const KB: f32 = 60.0;

pub struct Poly {
    t: f32,
    pos: Vec<[f32; 2]>,
    prev: Vec<Option<usize>>,
    chain: Vec<Option<u8>>,
    active: Vec<bool>,
    rng: Rng,
    links: f32,
    last: f32,
    pairs: Vec<(usize, usize, f32, f32)>,
}

impl Poly {
    fn fresh() -> Poly {
        let mut rng = Rng::new(1010);
        let n = NM + NR;
        let side = 20;
        let s = L / side as f32;
        let mut pos = Vec::new();
        for i in 0..n {
            pos.push([((i % side) as f32 + 0.5) * s + rng.range(-0.2, 0.2), ((i / side) as f32 + 0.5) * s + rng.range(-0.2, 0.2)]);
        }
        let mut chain = vec![None; n];
        let mut active = vec![false; n];
        // the initiators: spread through the dish
        for c in 0..NR {
            let i = (c * 67 + 31) % n;
            if let Some(x) = chain.get_mut(i) {
                *x = Some(c as u8);
            }
            if let Some(x) = active.get_mut(i) {
                *x = true;
            }
        }
        Poly { t: 0.0, pos, prev: vec![None; n], chain, active, rng, links: 0.0, last: -10.0, pairs: Vec::new() }
    }
    fn tick(&mut self) {
        let n = self.pos.len();
        pairs(&self.pos, L, 1.3, true, &mut self.pairs);
        let mut f = vec![[0.0f32; 2]; n];
        let mut joins = Vec::new();
        for &(i, j, dx, dy) in &self.pairs {
            let r2 = dx * dx + dy * dy;
            let s2 = 0.81;
            if r2 < 1.2599 * s2 {
                let x = s2 / r2.max(0.3);
                let s6 = x * x * x;
                let g = (24.0 * (2.0 * s6 * s6 - s6) / r2.max(0.3)).min(200.0);
                addf(&mut f, i, -g * dx, -g * dy);
                addf(&mut f, j, g * dx, g * dy);
            }
            let (ai, aj) = (self.active.get(i).copied().unwrap_or(false), self.active.get(j).copied().unwrap_or(false));
            let (ci, cj) = (self.chain.get(i).copied().flatten(), self.chain.get(j).copied().flatten());
            if (ai && cj.is_none()) || (aj && ci.is_none()) || (ai && aj) {
                joins.push((i, j));
            }
        }
        // bonds
        for k in 0..n {
            let Some(Some(p)) = self.prev.get(k).copied() else { continue };
            let (Some(a), Some(b)) = (self.pos.get(k), self.pos.get(p)) else { continue };
            let dx = super::s00::mi(b[0] - a[0], L, true);
            let dy = super::s00::mi(b[1] - a[1], L, true);
            let r = (dx * dx + dy * dy).sqrt().max(1e-4);
            let g = KB * (r - B0) / r;
            addf(&mut f, k, g * dx, g * dy);
            addf(&mut f, p, -g * dx, -g * dy);
        }
        let s = (2.0 * DT).sqrt();
        for (p, fk) in self.pos.iter_mut().zip(f.iter()) {
            p[0] = (p[0] + fk[0].clamp(-300.0, 300.0) * DT + s * gauss(&mut self.rng)).rem_euclid(L);
            p[1] = (p[1] + fk[1].clamp(-300.0, 300.0) * DT + s * gauss(&mut self.rng)).rem_euclid(L);
        }
        // growth and termination
        for (i, j) in joins {
            if !self.rng.chance(0.025) {
                continue;
            }
            let (ai, aj) = (self.active.get(i).copied().unwrap_or(false), self.active.get(j).copied().unwrap_or(false));
            let (ci, cj) = (self.chain.get(i).copied().flatten(), self.chain.get(j).copied().flatten());
            if ai && aj {
                // two radicals meet: they combine, the chains are dead
                if let Some(a) = self.active.get_mut(i) { *a = false; }
                if let Some(a) = self.active.get_mut(j) { *a = false; }
                self.last = self.t;
                continue;
            }
            let (end, mono) = if ai && cj.is_none() { (i, j) } else if aj && ci.is_none() { (j, i) } else { continue };
            let c = self.chain.get(end).copied().flatten();
            if let Some(x) = self.chain.get_mut(mono) { *x = c; }
            if let Some(x) = self.prev.get_mut(mono) { *x = Some(end); }
            if let Some(a) = self.active.get_mut(end) { *a = false; }
            if let Some(a) = self.active.get_mut(mono) { *a = true; }
            self.links += 1.0;
            self.last = self.t;
        }
        self.t += DT / RATE;
    }
    fn conversion(&self) -> f32 {
        self.links / NM as f32
    }
    /// The radius of gyration of chain c and its length.
    fn rg(&self, c: u8) -> (f32, usize) {
        // unwrap along the bonds from each link to its predecessor
        let members: Vec<usize> = (0..self.pos.len()).filter(|&k| self.chain.get(k).copied().flatten() == Some(c)).collect();
        let mut un: Vec<Option<[f32; 2]>> = vec![None; self.pos.len()];
        for _ in 0..members.len() {
            for &k in &members {
                if un.get(k).copied().flatten().is_some() {
                    continue;
                }
                let me = self.pos.get(k).copied().unwrap_or([0.0; 2]);
                match self.prev.get(k).copied().flatten() {
                    None => { if let Some(u) = un.get_mut(k) { *u = Some(me); } }
                    Some(p) => {
                        if let Some(pp) = un.get(p).copied().flatten() {
                            let q = self.pos.get(p).copied().unwrap_or([0.0; 2]);
                            let dx = super::s00::mi(me[0] - q[0], L, true);
                            let dy = super::s00::mi(me[1] - q[1], L, true);
                            if let Some(u) = un.get_mut(k) { *u = Some([pp[0] + dx, pp[1] + dy]); }
                        }
                    }
                }
            }
        }
        let pts: Vec<[f32; 2]> = members.iter().filter_map(|&k| un.get(k).copied().flatten()).collect();
        let n = pts.len().max(1) as f32;
        let cx = pts.iter().map(|p| p[0]).sum::<f32>() / n;
        let cy = pts.iter().map(|p| p[1]).sum::<f32>() / n;
        let r2 = pts.iter().map(|p| (p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sum::<f32>() / n;
        (r2.sqrt(), pts.len())
    }
}

impl super::Sim for Poly {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Poly::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick();
        }
    }
    fn data(&self, out: &mut [f32]) {
        let pts = (0..self.pos.len()).map(|k| {
            let p = self.pos.get(k).copied().unwrap_or([0.0; 2]);
            let kind = match self.chain.get(k).copied().flatten() {
                None => 1.0,
                Some(c) => 2.0 + c as f32 + if self.active.get(k).copied().unwrap_or(false) { 0.5 } else { 0.0 },
            };
            let q = match self.prev.get(k).copied().flatten().and_then(|j| self.pos.get(j)) {
                Some(q) => [p[0] + super::s00::mi(q[0] - p[0], L, true), p[1] + super::s00::mi(q[1] - p[1], L, true)],
                None => p,
            };
            let g = |v: f32| v / L * 2.0 - 1.0;
            [g(p[0]), g(p[1]), kind, g(q[0]), g(q[1])]
        });
        bin(out, 0, 5, pts);
        put(out, 11600, self.conversion());
        put(out, 11601, (self.links + NR as f32) / NR as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let (rg, n) = (0..NR as u8).map(|c| self.rg(c)).max_by_key(|x| x.1).unwrap_or((0.0, 0));
        let ideal = B0 * 0.5 * (n.max(1) as f32).powf(0.75);
        super::Metrics {
            loss: 1.0 - self.conversion(),
            accuracy: self.conversion(),
            step: self.links,
            event: pulse(self.t - self.last),
            extra: [(self.links + NR as f32) / NR as f32, rg, ideal, n as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Poly::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
