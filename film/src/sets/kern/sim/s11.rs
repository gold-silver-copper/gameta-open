//! Scene 11 (finale): everything settles at iron. Sixty nuclei, half light
//! (hydrogen to carbon), half heavy (lead to uranium), on the curve of
//! binding energy per nucleon from the semi-empirical mass formula
//! (Weizsäcker: volume 15.75, surface 17.8, Coulomb 0.711, asymmetry 23.7,
//! pairing 11.18 MeV; Z the most stable for each A). Each step a random
//! pair of nuclei may fuse, or a nucleus split into two plus two
//! neutrons, but only if the total binding energy grows; so light ones
//! fuse up and heavy ones split down until all sit near the peak at
//! A ≈ 56-62, where neither pays. Mass number is conserved throughout.

use super::s00::{pulse, put, steps};
use seed::Rng;

const DT: f32 = 1.0 / 30.0;
const N: usize = 60;
pub const SLOTS: usize = 120;

/// The binding energy of mass number a (MeV), at its most stable Z.
pub fn binding(a: u32) -> f32 {
    if a < 2 {
        return 0.0;
    }
    let af = a as f32;
    let z = (af / (2.0 + 0.0153 * af.powf(2.0 / 3.0))).round().max(1.0);
    let n = af - z;
    let mut b = 15.75 * af - 17.8 * af.powf(2.0 / 3.0) - 0.711 * z * (z - 1.0) / af.cbrt() - 23.7 * (n - z) * (n - z) / af;
    let even = |x: f32| (x as u32) % 2 == 0;
    let pair = 11.18 / af.sqrt();
    if even(z) && even(n) {
        b += pair;
    } else if !even(z) && !even(n) {
        b -= pair;
    }
    b.max(0.0)
}

#[derive(Clone, Copy)]
struct Nucleus {
    a: u32,
    /// The A drawn, easing to a.
    shown: f32,
    born: f32,
}

pub struct Finale {
    nuc: Vec<Nucleus>,
    rng: Rng,
    done: u32,
    last: f32,
    events: u32,
    released: f32,
}

impl Finale {
    fn fresh() -> Finale {
        let mut rng = Rng::new(56);
        let nuc = (0..N)
            .map(|i| {
                let a = if i < N / 2 { [1, 2, 3, 4, 4, 4, 7, 9, 12, 12].get(rng.below(10)).copied().unwrap_or(4) } else { 200 + rng.below(39) as u32 };
                Nucleus { a, shown: a as f32, born: -10.0 }
            })
            .collect();
        Finale { nuc, rng, done: 0, last: -10.0, events: 0, released: 0.0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn total(&self) -> f32 {
        self.nuc.iter().map(|n| binding(n.a)).sum()
    }

    fn update(&mut self) {
        let t = self.time();
        // A few tries a step: fusions of a random pair, fissions of one.
        for _ in 0..2 {
            let len = self.nuc.len();
            let i = self.rng.below(len);
            let j = self.rng.below(len);
            let (Some(x), Some(y)) = (self.nuc.get(i).copied(), self.nuc.get(j).copied()) else { continue };
            if self.rng.chance(0.5) {
                if i != j {
                    let gain = binding(x.a + y.a) - binding(x.a) - binding(y.a);
                    if gain > 0.0 && self.rng.chance(0.35) {
                        let (hi, lo) = (i.max(j), i.min(j));
                        self.nuc.remove(hi);
                        self.nuc.remove(lo);
                        self.nuc.push(Nucleus { a: x.a + y.a, shown: (x.shown * x.a as f32 + y.shown * y.a as f32) / (x.a + y.a) as f32, born: t });
                        self.released += gain;
                        self.events += 1;
                        self.last = t;
                    }
                }
            } else if x.a > 8 {
                // a split near 60:40, two neutrons free
                let f = self.rng.range(0.35, 0.5);
                let a1 = ((x.a - 2) as f32 * f).round() as u32;
                let a2 = x.a - 2 - a1;
                let gain = binding(a1) + binding(a2) - binding(x.a);
                if gain > 0.0 && a1 > 0 && self.rng.chance(0.25) && self.nuc.len() + 3 <= SLOTS {
                    self.nuc.remove(i);
                    for a in [a1, a2, 1, 1] {
                        self.nuc.push(Nucleus { a, shown: x.a as f32, born: t });
                    }
                    self.released += gain;
                    self.events += 1;
                    self.last = t;
                }
            }
        }
        for n in self.nuc.iter_mut() {
            n.shown += (n.a as f32 - n.shown) * (DT * 2.5).min(1.0);
        }
        self.done += 1;
    }

    fn mean_ba(&self) -> f32 {
        let a: u32 = self.nuc.iter().map(|n| n.a).sum();
        self.total() / a.max(1) as f32
    }
}

impl super::Sim for Finale {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Finale::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0 nuclei; 1 mean B/A; 16.. nuclei, 4 each: shown A, A, seconds
    /// since made, slot jitter.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        put(out, 0, self.nuc.len().min(SLOTS) as f32);
        put(out, 1, self.mean_ba());
        for (i, n) in self.nuc.iter().take(SLOTS).enumerate() {
            let b = 16 + i * 4;
            put(out, b, n.shown);
            put(out, b + 1, n.a as f32);
            put(out, b + 2, t - n.born);
            put(out, b + 3, i as f32);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let peak = 8.79;
        let ba = self.mean_ba();
        let near = self.nuc.iter().filter(|n| (40..=100).contains(&n.a)).count() as f32 / self.nuc.len().max(1) as f32;
        super::Metrics {
            loss: (peak - ba).max(0.0),
            accuracy: near,
            step: self.events as f32,
            event: pulse(self.time(), self.last, 4.0),
            extra: [ba, self.released, self.nuc.len() as f32, near],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Finale::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn everything_settles_near_iron() {
        // The curve peaks near iron at about 8.8 MeV a nucleon.
        let best = (2..250u32).max_by(|a, b| (super::binding(*a) / *a as f32).total_cmp(&(super::binding(*b) / *b as f32))).unwrap_or(0);
        eprintln!("finale: B/A peaks at A {best}: {}", super::binding(best) / best as f32);
        assert!((50..=66).contains(&best));
        let mut a = super::Finale::fresh();
        let mut b = super::Finale::fresh();
        let mass: u32 = a.nuc.iter().map(|n| n.a).sum();
        let ba0 = a.mean_ba();
        for t in [4.0, 8.0, 12.0, 16.0, 24.0] {
            a.step_to(t, 24.0);
            eprintln!("finale t {t}: {:?}", a.metrics());
        }
        assert_eq!(a.nuc.iter().map(|n| n.a).sum::<u32>(), mass);
        assert!(a.mean_ba() > ba0);
        assert!(a.metrics().accuracy > 0.5);
        b.step_to(10.0, 24.0);
        b.step_to(24.0, 24.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
