//! Scene 11 (finale): from one cell to an organism. A cell divides
//! (doubling time 1.4 s) inside a growing body, a fish's outline. Cells
//! are soft spheres: they push apart where they overlap, stick where they
//! touch, and the body's skin holds them in; packed, they settle as the
//! elastic energy drains away. Each reads a morphogen made at the head
//! (exponential decay along the body, length 0.9) and takes a fate by
//! Wolpert's thresholds (the French flag): head, trunk, tail.

use super::s00::{pulse, put};
use seed::Rng;
use std::collections::HashMap;

const DT: f32 = 1.0 / 60.0;
const MAX: usize = 560;
const R: f32 = 0.085;
const DOUBLING: f32 = 1.4;
/// The shader's grid: 16^3 cells 0.3 wide over -2.4..2.4.
pub(crate) const GRID: usize = 16;

type V3 = [f32; 3];

/// The body's signed distance, at growth `s` (0..1 of full size).
pub(crate) fn body(p: V3, s: f32) -> f32 {
    let k = 0.3 + 0.7 * s;
    let q = [p[0] / k, p[1] / k, p[2] / k];
    let e = ((q[0] / 1.5).powi(2) + (q[1] / 0.55).powi(2) + (q[2] / 0.34).powi(2)).sqrt();
    let trunk = (e - 1.0) * 0.34;
    // The tail fin: a wedge behind the trunk, thin in z.
    let tx = -q[0] - 1.25;
    let fin = (q[1].abs() - (0.12 + tx * 0.8)).max(-tx).max(tx - 0.7).max(q[2].abs() - 0.07);
    trunk.min(fin) * k
}

fn grow(t: f32) -> f32 {
    (t / 12.0).clamp(0.0, 1.0)
}

pub struct Embryo {
    p: Vec<V3>,
    due: Vec<f32>,
    rng: Rng,
    steps: u32,
    divisions: u32,
    last: f32,
    energy: f32,
}

impl Embryo {
    fn fresh() -> Embryo {
        Embryo { p: vec![[0.0; 3]], due: vec![0.8], rng: Rng::new(1924), steps: 0, divisions: 0, last: -10.0, energy: 0.0 }
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        let s = grow(now);
        let n0 = self.p.len();
        for i in 0..n0 {
            if self.p.len() >= MAX {
                break;
            }
            if self.due.get(i).is_some_and(|d| now >= *d) {
                let a = [self.rng.bipolar(), self.rng.bipolar(), self.rng.bipolar()];
                let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-3);
                let Some(p) = self.p.get(i).copied() else { continue };
                let q = [p[0] + a[0] / l * R * 0.6, p[1] + a[1] / l * R * 0.6, p[2] + a[2] / l * R * 0.6];
                self.p.push(q);
                let next = DOUBLING * (0.8 + 0.4 * self.rng.unit());
                self.due.push(now + next);
                if let Some(d) = self.due.get_mut(i) {
                    *d = now + DOUBLING * (0.8 + 0.4 * self.rng.unit());
                }
                self.divisions += 1;
                self.last = now;
            }
        }
        let n = self.p.len();
        let cell = |p: V3| ((p[0] / (2.0 * R)).floor() as i32, (p[1] / (2.0 * R)).floor() as i32, (p[2] / (2.0 * R)).floor() as i32);
        let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for (i, p) in self.p.iter().enumerate() {
            grid.entry(cell(*p)).or_default().push(i);
        }
        let mut f = vec![[0.0f32; 3]; n];
        let mut energy = 0.0;
        for (i, fi) in f.iter_mut().enumerate() {
            let Some(pi) = self.p.get(i).copied() else { continue };
            let c = cell(pi);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let Some(list) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) else { continue };
                        for &j in list {
                            let Some(pj) = self.p.get(j).copied() else { continue };
                            if j == i {
                                continue;
                            }
                            let d = [pj[0] - pi[0], pj[1] - pi[1], pj[2] - pi[2]];
                            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-5);
                            let over = 2.0 * R - l;
                            let k = if over > 0.0 {
                                energy += over * over * 0.5;
                                -30.0 * over
                            } else if l < 2.4 * R {
                                3.0 * -over
                            } else {
                                0.0
                            };
                            for (x, y) in fi.iter_mut().zip(d) {
                                *x += y / l * k;
                            }
                        }
                    }
                }
            }
            // The skin: pushed back in along the body's gradient.
            let b = body(pi, s) + R * 0.8;
            if b > 0.0 {
                let e = 0.01;
                let g = [
                    body([pi[0] + e, pi[1], pi[2]], s) - body([pi[0] - e, pi[1], pi[2]], s),
                    body([pi[0], pi[1] + e, pi[2]], s) - body([pi[0], pi[1] - e, pi[2]], s),
                    body([pi[0], pi[1], pi[2] + e], s) - body([pi[0], pi[1], pi[2] - e], s),
                ];
                let gl = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-6);
                for (x, y) in fi.iter_mut().zip(g) {
                    *x -= 40.0 * b * y / gl;
                }
                energy += b * b;
            }
        }
        for (p, f) in self.p.iter_mut().zip(&f) {
            for (x, y) in p.iter_mut().zip(f) {
                *x += DT * y.clamp(-8.0, 8.0) * 0.5;
            }
        }
        self.energy = energy;
        self.steps += 1;
    }

    /// The morphogen from the head (x = +1.5 of the grown body) and the fate.
    fn fate(&self, p: V3) -> f32 {
        let k = 0.3 + 0.7 * grow(self.steps as f32 * DT);
        let c = (-(1.5 - p[0] / k) / 0.9).exp();
        if c > 0.45 { 0.0 } else if c > 0.12 { 1.0 } else { 2.0 }
    }
}

impl super::Sim for Embryo {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Embryo::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// The cells in a 16^3 grid of 0.3 cells over -2.4..2.4: 0..4097 each
    /// grid cell's first (cell = (z * 16 + y) * 16 + x); 4100 + 4i cell i
    /// in that order (x, y, z, fate 0 head 1 trunk 2 tail); 6500 growth.
    fn data(&self, out: &mut [f32]) {
        let ix = |p: &V3| -> usize {
            let c = |x: f32| ((x + 2.4) / 0.3).floor().clamp(0.0, GRID as f32 - 1.0) as usize;
            (c(p[2]) * GRID + c(p[1])) * GRID + c(p[0])
        };
        let mut order: Vec<&V3> = self.p.iter().collect();
        order.sort_by_key(|p| ix(p));
        let mut k = 0;
        for c in 0..=GRID * GRID * GRID {
            while order.get(k).is_some_and(|p| ix(p) < c) {
                k += 1;
            }
            put(out, c, k as f32);
        }
        for (i, p) in order.iter().enumerate() {
            for (j, v) in [p[0], p[1], p[2], self.fate(**p)].into_iter().enumerate() {
                put(out, 4100 + i * 4 + j, v);
            }
        }
        put(out, 6500, grow(self.steps as f32 * DT));
    }
    fn metrics(&self) -> super::Metrics {
        let n = self.p.len() as f32;
        super::Metrics {
            loss: (self.energy / n.max(1.0) * 150.0).min(1.0),
            accuracy: n / MAX as f32,
            step: self.divisions as f32,
            event: pulse(self.steps as f32 * DT - self.last),
            extra: [n, self.energy, grow(self.steps as f32 * DT), 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Embryo::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_grows_and_settles_deterministically() {
        let mut a = super::Embryo::fresh();
        a.step_to(16.0, 24.0);
        let mid = a.metrics().loss;
        a.step_to(22.0, 24.0);
        let m = a.metrics();
        eprintln!("embryo n {} loss {mid} -> {} energy {}", m.extra[0], m.loss, m.extra[1]);
        assert!(a.p.len() >= 500);
        assert!(m.loss < mid);
        assert!(a.p.iter().all(|p| p.iter().all(|x| x.is_finite() && x.abs() < 2.4)));
        let mut b = super::Embryo::fresh();
        b.step_to(9.0, 24.0);
        b.step_to(22.0, 24.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
