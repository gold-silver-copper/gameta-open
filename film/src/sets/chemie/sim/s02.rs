//! Scene 02 (bindung): two hydrogen atoms on the Morse potential of H2
//! (De = 4.746 eV, a = 1.942 per angstrom, re = 0.741 angstrom, reduced
//! mass 0.504 u), integrated by velocity Verlet in femtoseconds. They meet,
//! fall into the well and vibrate; a weak friction stands for the third
//! body that must carry the bond energy away, so the vibration settles.
//!
//! Data: 0 r (angstrom), 1 total energy (eV), 2 kinetic energy, 3 the
//! overlap integral S of the two 1s orbitals, 4 the time, 5 vibrations.

use super::s00::{pulse, put};

const DE: f32 = 4.746;
const A: f32 = 1.942;
const RE: f32 = 0.741;
const MU: f32 = 0.504;
/// eV / (angstrom u) in angstrom / fs^2.
const ACC: f32 = 9.648e-3;
/// Femtoseconds a screen second, and the step.
const FS: f32 = 5.0;
const DT: f32 = 0.02;
/// The friction (per fs): the third body's share.
const GAMMA: f32 = 0.012;

pub fn morse(r: f32) -> f32 {
    let e = 1.0 - (-A * (r - RE)).exp();
    DE * e * e - DE
}
fn force(r: f32) -> f32 {
    let x = (-A * (r - RE)).exp();
    -2.0 * DE * A * (1.0 - x) * x
}

pub struct Bond {
    t: f32,
    r: f32,
    v: f32,
    vib: f32,
    last: f32,
}

impl Bond {
    fn fresh() -> Bond {
        Bond { t: 0.0, r: 4.2, v: -0.09, vib: 0.0, last: -10.0 }
    }
    fn energy(&self) -> (f32, f32) {
        let ek = 0.5 * MU * self.v * self.v / ACC;
        (ek + morse(self.r), ek)
    }
}

impl super::Sim for Bond {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Bond::fresh();
        }
        while self.t + DT / FS <= t {
            let v0 = self.v;
            self.v += 0.5 * DT * force(self.r) / MU * ACC;
            self.r += DT * self.v;
            self.v += 0.5 * DT * force(self.r) / MU * ACC;
            // friction only once bound
            if self.energy().0 < 0.0 || self.r < 2.0 {
                self.v *= 1.0 - GAMMA * DT;
            }
            // the inner turning point: one vibration
            if v0 < 0.0 && self.v >= 0.0 {
                self.vib += 1.0;
                self.last = self.t;
            }
            self.t += DT / FS;
        }
    }
    fn data(&self, out: &mut [f32]) {
        let (e, ek) = self.energy();
        let rb = self.r / 0.529;
        let s = (-rb).exp() * (1.0 + rb + rb * rb / 3.0);
        for (i, v) in [self.r, e, ek, s, self.t, self.vib].iter().enumerate() {
            put(out, i, *v);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let (e, ek) = self.energy();
        let rb = self.r / 0.529;
        let s = (-rb).exp() * (1.0 + rb + rb * rb / 3.0);
        super::Metrics {
            loss: ((e + DE) / DE).clamp(0.0, 1.5),
            accuracy: s.clamp(0.0, 1.0),
            step: self.vib,
            event: pulse(self.t - self.last),
            extra: [self.r, e, ek, s],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Bond::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
