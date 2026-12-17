//! Scene 07 (zyklotron): a proton in a cyclotron, integrated (screen
//! units, q/m = 1). In the dees only the magnetic field acts: the velocity
//! turns at the cyclotron frequency ω = qB/m, whatever the speed, so every
//! half-turn takes the same time. In the gap between the dees the
//! alternating voltage, V₀ cos(ω t) at that same frequency, accelerates
//! it: a kick each half-turn, energy + qV₀, so the radius r = v/ω grows as
//! the square root of the kicks. At the edge it leaves through the
//! deflector. Each half-turn's circle (centre, radius) is recorded from
//! the motion itself.

use super::s00::{pulse, put, steps};

const DT: f32 = 1.0 / 4000.0;
pub const OMEGA: f32 = std::f32::consts::TAU * 0.8;
pub const GAP: f32 = 0.03;
/// The kick a crossing gives (energy, unit²/s²), V₀ q.
const KICK: f32 = 3.3;
const R_OUT: f32 = 2.25;
const START: f32 = 0.5;

#[derive(Clone, Copy)]
struct Arc {
    c: [f32; 2],
    r: f32,
    entry: [f32; 2],
    side: f32,
}

pub struct Zyklotron {
    done: u32,
    p: [f32; 2],
    v: [f32; 2],
    arcs: Vec<Arc>,
    kicks: u32,
    last: f32,
    out: bool,
    in_gap: bool,
}

impl Zyklotron {
    fn fresh() -> Zyklotron {
        Zyklotron { done: 0, p: [0.0, 0.0], v: [1.0, 0.0], arcs: Vec::new(), kicks: 0, last: -10.0, out: false, in_gap: true }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn volts(t: f32) -> f32 {
        (OMEGA * (t - START)).cos()
    }

    fn energy(&self) -> f32 {
        0.5 * (self.v[0] * self.v[0] + self.v[1] * self.v[1])
    }

    fn update(&mut self) {
        let t = self.time();
        self.done += 1;
        if t < START {
            // Waiting in the ion source.
            return;
        }
        let gap = self.p[0].abs() < GAP;
        if self.out {
            // Extracted: past the deflector, no field.
        } else if gap {
            // E = V / (2 GAP) across the gap; the kick over it is q V.
            let e = KICK * Self::volts(t) / (2.0 * GAP);
            self.v[0] += e * DT;
        } else {
            let (s, c) = (OMEGA * DT).sin_cos();
            self.v = [c * self.v[0] - s * self.v[1], s * self.v[0] + c * self.v[1]];
        }
        self.p[0] += self.v[0] * DT;
        self.p[1] += self.v[1] * DT;
        let now_gap = self.p[0].abs() < GAP;
        if self.in_gap && !now_gap && !self.out {
            // Into a dee: a new half-turn, its circle from the motion.
            let r = (self.v[0] * self.v[0] + self.v[1] * self.v[1]).sqrt() / OMEGA;
            let c = [self.p[0] - self.v[1] / OMEGA, self.p[1] + self.v[0] / OMEGA];
            self.arcs.push(Arc { c, r, entry: self.p, side: self.p[0].signum() });
            self.kicks += 1;
            self.last = t;
        }
        if !self.out && !now_gap && self.p[0] > 0.0 && self.v[0] <= 0.0 && self.v[1] > 0.0 && self.arcs.last().is_some_and(|a| a.r > R_OUT) {
            // Past the last orbit, at the dee's far side, the deflector takes it out.
            self.out = true;
        }
        self.in_gap = now_gap;
    }
}

impl super::Sim for Zyklotron {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Zyklotron::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0, 1 the proton (x, z); 2 the voltage V/V₀; 3 energy; 4 half-turns;
    /// 5 out 1/0; 16.. half-turns, 8 each: centre x z, radius, entry x z, side.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        put(out, 0, self.p[0]);
        put(out, 1, self.p[1]);
        put(out, 2, if t < START { 0.0 } else { Self::volts(t) });
        put(out, 3, self.energy());
        put(out, 4, self.arcs.len() as f32);
        put(out, 5, if self.out { 1.0 } else { 0.0 });
        for (i, a) in self.arcs.iter().take(60).enumerate() {
            let b = 16 + i * 8;
            put(out, b, a.c[0]);
            put(out, b + 1, a.c[1]);
            put(out, b + 2, a.r);
            put(out, b + 3, a.entry[0]);
            put(out, b + 4, a.entry[1]);
            put(out, b + 5, a.side);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let emax = 0.5 * (R_OUT * OMEGA).powi(2);
        let f = (self.energy() / emax).min(1.0);
        super::Metrics {
            loss: 1.0 - f,
            accuracy: f,
            step: self.kicks as f32,
            event: pulse(self.time(), self.last, 8.0),
            extra: [self.energy(), self.arcs.last().map_or(0.0, |a| a.r), Self::volts(self.time()), if self.out { 1.0 } else { 0.0 }],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Zyklotron::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn radius_grows_as_root_of_kicks() {
        let mut a = super::Zyklotron::fresh();
        let mut b = super::Zyklotron::fresh();
        a.step_to(20.0, 20.0);
        let n = a.arcs.len();
        eprintln!("zyklotron: {n} half-turns, out {}, radii {:?}", a.out, a.arcs.iter().map(|x| x.r).collect::<Vec<_>>());
        assert!(n > 20);
        // r grows as √n: r(n) / r(n/4) ≈ 2.
        let r = |k: usize| a.arcs.get(k - 1).map_or(0.0, |x| x.r);
        let ratio = r(24) / r(6);
        assert!((ratio - 2.0).abs() < 0.25, "ratio {ratio}");
        b.step_to(7.3, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
