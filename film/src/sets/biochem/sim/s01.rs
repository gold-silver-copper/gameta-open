//! Scene 01 (dna): 120 base pairs of the insulin gene breathing at body
//! temperature by the Peyrard-Bishop-Dauxois model: each pair's opening y
//! (Å) sits in a Morse well (A-T shallower and softer than G-C), neighbours
//! are held by the anharmonic stacking term, and Langevin dynamics at 310 K
//! (ps, eV, amu) gives the thermal motion. Pairs that stretch past 1.5 Å
//! open a moment: the bubbles live in A-T rich stretches.

use super::s00::{gauss, pulse, seq, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

pub const N: usize = 120;
const KT: f32 = 8.617e-5 * 310.0;
/// 300 amu in eV ps² / Å².
const MASS: f32 = 300.0 * 1.0364e-4;
const K: f32 = 0.025;
const RHO: f32 = 2.0;
const DELTA: f32 = 0.35;
const GAMMA: f32 = 0.5;
/// ps of the molecule per step, steps per film tick.
const H: f32 = 0.01;
const SUB: usize = 25;
const OPEN: f32 = 2.2;

pub struct Breathing {
    rng: Rng,
    y: Vec<f32>,
    v: Vec<f32>,
    b: Vec<u8>,
    open: Vec<bool>,
    opened: u32,
    last: f32,
    energy: f32,
}

fn morse(b: u8) -> (f32, f32) {
    // A-T (0, 3): D 0.05 eV, a 4.2/Å; G-C: 0.075 eV, 6.9/Å
    if b == 0 || b == 3 { (0.05, 4.2) } else { (0.075, 6.9) }
}

impl Breathing {
    fn forces(&self) -> (Vec<f32>, f32) {
        let mut f = vec![0.0; N];
        let mut e = 0.0;
        for i in 0..N {
            let y = self.y.get(i).copied().unwrap_or(0.0);
            let (d, a) = morse(self.b.get(i).copied().unwrap_or(0));
            let x = (-a * y).exp();
            e += d * (x - 1.0) * (x - 1.0);
            if let Some(fi) = f.get_mut(i) { *fi += 2.0 * d * a * x * (x - 1.0); }
            if let Some(&z) = self.y.get(i + 1) {
                let w = 1.0 + RHO * (-DELTA * (y + z)).exp();
                let dy = z - y;
                e += 0.5 * K * w * dy * dy;
                // dW/dy and dW/dz
                let g = 0.5 * K * dy * dy * RHO * (-DELTA) * (-DELTA * (y + z)).exp();
                if let Some(fi) = f.get_mut(i) { *fi += K * w * dy - g; }
                if let Some(fj) = f.get_mut(i + 1) { *fj += -K * w * dy - g; }
            }
        }
        (f, e)
    }
}

impl Tick for Breathing {
    const DT: f32 = 1.0 / 60.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_01);
        let b: Vec<u8> = (0..N).map(seq).collect();
        let v = (0..N).map(|_| gauss(&mut rng) * (KT / MASS).sqrt()).collect();
        Breathing { rng, y: vec![0.0; N], v, b, open: vec![false; N], opened: 0, last: -1.0, energy: 0.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let noise = (2.0 * GAMMA * KT / MASS * H).sqrt();
        for _ in 0..SUB {
            let (f, e) = self.forces();
            self.energy = e;
            for ((y, v), f) in self.y.iter_mut().zip(self.v.iter_mut()).zip(&f) {
                *v += (f / MASS - GAMMA * *v) * H + noise * gauss(&mut self.rng);
                *y += *v * H;
                // the backbone's steric wall: a pair cannot squeeze shut
                if *y < -0.6 { *y = -0.6; *v = v.abs(); }
            }
        }
        for (o, y) in self.open.iter_mut().zip(&self.y) {
            let now_open = *y > OPEN;
            if now_open && !*o {
                self.opened += 1;
                self.last = now;
            }
            *o = now_open || (*o && *y > OPEN * 0.6);
        }
    }
    fn draw(&self, o: &mut Out) {
        for i in 0..N {
            o.push(self.b.get(i).copied().unwrap_or(0) as f32);
            o.push(self.y.get(i).copied().unwrap_or(0.0));
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let open = self.open.iter().filter(|&&o| o).count() as f32;
        // loss: the thermal energy per pair above its share, in kT
        let per = self.energy / N as f32 / KT;
        Metrics { loss: per.min(4.0) / 4.0, accuracy: open / 8.0, step: self.opened as f32, event: pulse(now, self.last), extra: [open, per, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Breathing>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_breathes_and_is_deterministic() {
        let (_, m) = super::super::s00::check::<super::Breathing>(20.0);
        assert!(m.step > 0.0, "no pair ever opened");
        assert!(m.extra[1] < 3.0, "the helix melted");
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
