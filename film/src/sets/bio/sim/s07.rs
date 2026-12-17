//! Scene 07 (wachstum): Turing patterns. Gray-Scott reaction-diffusion,
//!   dA/dt = Da lap A - A B^2 + f (1 - A),   dB/dt = Db lap B + A B^2 - (k + f) B
//! with Da = 1, Db = 0.5, on a 128 x 64 grid wrapped round an animal's
//! body (128 around, 64 head to tail). Feed f and kill k change along the
//! body, so the head grows spots, the tail labyrinth stripes, as in a
//! leopard's head and a zebrafish's flank. The pattern is counted (its
//! patches, by flood fill): each new patch is a spot dividing.

use super::s00::{at, pulse, put};
use seed::Rng;

pub(crate) const W: usize = 128;
pub(crate) const H: usize = 64;
/// Iterations a screen second.
const RATE: f32 = 450.0;

pub struct Turing {
    a: Vec<f32>,
    b: Vec<f32>,
    steps: u32,
    change: f32,
    patches: u32,
    splits: u32,
    last: f32,
}

fn fk(j: usize) -> (f32, f32) {
    let s = j as f32 / (H - 1) as f32;
    (0.026 + 0.03 * s, 0.061 + 0.0005 * s)
}

impl Turing {
    fn fresh() -> Turing {
        let mut rng = Rng::new(1952);
        let mut a = vec![1.0; W * H];
        let mut b = vec![0.0; W * H];
        for _ in 0..60 {
            let (ci, cj) = (rng.below(W), rng.below(H));
            for dj in 0..3 {
                for di in 0..3 {
                    let c = ((cj + dj) % H) * W + (ci + di) % W;
                    put(&mut a, c, 0.5);
                    put(&mut b, c, 0.25 + rng.unit() * 0.1);
                }
            }
        }
        Turing { a, b, steps: 0, change: 1.0, patches: 0, splits: 0, last: -10.0 }
    }

    fn lap(v: &[f32], i: usize, j: usize) -> f32 {
        let l = (i + W - 1) % W;
        let r = (i + 1) % W;
        let u = j.saturating_sub(1);
        let d = (j + 1).min(H - 1);
        let c = at(v, j * W + i);
        0.2 * (at(v, j * W + l) + at(v, j * W + r) + at(v, u * W + i) + at(v, d * W + i))
            + 0.05 * (at(v, u * W + l) + at(v, u * W + r) + at(v, d * W + l) + at(v, d * W + r))
            - c
    }

    fn tick(&mut self) {
        let (a0, b0) = (self.a.clone(), self.b.clone());
        let mut change = 0.0;
        for j in 0..H {
            let (f, k) = fk(j);
            for i in 0..W {
                let c = j * W + i;
                let (a, b) = (at(&a0, c), at(&b0, c));
                let r = a * b * b;
                let na = a + Turing::lap(&a0, i, j) - r + f * (1.0 - a);
                let nb = b + 0.5 * Turing::lap(&b0, i, j) + r - (k + f) * b;
                change += (nb - b).abs();
                put(&mut self.a, c, na.clamp(0.0, 1.0));
                put(&mut self.b, c, nb.clamp(0.0, 1.0));
            }
        }
        self.change = change / (W * H) as f32;
        self.steps += 1;
        if self.steps % 60 == 0 {
            let n = self.count();
            if n > self.patches && self.patches > 0 {
                self.splits += n - self.patches;
                self.last = self.steps as f32 / RATE;
            }
            self.patches = n;
        }
    }

    /// The patches of B > 0.2 (4-connected, wrapping round).
    fn count(&self) -> u32 {
        let mut seen = vec![false; W * H];
        let mut n = 0;
        let mut stack = Vec::new();
        for s in 0..W * H {
            if seen.get(s).copied().unwrap_or(true) || at(&self.b, s) < 0.2 {
                continue;
            }
            n += 1;
            stack.push(s);
            while let Some(c) = stack.pop() {
                match seen.get_mut(c) {
                    Some(x) if !*x => *x = true,
                    _ => continue,
                }
                if at(&self.b, c) < 0.2 {
                    continue;
                }
                let (i, j) = (c % W, c / W);
                stack.push(j * W + (i + 1) % W);
                stack.push(j * W + (i + W - 1) % W);
                if j > 0 {
                    stack.push(c - W);
                }
                if j + 1 < H {
                    stack.push(c + W);
                }
            }
        }
        n
    }
}

impl super::Sim for Turing {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) * RATE) as u32;
        if want < self.steps {
            *self = Turing::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0..8192 B on the 128 (around) x 64 (head to tail) grid, row by row.
    fn data(&self, out: &mut [f32]) {
        for (i, v) in self.b.iter().enumerate() {
            put(out, i, *v);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let cover = self.b.iter().filter(|b| **b > 0.2).count() as f32 / (W * H) as f32;
        super::Metrics {
            loss: (self.change * 400.0).min(1.0),
            accuracy: (cover * 3.0).min(1.0),
            step: self.splits as f32,
            event: pulse(self.steps as f32 / RATE - self.last),
            extra: [self.patches as f32, cover, self.change, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Turing::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn a_pattern_grows_deterministically() {
        let mut a = super::Turing::fresh();
        a.step_to(1.0, 20.0);
        let early = a.metrics().extra[1];
        a.step_to(8.0, 20.0);
        let m = a.metrics();
        eprintln!("turing cover {early} -> {} patches {} splits {} change {}", m.extra[1], m.extra[0], a.splits, m.extra[2]);
        assert!(m.extra[1] > early);
        assert!(a.b.iter().all(|x| x.is_finite()));
        let mut b = super::Turing::fresh();
        b.step_to(3.0, 20.0);
        b.step_to(8.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
