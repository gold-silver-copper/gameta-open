//! Scene 06 (reaktor): point kinetics of a thermal reactor with one group
//! of delayed neutrons (β = 0.0065, λ = 0.08 /s, Λ = 10⁻⁴ s), real time:
//!   dn/dt = (ρ - β)/Λ n + λC,  dC/dt = β/Λ n - λC,
//! with fuel temperature feedback (ρ falls 3·10⁻⁵ per kelvin) and the
//! reactivity of the control rods, their worth an S-curve of insertion.
//! A controller (proportional-integral on the power error) drives the
//! rods, in steps of 1/200 of their travel at most 20 steps a second, to
//! hold the power at its demand: from 5 % up to 100 % (k stays a little above 1 for a while:
//! the delayed neutrons' precursors take ~1/λ = 12 s to fill), then a drop of
//! the coolant temperature at 12 s adds reactivity it must take back.

use super::s00::{pulse, put, steps};

const DT: f32 = 0.002;
const BETA: f32 = 0.0065;
const LAMBDA: f32 = 0.08;
const GEN: f32 = 1e-4;
const WORTH: f32 = 0.02;
const ALPHA_T: f32 = 3e-5;
pub const HIST: usize = 160;
const STEP: f32 = 1.0 / 200.0;

pub struct Reaktor {
    done: u32,
    n: f32,
    c: f32,
    temp: f32,
    rods: f32,
    integral: f32,
    moves: u32,
    last: f32,
    next_move: f32,
    n_then: f32,
    rho: f32,
    hist: Vec<[f32; 2]>,
}

/// The rods' worth inserted to depth `x` (0 out .. 1 in): an S-curve.
fn worth(x: f32) -> f32 {
    WORTH * (x - (std::f32::consts::TAU * x).sin() / std::f32::consts::TAU)
}

impl Reaktor {
    fn fresh() -> Reaktor {
        // Critical at 5 % power with the rods at 0.6 and the fuel at 300 K.
        let n = 0.05;
        Reaktor { done: 0, n, c: BETA / (GEN * LAMBDA) * n, temp: 0.0, rods: 0.6, integral: 0.0, moves: 0, last: -10.0, next_move: 0.0, n_then: n, rho: 0.0, hist: Vec::new() }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn demand(t: f32) -> f32 {
        if t < 1.0 { 0.05 } else { 0.05 + 0.95 * ((t - 1.0) / 4.0).min(1.0) }
    }

    fn update(&mut self) {
        let t = self.time();
        // The coolant: its temperature drops 40 K at 12 s, making the fuel cooler.
        let coolant = if t > 12.0 { -40.0 } else { 0.0 };
        // The fuel heats with power (60 K at full) and cools to the coolant.
        let target = 60.0 * self.n + coolant;
        self.temp += (target - self.temp) * DT / 1.5;
        self.rho = worth(0.6) - worth(self.rods) - ALPHA_T * self.temp;
        let dn = ((self.rho - BETA) / GEN * self.n + LAMBDA * self.c) * DT;
        let dc = (BETA / GEN * self.n - LAMBDA * self.c) * DT;
        self.n = (self.n + dn).max(1e-6);
        self.c += dc;
        // The controller: PI on the power error, rods move in steps.
        let err = self.n - Self::demand(t);
        // (anti-windup: the integral is held within what the rods can do)
        self.integral = (self.integral + err * DT).clamp(-0.4, 0.4);
        if t >= self.next_move {
            // and on the power's rate of rise (the inverse period).
            let rate = (self.n - self.n_then) / self.n / 0.05;
            self.n_then = self.n;
            let want = 0.6 + 0.8 * err + 1.0 * self.integral + 0.3 * rate;
            let d = want - self.rods;
            if d.abs() > STEP * 0.5 {
                self.rods = (self.rods + STEP * d.signum()).clamp(0.0, 1.0);
                self.moves += 1;
                self.last = t;
            }
            self.next_move = t + 0.05;
        }
        self.done += 1;
        if self.done % 65 == 0 && self.hist.len() < HIST {
            self.hist.push([self.n, self.k()]);
        }
    }

    fn k(&self) -> f32 {
        1.0 / (1.0 - self.rho)
    }
}

impl super::Sim for Reaktor {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Reaktor::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0 power (1 = full), 1 rod insertion 0..1, 2 k, 3 demand, 4 fuel
    /// temperature rise (K), 5 history length; 16.. power, 200.. k every 0.13 s.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        put(out, 0, self.n);
        put(out, 1, self.rods);
        put(out, 2, self.k());
        put(out, 3, Self::demand(t));
        put(out, 4, self.temp);
        put(out, 5, self.hist.len() as f32);
        for (i, h) in self.hist.iter().enumerate() {
            put(out, 16 + i, h[0]);
            put(out, 200 + i, h[1]);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let d = Self::demand(self.time());
        super::Metrics {
            loss: (self.rho.abs() / BETA).min(2.0) + (self.n - d).abs(),
            accuracy: (1.0 - (self.n - d).abs() / d).clamp(0.0, 1.0),
            step: self.moves as f32,
            event: pulse(self.time(), self.last, 12.0),
            extra: [self.n, self.rods, self.k(), self.rho / BETA],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Reaktor::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_rods_hold_k_at_one() {
        let mut a = super::Reaktor::fresh();
        let mut b = super::Reaktor::fresh();
        for t in [1.0, 3.0, 5.0, 8.0, 11.0, 12.5, 14.0, 17.0, 20.0] {
            a.step_to(t, 20.0);
            eprintln!("reaktor t {t}: power {} rods {} k {} rho$ {}", a.n, a.rods, a.k(), a.rho / super::BETA);
            assert!(a.n.is_finite() && a.n < 2.0);
        }
        assert!((a.n - 1.0).abs() < 0.1);
        assert!((a.k() - 1.0).abs() < 0.0025);
        b.step_to(9.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
