//! Scene 05 (kettenreaktion): a branching process. A 24 x 24 lattice of
//! uranium-235 nuclei; neutrons fly straight (slowed for the screen) and
//! in intact fuel are absorbed with probability 1 - exp(-ds/λ), λ the
//! mean free path. An absorption is a fission 85 % of the time (else a
//! capture), releasing 2 or 3 neutrons (mean 2.43) in random directions.
//! So k ≈ 2.43 x 0.85 ≈ 2 less the leakage from the edge: the population
//! doubles each generation until the fuel runs out. One neutron starts it.

use super::s00::{pulse, put, steps};
use seed::Rng;

pub const G: usize = 24;
pub const CELL: f32 = 0.2;
const DT: f32 = 1.0 / 60.0;
const SPEED: f32 = 0.36;
const MFP: f32 = 0.33;
const START: f32 = 1.0;
pub const HIST: usize = 160;
const SLOTS: usize = 4;

#[derive(Clone, Copy)]
struct Neutron {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Fuel {
    Intact,
    Split(f32),
    Captured(f32),
}

pub struct Kette {
    fuel: Vec<Fuel>,
    n: Vec<Neutron>,
    rng: Rng,
    done: u32,
    fissions: u32,
    hist: Vec<f32>,
    last: f32,
    gen_size: Vec<u32>,
}

fn cell(x: f32, y: f32) -> Option<usize> {
    let h = G as f32 * CELL * 0.5;
    let gx = ((x + h) / CELL).floor();
    let gy = ((y + h) / CELL).floor();
    if gx < 0.0 || gy < 0.0 || gx >= G as f32 || gy >= G as f32 {
        return None;
    }
    Some(gy as usize * G + gx as usize)
}

impl Kette {
    fn fresh() -> Kette {
        Kette { fuel: vec![Fuel::Intact; G * G], n: Vec::new(), rng: Rng::new(1942), done: 0, fissions: 0, hist: Vec::new(), last: -10.0, gen_size: Vec::new() }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn update(&mut self) {
        let t = self.time();
        if self.done == (START / DT) as u32 {
            self.n.push(Neutron { x: 0.03, y: 0.05, dx: 0.8, dy: 0.6 });
        }
        let ds = SPEED * DT;
        let p = 1.0 - (-ds / MFP).exp();
        let mut born = Vec::new();
        let mut keep = Vec::with_capacity(self.n.len());
        for mut nn in std::mem::take(&mut self.n) {
            nn.x += nn.dx * ds;
            nn.y += nn.dy * ds;
            let Some(c) = cell(nn.x, nn.y) else { continue };
            let Some(f) = self.fuel.get_mut(c) else { continue };
            if *f == Fuel::Intact && self.rng.unit() < p {
                if self.rng.chance(0.85) {
                    *f = Fuel::Split(t);
                    self.fissions += 1;
                    self.last = t;
                    let nu = if self.rng.chance(0.43) { 3 } else { 2 };
                    for _ in 0..nu {
                        let a = self.rng.unit() * std::f32::consts::TAU;
                        born.push(Neutron { x: nn.x, y: nn.y, dx: a.cos(), dy: a.sin() });
                    }
                } else {
                    *f = Fuel::Captured(t);
                }
                continue;
            }
            keep.push(nn);
        }
        keep.extend(born);
        keep.truncate(4000);
        self.n = keep;
        self.done += 1;
        if self.done % 8 == 0 && self.hist.len() < HIST {
            self.hist.push(self.n.len() as f32);
        }
        if self.done % 60 == 0 {
            self.gen_size.push(self.fissions);
        }
    }

    fn intact(&self) -> usize {
        self.fuel.iter().filter(|f| **f == Fuel::Intact).count()
    }
}

impl super::Sim for Kette {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Kette::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..576 the fuel: 1e6 intact, the time it split, or minus the time
    /// it captured; 1024.. neutrons binned by cell, SLOTS (4) a cell, x y
    /// each (1e3 empty); 6000.. neutron count every 8/60 s, log2(1 + n).
    fn data(&self, out: &mut [f32]) {
        for (i, f) in self.fuel.iter().enumerate() {
            put(out, i, match f {
                Fuel::Intact => 1e6,
                Fuel::Split(t) => *t,
                Fuel::Captured(t) => -t.max(0.001),
            });
        }
        let mut fill = vec![0usize; G * G];
        for i in 0..G * G * SLOTS {
            put(out, 1024 + i * 2, 1e3);
        }
        for n in &self.n {
            let Some(c) = cell(n.x, n.y) else { continue };
            let Some(k) = fill.get_mut(c) else { continue };
            if *k < SLOTS {
                let b = 1024 + (c * SLOTS + *k) * 2;
                put(out, b, n.x);
                put(out, b + 1, n.y);
                *k += 1;
            }
        }
        for (i, h) in self.hist.iter().enumerate() {
            put(out, 6000 + i, (1.0 + h).log2());
        }
    }
    fn metrics(&self) -> super::Metrics {
        let used = 1.0 - self.intact() as f32 / (G * G) as f32;
        super::Metrics {
            loss: (self.n.len() as f32 / 200.0).min(3.0),
            accuracy: used,
            step: self.fissions as f32,
            event: pulse(self.time(), self.last, 8.0),
            extra: [self.n.len() as f32, self.hist.len() as f32, self.fissions as f32, ((self.time() - START).max(0.0) * SPEED / MFP)],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Kette::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn neutrons_multiply_then_the_fuel_runs_out() {
        let mut a = super::Kette::fresh();
        let mut b = super::Kette::fresh();
        let mut peak = 0usize;
        for t in 1..=20 {
            a.step_to(t as f32, 20.0);
            peak = peak.max(a.n.len());
            eprintln!("kette t {t}: neutrons {} fissions {} intact {}", a.n.len(), a.fissions, a.intact());
        }
        assert!(peak > 100);
        assert!(a.fissions > 300);
        b.step_to(8.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
