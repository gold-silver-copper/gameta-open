//! Scene 09 (elektrolyse): galvanostatic electrolysis of water. 260 ions
//! (H+ and OH-) drift in the field between two electrodes and diffuse:
//! overdamped Langevin with D = mu kT (Einstein), H+ about 1.8 times as
//! mobile as OH- (their real ratio). The external circuit pushes electrons
//! at a fixed current: each one at the cathode discharges an H+ that has
//! reached it (2 H+ + 2 e- -> H2), and at the anode one is taken from an
//! OH- (4 OH- -> O2 + 2 H2O + 4 e-), so both electrodes pass the same
//! charge and H2 comes off at twice the rate of O2. The gas forms bubbles
//! on the electrode, which grow, let go and rise into the tubes. Water's
//! autoionisation replaces each discharged ion somewhere in the bulk.
//!
//! Data: grid at 0 (stride 3, kind 1 H+, 2 OH-); 2400 H2 molecules
//! made, 2401 O2 made, 2402 electrons passed; 2410.. 64 bubbles (x, y, r,
//! kind 1 H2 / 2 O2; x, y in -1..1).

use super::s00::{bin, gauss, pulse, put};
use seed::Rng;

const L: f32 = 36.0;
const NI: usize = 260;
const XC: f32 = 5.0;
const XA: f32 = 31.0;
const DT: f32 = 0.01;
const RATE: f32 = 3.0;
const FIELD: f32 = 1.5;
/// Electrons a time unit.
const CURRENT: f32 = 14.0;
const MAXB: usize = 64;

pub struct Cell {
    t: f32,
    pos: Vec<[f32; 2]>,
    plus: Vec<bool>,
    rng: Rng,
    queue: f32,
    h_atoms: u32,
    o_count: u32,
    h2: f32,
    o2: f32,
    electrons: f32,
    /// x, y, molecules, kind (1 H2, 2 O2), attached
    bubbles: Vec<([f32; 2], f32, u8, bool)>,
    last: f32,
}

impl Cell {
    fn fresh() -> Cell {
        let mut rng = Rng::new(909);
        let mut pos = Vec::new();
        let mut plus = Vec::new();
        for i in 0..NI {
            pos.push([rng.range(XC + 0.5, XA - 0.5), rng.range(1.0, L * 0.72)]);
            plus.push(i % 2 == 0);
        }
        Cell { t: 0.0, pos, plus, rng, queue: 0.0, h_atoms: 0, o_count: 0, h2: 0.0, o2: 0.0, electrons: 0.0, bubbles: Vec::new(), last: -10.0 }
    }
    fn respawn(&mut self, i: usize) {
        let p = [self.rng.range(XC + 3.0, XA - 3.0), self.rng.range(1.0, L * 0.72)];
        if let Some(q) = self.pos.get_mut(i) {
            *q = p;
        }
    }
    /// One gas molecule at (x, y) on an electrode: joins a bubble there or starts one.
    fn gas(&mut self, x: f32, y: f32, kind: u8) {
        let near = self.bubbles.iter_mut().find(|b| b.3 && b.2 == kind && (b.0[1] - y).abs() < 1.6);
        if let Some(b) = near {
            b.1 += 1.0;
        } else if self.bubbles.len() < MAXB {
            self.bubbles.push(([x, y], 1.0, kind, true));
        }
        self.last = self.t;
    }
    fn tick(&mut self) {
        let kt = 1.0;
        let top = L * 0.72;
        for (p, &pl) in self.pos.iter_mut().zip(self.plus.iter()) {
            let mu = if pl { 1.8 } else { 1.0 };
            let q = if pl { 1.0 } else { -1.0 };
            // the field points from anode (right, +) to cathode (left, -)
            let drift = -q * mu * FIELD;
            let s = (2.0 * mu * kt * DT).sqrt();
            p[0] += drift * DT + s * gauss(&mut self.rng);
            p[1] += s * gauss(&mut self.rng);
            p[0] = p[0].clamp(XC + 0.3, XA - 0.3);
            p[1] = p[1].clamp(0.5, top);
        }
        // the circuit: electrons arrive at both electrodes at the same rate
        self.queue += CURRENT * DT;
        while self.queue >= 1.0 {
            let cat = self.pos.iter().zip(self.plus.iter()).position(|(p, &pl)| pl && p[0] < XC + 0.8);
            let an = self.pos.iter().zip(self.plus.iter()).position(|(p, &pl)| !pl && p[0] > XA - 0.8);
            let (Some(c), Some(a)) = (cat, an) else { break };
            self.queue -= 1.0;
            self.electrons += 1.0;
            let yc = self.pos.get(c).map_or(0.0, |p| p[1]);
            let ya = self.pos.get(a).map_or(0.0, |p| p[1]);
            self.respawn(c);
            self.respawn(a);
            self.h_atoms += 1;
            if self.h_atoms % 2 == 0 {
                self.h2 += 1.0;
                self.gas(XC - 0.2, yc, 1);
            }
            self.o_count += 1;
            if self.o_count % 4 == 0 {
                self.o2 += 1.0;
                self.gas(XA + 0.2, ya, 2);
            }
        }
        // bubbles: grow on the electrode, let go at 6 molecules, rise (Stokes, v ~ r^2)
        for b in self.bubbles.iter_mut() {
            let r = 0.35 * b.1.sqrt();
            if b.3 && b.1 >= 6.0 {
                b.3 = false;
            }
            if !b.3 {
                b.0[1] += (0.8 + 1.5 * r * r) * DT * 3.0;
                b.0[0] += (b.0[1] * 0.7).sin() * 0.01;
            } else {
                b.0[1] += 0.2 * DT;
            }
        }
        self.bubbles.retain(|b| b.0[1] < L * 0.98);
        self.t += DT / RATE;
    }
}

impl super::Sim for Cell {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Cell::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick();
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(out, 0, 3, self.pos.iter().zip(self.plus.iter()).map(|(p, &pl)| [p[0] / L * 2.0 - 1.0, p[1] / L * 2.0 - 1.0, if pl { 1.0 } else { 2.0 }, 0.0, 0.0]));
        put(out, 2400, self.h2);
        put(out, 2401, self.o2);
        put(out, 2402, self.electrons);
        for (k, b) in self.bubbles.iter().take(MAXB).enumerate() {
            put(out, 2410 + k * 4, b.0[0] / L * 2.0 - 1.0);
            put(out, 2411 + k * 4, b.0[1] / L * 2.0 - 1.0);
            put(out, 2412 + k * 4, 0.35 * b.1.sqrt() / L * 2.0);
            put(out, 2413 + k * 4, b.2 as f32);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let ratio = if self.o2 > 0.0 { self.h2 / self.o2 } else { 0.0 };
        super::Metrics {
            loss: (1.0 - self.electrons / 400.0).clamp(0.0, 1.0),
            accuracy: (self.electrons / 400.0).clamp(0.0, 1.0),
            step: self.h2 + self.o2,
            event: pulse(self.t - self.last),
            extra: [self.h2, self.o2, ratio, self.electrons],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Cell::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
