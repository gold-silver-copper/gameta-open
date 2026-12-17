//! Numbers for the tests: the same sequence for the same seed, so a failure names its case.
//! Shared by the crate's own unit tests (`src/lib.rs` names this file) and the tests in `tests/`.

#![allow(dead_code)]

use glam::{DQuat, DVec3};

/// A sequence of well-mixed numbers from a seed (SplitMix64).
pub struct Seq(pub u64);

impl Seq {
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// In [lo, hi).
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// One of 0..n.
    pub fn below(&mut self, n: usize) -> usize {
        (self.bits() % n.max(1) as u64) as usize
    }

    /// A point of the cube of half side `r` about the origin.
    pub fn point(&mut self, r: f64) -> DVec3 {
        DVec3::new(self.range(-r, r), self.range(-r, r), self.range(-r, r))
    }

    /// A unit vector, any direction as likely as another.
    pub fn dir(&mut self) -> DVec3 {
        loop {
            let v = self.point(1.0);
            let l = v.length();
            if l > 0.1 && l <= 1.0 {
                return v / l;
            }
        }
    }

    /// Any rotation.
    pub fn turn(&mut self) -> DQuat {
        DQuat::from_axis_angle(self.dir(), self.range(-3.1, 3.1))
    }
}
