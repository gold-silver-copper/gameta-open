//! Scene 09 (evolution): the peppered moth. 300 moths rest on bark; each
//! carries two alleles of one gene, carbonaria: C (melanic) is dominant,
//! so CC and Cc moths are black, cc pale, each with a little individual
//! variation (0 pale, 1 black). Birds hunt by sight: a
//! bird looks at four moths and takes the one that stands out most
//! against the bark (tournament selection; the contrast is |d - bark|
//! plus the bird's noise). Each loss is made good by a birth from two
//! random survivors, one allele from each by Mendel's law (a Moran
//! process). C starts rare, 8 percent, and arises anew by mutation. The bark starts pale with lichen and goes black
//! with soot from the first second; the population follows, or not, as
//! selection and variation allow.

use super::s00::{pulse, put};
use seed::Rng;

const N: usize = 300;
/// Birds' catches a second.
const CATCH: f32 = 90.0;
const HIST: usize = 256;

#[derive(Clone, Copy)]
struct Moth {
    p: [f32; 2],
    d: f32,
    genes: [bool; 2],
}

fn shade(genes: [bool; 2], own: f32) -> f32 {
    (if genes[0] || genes[1] { 0.86 } else { 0.16 } + own).clamp(0.0, 1.0)
}

pub struct Moths {
    moths: Vec<Moth>,
    rng: Rng,
    catches: u32,
    hist: Vec<f32>,
    marks: u32,
    last: f32,
    strike: [f32; 2],
}

/// The bark's darkness at `t` seconds: lichen, then soot.
pub(crate) fn bark(t: f32) -> f32 {
    let s = ((t - 1.0) / 5.0).clamp(0.0, 1.0);
    0.15 + 0.7 * s * s * (3.0 - 2.0 * s)
}

impl Moths {
    fn fresh() -> Moths {
        let mut rng = Rng::new(1848);
        let moths = (0..N)
            .map(|_| {
                let genes = [rng.chance(0.08), rng.chance(0.08)];
                let own = rng.bipolar() * 0.07;
                Moth { p: [rng.bipolar(), rng.bipolar()], d: shade(genes, own), genes }
            })
            .collect();
        Moths { moths, rng, catches: 0, hist: Vec::new(), marks: 0, last: -10.0, strike: [9.0, 9.0] }
    }

    fn now(&self) -> f32 {
        self.catches as f32 / CATCH
    }

    fn mean(&self) -> f32 {
        self.moths.iter().map(|m| m.d).sum::<f32>() / N as f32
    }

    fn catch(&mut self) {
        let e = bark(self.now());
        let mut best = (0usize, -1.0f32);
        for _ in 0..6 {
            let i = self.rng.below(N);
            let d = self.moths.get(i).map_or(0.0, |m| m.d);
            let seen = (d - e).abs() + self.rng.unit() * 0.08;
            if seen > best.1 {
                best = (i, seen);
            }
        }
        let a = self.moths.get(self.rng.below(N)).map_or([false; 2], |m| m.genes);
        let b = self.moths.get(self.rng.below(N)).map_or([false; 2], |m| m.genes);
        let mut genes = [if self.rng.chance(0.5) { a[0] } else { a[1] }, if self.rng.chance(0.5) { b[0] } else { b[1] }];
        // carbonaria arises anew now and then (a transposon insertion)
        if self.rng.chance(0.004) {
            genes[0] = true;
        }
        let own = self.rng.bipolar() * 0.07;
        let child = Moth { p: [self.rng.bipolar(), self.rng.bipolar()], d: shade(genes, own), genes };
        if let Some(m) = self.moths.get_mut(best.0) {
            self.strike = m.p;
            *m = child;
        }
        let before = (self.mean() * 10.0).floor();
        self.catches += 1;
        if self.catches % 18 == 0 {
            self.hist.push(self.mean());
            if self.hist.len() > HIST {
                self.hist.remove(0);
            }
        }
        if (self.mean() * 10.0).floor() != before {
            self.marks += 1;
            self.last = self.now();
        }
    }
}

impl super::Sim for Moths {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) * CATCH) as u32;
        if want < self.catches {
            *self = Moths::fresh();
        }
        while self.catches < want {
            self.catch();
        }
    }
    /// 0..32 the histogram of darkness (fractions); 40 the bark; 41 the mean;
    /// 42, 43 the last catch's place; 44 seconds since it; 100 + 3i moth i
    /// (x, y in -1..1, darkness); 1100 + k the mean darkness, oldest first; 1099
    /// how many.
    fn data(&self, out: &mut [f32]) {
        let mut h = [0.0f32; 32];
        for m in &self.moths {
            if let Some(b) = h.get_mut(((m.d * 32.0) as usize).min(31)) {
                *b += 1.0 / N as f32;
            }
        }
        for (i, v) in h.iter().enumerate() {
            put(out, i, *v);
        }
        put(out, 40, bark(self.now()));
        put(out, 41, self.mean());
        put(out, 42, self.strike[0]);
        put(out, 43, self.strike[1]);
        put(out, 44, 0.0);
        for (i, m) in self.moths.iter().enumerate() {
            put(out, 100 + 3 * i, m.p[0]);
            put(out, 101 + 3 * i, m.p[1]);
            put(out, 102 + 3 * i, m.d);
        }
        put(out, 1099, self.hist.len() as f32);
        for (i, v) in self.hist.iter().enumerate() {
            put(out, 1100 + i, *v);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let e = bark(self.now());
        let mis = self.moths.iter().map(|m| (m.d - e).abs()).sum::<f32>() / N as f32;
        super::Metrics {
            loss: (mis * 1.6).min(1.0),
            accuracy: self.mean(),
            step: self.catches as f32,
            event: pulse(self.now() - self.last),
            extra: [e, self.mean(), mis, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Moths::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn selection_shifts_the_trait_deterministically() {
        let mut a = super::Moths::fresh();
        let start = a.mean();
        a.step_to(20.0, 20.0);
        eprintln!("moths mean {start} -> {} bark {}", a.mean(), super::bark(20.0));
        assert!(a.mean() > start + 0.2);
        let mut b = super::Moths::fresh();
        b.step_to(7.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
