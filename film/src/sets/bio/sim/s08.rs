//! Scene 08 (oekosystem): foxes and rabbits, Lotka-Volterra as individuals.
//! Gillespie's exact stochastic algorithm on three reactions:
//!   rabbit -> 2 rabbits        rate a X (1 - X / K)
//!   rabbit + fox -> 2 foxes    rate b X Y   (the fox eats the rabbit
//!                                            nearest it, and breeds)
//!   fox -> nothing             rate c Y
//! a = c = 1 a second, b = 0.01, K = 900: the populations cycle round
//! the equilibrium (c / b, a / b) with a period near 2 pi seconds. Each
//! animal is somewhere: it wanders, is born beside its parent, and a
//! fox's prey is the rabbit closest to it.

use super::s00::{pulse, put};
use seed::Rng;

const A: f64 = 1.0;
const B: f64 = 0.01;
const C: f64 = 1.0;
const K: f64 = 900.0;
pub(crate) const SIDE: f32 = 3.6;
const HIST: usize = 256;
/// Seconds between the graph's samples.
const SAMPLE: f32 = 0.1;
const MAX: usize = 1400;

#[derive(Clone, Copy)]
struct Animal {
    p: [f32; 2],
    fox: bool,
}

pub struct Ecosystem {
    animals: Vec<Animal>,
    rng: Rng,
    time: f64,
    samples: u32,
    hist: Vec<[f32; 2]>,
    eaten: u32,
    last: f32,
}

impl Ecosystem {
    fn fresh() -> Ecosystem {
        let mut rng = Rng::new(1925);
        let mut animals = Vec::new();
        for k in 0..220 {
            animals.push(Animal { p: [rng.bipolar() * SIDE, rng.bipolar() * SIDE], fox: k < 50 });
        }
        Ecosystem { animals, rng, time: 0.0, samples: 0, hist: Vec::new(), eaten: 0, last: -10.0 }
    }

    fn counts(&self) -> (f64, f64) {
        let f = self.animals.iter().filter(|a| a.fox).count();
        ((self.animals.len() - f) as f64, f as f64)
    }

    fn pick(&mut self, fox: bool) -> Option<usize> {
        let n = self.animals.iter().filter(|a| a.fox == fox).count();
        if n == 0 {
            return None;
        }
        let k = self.rng.below(n);
        self.animals.iter().enumerate().filter(|(_, a)| a.fox == fox).nth(k).map(|(i, _)| i)
    }

    fn near(&mut self, p: [f32; 2]) -> [f32; 2] {
        let s = SIDE * 0.995;
        [(p[0] + self.rng.bipolar() * 0.15).clamp(-s, s), (p[1] + self.rng.bipolar() * 0.15).clamp(-s, s)]
    }

    /// One reaction, at its exponentially distributed time.
    fn react(&mut self) {
        let (x, y) = self.counts();
        let r = [A * x * (1.0 - x / K).max(0.0), B * x * y, C * y];
        let total = r.iter().sum::<f64>();
        if total <= 0.0 {
            self.time = f64::INFINITY;
            return;
        }
        self.time += -(f64::from(self.rng.unit()).max(1e-9)).ln() / total;
        let pick = f64::from(self.rng.unit()) * total;
        if pick < r[0] {
            if let Some(i) = self.pick(false) {
                let p = self.animals.get(i).map_or([0.0; 2], |a| a.p);
                let q = self.near(p);
                if self.animals.len() < MAX {
                    self.animals.push(Animal { p: q, fox: false });
                }
            }
        } else if pick < r[0] + r[1] {
            if let Some(f) = self.pick(true) {
                let fp = self.animals.get(f).map_or([0.0; 2], |a| a.p);
                let prey = self.animals.iter().enumerate().filter(|(_, a)| !a.fox).min_by(|a, b| {
                    let d = |p: [f32; 2]| (p[0] - fp[0]).powi(2) + (p[1] - fp[1]).powi(2);
                    d(a.1.p).total_cmp(&d(b.1.p))
                });
                if let Some((i, a)) = prey.map(|(i, a)| (i, *a)) {
                    if let Some(slot) = self.animals.get_mut(i) {
                        // The rabbit becomes the fox's cub where it was caught.
                        *slot = Animal { p: a.p, fox: true };
                    }
                    self.eaten += 1;
                }
            }
        } else if let Some(i) = self.pick(true) {
            self.animals.swap_remove(i);
        }
    }

    /// Runs reactions to `t`; animals wander a little each sample.
    fn advance(&mut self, t: f32) {
        while (self.samples as f32) * SAMPLE < t {
            let until = f64::from(self.samples as f32 * SAMPLE);
            while self.time < until {
                self.react();
            }
            let step = 0.06;
            let s = SIDE * 0.995;
            for k in 0..self.animals.len() {
                let d = [self.rng.bipolar() * step, self.rng.bipolar() * step];
                if let Some(a) = self.animals.get_mut(k) {
                    let m = if a.fox { 1.6 } else { 1.0 };
                    a.p = [(a.p[0] + d[0] * m).clamp(-s, s), (a.p[1] + d[1] * m).clamp(-s, s)];
                }
            }
            let (x, y) = self.counts();
            self.hist.push([x as f32, y as f32]);
            if self.hist.len() > HIST {
                self.hist.remove(0);
            }
            // A peak of the rabbits: the turn of the cycle.
            let n = self.hist.len();
            if n >= 7 {
                let v = |i: usize| self.hist.get(i).map_or(0.0, |h| h[0]);
                let mid = v(n - 4);
                if (n - 7..n).all(|i| v(i) <= mid) && mid > 0.0 {
                    self.last = self.samples as f32 * SAMPLE;
                }
            }
            self.samples += 1;
        }
    }
}

impl super::Sim for Ecosystem {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < (self.samples as f32 - 1.0) * SAMPLE {
            *self = Ecosystem::fresh();
        }
        self.advance(t.max(0.0));
    }
    /// The animals in a 16x16 grid of cells over -4..4 (x, z): 0..257 each
    /// cell's first animal (cell = z * 16 + x); 300 + 3i animal i in that
    /// order (x, z, 1 fox / 0 rabbit); 5000 + 2k the graph, sample k (rabbits,
    /// foxes), oldest first; 4999 the samples drawn.
    fn data(&self, out: &mut [f32]) {
        let ix = |a: &Animal| -> usize {
            let c = |x: f32| ((x + 4.0) * 2.0).floor().clamp(0.0, 15.0) as usize;
            c(a.p[1]) * 16 + c(a.p[0])
        };
        let mut order: Vec<&Animal> = self.animals.iter().collect();
        order.sort_by_key(|a| ix(a));
        let mut k = 0;
        for c in 0..=256 {
            while order.get(k).is_some_and(|a| ix(a) < c) {
                k += 1;
            }
            put(out, c, k as f32);
        }
        for (i, a) in order.iter().enumerate().take(MAX) {
            put(out, 300 + i * 3, a.p[0]);
            put(out, 301 + i * 3, a.p[1]);
            put(out, 302 + i * 3, if a.fox { 1.0 } else { 0.0 });
        }
        put(out, 4999, self.hist.len() as f32);
        for (i, h) in self.hist.iter().enumerate() {
            put(out, 5000 + 2 * i, h[0]);
            put(out, 5001 + 2 * i, h[1]);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let (x, y) = self.counts();
        let (dx, dy) = ((x - C / B) / (C / B), (y - A / B) / (A / B));
        let phase = (dy.atan2(dx) / std::f64::consts::TAU + 0.5) as f32;
        super::Metrics {
            loss: ((dx * dx + dy * dy).sqrt() as f32 * 0.6).min(1.0),
            accuracy: phase,
            step: self.eaten as f32,
            event: pulse(self.samples as f32 * SAMPLE - self.last),
            extra: [x as f32, y as f32, phase, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Ecosystem::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_populations_cycle_deterministically() {
        let mut a = super::Ecosystem::fresh();
        let (mut lo, mut hi) = (1e9f32, 0.0f32);
        for k in 1..=50 {
            a.step_to(k as f32 * 0.5, 25.0);
            let m = a.metrics();
            if k % 4 == 0 {
                eprintln!("lv t {:.1} rabbits {} foxes {}", k as f32 * 0.5, m.extra[0], m.extra[1]);
            }
            lo = lo.min(m.extra[1]);
            hi = hi.max(m.extra[1]);
        }
        assert!(lo > 3.0, "the foxes survive");
        assert!(hi > lo * 2.0, "the foxes cycle");
        let mut b = super::Ecosystem::fresh();
        b.step_to(10.0, 25.0);
        b.step_to(25.0, 25.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
