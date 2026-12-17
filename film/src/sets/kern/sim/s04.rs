//! Scene 04 (spaltung): a slow neutron is captured by uranium-235; the
//! compound nucleus U-236 (6.5 MeV excited, above its 5.7 MeV fission
//! barrier) wobbles along its elongation d by Langevin dynamics in the
//! liquid-drop barrier V(d) = Vb x²(2 - x²), x = d/6 fm, with friction and
//! the thermal kicks of its internal heat. Past the scission point it
//! splits into barium-140 (Z 56) and krypton-93 (Z 36) plus 2 or 3 prompt
//! neutrons of about 2 MeV; the fragments are then driven apart by their
//! Coulomb repulsion, 1.44 MeV fm Z₁Z₂/r², from 17 fm: about 170 MeV of
//! kinetic energy, the bulk of the 200 MeV a fission releases. One time
//! scale for all of it (the 10⁻²¹ s are stretched); one history is filmed,
//! the first seed whose scission comes 9 to 11 s in.

use super::s00::{pulse, put, steps};
use seed::Rng;

const DT: f32 = 1.0 / 600.0;
const VB: f32 = 5.7;
const DB: f32 = 6.0;
const DS: f32 = 9.3;
const MU: f32 = 0.1;
const GAMMA: f32 = 1.2;
const TEMP: f32 = 2.6;
const R_SCISSION: f32 = 17.0;
const Z1Z2: f32 = 56.0 * 36.0;
/// The neutron's mass on the same scale as MU (52000 MeV reduced mass).
const MN: f32 = MU * 939.6 / 52000.0;
/// Screen units a femtometre.
pub const FM: f32 = 0.135;
const T_ABS: f32 = 3.0;
const Q: f32 = 200.0;

#[derive(Clone, Copy, Default)]
struct Neutron {
    p: [f32; 3],
    v: [f32; 3],
}

pub struct Spaltung {
    rng: Rng,
    done: u32,
    d: f32,
    vd: f32,
    split: Option<f32>,
    r: f32,
    vr: f32,
    neutrons: Vec<Neutron>,
    released: f32,
    last: f32,
    seed: u64,
}

fn force(d: f32) -> f32 {
    let x = d / DB;
    // V = Vb (2x² - x⁴): -dV/dd
    -VB * (4.0 * x - 4.0 * x * x * x) / DB
}

impl Spaltung {
    fn with_seed(seed: u64) -> Spaltung {
        Spaltung { rng: Rng::new(seed), done: 0, d: 0.0, vd: 0.0, split: None, r: R_SCISSION, vr: 0.0, neutrons: Vec::new(), released: 0.0, last: -10.0, seed }
    }

    fn fresh() -> Spaltung {
        for seed in 1..400u64 {
            let mut s = Spaltung::with_seed(seed);
            while s.split.is_none() && s.time() < 11.0 {
                s.update();
            }
            if s.split.is_some_and(|t| t > 9.0) {
                return Spaltung::with_seed(seed);
            }
        }
        Spaltung::with_seed(1)
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn update(&mut self) {
        let t = self.time();
        if t >= T_ABS && self.split.is_none() {
            if self.done == (T_ABS / DT) as u32 + 1 {
                self.last = t;
                // The neutron's binding energy, 6.5 MeV, now heats the nucleus.
                self.released += 6.5;
            }
            let noise = (2.0 * GAMMA * TEMP / MU * DT).sqrt() * 1.732 * self.rng.bipolar();
            self.vd += (force(self.d) / MU - GAMMA * self.vd) * DT + noise;
            self.d += self.vd * DT;
            if self.d.abs() > DS {
                self.split = Some(t);
                self.last = t;
                let n = if self.rng.chance(0.45) { 3 } else { 2 };
                for k in 0..n {
                    let th = self.rng.unit() * std::f32::consts::TAU;
                    let ph = self.rng.bipolar();
                    let s = (1.0 - ph * ph).sqrt();
                    let v = (2.0 * 2.0 / MN).sqrt() * FM;
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    self.neutrons.push(Neutron { p: [side * 0.9, 0.0, 0.0], v: [s * th.cos() * v + side * 2.5, ph * v, s * th.sin() * v] });
                }
                self.released += 2.0 * n as f32 + 7.0;
            }
        }
        if self.split.is_some() {
            // Coulomb repulsion of the two fragments' charges.
            let a = 1.44 * Z1Z2 / (self.r * self.r) / MU;
            self.vr += a * DT;
            self.r += self.vr * DT;
            for n in self.neutrons.iter_mut() {
                for (p, v) in n.p.iter_mut().zip(n.v) {
                    *p += v * DT;
                }
            }
        }
        self.done += 1;
    }

    fn kinetic(&self) -> f32 {
        0.5 * MU * self.vr * self.vr
    }
}

impl super::Sim for Spaltung {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Spaltung::with_seed(self.seed);
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0 phase (0 neutron coming, 1 compound, 2 split); 1 elongation d (fm);
    /// 2 the heavy fragment's x, 3 the light's (units); 4 the incoming
    /// neutron's x; 5 seconds since scission; 6 since capture; 7 neutrons;
    /// 16.. neutrons, 4 each: x y z.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        let phase = if t < T_ABS { 0.0 } else if self.split.is_none() { 1.0 } else { 2.0 };
        put(out, 0, phase);
        put(out, 1, self.d.abs());
        // Fragments: the centre of mass stays put, Ba 140 and Kr 93.
        let r = if self.split.is_some() { self.r } else { self.d.abs() / DS * R_SCISSION } * FM;
        put(out, 2, -r * 93.0 / 233.0);
        put(out, 3, r * 140.0 / 233.0);
        put(out, 4, -4.0 + 1.0 * t.min(T_ABS) - 0.0);
        put(out, 5, self.split.map_or(-1.0, |s| t - s));
        put(out, 6, t - T_ABS);
        put(out, 7, self.neutrons.len() as f32);
        for (i, n) in self.neutrons.iter().enumerate() {
            put(out, 16 + i * 4, n.p[0]);
            put(out, 17 + i * 4, n.p[1]);
            put(out, 18 + i * 4, n.p[2]);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let rel = self.released + self.kinetic();
        let x = self.d / DB;
        let pot = VB * (2.0 * x * x - x * x * x * x);
        super::Metrics {
            loss: (Q - rel) / Q,
            accuracy: (rel / Q).min(1.0),
            step: self.neutrons.len() as f32 + if self.split.is_some() { 1.0 } else { 0.0 },
            event: pulse(self.time(), self.last, 4.0),
            extra: [self.kinetic(), pot, self.d.abs() / DS, self.split.unwrap_or(-1.0)],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Spaltung::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_splits_and_releases_170_mev() {
        let mut a = super::Spaltung::fresh();
        let mut b = super::Spaltung::fresh();
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        eprintln!("spaltung: seed {} {m:?}", a.seed);
        let at = m.extra[3];
        assert!(at > 9.0 && at < 11.0);
        // Nearly all the Coulomb energy, 1.44 Z1Z2/17 fm = 171 MeV, is kinetic.
        assert!(m.extra[0] > 150.0 && m.extra[0] < 172.0);
        assert!(a.neutrons.len() >= 2);
        b.step_to(7.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
