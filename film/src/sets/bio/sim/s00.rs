//! Scene 00 (titel): cleavage. A fertilised egg divides into 2, 4, 8, 16,
//! 32 cells without growing (each daughter has half its mother's volume),
//! inside the zona pellucida. The cells are soft spheres: overlapping ones
//! push apart, touching ones stick (adhesion), the zona holds them in;
//! the packing relaxes overdamped into a morula. Each cell divides about
//! two seconds after its mother did, its plane at right angles to hers.
//! Also the set's small helpers.

use seed::Rng;

/// The value at `i`, or 0 past the end.
pub(crate) fn at(v: &[f32], i: usize) -> f32 {
    v.get(i).copied().unwrap_or(0.0)
}
/// Sets `v[i]` when it exists.
pub(crate) fn put(v: &mut [f32], i: usize, x: f32) {
    if let Some(o) = v.get_mut(i) {
        *o = x;
    }
}
/// A pulse 1 at an event `dt` seconds ago, falling.
pub(crate) fn pulse(dt: f32) -> f32 {
    if dt < 0.0 { 0.0 } else { (-dt * 5.0).exp() }
}

const DT: f32 = 1.0 / 120.0;
const MAX: usize = 32;
const ZONA: f32 = 1.0;

#[derive(Clone, Copy)]
struct Cell {
    p: [f32; 3],
    r: f32,
    /// When it divides, and the axis its mother divided along.
    due: f32,
    axis: [f32; 3],
}

pub struct Cleavage {
    cells: Vec<Cell>,
    rng: Rng,
    steps: u32,
    divisions: u32,
    last: f32,
    energy: f32,
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

impl Cleavage {
    fn fresh() -> Cleavage {
        let egg = Cell { p: [0.0; 3], r: 0.82, due: 1.5, axis: [0.0, 0.0, 1.0] };
        Cleavage { cells: vec![egg], rng: Rng::new(7), steps: 0, divisions: 0, last: -10.0, energy: 0.0 }
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        // Division: volume halves, so the radius goes by 2^(-1/3).
        let mut born = Vec::new();
        let n0 = self.cells.len();
        for c in self.cells.iter_mut() {
            if now >= c.due && n0 + born.len() < MAX {
                let rand = [self.rng.bipolar(), self.rng.bipolar(), self.rng.bipolar()];
                let ax = norm(cross(c.axis, rand));
                let r = c.r * 0.793_700_5;
                let off = r * 0.45;
                let a = Cell { p: [c.p[0] + ax[0] * off, c.p[1] + ax[1] * off, c.p[2] + ax[2] * off], r, due: now + 2.0 + self.rng.unit() * 0.3, axis: ax };
                let b = Cell { p: [c.p[0] - ax[0] * off, c.p[1] - ax[1] * off, c.p[2] - ax[2] * off], r, due: now + 2.0 + self.rng.unit() * 0.3, axis: ax };
                *c = a;
                born.push(b);
                self.divisions += 1;
                self.last = now;
            }
        }
        self.cells.extend(born);
        if self.cells.len() >= MAX {
            for c in self.cells.iter_mut() {
                c.due = f32::INFINITY;
            }
        }
        // Mechanics: overdamped, force = k * overlap (repulsion), weak
        // adhesion within a contact band, and the zona's wall.
        let n = self.cells.len();
        let mut f = vec![[0.0f32; 3]; n];
        let mut energy = 0.0;
        for i in 0..n {
            for j in i + 1..n {
                let (Some(a), Some(b)) = (self.cells.get(i), self.cells.get(j)) else { continue };
                let d = [b.p[0] - a.p[0], b.p[1] - a.p[1], b.p[2] - a.p[2]];
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-5);
                let s = a.r + b.r;
                let over = s * 0.92 - l;
                let k = if over > 0.0 {
                    energy += over * over;
                    -12.0 * over
                } else if l < s * 1.1 {
                    0.6 * (-over)
                } else {
                    0.0
                };
                let u = [d[0] / l * k, d[1] / l * k, d[2] / l * k];
                if let Some(fi) = f.get_mut(i) {
                    for (x, y) in fi.iter_mut().zip(u) {
                        *x += y;
                    }
                }
                if let Some(fj) = f.get_mut(j) {
                    for (x, y) in fj.iter_mut().zip(u) {
                        *x -= y;
                    }
                }
            }
        }
        for (c, f) in self.cells.iter_mut().zip(&f) {
            let l = (c.p[0] * c.p[0] + c.p[1] * c.p[1] + c.p[2] * c.p[2]).sqrt().max(1e-5);
            let out = l + c.r * 0.9 - ZONA;
            let wall = if out > 0.0 { -20.0 * out } else { 0.0 };
            for (k, x) in c.p.iter_mut().enumerate() {
                let fk = f.get(k).copied().unwrap_or(0.0);
                *x += DT * (fk + wall * *x / l);
            }
        }
        self.energy = energy;
        self.steps += 1;
    }
}

impl super::Sim for Cleavage {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Cleavage::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0: cell count; 4 + 4i: cell i (x, y, z, r).
    fn data(&self, out: &mut [f32]) {
        put(out, 0, self.cells.len() as f32);
        for (i, c) in self.cells.iter().enumerate() {
            for (k, v) in [c.p[0], c.p[1], c.p[2], c.r].into_iter().enumerate() {
                put(out, 4 + i * 4 + k, v);
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        let now = self.steps as f32 * DT;
        let n = self.cells.len() as f32;
        super::Metrics {
            loss: (self.energy * 20.0).min(1.0) + (1.0 - n / MAX as f32) * 0.5,
            accuracy: n.log2() / 5.0,
            step: self.divisions as f32,
            event: pulse(now - self.last),
            extra: [n, self.energy, now - self.last, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Cleavage::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_cleaves_to_a_morula_deterministically() {
        let mut a = super::Cleavage::fresh();
        a.step_to(14.0, 16.0);
        assert_eq!(a.cells.len(), 32);
        assert!(a.cells.iter().all(|c| c.p.iter().all(|x| x.is_finite() && x.abs() < 1.2)));
        assert!(a.metrics().accuracy > 0.99);
        let mut b = super::Cleavage::fresh();
        b.step_to(5.0, 16.0);
        b.step_to(14.0, 16.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
