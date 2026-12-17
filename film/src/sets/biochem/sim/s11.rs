//! Scene 11 (finale): the cell's machinery together. Ribosomes, enzymes,
//! ATP synthases, kinesins and small metabolites, packed far too tight in
//! the middle of a cell, relax by overdamped Langevin dynamics: soft
//! excluded-volume springs between every pair, the membrane holding them
//! in, thermal kicks. The overlap energy falls as the crowd spreads and
//! settles into the cell's crowded equilibrium.

use super::s00::{gauss, pulse, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

const N: usize = 180;
const CELL: f32 = 10.0;
const KT: f32 = 0.02;

pub struct Crowd {
    rng: Rng,
    p: Vec<[f32; 3]>,
    r: Vec<f32>,
    kind: Vec<u8>,
    e: f32,
    e0: f32,
    marks: u32,
    last: f32,
}

impl Crowd {
    fn forces(&self) -> (Vec<[f32; 3]>, f32) {
        let mut f = vec![[0.0f32; 3]; N];
        let mut e = 0.0;
        for i in 0..N {
            let (Some(a), Some(ra)) = (self.p.get(i).copied(), self.r.get(i).copied()) else { continue };
            for j in i + 1..N {
                let (Some(b), Some(rb)) = (self.p.get(j).copied(), self.r.get(j).copied()) else { continue };
                let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
                let o = ra + rb - l;
                if o > 0.0 {
                    e += 5.0 * o * o;
                    let g = 10.0 * o / l;
                    if let Some(x) = f.get_mut(i) { x[0] += d[0] * g; x[1] += d[1] * g; x[2] += d[2] * g; }
                    if let Some(x) = f.get_mut(j) { x[0] -= d[0] * g; x[1] -= d[1] * g; x[2] -= d[2] * g; }
                }
            }
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-3);
            let o = l + ra - CELL;
            if o > 0.0 {
                e += 5.0 * o * o;
                if let Some(x) = f.get_mut(i) { for k in 0..3 { if let (Some(v), Some(q)) = (x.get_mut(k), a.get(k)) { *v -= 10.0 * o * q / l; } } }
            }
        }
        (f, e)
    }
}

impl Tick for Crowd {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_11);
        let mut p = Vec::new();
        let mut r = Vec::new();
        let mut kind = Vec::new();
        for i in 0..N {
            let k = match i { 0..=29 => 0u8, 30..=39 => 1, 40..=49 => 2, 50..=119 => 3, _ => 4 };
            let rad = [1.25, 0.9, 0.6, 0.55, 0.3].get(k as usize).copied().unwrap_or(0.3);
            loop {
                let q = [rng.bipolar() * 4.5, rng.bipolar() * 4.5, rng.bipolar() * 4.5];
                if q.iter().map(|x| x * x).sum::<f32>() < 20.0 {
                    p.push(q);
                    break;
                }
            }
            r.push(rad);
            kind.push(k);
        }
        let mut c = Crowd { rng, p, r, kind, e: 0.0, e0: 0.0, marks: 0, last: -1.0 };
        c.e0 = c.forces().1;
        c.e = c.e0;
        c
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let h = 0.004;
        for _ in 0..4 {
            let (f, e) = self.forces();
            self.e = e;
            for ((p, f), r) in self.p.iter_mut().zip(&f).zip(&self.r) {
                // bigger molecules are slower (Stokes: drag goes with radius)
                let g = 1.0 / r;
                let s = (2.0 * KT * h * g).sqrt();
                for k in 0..3 {
                    if let (Some(x), Some(fk)) = (p.get_mut(k), f.get(k)) {
                        *x += fk.clamp(-50.0, 50.0) * h * g + s * gauss(&mut self.rng);
                    }
                }
            }
        }
        // a pulse each time the crowd's overlap energy halves again
        let lvl = (self.e0 / self.e.max(1e-6)).log2().floor().max(0.0) as u32;
        if lvl > self.marks {
            self.marks = lvl;
            self.last = now;
        }
    }
    fn draw(&self, o: &mut Out) {
        for ((p, r), k) in self.p.iter().zip(&self.r).zip(&self.kind) {
            o.v3(*p);
            o.push(*r + *k as f32 * 10.0);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let f = (self.e / self.e0.max(1e-6)).clamp(0.0, 1.0);
        Metrics { loss: f.sqrt(), accuracy: 1.0 - f.sqrt(), step: self.marks as f32, event: pulse(now, self.last), extra: [self.e, 0.0, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Crowd>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_crowd_settles() {
        let (a, b) = super::super::s00::check::<super::Crowd>(24.0);
        assert!(b.loss < a.loss * 0.5, "{} {}", a.loss, b.loss);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
