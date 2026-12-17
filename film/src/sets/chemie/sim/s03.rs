//! Scene 03 (gas): 500 hard disks (radius 0.3, mass 1) in a box with a
//! piston, stepped in time with exact elastic collisions (a pair that
//! overlaps and approaches swaps the normal parts of its velocities). They
//! all start at the same speed; collisions spread the speeds into the 2D
//! Maxwell-Boltzmann distribution f(v) = v/kT exp(-v^2 / 2kT). Then the
//! piston comes down (work done on the gas: it heats), then the floor is
//! held hot (a thermal wall). Pressure is the momentum the walls take per
//! time and length, checked against the ideal gas law P A = N kT.
//!
//! Data: grid (s00::bin, stride 3, kind = 1 + speed/4) at 0; 2400 piston
//! height (0..1 of the box); 2401 kT; 2402 P measured; 2403 N kT / A;
//! 2404 T of the hot floor (0 when off); 2410..2442 the speed histogram
//! (32 bins over 0..4, as a density); 2405 P by the hard-disk equation
//! of state (Henderson), which the measured pressure follows (ideal gas
//! law low by the excluded area).

use super::s00::{bin, gauss, pairs, pulse, put};
use seed::Rng;

const N: usize = 500;
const L: f32 = 36.0;
const R: f32 = 0.3;
const DT: f32 = 0.02;
const RATE: f32 = 2.0;
const HOT: f32 = 2.6;

pub struct Gas {
    t: f32,
    pos: Vec<[f32; 2]>,
    vel: Vec<[f32; 2]>,
    rng: Rng,
    h: f32,
    impulse: f32,
    pressure: f32,
    hits: f32,
    collisions: f32,
    last: f32,
    heat: bool,
    pairs: Vec<(usize, usize, f32, f32)>,
}

impl Gas {
    fn fresh() -> Gas {
        let mut rng = Rng::new(303);
        let mut pos = Vec::with_capacity(N);
        let mut vel = Vec::with_capacity(N);
        let side = 23;
        for i in 0..N {
            let (gx, gy) = ((i % side) as f32, (i / side) as f32);
            pos.push([1.0 + gx * (L - 2.0) / side as f32 + rng.range(0.0, 0.5), 1.0 + gy * (L - 2.0) / side as f32 + rng.range(0.0, 0.5)]);
            let a = rng.range(0.0, std::f32::consts::TAU);
            vel.push([a.cos(), a.sin()]);
        }
        Gas { t: 0.0, pos, vel, rng, h: L, impulse: 0.0, pressure: 0.0, hits: 0.0, collisions: 0.0, last: -10.0, heat: false, pairs: Vec::new() }
    }
    fn piston(&self, len: f32) -> (f32, f32) {
        // height and speed: still, then down from L to 0.6 L, then still
        let (a, b) = (0.3 * len, 0.55 * len);
        let x = ((self.t - a) / (b - a)).clamp(0.0, 1.0);
        let s = x * x * (3.0 - 2.0 * x);
        let ds = if x > 0.0 && x < 1.0 { 6.0 * x * (1.0 - x) / ((b - a) * RATE) } else { 0.0 };
        (L * (1.0 - 0.4 * s), -0.4 * L * ds)
    }
    fn hot(&self, len: f32) -> bool {
        self.t > 0.62 * len
    }
    fn kt(&self) -> f32 {
        self.vel.iter().map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1])).sum::<f32>() / N as f32
    }
    fn tick(&mut self, len: f32) {
        let (h, vp) = self.piston(len);
        self.h = h;
        let hot = self.hot(len);
        self.heat = hot;
        let mut imp = 0.0;
        for (p, v) in self.pos.iter_mut().zip(self.vel.iter_mut()) {
            p[0] += v[0] * DT;
            p[1] += v[1] * DT;
            if p[0] < R && v[0] < 0.0 {
                v[0] = -v[0];
                imp += 2.0 * v[0].abs();
            }
            if p[0] > L - R && v[0] > 0.0 {
                imp += 2.0 * v[0].abs();
                v[0] = -v[0];
            }
            if p[1] < R && v[1] < 0.0 {
                let vin = v[1].abs();
                if hot {
                    // the thermal wall: a fresh velocity from the floor's temperature
                    let s = HOT.sqrt();
                    let up = (-2.0 * HOT * self.rng.unit().max(1e-7).ln()).sqrt();
                    v[0] = gauss(&mut self.rng) * s;
                    v[1] = up;
                } else {
                    v[1] = -v[1];
                }
                imp += vin + v[1].abs();
            }
            if p[1] > h - R && v[1] > vp {
                let vin = v[1] - vp;
                v[1] = vp - vin;
                imp += 2.0 * vin;
                if p[1] > h - R {
                    p[1] = h - R;
                }
            }
        }
        // collisions between disks
        pairs(&self.pos, L, 2.0 * R, false, &mut self.pairs);
        let mut n = 0.0;
        for &(i, j, dx, dy) in &self.pairs {
            let (Some(&vi), Some(&vj)) = (self.vel.get(i), self.vel.get(j)) else { continue };
            let r2 = dx * dx + dy * dy;
            let dvn = (vj[0] - vi[0]) * dx + (vj[1] - vi[1]) * dy;
            if dvn < 0.0 && r2 > 1e-8 {
                let k = dvn / r2;
                if let Some(v) = self.vel.get_mut(i) {
                    v[0] += k * dx;
                    v[1] += k * dy;
                }
                if let Some(v) = self.vel.get_mut(j) {
                    v[0] -= k * dx;
                    v[1] -= k * dy;
                }
                n += 1.0;
            }
        }
        self.collisions += n;
        if n > 0.0 && self.t - self.last > 0.12 {
            self.last = self.t;
        }
        let perim = 2.0 * (L + self.h);
        self.impulse += imp;
        let p_now = imp / (DT * perim);
        self.pressure += (p_now - self.pressure) * 0.01;
        self.hits += imp;
        self.t += DT / RATE;
    }
    fn hist(&self) -> [f32; 32] {
        let mut hs = [0.0f32; 32];
        for v in &self.vel {
            let s = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let b = (s / 4.0 * 32.0) as usize;
            if let Some(x) = hs.get_mut(b) {
                *x += 1.0 / (N as f32 * 0.125);
            }
        }
        hs
    }
    /// The hard-disk equation of state (Henderson): P = n kT (1 + eta^2/8) / (1 - eta)^2.
    fn henderson(&self) -> f32 {
        let area = L * self.h;
        let eta = N as f32 * std::f32::consts::PI * R * R / area;
        N as f32 * self.kt() / area * (1.0 + eta * eta / 8.0) / ((1.0 - eta) * (1.0 - eta))
    }
    /// How far the speeds are from Maxwell-Boltzmann at their temperature.
    fn misfit(&self) -> f32 {
        let kt = self.kt();
        let hs = self.hist();
        let mut e = 0.0;
        for (i, x) in hs.iter().enumerate() {
            let v = (i as f32 + 0.5) * 0.125;
            let f = v / kt * (-v * v / (2.0 * kt)).exp();
            e += (x - f).abs() * 0.125;
        }
        e * 0.5
    }
}

impl super::Sim for Gas {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Gas::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick(len);
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(
            out,
            0,
            3,
            self.pos.iter().zip(self.vel.iter()).map(|(p, v)| {
                let s = (v[0] * v[0] + v[1] * v[1]).sqrt();
                [p[0] / L * 2.0 - 1.0, p[1] / L * 2.0 - 1.0, 1.0 + (s / 4.0).min(0.99), 0.0, 0.0]
            }),
        );
        let kt = self.kt();
        put(out, 2400, self.h / L);
        put(out, 2401, kt);
        put(out, 2402, self.pressure);
        put(out, 2403, N as f32 * kt / (L * self.h));
        put(out, 2405, self.henderson());
        put(out, 2404, if self.heat { HOT } else { 0.0 });
        for (i, x) in self.hist().iter().enumerate() {
            put(out, 2410 + i, *x);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let kt = self.kt();
        super::Metrics {
            loss: self.misfit(),
            accuracy: (self.collisions / (N as f32 * 10.0)).min(1.0),
            step: self.collisions,
            event: pulse(self.t - self.last),
            extra: [self.pressure, self.henderson(), kt, self.h / L],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Gas::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
