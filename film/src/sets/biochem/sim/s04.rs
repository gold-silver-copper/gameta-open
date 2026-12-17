//! Scene 04 (ribosom): translation of the insulin mRNA. Aminoacyl-tRNAs
//! (each charged with one amino acid, drawn from the gene's own usage, as
//! the cell's tRNA pool follows codon usage) diffuse by Brownian motion.
//! One that reaches the empty A site is tested against the codon there by
//! the standard genetic code: the cognate one is accepted, others leave.
//! Then the peptide bond (the chain moves onto the A-site tRNA), then
//! translocation (the ribosome steps one codon, three nucleotides; the
//! empty tRNA leaves from the E site). The chain leaves the exit tunnel as
//! a Langevin bead chain.

use super::s00::{add, base, class, codon, gauss, len, pulse, sub, Chain, Out, Run, Tick, SEQ, V3};
use super::{Metrics, Sim};
use seed::Rng;

const POOL: usize = 60;
const BOX: f32 = 5.0;
const DIFF: f32 = 14.0;
const CAPTURE: f32 = 1.5;
const PEPTIDYL: f32 = 0.15;
const SHIFT: f32 = 0.3;
pub const A_SITE: V3 = [1.0, 1.0, 0.0];

/// The amino acid of codon k of the gene.
pub fn aa(k: usize) -> u8 {
    let b = |i: usize| SEQ.get(k * 3 + i).map_or(3, |&c| base(c));
    codon(b(0), b(1), b(2))
}

pub struct Ribosome {
    rng: Rng,
    /// The codon in the P site (the A site is the next).
    pub at: usize,
    /// 0: A site empty, 1: peptide bond forming, 2: translocating.
    phase: u8,
    clock: f32,
    pos: Vec<V3>,
    load: Vec<u8>,
    pub chain: Vec<u8>,
    beads: Chain,
    rejected: u32,
    last: f32,
}

impl Ribosome {
    fn charge(r: &mut Rng) -> u8 {
        aa(r.below(SEQ.len() / 3 - 1))
    }
    fn away(r: &mut Rng) -> V3 {
        let a = r.unit() * std::f32::consts::TAU;
        [BOX * 0.9 * a.cos(), r.range(-1.0, 3.0), BOX * 0.9 * a.sin()]
    }
}

impl Tick for Ribosome {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_04);
        let pos = (0..POOL).map(|_| [rng.bipolar() * BOX, rng.range(-2.0, 4.0), rng.bipolar() * BOX]).collect();
        let load = (0..POOL).map(|_| Ribosome::charge(&mut rng)).collect();
        // initiation done: Met in the P site
        Ribosome { rng, at: 0, phase: 0, clock: 0.0, pos, load, chain: vec![b'M'], beads: Chain { p: vec![[0.0, 2.6, 0.0]], tag: vec![class(b'M')] }, rejected: 0, last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        let s = (2.0 * DIFF * dt).sqrt();
        let want = aa(self.at + 1);
        let mut came = None;
        for (i, p) in self.pos.iter_mut().enumerate() {
            let q = add(*p, [gauss(&mut self.rng) * s, gauss(&mut self.rng) * s, gauss(&mut self.rng) * s]);
            // the box, and the ribosome's body is in the way
            let inside = q[0].abs() < BOX && q[2].abs() < BOX && q[1] > -3.0 && q[1] < 5.0;
            let body = len(sub(q, [-0.6, 2.6, 0.0])) < 1.9 || len(sub(q, [0.0, -1.0, 0.0])) < 1.5;
            if inside && !body {
                *p = q;
            }
            if came.is_none() && self.phase == 0 && len(sub(*p, A_SITE)) < CAPTURE {
                came = Some(i);
            }
        }
        if let Some(i) = came {
            if self.load.get(i).copied() == Some(want) && want != b'*' {
                self.phase = 1;
                self.clock = 0.0;
                if let Some(p) = self.pos.get_mut(i) { *p = Ribosome::away(&mut self.rng); }
                if let Some(l) = self.load.get_mut(i) { *l = Ribosome::charge(&mut self.rng); }
            } else {
                self.rejected += 1;
                if let Some(p) = self.pos.get_mut(i) { *p = add(*p, [2.0, 1.0, 2.0]); }
            }
        }
        if self.phase > 0 {
            self.clock += dt;
            if self.phase == 1 && self.clock > PEPTIDYL {
                self.phase = 2;
                self.clock = 0.0;
                self.chain.push(want);
                self.beads.grow([0.0, 2.6, 0.0], [-0.3, 0.9, -0.3], 0.55, class(want));
                self.last = now;
            } else if self.phase == 2 && self.clock > SHIFT {
                self.phase = 0;
                self.clock = 0.0;
                self.at += 1;
            }
        }
        for _ in 0..2 {
            self.beads.step(&mut self.rng, dt * 0.5, [0.0, 2.6, 0.0], [-0.3, 0.9, -0.3], 0.55, 0.04);
        }
    }
    fn draw(&self, o: &mut Out) {
        let prog = match self.phase {
            2 => (self.clock / SHIFT).min(1.0),
            _ => 0.0,
        };
        o.push(self.at as f32);
        o.push(self.phase as f32);
        o.push(prog);
        o.push(class(aa(self.at)));
        o.push(class(aa(self.at + 1)));
        o.push(self.beads.p.len().min(80) as f32);
        o.at(8);
        for (p, l) in self.pos.iter().zip(&self.load) {
            o.v3(*p);
            o.push(class(*l));
        }
        o.at(300);
        SEQ.iter().for_each(|&c| o.push(base(c) as f32));
        o.at(700);
        for (p, t) in self.beads.p.iter().zip(&self.beads.tag).take(80) {
            o.v3(*p);
            o.push(*t);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let n = self.chain.len() as f32;
        let total = (SEQ.len() / 3 - 1) as f32;
        Metrics { loss: 1.0 - n / total, accuracy: (n / 24.0).min(1.0), step: n, event: pulse(now, self.last), extra: [self.rejected as f32, self.phase as f32, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Ribosome>::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_makes_insulin_by_the_code() {
        let (a, b) = super::super::s00::check::<Ribosome>(20.0);
        assert!(b.loss < a.loss);
        let mut r = Run::<Ribosome>::new();
        r.step_to(20.0, 20.0);
        eprintln!("protein {}", String::from_utf8_lossy(&r.s.chain));
        assert!(r.s.chain.len() >= 6);
        assert!(b"MALWMRLLPLLALLALWGPDPAAAFVNQ".starts_with(&r.s.chain[..r.s.chain.len().min(28)]));
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
