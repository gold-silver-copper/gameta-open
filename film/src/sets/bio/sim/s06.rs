//! Scene 06 (schwarm): a murmuration, Reynolds' boids (1987). 900
//! starlings, each steering by what it sees within its radius only:
//! separation from the nearest, alignment with its neighbours' heading,
//! cohesion to their centre, a weak pull to the roost, and flight from the
//! falcon within its fear radius. Speeds are held between a minimum and a
//! maximum. The falcon cruises, then every five seconds dives at the
//! bird nearest to it; the flock splits around it and closes again.
//! Neighbours are found through a grid of cells one radius wide.

use super::s00::{pulse, put};
use seed::Rng;
use std::collections::HashMap;

const N: usize = 900;
const DT: f32 = 1.0 / 60.0;
const SEE: f32 = 0.7;
const NEAR: f32 = 0.22;
const FEAR: f32 = 2.2;
/// The shader's grid: 16^3 cells of 1 over -8..8.
pub(crate) const GRID: usize = 16;

type V3 = [f32; 3];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn len(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub struct Flock {
    p: Vec<V3>,
    v: Vec<V3>,
    hawk: V3,
    hawk_v: V3,
    rng: Rng,
    steps: u32,
    dives: u32,
    last: f32,
    order: f32,
    spread: f32,
}

fn cell(p: V3) -> (i32, i32, i32) {
    ((p[0] / SEE).floor() as i32, (p[1] / SEE).floor() as i32, (p[2] / SEE).floor() as i32)
}

impl Flock {
    fn fresh() -> Flock {
        let mut rng = Rng::new(1987);
        let mut p = Vec::with_capacity(N);
        let mut v = Vec::with_capacity(N);
        for _ in 0..N {
            p.push([rng.bipolar() * 2.5, rng.bipolar() * 1.0, rng.bipolar() * 1.5]);
            v.push([1.6 + rng.bipolar() * 0.3, rng.bipolar() * 0.3, rng.bipolar() * 0.6]);
        }
        Flock { p, v, hawk: [-6.0, 3.0, 2.0], hawk_v: [1.0, 0.0, 0.0], rng, steps: 0, dives: 0, last: -10.0, order: 0.0, spread: 0.0 }
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for (i, p) in self.p.iter().enumerate() {
            grid.entry(cell(*p)).or_default().push(i);
        }
        let mut acc = vec![[0.0f32; 3]; N];
        for (i, a) in acc.iter_mut().enumerate() {
            let (Some(&pi), Some(&vi)) = (self.p.get(i), self.v.get(i)) else { continue };
            let c = cell(pi);
            let (mut sep, mut ali, mut coh, mut n) = ([0.0f32; 3], [0.0f32; 3], [0.0f32; 3], 0.0);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let Some(list) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) else { continue };
                        for &j in list {
                            if j == i {
                                continue;
                            }
                            let (Some(&pj), Some(&vj)) = (self.p.get(j), self.v.get(j)) else { continue };
                            let d = sub(pj, pi);
                            let l = len(d);
                            if l < SEE {
                                ali = add(ali, vj);
                                coh = add(coh, pj);
                                n += 1.0;
                                if l < NEAR {
                                    sep = sub(sep, mul(d, (NEAR - l) / (l * NEAR + 1e-4)));
                                }
                            }
                        }
                    }
                }
            }
            let mut f = mul(sep, 6.0);
            if n > 0.0 {
                f = add(f, mul(sub(mul(ali, 1.0 / n), vi), 1.2));
                f = add(f, mul(sub(mul(coh, 1.0 / n), pi), 1.0));
            }
            // The roost pulls weakly, more beyond 4 units.
            let r = len(pi);
            f = add(f, mul(pi, -0.05 - 0.4 * (r - 4.0).max(0.0)));
            f[1] -= pi[1] * 0.15;
            let h = sub(pi, self.hawk);
            let lh = len(h);
            if lh < FEAR {
                f = add(f, mul(h, 9.0 * (FEAR - lh) / (lh * FEAR + 1e-3)));
            }
            *a = f;
        }
        for ((p, v), a) in self.p.iter_mut().zip(self.v.iter_mut()).zip(&acc) {
            *v = add(*v, mul(*a, DT));
            let s = len(*v).max(1e-4);
            let c = s.clamp(1.4, 3.0);
            *v = mul(*v, c / s);
            *p = add(*p, mul(*v, DT));
        }
        // The falcon: a dive every 5 s at the nearest bird, else it circles.
        let ph = (now + 2.0) % 5.0;
        if ph < DT {
            self.dives += 1;
            self.last = now;
        }
        let want = if ph < 1.6 {
            let near = self.p.iter().fold((9e9f32, [0.0f32; 3]), |b, p| {
                let l = len(sub(*p, self.hawk));
                if l < b.0 { (l, *p) } else { b }
            });
            mul(sub(near.1, self.hawk), 5.0 / len(sub(near.1, self.hawk)).max(1e-3))
        } else {
            let a = now * 0.4;
            let goal = [6.0 * a.cos(), 3.0, 6.0 * a.sin()];
            mul(sub(goal, self.hawk), 0.8)
        };
        self.hawk_v = add(self.hawk_v, mul(sub(want, self.hawk_v), DT * 2.5));
        self.hawk = add(self.hawk, mul(self.hawk_v, DT));
        let mean_v = self.v.iter().fold([0.0f32; 3], |s, v| add(s, mul(*v, 1.0 / len(*v).max(1e-4))));
        self.order = len(mean_v) / N as f32;
        let centre = mul(self.p.iter().fold([0.0f32; 3], |s, p| add(s, *p)), 1.0 / N as f32);
        self.spread = self.p.iter().map(|p| len(sub(*p, centre))).sum::<f32>() / N as f32;
        let _ = self.rng.unit();
        self.steps += 1;
    }
}

impl super::Sim for Flock {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Flock::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// The birds sorted into a 16^3 grid of unit cells over -8..8: 0..4097
    /// each cell's first bird (cell = (z * 16 + y) * 16 + x), 4100 + 3i
    /// bird i's position in that order, 7000 the falcon, 7004 its velocity,
    /// 7010 the flock's centre.
    fn data(&self, out: &mut [f32]) {
        let ix = |p: &V3| -> usize {
            let c = |x: f32| ((x + 8.0).floor().clamp(0.0, GRID as f32 - 1.0)) as usize;
            (c(p[2]) * GRID + c(p[1])) * GRID + c(p[0])
        };
        let mut order: Vec<usize> = (0..N).collect();
        order.sort_by_key(|&i| self.p.get(i).map_or(0, ix));
        let mut k = 0;
        for c in 0..=GRID * GRID * GRID {
            while order.get(k).and_then(|&i| self.p.get(i)).is_some_and(|p| ix(p) < c) {
                k += 1;
            }
            put(out, c, k as f32);
        }
        for (s, &i) in order.iter().enumerate() {
            for (j, x) in self.p.get(i).copied().unwrap_or_default().into_iter().enumerate() {
                put(out, 4100 + s * 3 + j, x);
            }
        }
        for (j, x) in self.hawk.into_iter().chain(self.hawk_v).enumerate() {
            put(out, 7000 + j + j / 3, x);
        }
        let centre = mul(self.p.iter().fold([0.0f32; 3], |s, p| add(s, *p)), 1.0 / N as f32);
        for (j, x) in centre.into_iter().enumerate() {
            put(out, 7010 + j, x);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let near = self.p.iter().filter(|p| len(sub(**p, self.hawk)) < FEAR).count() as f32;
        super::Metrics {
            loss: (near / 60.0).min(1.0) * 0.6 + (self.spread / 4.0).min(0.4),
            accuracy: self.order,
            step: self.dives as f32,
            event: pulse(self.steps as f32 * DT - self.last),
            extra: [self.order, self.spread, near, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Flock::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_flock_orders_itself_deterministically() {
        let mut a = super::Flock::fresh();
        a.step_to(0.1, 10.0);
        let start = a.order;
        a.step_to(8.0, 10.0);
        eprintln!("boids order {start} -> {} spread {}", a.order, a.spread);
        assert!(a.order > 0.5 && start > 0.5);
        assert!(a.p.iter().all(|p| p.iter().all(|x| x.is_finite() && x.abs() < 8.0)));
        let mut b = super::Flock::fresh();
        b.step_to(3.0, 10.0);
        b.step_to(8.0, 10.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
