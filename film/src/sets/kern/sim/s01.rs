//! Scene 01 (atomkern): calcium-40, twenty protons and twenty neutrons, as
//! a liquid drop. Each pair of nucleons feels a Morse potential (a short
//! repulsive core and the strong force's attraction at about one nucleon
//! spacing); protons also repel by Coulomb. Molecular dynamics (velocity
//! Verlet) with a weak Langevin bath keeps it jostling at a low temperature.
//! The drop starts stretched and rings; every four seconds a quadrupole
//! kick (a passing photon exciting the giant resonance) sets the surface
//! vibrating again. The quadrupole moment is measured each step.

use super::s00::{len3, pulse, put, steps, sub3};
use seed::Rng;

const N: usize = 40;
const DT: f32 = 1.0 / 400.0;
const R0: f32 = 0.34;
const ALPHA: f32 = 7.0;
const DEPTH: f32 = 1.0;
const COULOMB: f32 = 0.012;
const KICK: f32 = 2.4;

pub struct Kern {
    p: Vec<[f32; 3]>,
    v: Vec<[f32; 3]>,
    f: Vec<[f32; 3]>,
    rng: Rng,
    done: u32,
    pot: f32,
    q2: f32,
    q2_prev: f32,
    turns: u32,
    last: f32,
    kicks: u32,
}

fn proton(i: usize) -> bool {
    i % 2 == 0
}

impl Kern {
    fn fresh() -> Kern {
        let mut rng = Rng::new(40);
        let mut p: Vec<[f32; 3]> = Vec::new();
        while p.len() < N {
            let c = [rng.bipolar() * 0.8, rng.bipolar() * 1.25, rng.bipolar() * 0.8];
            let e = (c[0] / 0.8).powi(2) + (c[1] / 1.25).powi(2) + (c[2] / 0.8).powi(2);
            if e < 1.0 && p.iter().all(|q| len3(sub3(*q, c)) > 0.31) {
                p.push(c);
            }
        }
        let mut k = Kern { p, v: vec![[0.0; 3]; N], f: vec![[0.0; 3]; N], rng, done: 0, pot: 0.0, q2: 0.0, q2_prev: 0.0, turns: 0, last: -10.0, kicks: 0 };
        k.forces();
        k
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn forces(&mut self) {
        let mut pot = 0.0;
        for (i, (fi, a)) in self.f.iter_mut().zip(&self.p).enumerate() {
            *fi = [0.0; 3];
            for (j, b) in self.p.iter().enumerate() {
                if i == j {
                    continue;
                }
                let d = sub3(*a, *b);
                let r = len3(d).max(0.05);
                let e = (-ALPHA * (r - R0)).exp();
                // V = D((1 - e)^2 - 1); F = -dV/dr = -2 D α e (1 - e)
                let mut fr = -2.0 * DEPTH * ALPHA * e * (1.0 - e);
                pot += 0.5 * DEPTH * ((1.0 - e) * (1.0 - e) - 1.0);
                if proton(i) && proton(j) {
                    fr += COULOMB / (r * r);
                    pot += 0.5 * COULOMB / r;
                }
                for (o, dd) in fi.iter_mut().zip(d) {
                    *o += fr * dd / r;
                }
            }
        }
        self.pot = pot;
    }

    fn centre(&self) -> [f32; 3] {
        let mut c = [0.0; 3];
        for p in &self.p {
            for (a, b) in c.iter_mut().zip(p) {
                *a += b / N as f32;
            }
        }
        c
    }

    /// The quadrupole deformation along y: sum(2y² - x² - z²) / sum(r²).
    fn quadrupole(&self) -> f32 {
        let c = self.centre();
        let (mut q, mut r2) = (0.0, 0.0);
        for p in &self.p {
            let d = sub3(*p, c);
            q += 2.0 * d[1] * d[1] - d[0] * d[0] - d[2] * d[2];
            r2 += d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        }
        q / r2.max(1e-6)
    }

    fn update(&mut self) {
        let t = self.time();
        // The giant quadrupole resonance, excited every four seconds.
        if self.done > 0 && self.done % (4.0 / DT) as u32 == 0 {
            let c = self.centre();
            let s = if self.kicks % 2 == 0 { 1.0 } else { -1.0 };
            for (v, p) in self.v.iter_mut().zip(&self.p) {
                let d = sub3(*p, c);
                v[0] -= s * 0.5 * KICK * d[0] * 0.25;
                v[1] += s * KICK * d[1] * 0.25;
                v[2] -= s * 0.5 * KICK * d[2] * 0.25;
            }
            self.kicks += 1;
            self.last = t;
        }
        // The bath: strong at first while the drop settles, then weak.
        let gamma = if t < 1.5 { 3.0 } else { 0.3 };
        let temp = 0.02;
        let noise = (2.0 * gamma * temp * DT).sqrt() * 1.732;
        for ((p, v), f) in self.p.iter_mut().zip(self.v.iter_mut()).zip(&self.f) {
            for a in 0..3 {
                if let (Some(pa), Some(va), Some(fa)) = (p.get_mut(a), v.get_mut(a), f.get(a)) {
                    *va += 0.5 * fa * DT;
                    *pa += *va * DT;
                }
            }
        }
        self.forces();
        for (v, f) in self.v.iter_mut().zip(&self.f) {
            for a in 0..3 {
                if let (Some(va), Some(fa)) = (v.get_mut(a), f.get(a)) {
                    *va += 0.5 * fa * DT - gamma * *va * DT + noise * self.rng.bipolar();
                }
            }
        }
        let q = self.quadrupole();
        // A turning point of the vibration: the deformation's rate changes sign.
        if (q - self.q2) * (self.q2 - self.q2_prev) < 0.0 && (q - self.q2).abs() > 1e-6 {
            self.turns += 1;
            if t - self.last > 0.25 {
                self.last = t;
            }
        }
        self.q2_prev = self.q2;
        self.q2 = q;
        self.done += 1;
    }

    fn kinetic(&self) -> f32 {
        self.v.iter().map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])).sum()
    }
}

impl super::Sim for Kern {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Kern::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..160 the nucleons, 4 each: x y z, proton 1/0 (centred on 0).
    fn data(&self, out: &mut [f32]) {
        let c = self.centre();
        for (i, p) in self.p.iter().enumerate() {
            let d = sub3(*p, c);
            put(out, i * 4, d[0]);
            put(out, i * 4 + 1, d[1]);
            put(out, i * 4 + 2, d[2]);
            put(out, i * 4 + 3, if proton(i) { 1.0 } else { 0.0 });
        }
    }
    fn metrics(&self) -> super::Metrics {
        let c = self.centre();
        let rmax = self.p.iter().map(|p| len3(sub3(*p, c))).fold(0.0f32, f32::max);
        super::Metrics {
            loss: self.q2.abs() * 3.0 + self.kinetic() / N as f32,
            accuracy: (1.0 - self.q2.abs() * 3.0).clamp(0.0, 1.0),
            step: self.turns as f32,
            event: pulse(self.time(), self.last, 5.0),
            extra: [rmax, self.q2, self.pot / N as f32, self.kinetic() / N as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Kern::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_drop_holds_and_rings() {
        let mut a = super::Kern::fresh();
        let q0 = a.quadrupole();
        let mut b = super::Kern::fresh();
        for t in [1.0, 2.0, 3.0, 3.9] {
            a.step_to(t, 20.0);
            eprintln!("atomkern t {t}: {:?}", a.metrics());
        }
        // The stretched drop has relaxed toward round, and holds together.
        assert!(a.quadrupole().abs() < q0.abs());
        assert!(a.metrics().extra[0] < 1.2);
        a.step_to(20.0, 20.0);
        assert!(a.metrics().extra[0] < 1.2);
        assert!(a.metrics().step > 4.0);
        assert!(a.p.iter().flatten().all(|v| v.is_finite()));
        b.step_to(7.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
