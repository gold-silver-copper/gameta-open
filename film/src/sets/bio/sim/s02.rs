//! Scene 02 (mitose): mitosis as mechanics. Prophase: chromatin condenses
//! (condensin, first order) and kinesin-5 pushes the two spindle poles
//! apart. Prometaphase: the nuclear envelope breaks down and microtubules
//! search and capture kinetochores (a capture rate each). Each captured
//! kinetochore is pulled to its pole, the polar ejection force pushes the
//! arms away from both poles; the forces balance at the equator
//! (congression). The spindle checkpoint holds until every pair is
//! bi-oriented and on the plate; then separase cuts cohesin and the
//! chromatids walk to the poles (anaphase A) while the poles part
//! (anaphase B). The actomyosin ring then contracts against the cortex
//! (overdamped) and pinches the cell in two.

use super::s00::{pulse, put};
use seed::Rng;

const DT: f32 = 1.0 / 120.0;
const PAIRS: usize = 6;
const R: f32 = 1.45;

#[derive(Clone, Copy)]
struct Pair {
    p: [f32; 3],
    /// Captured kinetochores: towards the -x pole, the +x pole.
    caught: [bool; 2],
    /// After anaphase: each chromatid's own x.
    xs: [f32; 2],
    tilt: f32,
}

pub struct Mitosis {
    pairs: [Pair; PAIRS],
    cond: f32,
    pole: f32,
    envelope: f32,
    anaphase: Option<f32>,
    rho: f32,
    lobe: f32,
    rng: Rng,
    steps: u32,
    events: u32,
    last: f32,
}

impl Mitosis {
    fn fresh() -> Mitosis {
        let mut rng = Rng::new(22);
        let mut pairs = [Pair { p: [0.0; 3], caught: [false; 2], xs: [0.0; 2], tilt: 0.0 }; PAIRS];
        for q in pairs.iter_mut() {
            q.p = [rng.bipolar() * 0.45, rng.bipolar() * 0.45, rng.bipolar() * 0.3];
            q.tilt = rng.bipolar() * 1.5;
        }
        Mitosis { pairs, cond: 0.05, pole: 0.15, envelope: 1.0, anaphase: None, rho: R, lobe: 0.0, rng, steps: 0, events: 0, last: -10.0 }
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        // Condensation and pole separation by kinesin-5.
        self.cond += DT * 0.5 * (1.0 - self.cond);
        let target = if self.anaphase.is_some() { 1.35 } else { 1.05 };
        self.pole += DT * 0.5 * (target - self.pole).max(0.0);
        if self.cond > 0.6 {
            self.envelope = (self.envelope - DT * 0.6).max(0.0);
        }
        match self.anaphase {
            None => {
                let mut ready = true;
                for i in 0..PAIRS {
                    let Some(q) = self.pairs.get_mut(i) else { continue };
                    if self.envelope < 0.5 {
                        for c in q.caught.iter_mut() {
                            if !*c && self.rng.chance(1.0 * DT) {
                                *c = true;
                                self.events += 1;
                                self.last = now;
                            }
                        }
                    }
                    // Forces along the spindle: kinetochore pull to each
                    // captured pole, polar ejection away from both.
                    let x = q.p[0];
                    let da = (x + self.pole).max(0.05);
                    let db = (self.pole - x).max(0.05);
                    let pull = if q.caught[0] { -0.6 } else { 0.0 } + if q.caught[1] { 0.6 } else { 0.0 };
                    let eject = 0.4 / (da * da) - 0.4 / (db * db);
                    q.p[0] += DT * (pull + eject).clamp(-2.0, 2.0) * 0.8;
                    q.p[0] = q.p[0].clamp(-self.pole + 0.1, self.pole - 0.1);
                    if !(q.caught[0] && q.caught[1] && q.p[0].abs() < 0.06) {
                        ready = false;
                    }
                }
                // On the plate the pairs spread out radially (they repel).
                for i in 0..PAIRS {
                    let mut f = [0.0f32; 2];
                    let Some(pi) = self.pairs.get(i).map(|q| q.p) else { continue };
                    for (j, o) in self.pairs.iter().enumerate() {
                        if i == j {
                            continue;
                        }
                        let d = [pi[1] - o.p[1], pi[2] - o.p[2]];
                        let l2 = d[0] * d[0] + d[1] * d[1] + 0.01;
                        f[0] += d[0] / l2 * 0.03;
                        f[1] += d[1] / l2 * 0.03;
                    }
                    if let Some(q) = self.pairs.get_mut(i) {
                        let r = (q.p[1] * q.p[1] + q.p[2] * q.p[2]).sqrt().max(1e-3);
                        let back = if r > 0.75 { -(r - 0.75) * 2.0 } else { 0.0 };
                        q.p[1] += DT * (f[0] + back * q.p[1] / r);
                        q.p[2] += DT * (f[1] + back * q.p[2] / r);
                        q.xs = [q.p[0], q.p[0]];
                    }
                }
                if ready && self.cond > 0.9 {
                    self.anaphase = Some(now);
                    self.events += 1;
                    self.last = now;
                }
            }
            Some(t0) => {
                // Anaphase A: each chromatid walks to its pole.
                for q in self.pairs.iter_mut() {
                    q.xs[0] = (q.xs[0] - DT * 0.45).max(-self.pole + 0.22);
                    q.xs[1] = (q.xs[1] + DT * 0.45).min(self.pole - 0.22);
                }
                self.lobe = (self.lobe + DT * 0.3).min(0.6);
                // The ring: myosin tension against the cortex's resistance.
                if now - t0 > 1.5 && self.rho > 0.02 {
                    let myo = 0.9;
                    let cortex = 0.25 * (R - self.rho) / R;
                    self.rho = (self.rho - DT * (myo - cortex) * 0.5).max(0.02);
                    if self.rho <= 0.02 {
                        self.events += 1;
                        self.last = now;
                    }
                }
            }
        }
        self.steps += 1;
    }

    fn progress(&self) -> f32 {
        let caught = self.pairs.iter().map(|q| q.caught.iter().filter(|c| **c).count()).sum::<usize>() as f32 / (2 * PAIRS) as f32;
        match self.anaphase {
            None => 0.25 * self.cond + 0.35 * caught,
            Some(_) => 0.6 + 0.4 * (1.0 - self.rho / R),
        }
    }
}

impl super::Sim for Mitosis {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Mitosis::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0 pole x; 1 ring radius; 2 lobe offset; 3 condensation; 4
    /// anaphase (0/1); 5 nuclear envelope; 16 + 8k chromatid k (pair k/2,
    /// side k%2): x, y, z, tilt, captured, 0, 0, 0.
    fn data(&self, out: &mut [f32]) {
        let head = [self.pole, self.rho, self.lobe, self.cond, if self.anaphase.is_some() { 1.0 } else { 0.0 }, self.envelope];
        for (k, v) in head.into_iter().enumerate() {
            put(out, k, v);
        }
        for (i, q) in self.pairs.iter().enumerate() {
            for s in 0..2 {
                let b = 16 + (i * 2 + s) * 8;
                let x = q.xs.get(s).copied().unwrap_or(0.0);
                let sep = if self.anaphase.is_some() { 0.0 } else if s == 0 { -0.035 } else { 0.035 };
                let caught = q.caught.get(s).copied().unwrap_or(false);
                for (k, v) in [x + sep, q.p[1], q.p[2], q.tilt, if caught { 1.0 } else { 0.0 }].into_iter().enumerate() {
                    put(out, b + k, v);
                }
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        let now = self.steps as f32 * DT;
        let off = self.pairs.iter().map(|q| q.p[0].abs() + q.caught.iter().filter(|c| !**c).count() as f32 * 0.3).sum::<f32>() / PAIRS as f32;
        let loss = if self.anaphase.is_some() { self.rho / R } else { off.min(1.0) };
        super::Metrics {
            loss,
            accuracy: self.progress(),
            step: self.events as f32,
            event: pulse(now - self.last),
            extra: [self.cond, self.rho, self.pole, if self.anaphase.is_some() { 1.0 } else { 0.0 }],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Mitosis::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_divides_deterministically() {
        let mut a = super::Mitosis::fresh();
        a.step_to(19.0, 20.0);
        eprintln!("anaphase {:?} rho {}", a.anaphase, a.rho);
        assert!(a.anaphase.is_some_and(|t| t < 13.0));
        assert!(a.rho < 0.3);
        let mut b = super::Mitosis::fresh();
        b.step_to(7.0, 20.0);
        b.step_to(19.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
