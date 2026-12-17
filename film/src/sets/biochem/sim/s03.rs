//! Scene 03 (transkription): RNA polymerase on the insulin gene. Each
//! step NTPs collide with the active site at random; only the partner of
//! the template base (strand 2) is joined, so the mRNA is the coding
//! strand's sequence with U for T. Elongation sometimes enters a pause
//! (exponential dwell), as polymerases really do. The RNA past the 8 nt
//! RNA-DNA hybrid leaves through the exit channel as a bead chain under
//! overdamped Langevin dynamics.

use super::s00::{comp, pulse, seq, Chain, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

pub const N: usize = 110;
const COLLIDE: f32 = 22.0;
const PAUSE: f32 = 0.06;
const PAUSE_S: f32 = 1.1;
const HYBRID: usize = 8;
pub const BOND: f32 = 0.6;

pub struct Polymerase {
    rng: Rng,
    /// The template position being read; the RNA's 3' end pairs here.
    pub at: usize,
    start: usize,
    pub rna: Vec<u8>,
    paused: f32,
    chain: Chain,
    last: f32,
    tries: u32,
}

pub fn x(i: f32) -> f32 {
    (i - 55.0) * 0.34
}

impl Polymerase {
    fn exit(&self) -> ([f32; 3], [f32; 3]) {
        ([x(self.at as f32 - HYBRID as f32) - 0.3, 1.6, 0.6], [-0.35, 0.8, 0.45])
    }
}

impl Tick for Polymerase {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let start = 16;
        Polymerase { rng: Rng::new(0xB10_03), at: start, start, rna: Vec::new(), paused: 0.0, chain: Chain { p: Vec::new(), tag: Vec::new() }, last: -1.0, tries: 0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        if self.paused > 0.0 {
            self.paused -= dt;
        } else if self.at + 3 < N && self.rng.chance(COLLIDE * dt) {
            let ntp = self.rng.below(4) as u8;
            self.tries += 1;
            // the template is strand 2, comp(seq): its partner is seq
            if ntp == comp(comp(seq(self.at))) {
                self.rna.push(ntp);
                self.at += 1;
                self.last = now;
                if self.rna.len() > HYBRID {
                    let (a, d) = self.exit();
                    let b = self.rna.get(self.rna.len() - HYBRID - 1).copied().unwrap_or(0);
                    self.chain.grow(a, d, BOND, b as f32);
                }
                if self.rng.chance(PAUSE) {
                    self.paused = -PAUSE_S * self.rng.unit().max(1e-4).ln();
                }
            }
        }
        let (a, d) = self.exit();
        for _ in 0..2 {
            self.chain.step(&mut self.rng, dt * 0.5, a, d, BOND, 0.04);
        }
    }
    fn draw(&self, o: &mut Out) {
        o.push(self.at as f32);
        o.push(self.start as f32);
        o.push(if self.paused > 0.0 { 1.0 } else { 0.0 });
        o.push(self.chain.p.len().min(90) as f32);
        for i in 0..N {
            o.push(seq(i) as f32);
        }
        o.at(200);
        for (p, t) in self.chain.p.iter().zip(&self.chain.tag).take(90) {
            o.v3(*p);
            o.push(*t);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let n = self.rna.len() as f32;
        let todo = (N - 3 - self.start) as f32;
        Metrics { loss: 1.0 - n / todo, accuracy: n / todo, step: n, event: pulse(now, self.last), extra: [self.paused.max(0.0), self.tries as f32, n, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Polymerase>::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_transcribes_the_coding_strand() {
        let (a, b) = super::super::s00::check::<Polymerase>(20.0);
        assert!(b.loss < a.loss);
        let mut r = Run::<Polymerase>::new();
        r.step_to(20.0, 20.0);
        assert!(r.s.rna.len() > 20);
        for (k, b) in r.s.rna.iter().enumerate() {
            assert_eq!(*b, seq(r.s.start + k));
        }
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
