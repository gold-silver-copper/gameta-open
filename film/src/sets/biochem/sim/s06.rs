//! Scene 06 (enzym): Michaelis-Menten kinetics from single molecules.
//! Four enzymes sit in a periodic box of 160 substrate molecules that
//! diffuse by Brownian motion. A substrate meeting a free active site binds
//! (k1, on encounter); the complex falls apart at k-1 or turns over at
//! kcat, and the product diffuses away. The rate per enzyme against [S] is
//! measured as the substrate runs down: the hyperbola v = kcat [S]/(Km +
//! [S]) appears, under its asymptote kcat.

use super::s00::{add, gauss, len, mul, pulse, sub, Out, Run, Tick, V3};
use super::{Metrics, Sim};
use seed::Rng;

const L: f32 = 12.0;
const NS: usize = 160;
const DIFF: f32 = 4.0;
const ER: f32 = 1.5;
const SITE: f32 = 0.8;
const P_BIND: f32 = 1.0;
const K_OFF: f32 = 1.0;
pub const KCAT: f32 = 3.0;
const WINDOW: f32 = 2.0;

pub struct Enzymes {
    rng: Rng,
    p: Vec<V3>,
    /// 0 substrate, 1 product, 2 bound in enzyme k (then `at`).
    kind: Vec<u8>,
    at: Vec<usize>,
    e: [(V3, V3); 4],
    busy: [Option<usize>; 4],
    made: Vec<f32>,
    plot: Vec<(f32, f32)>,
    next_plot: f32,
    last: f32,
}

fn wrap(x: f32) -> f32 {
    x - L * (x / L + 0.5).floor()
}

impl Enzymes {
    fn substrates(&self) -> usize {
        self.kind.iter().filter(|&&k| k != 1).count()
    }
}

impl Tick for Enzymes {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_06);
        let e = [([0.0, 0.0, 0.0], [0.0, 0.6, 0.8]), ([-4.0, 3.0, -2.5], [1.0, 0.0, 0.0]), ([4.0, -3.0, -3.0], [0.0, 1.0, 0.0]), ([-3.0, -3.5, 3.5], [0.0, 0.0, 1.0])];
        let e = e.map(|(c, d): (V3, V3)| (c, mul(d, 1.0 / len(d))));
        let mut p = Vec::new();
        while p.len() < NS {
            let q = [rng.bipolar() * L * 0.5, rng.bipolar() * L * 0.5, rng.bipolar() * L * 0.5];
            if e.iter().all(|(c, _)| len(sub(q, *c)) > ER + 0.3) {
                p.push(q);
            }
        }
        Enzymes { rng, p, kind: vec![0; NS], at: vec![0; NS], e, busy: [None; 4], made: Vec::new(), plot: Vec::new(), next_plot: 1.0, last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        let s = (2.0 * DIFF * dt).sqrt();
        for i in 0..NS {
            let k = self.kind.get(i).copied().unwrap_or(1);
            if k == 2 {
                continue;
            }
            let Some(&p) = self.p.get(i) else { continue };
            let mut q = add(p, [gauss(&mut self.rng) * s, gauss(&mut self.rng) * s, gauss(&mut self.rng) * s]);
            q = q.map(wrap);
            // enzymes are solid
            if self.e.iter().any(|(c, _)| len(sub(q, *c)) < ER) {
                q = p;
            }
            if let Some(x) = self.p.get_mut(i) { *x = q; }
            if k == 0 {
                for (j, (c, d)) in self.e.iter().enumerate() {
                    let site = add(*c, mul(*d, ER));
                    let free = self.busy.get(j).is_some_and(|b| b.is_none());
                    if free && len(sub(q, site)) < SITE && self.rng.chance(P_BIND) {
                        if let Some(b) = self.busy.get_mut(j) { *b = Some(i); }
                        if let Some(x) = self.kind.get_mut(i) { *x = 2; }
                        if let Some(x) = self.at.get_mut(i) { *x = j; }
                        if let Some(x) = self.p.get_mut(i) { *x = add(*c, mul(*d, ER * 0.8)); }
                        break;
                    }
                }
            }
        }
        for j in 0..4 {
            let Some(Some(i)) = self.busy.get(j).copied() else { continue };
            let (c, d) = self.e.get(j).copied().unwrap_or(([0.0; 3], [0.0, 1.0, 0.0]));
            let out = add(c, mul(d, ER + 0.45));
            let u = self.rng.unit();
            if u < KCAT * dt {
                if let Some(x) = self.kind.get_mut(i) { *x = 1; }
                if let Some(x) = self.p.get_mut(i) { *x = out; }
                if let Some(b) = self.busy.get_mut(j) { *b = None; }
                self.made.push(now);
                self.last = now;
            } else if u < (KCAT + K_OFF) * dt {
                if let Some(x) = self.kind.get_mut(i) { *x = 0; }
                if let Some(x) = self.p.get_mut(i) { *x = out; }
                if let Some(b) = self.busy.get_mut(j) { *b = None; }
            }
        }
        if now >= self.next_plot && now >= WINDOW {
            self.next_plot += 0.5;
            let v = self.made.iter().filter(|&&t| t > now - WINDOW).count() as f32 / WINDOW / 4.0;
            self.plot.push((self.substrates() as f32 / NS as f32, v / KCAT));
        }
    }
    fn draw(&self, o: &mut Out) {
        for (p, k) in self.p.iter().zip(&self.kind) {
            o.v3(*p);
            o.push(*k as f32);
        }
        o.at(900);
        for ((c, d), b) in self.e.iter().zip(&self.busy) {
            o.v3(*c);
            o.v3(*d);
            o.push(if b.is_some() { 1.0 } else { 0.0 });
        }
        o.at(1000);
        o.push(self.plot.len().min(60) as f32);
        for (s, v) in self.plot.iter().rev().take(60) {
            o.push(*s);
            o.push(*v);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let s = self.substrates() as f32 / NS as f32;
        let v = self.plot.last().map_or(0.0, |p| p.1);
        Metrics { loss: s, accuracy: 1.0 - s, step: self.made.len() as f32, event: pulse(now, self.last), extra: [v, self.busy.iter().filter(|b| b.is_some()).count() as f32, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Enzymes>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn substrate_turns_to_product() {
        let (a, b) = super::super::s00::check::<super::Enzymes>(20.0);
        assert!(b.loss < a.loss * 0.75, "{} {}", a.loss, b.loss);
        assert!(b.step > 20.0);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
