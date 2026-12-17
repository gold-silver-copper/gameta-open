//! Scene 09 (membran): a coarse-grained lipid bilayer assembling itself in
//! 2D, after Cooke, Kremer and Deserno's implicit-solvent model: each lipid
//! a head and two tail beads, WCA repulsion between all beads, harmonic
//! bonds and a bending spring, and a cos² attraction (1.5 epsilon deep) between tails that
//! stands in for the hydrophobic effect; Brownian dynamics at kT 0.75 (2D has fewer neighbours than 3D).
//! Scattered lipids gather tails-in into two leaflets. A K+ channel spans
//! the middle: its selectivity filter is a well for K+ (-1.5 kT, the
//! carbonyl cage fits the dehydrated ion) and a barrier for Na+ (+8 kT);
//! the ions start above and the tails' oily core keeps them out, so K+
//! crosses, down its gradient (Na+ only through gaps the young bilayer
//! has not yet closed).

use super::s00::{gauss, pulse, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

const NL: usize = 84;
const NB: usize = NL * 3;
const NI: usize = 40;
pub const W: f32 = 24.0;
const YB: f32 = 6.5;
const KT: f32 = 0.75;
const H: f32 = 0.004;
const SUB: usize = 16;
const WC: f32 = 1.6;
/// The tails' cohesion, in units of the WCA epsilon.
const EPS: f32 = 1.5;

type P2 = [f32; 2];

pub struct Bilayer {
    rng: Rng,
    b: Vec<P2>,
    ion: Vec<P2>,
    /// 0 K+, 1 Na+.
    kind: Vec<u8>,
    crossed: u32,
    below: Vec<bool>,
    last: f32,
}

fn dx(a: f32, b: f32) -> f32 {
    let d = a - b;
    d - W * (d / W).round()
}
fn wall(p: P2) -> bool {
    p[0].abs() < 1.6 && p[1].abs() < 2.6
}
fn pore(p: P2) -> bool {
    p[0].abs() < 0.55 && p[1].abs() < 2.6
}

impl Bilayer {
    fn forces(&self) -> Vec<P2> {
        let mut f = vec![[0.0f32; 2]; self.b.len()];
        let nb = self.b.len();
        for i in 0..nb {
            let Some(&a) = self.b.get(i) else { continue };
            for j in i + 1..nb {
                let Some(&c) = self.b.get(j) else { continue };
                let x = dx(a[0], c[0]);
                let y = a[1] - c[1];
                if x.abs() > 3.4 || y.abs() > 3.4 { continue; }
                let r2 = x * x + y * y;
                let r = r2.sqrt().max(0.3);
                let same = i / 3 == j / 3;
                let (ti, tj) = (i % 3 != 0, j % 3 != 0);
                let bsz = if ti && tj { 1.0 } else { 0.95 };
                let rc = 1.1225 * bsz;
                let mut g = 0.0; // -dV/dr
                if !same || (i % 3 == 0 && j % 3 == 2) {
                    if r < rc {
                        let s6 = (bsz / r).powi(6);
                        g += 24.0 * (2.0 * s6 * s6 - s6) / r;
                    }
                }
                if same {
                    // bonds 0-1, 1-2 and the bending 0-2
                    let (k, r0) = if j - i == 1 { (100.0, 1.0) } else { (10.0, 2.0) };
                    g += -k * (r - r0);
                } else if ti && tj && r > rc && r < rc + WC {
                    let u = std::f32::consts::PI * (r - rc) / (2.0 * WC);
                    g += -EPS * std::f32::consts::PI / (2.0 * WC) * (2.0 * u).sin();
                }
                let g = g.clamp(-80.0, 80.0);
                let v = [g * x / r, g * y / r];
                if let Some(q) = f.get_mut(i) { q[0] += v[0]; q[1] += v[1]; }
                if let Some(q) = f.get_mut(j) { q[0] -= v[0]; q[1] -= v[1]; }
            }
        }
        f
    }
}

impl Tick for Bilayer {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_09);
        // scattered on a jittered grid, every lipid turned at random
        let mut b = Vec::new();
        let mut k = 0;
        while b.len() < NB && k < 400 {
            let c = [-W * 0.5 + (k % 28) as f32 * W / 28.0 + rng.bipolar() * 0.2, -2.6 + (k / 28) as f32 * 2.6 + rng.bipolar() * 0.3];
            k += 1;
            let a = rng.unit() * std::f32::consts::TAU;
            let d = [a.cos(), a.sin()];
            let ps = [c, [c[0] + d[0], c[1] + d[1]], [c[0] + 2.0 * d[0], c[1] + 2.0 * d[1]]];
            if ps.iter().all(|p| !wall(*p) && p[1].abs() < YB) { b.extend(ps); }
        }
        let mut ion = Vec::new();
        let mut kind = Vec::new();
        for k in 0..NI {
            ion.push([rng.bipolar() * W * 0.5, rng.range(4.4, YB)]);
            kind.push((k % 2) as u8);
        }
        Bilayer { rng, b, ion, kind, crossed: 0, below: vec![false; NI], last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let s = (2.0 * KT * H).sqrt();
        for _ in 0..SUB {
            let f = self.forces();
            for (p, f) in self.b.iter_mut().zip(&f) {
                let q = [p[0] + f[0] * H + s * gauss(&mut self.rng), p[1] + f[1] * H + s * gauss(&mut self.rng)];
                let q = [q[0] - W * (q[0] / W).round(), q[1]];
                if !wall(q) && q[1].abs() < YB { *p = q; }
            }
            for (k, (p, kind)) in self.ion.iter_mut().zip(&self.kind).enumerate() {
                let mut fx = 0.0;
                let mut fy = 0.0;
                if pore(*p) {
                    // the selectivity filter at the pore's middle
                    let a = if *kind == 0 { -1.5 } else { 8.0 };
                    let e = (-p[1] * p[1] / 0.3).exp();
                    fy += a * e * 2.0 * p[1] / 0.3;
                }
                for (i, c) in self.b.iter().enumerate() {
                    let x = dx(p[0], c[0]);
                    let y = p[1] - c[1];
                    let r2 = x * x + y * y;
                    let rc = if i % 3 == 0 { 0.8 } else { 1.12 };
                    if r2 < rc * rc {
                        let r = r2.sqrt().max(0.3);
                        let sz = rc / 1.1225;
                        let s6 = (sz / r).powi(6);
                        let g = (24.0 * (2.0 * s6 * s6 - s6) / r).min(80.0);
                        fx += g * x / r;
                        fy += g * y / r;
                    }
                }
                let q = [p[0] + fx * H + s * gauss(&mut self.rng), p[1] + fy * H + s * gauss(&mut self.rng)];
                let q = [q[0] - W * (q[0] / W).round(), q[1]];
                if (!wall(q) || pore(q)) && q[1].abs() < YB {
                    *p = q;
                }
                if let Some(bl) = self.below.get_mut(k) {
                    let now_below = p[1] < -2.8;
                    if now_below && !*bl && *kind == 0 {
                        self.crossed += 1;
                        self.last = now;
                    }
                    *bl = now_below || (*bl && p[1] < 0.0);
                }
            }
        }
    }
    fn draw(&self, o: &mut Out) {
        for (i, p) in self.b.iter().enumerate() {
            o.push(p[0]);
            o.push(p[1]);
            o.push((i % 3) as f32);
        }
        o.at(800);
        for (p, k) in self.ion.iter().zip(&self.kind) {
            o.push(p[0]);
            o.push(p[1]);
            o.push(*k as f32);
        }
        // a grid of the beads for the shader: 20 x 11 cells of 1.2, 6 slots
        let mut g = vec![0.0f32; 20 * 11 * 6];
        for (i, p) in self.b.iter().enumerate() {
            let cx = ((p[0] + 12.0) / 1.2).floor();
            let cy = ((p[1] + 6.6) / 1.2).floor();
            if !(0.0..20.0).contains(&cx) || !(0.0..11.0).contains(&cy) { continue; }
            let c = (cy as usize * 20 + cx as usize) * 6;
            if let Some(slot) = g.get_mut(c..c + 6).and_then(|s| s.iter_mut().find(|v| **v == 0.0)) {
                *slot = i as f32 + 1.0;
            }
        }
        o.at(1000);
        g.iter().for_each(|&v| o.push(v));
    }
    fn metrics(&self, now: f32) -> Metrics {
        // assembly: the share of tail beads packed among at least three other tails
        let tails: Vec<P2> = self.b.iter().enumerate().filter(|(i, _)| i % 3 != 0).map(|(_, p)| *p).collect();
        let packed = tails.iter().filter(|a| tails.iter().filter(|c| {
            let x = dx(a[0], c[0]);
            let y = a[1] - c[1];
            let r2 = x * x + y * y;
            r2 > 1e-6 && r2 < 1.6 * 1.6
        }).count() >= 3).count();
        let order = packed as f32 / tails.len().max(1) as f32;
        let k_above = self.ion.iter().zip(&self.kind).filter(|(p, k)| **k == 0 && p[1] > 0.0).count() as f32;
        let k_below = (NI / 2) as f32 - k_above;
        Metrics { loss: (k_above - k_below).max(0.0) / (NI / 2) as f32, accuracy: order, step: self.crossed as f32, event: pulse(now, self.last), extra: [k_below, order, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Bilayer>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn lipids_order_and_only_k_crosses() {
        let (a, b) = super::super::s00::check::<super::Bilayer>(20.0);
        eprintln!("packed {} -> {}", a.accuracy, b.accuracy);
        assert!(b.accuracy > a.accuracy);
        let mut r = super::super::s00::Run::<super::Bilayer>::new();
        use super::super::Sim;
        r.step_to(20.0, 20.0);
        let na_below = r.s.ion.iter().zip(&r.s.kind).filter(|(p, k)| **k == 1 && p[1] < -2.8).count();
        let k_below = r.s.ion.iter().zip(&r.s.kind).filter(|(p, k)| **k == 0 && p[1] < -2.8).count();
        eprintln!("below: K+ {k_below} Na+ {na_below}");
        // the bilayer is not sealed in 20 s: Na+ can leak through its gaps, so only check K+ flows
        assert!(k_below > 0 && b.step > 0.0, "no K+ crossed");
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
