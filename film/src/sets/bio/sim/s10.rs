//! Scene 10 (immunsystem): an immune response in a patch of tissue.
//! Viruses drift (Brownian); one touching a healthy cell infects it, and
//! four seconds later the cell bursts and frees six new ones. Plasma cells
//! upstream secrete antibodies at a rate that grows as their clone expands
//! (doubling every 2.5 s, capped); antibodies diffuse, and one that meets
//! a free virus binds it (neutralised: it can no longer infect). A
//! cytotoxic T cell crawls up the gradient to the nearest infected cell,
//! and on contact kills it before it bursts.

use super::s00::{pulse, put};
use seed::Rng;

const DT: f32 = 1.0 / 60.0;
pub(crate) const SIDE: f32 = 3.6;
const MAX_AB: usize = 600;
const MAX_V: usize = 240;
const CELLS: usize = 9;
const BURST: f32 = 4.0;

#[derive(Clone, Copy)]
struct Agent {
    p: [f32; 2],
    a: f32,
    /// Antibody: 0 free, 1 bound. Virus: 0 free, 1 neutralised.
    bound: bool,
}

#[derive(Clone, Copy)]
struct Cell {
    p: [f32; 2],
    /// 0 healthy, 1 infected, 2 burst, 3 killed by the T cell.
    state: u8,
    since: f32,
}

pub struct Immune {
    ab: Vec<Agent>,
    vir: Vec<Agent>,
    cells: [Cell; CELLS],
    tcell: [f32; 2],
    rng: Rng,
    steps: u32,
    made: f32,
    events: u32,
    last: f32,
}

fn d2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

impl Immune {
    fn fresh() -> Immune {
        let mut rng = Rng::new(1890);
        let mut cells = [Cell { p: [0.0; 2], state: 0, since: 0.0 }; CELLS];
        for (k, c) in cells.iter_mut().enumerate() {
            let (i, j) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
            c.p = [i * 1.9 + rng.bipolar() * 0.3, j * 1.9 + rng.bipolar() * 0.3];
        }
        if let Some(c) = cells.get_mut(4) {
            c.state = 1;
        }
        let vir = (0..30).map(|_| Agent { p: [rng.bipolar() * 1.0, rng.bipolar() * 1.0], a: rng.unit() * std::f32::consts::TAU, bound: false }).collect();
        Immune { ab: Vec::new(), vir, cells, tcell: [-3.2, -3.0], rng, steps: 0, made: 0.0, events: 0, last: -10.0 }
    }

    fn walk(rng: &mut Rng, a: &mut Agent, sd: f32) {
        let s = SIDE;
        a.p = [(a.p[0] + rng.bipolar() * sd).clamp(-s, s), (a.p[1] + rng.bipolar() * sd).clamp(-s, s)];
        a.a += rng.bipolar() * 0.1;
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        // Secretion from the left edge (the lymph vessel), growing.
        let rate = (12.0 * 2f32.powf(now / 2.5)).min(80.0);
        self.made += rate * DT;
        while self.made >= 1.0 {
            self.made -= 1.0;
            if self.ab.len() < MAX_AB {
                let y = self.rng.bipolar() * SIDE;
                self.ab.push(Agent { p: [-SIDE, y], a: self.rng.unit() * std::f32::consts::TAU, bound: false });
            }
        }
        for a in self.ab.iter_mut().filter(|a| !a.bound) {
            Immune::walk(&mut self.rng, a, 0.06);
            a.p[0] = (a.p[0] + 0.25 * DT).min(SIDE);
        }
        for v in self.vir.iter_mut().filter(|v| !v.bound) {
            Immune::walk(&mut self.rng, v, 0.03);
        }
        // Binding: a free antibody within reach of a free virus.
        for a in self.ab.iter_mut().filter(|a| !a.bound) {
            for v in self.vir.iter_mut().filter(|v| !v.bound) {
                if d2(a.p, v.p) < 0.1 * 0.1 {
                    v.bound = true;
                    a.bound = true;
                    a.p = [v.p[0] - 0.07 * a.a.cos(), v.p[1] - 0.07 * a.a.sin()];
                    self.events += 1;
                    self.last = now;
                    break;
                }
            }
        }
        // Infection and bursting.
        let mut freed = Vec::new();
        for c in self.cells.iter_mut() {
            match c.state {
                0 => {
                    if let Some(v) = self.vir.iter_mut().find(|v| !v.bound && d2(v.p, c.p) < 0.3 * 0.3) {
                        v.bound = true;
                        v.p = [99.0, 99.0];
                        c.state = 1;
                        c.since = now;
                    }
                }
                1 if now - c.since > BURST => {
                    c.state = 2;
                    for k in 0..6 {
                        let a = k as f32 * 1.047;
                        freed.push(Agent { p: [c.p[0] + 0.35 * a.cos(), c.p[1] + 0.35 * a.sin()], a, bound: false });
                    }
                    self.events += 1;
                    self.last = now;
                }
                _ => {}
            }
        }
        for v in freed {
            if self.vir.len() < MAX_V {
                self.vir.push(v);
            }
        }
        self.vir.retain(|v| v.p[0] < 50.0);
        // The T cell: to the nearest infected cell; contact kills it.
        let target = self.cells.iter_mut().filter(|c| c.state == 1).min_by(|a, b| d2(a.p, self.tcell).total_cmp(&d2(b.p, self.tcell)));
        if let Some(c) = target {
            let d = d2(c.p, self.tcell).sqrt().max(1e-4);
            if d < 0.45 {
                c.state = 3;
                c.since = now;
                self.events += 1;
                self.last = now;
            } else {
                let s = 0.7 * DT / d;
                self.tcell = [self.tcell[0] + (c.p[0] - self.tcell[0]) * s, self.tcell[1] + (c.p[1] - self.tcell[1]) * s];
            }
        }
        self.steps += 1;
    }

    fn free(&self) -> usize {
        self.vir.iter().filter(|v| !v.bound).count()
    }
}

impl super::Sim for Immune {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Immune::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// A 16x16 grid of cells over -4..4 (x, z): 0..257 each cell's first
    /// agent; 300 + 4i agent i in that order (x, z, angle, kind: 0 free
    /// antibody, 1 bound antibody, 2 free virus, 3 neutralised virus);
    /// 4000 + 4k tissue cell k (x, z, state, seconds in it); 4040 the T cell.
    fn data(&self, out: &mut [f32]) {
        let ix = |p: [f32; 2]| -> usize {
            let c = |x: f32| ((x + 4.0) * 2.0).floor().clamp(0.0, 15.0) as usize;
            c(p[1]) * 16 + c(p[0])
        };
        let mut all: Vec<(Agent, f32)> = self.ab.iter().map(|a| (*a, if a.bound { 1.0 } else { 0.0 })).chain(self.vir.iter().map(|v| (*v, if v.bound { 3.0 } else { 2.0 }))).collect();
        all.sort_by_key(|(a, _)| ix(a.p));
        let mut k = 0;
        for c in 0..=256 {
            while all.get(k).is_some_and(|(a, _)| ix(a.p) < c) {
                k += 1;
            }
            put(out, c, k as f32);
        }
        for (i, (a, kind)) in all.iter().enumerate() {
            for (j, v) in [a.p[0], a.p[1], a.a, *kind].into_iter().enumerate() {
                put(out, 300 + i * 4 + j, v);
            }
        }
        let now = self.steps as f32 * DT;
        for (i, c) in self.cells.iter().enumerate() {
            for (j, v) in [c.p[0], c.p[1], c.state as f32, now - c.since].into_iter().enumerate() {
                put(out, 4000 + i * 4 + j, v);
            }
        }
        put(out, 4040, self.tcell[0]);
        put(out, 4041, self.tcell[1]);
    }
    fn metrics(&self) -> super::Metrics {
        let free = self.free() as f32;
        let total = self.vir.len().max(1) as f32;
        let sick = self.cells.iter().filter(|c| c.state == 1).count() as f32;
        super::Metrics {
            loss: (free / 60.0 + sick * 0.1).min(1.0),
            accuracy: 1.0 - free / total,
            step: self.events as f32,
            event: pulse(self.steps as f32 * DT - self.last),
            extra: [free, self.ab.len() as f32, sick, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Immune::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_virus_is_cleared_deterministically() {
        let mut a = super::Immune::fresh();
        a.step_to(4.0, 20.0);
        let early = a.metrics().accuracy;
        a.step_to(18.0, 20.0);
        let m = a.metrics();
        eprintln!("immune free {} ab {} sick {} acc {early} -> {}", m.extra[0], m.extra[1], m.extra[2], m.accuracy);
        assert!(m.accuracy > early);
        let mut b = super::Immune::fresh();
        b.step_to(9.0, 20.0);
        b.step_to(18.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
