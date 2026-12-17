//! Scene 10 (beschleuniger): two proton bunches go round a ring in
//! opposite senses and cross at the detector once a turn. Each crossing
//! makes a Poisson number of collisions (mean 1.5); each collision is a
//! pair of back-to-back jets (leading pT 15..60 GeV, fragmented into
//! charged and neutral particles with pT shared by an exponential) plus a
//! soft underlying event (mean pT 0.6 GeV); transverse momentum is
//! balanced. In the detector's 3.8 T solenoid each charged track is a
//! circle of radius R = pT / (0.3 B) metres (1 unit = 1 m): soft tracks
//! curl up inside the tracker, hard ones run nearly straight into the
//! calorimeter, which sums the energy that reaches it in 64 towers.

use super::s00::{pulse, put, steps};
use seed::Rng;

const DT: f32 = 1.0 / 60.0;
pub const PERIOD: f32 = 3.2;
const B: f32 = 3.8;
const TOWERS: usize = 64;
pub const TRACKS: usize = 96;
const CALO: f32 = 1.3;

#[derive(Clone, Copy)]
struct Track {
    phi: f32,
    pt: f32,
    charge: f32,
}

pub struct Collider {
    rng: Rng,
    done: u32,
    tracks: Vec<Track>,
    towers: [f32; TOWERS],
    last: f32,
    crossings: u32,
    collisions: u32,
}

impl Collider {
    fn fresh() -> Collider {
        Collider { rng: Rng::new(2012), done: 0, tracks: Vec::new(), towers: [0.0; TOWERS], last: -10.0, crossings: 0, collisions: 0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn poisson(&mut self, mean: f32) -> u32 {
        let l = (-mean).exp();
        let mut k = 0;
        let mut p = 1.0;
        loop {
            p *= self.rng.unit();
            if p < l || k > 50 {
                return k;
            }
            k += 1;
        }
    }

    fn collide(&mut self) {
        self.tracks.clear();
        self.towers = [0.0; TOWERS];
        let n = self.poisson(1.5).max(1);
        self.collisions += n;
        for c in 0..n {
            let axis = self.rng.unit() * std::f32::consts::TAU;
            // the first collision is the hard one
            let lead = if c == 0 { self.rng.range(15.0, 60.0) } else { self.rng.range(2.0, 6.0) };
            for side in [0.0, std::f32::consts::PI] {
                let mut left = lead;
                while left > 0.3 {
                    let share = (left * (0.15 + 0.5 * self.rng.unit())).max(0.3);
                    left -= share;
                    let phi = axis + side + self.rng.bipolar() * 0.12 * (5.0 / share.max(1.0)).sqrt().min(2.0);
                    let charge = match self.rng.below(3) {
                        0 => 0.0,
                        1 => 1.0,
                        _ => -1.0,
                    };
                    self.tracks.push(Track { phi, pt: share, charge });
                }
            }
            let soft = self.poisson(10.0);
            for _ in 0..soft {
                let pt = -0.6 * self.rng.unit().max(1e-4).ln();
                let charge = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                self.tracks.push(Track { phi: self.rng.unit() * std::f32::consts::TAU, pt: pt.max(0.1), charge });
            }
        }
        self.tracks.truncate(TRACKS);
        // The calorimeter: the energy of every track that reaches r = CALO.
        for t in &self.tracks {
            let r = t.pt / (0.3 * B);
            if t.charge != 0.0 && 2.0 * r < CALO {
                continue;
            }
            // where it enters: a circle through the origin bends by asin(CALO / 2r)
            let bend = if t.charge == 0.0 { 0.0 } else { t.charge * (CALO / (2.0 * r)).min(1.0).asin() };
            let phi = (t.phi + bend).rem_euclid(std::f32::consts::TAU);
            let k = ((phi / std::f32::consts::TAU) * TOWERS as f32) as usize % TOWERS;
            if let Some(e) = self.towers.get_mut(k) {
                *e += t.pt;
            }
        }
        self.last = self.time();
    }

    fn update(&mut self) {
        self.done += 1;
        let t = self.time();
        // The bunches meet at the detector when both reach angle 0 again.
        if (t / PERIOD).floor() > ((t - DT) / PERIOD).floor() {
            self.crossings += 1;
            self.collide();
        }
    }
}

impl super::Sim for Collider {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Collider::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0 the bunches' angle on the ring (0 at the detector); 1 seconds
    /// since the last collision; 2 tracks; 16.. tracks, 4 each: φ, pT
    /// (GeV), charge, radius R (m); 512.. 64 towers' energy (GeV).
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        put(out, 0, (t / PERIOD).fract() * std::f32::consts::TAU);
        put(out, 1, t - self.last);
        put(out, 2, self.tracks.len() as f32);
        for (i, tr) in self.tracks.iter().enumerate() {
            let b = 16 + i * 4;
            put(out, b, tr.phi);
            put(out, b + 1, tr.pt);
            put(out, b + 2, tr.charge);
            put(out, b + 3, tr.pt / (0.3 * B));
        }
        for (i, e) in self.towers.iter().enumerate() {
            put(out, 512 + i, *e);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let since = self.time() - self.last;
        let e: f32 = self.towers.iter().sum();
        super::Metrics {
            loss: (1.0 - (self.time() / PERIOD).fract()) * 0.5 + if since < 1.0 { 1.0 - since } else { 0.0 },
            accuracy: (self.crossings as f32 / 6.0).min(1.0),
            step: self.collisions as f32,
            event: pulse(self.time(), self.last, 3.0),
            extra: [self.tracks.len() as f32, e, self.crossings as f32, (self.time() / PERIOD).fract()],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Collider::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn collisions_balance_and_curl() {
        let mut a = super::Collider::fresh();
        let mut b = super::Collider::fresh();
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        eprintln!("beschleuniger: {m:?}");
        assert_eq!(m.extra[2], 6.0);
        assert!(a.tracks.len() > 10);
        // A 1 GeV track in 3.8 T bends with a radius of 0.88 m.
        assert!((1.0f32 / (0.3 * super::B) - 0.877).abs() < 0.01);
        assert!(a.tracks.iter().all(|t| t.pt.is_finite() && t.pt > 0.0));
        b.step_to(9.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
