//! Scene 02 (replikation): a replication fork on 110 pairs of the insulin
//! gene. The helicase unzips a pair at a time (Poisson steps, held back
//! when the leading polymerase falls behind); polymerases try random dNTPs
//! from an equal pool and keep only the Watson-Crick partner of the
//! template base. The leading strand grows continuously behind the fork;
//! on the lagging strand a primer is laid each time the fork has opened 14
//! more pairs, its Okazaki fragment grows backwards, and ligase seals it to
//! the one before.

use super::s00::{comp, pulse, seq, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

pub const N: usize = 110;
const HELICASE: f32 = 5.0;
const POL: f32 = 40.0;
const OKAZAKI: usize = 14;

pub struct Fork {
    rng: Rng,
    /// Pairs below `fork` are open.
    fork: usize,
    /// The leading new strand (on parental strand 2), base or -1.
    lead: Vec<i8>,
    /// The lagging new strand (on parental strand 1), base or -1.
    lag: Vec<i8>,
    /// The lagging strand's fragment numbers (primer start, then grown down).
    frag: Vec<i8>,
    /// Okazaki fragments: (start, where synthesis is now), newest last.
    frags: Vec<(usize, usize)>,
    lead_at: usize,
    tries: u32,
    wrong: u32,
    joins: u32,
    last: f32,
}

impl Tick for Fork {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        Fork { rng: Rng::new(0xB10_02), fork: 6, lead: vec![-1; N], lag: vec![-1; N], frag: vec![-1; N], frags: Vec::new(), lead_at: 0, tries: 0, wrong: 0, joins: 0, last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        // the helicase
        if self.fork < N && self.fork < self.lead_at + 6 && self.rng.chance(HELICASE * dt) {
            self.fork += 1;
        }
        // the leading polymerase: dNTPs collide, only the partner of strand 2's base (that is, strand 1's base) stays
        if self.lead_at + 1 < self.fork && self.rng.chance(POL * dt) {
            let dntp = self.rng.below(4) as u8;
            self.tries += 1;
            if dntp == comp(comp(seq(self.lead_at))) {
                if let Some(x) = self.lead.get_mut(self.lead_at) { *x = dntp as i8; }
                self.lead_at += 1;
            } else {
                self.wrong += 1;
            }
        }
        // primase: a new fragment once the fork is far enough past the last
        let newest = self.frags.last().map_or(0, |f| f.0);
        if self.fork >= newest + OKAZAKI && self.fork > 3 {
            let s = self.fork - 2;
            self.frags.push((s, s + 1));
            self.last = now;
        }
        // the lagging polymerase works on the oldest unfinished fragment, backwards
        let n = self.frags.len();
        let id = (0..n).find(|&k| {
            let floor = if k == 0 { 0 } else { self.frags.get(k - 1).map_or(0, |f| f.0 + 1) };
            self.frags.get(k).is_some_and(|f| f.1 > floor)
        });
        if let Some(k) = id {
            let floor = if k == 0 { 0 } else { self.frags.get(k - 1).map_or(0, |f| f.0 + 1) };
            if self.rng.chance(POL * dt) {
                if let Some(f) = self.frags.get_mut(k) {
                    let i = f.1 - 1;
                    let dntp = self.rng.below(4) as u8;
                    self.tries += 1;
                    if dntp == comp(seq(i)) {
                        if let Some(x) = self.lag.get_mut(i) { *x = dntp as i8; }
                        if let Some(x) = self.frag.get_mut(i) { *x = (k % 8) as i8; }
                        f.1 = i;
                        if i == floor {
                            // ligase seals the nick
                            self.joins += 1;
                            self.last = now;
                        }
                    } else {
                        self.wrong += 1;
                    }
                }
            }
        }
    }
    fn draw(&self, o: &mut Out) {
        o.push(self.fork as f32);
        o.push(self.lead_at as f32);
        o.push(self.frags.last().map_or(-1.0, |f| f.1 as f32));
        o.push(N as f32);
        for i in 0..N {
            o.push(seq(i) as f32);
            o.push(self.lead.get(i).copied().unwrap_or(-1) as f32);
            o.push(self.lag.get(i).copied().unwrap_or(-1) as f32);
            o.push(self.frag.get(i).copied().unwrap_or(-1) as f32);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        let made = self.lead.iter().chain(&self.lag).filter(|&&b| b >= 0).count() as f32 / (2 * N) as f32;
        Metrics { loss: 1.0 - made, accuracy: made, step: (self.joins + self.frags.len() as u32) as f32, event: pulse(now, self.last), extra: [self.fork as f32, self.tries as f32, self.wrong as f32, self.joins as f32] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Fork>::new())
}

#[cfg(test)]
mod tests {
    use super::super::s00::{comp, seq, Run};
    use super::*;

    #[test]
    fn it_copies_by_the_pairing_rules() {
        let (a, b) = super::super::s00::check::<Fork>(20.0);
        assert!(b.loss < a.loss * 0.6);
        let mut r = Run::<Fork>::new();
        r.step_to(20.0, 20.0);
        for i in 0..N {
            if r.s.lead[i] >= 0 { assert_eq!(r.s.lead[i] as u8, seq(i)); }
            if r.s.lag[i] >= 0 { assert_eq!(r.s.lag[i] as u8, comp(seq(i))); }
        }
        assert!(r.s.joins >= 2, "no Okazaki fragment was sealed");
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
