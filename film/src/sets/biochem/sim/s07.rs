//! Scene 07 (atpsynthase): the rotary motor run by its free energies. Ten
//! c-subunits: each proton crossing the membrane turns the rotor 36
//! degrees; every 120 degrees the gamma shaft changes the three beta sites
//! (open, loose, tight) and one ATP leaves: 10 protons, 3 ATP a turn. A
//! step's free energy is the proton motive force (membrane potential 5 kT
//! plus ln of the proton ratio across, which falls as protons cross) less
//! 3/10 of the ATP's 19.4 kT (50 kJ/mol). Forward and backward steps fire
//! as Poisson events at k0 e^(±dG/2): the motor slows to a stop where the
//! gradient no longer pays for ATP. Protons diffuse on both sides.

use super::s00::{add, gauss, pulse, Out, Run, Tick, V3};
use super::{Metrics, Sim};
use seed::Rng;

const K0: f32 = 4.0;
const PSI: f32 = 5.0;
const G_ATP: f32 = 19.4;
const H0: usize = 300;
const HN0: usize = 30;
const DIFF: f32 = 1.5;
const BOX: f32 = 6.0;

pub struct Synthase {
    rng: Rng,
    /// Net rotor steps (36 degrees each).
    steps: i32,
    shown: f32,
    atp: i32,
    hp: usize,
    hn: usize,
    /// Protons: position and side (0 below, the P side; 1 above, the matrix).
    h: Vec<(V3, u8)>,
    /// Recent crossings: age and direction.
    cross: Vec<(f32, f32)>,
    made: Vec<V3>,
    dg: f32,
    last: f32,
}

impl Synthase {
    fn spot(r: &mut Rng, side: u8) -> V3 {
        let y = if side == 0 { r.range(-BOX, -1.0) } else { r.range(1.0, BOX) };
        [r.bipolar() * BOX, y, r.bipolar() * BOX]
    }
    fn dg(&self) -> f32 {
        PSI + (self.hp as f32 / self.hn.max(1) as f32).ln() - G_ATP * 0.3
    }
    /// Moves the proton of `side` nearest the entry to the other side's exit.
    fn carry(&mut self, from: u8) {
        let entry: V3 = if from == 0 { [1.7, -1.0, 0.0] } else { [1.7, 1.0, 0.0] };
        let d = |p: &V3| (p[0] - entry[0]).powi(2) + (p[1] - entry[1]).powi(2) + (p[2] - entry[2]).powi(2);
        let best = self.h.iter().enumerate().filter(|(_, x)| x.1 == from).min_by(|a, b| d(&a.1 .0).total_cmp(&d(&b.1 .0))).map(|(i, _)| i);
        if let Some(x) = best.and_then(|i| self.h.get_mut(i)) {
            *x = ([1.7, if from == 0 { 1.1 } else { -1.1 }, 0.3], 1 - from);
        }
    }
}

impl Tick for Synthase {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_07);
        let mut h = Vec::new();
        for _ in 0..H0 { h.push((Synthase::spot(&mut rng, 0), 0)); }
        for _ in 0..HN0 { h.push((Synthase::spot(&mut rng, 1), 1)); }
        let mut s = Synthase { rng, steps: 0, shown: 0.0, atp: 0, hp: H0, hn: HN0, h, cross: Vec::new(), made: Vec::new(), dg: 0.0, last: -1.0 };
        s.dg = s.dg();
        s
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        self.dg = self.dg();
        let kf = K0 * (self.dg * 0.5).exp();
        let kb = K0 * (-self.dg * 0.5).exp();
        let u = self.rng.unit();
        let before = (self.steps * 3).div_euclid(10);
        if u < kf * dt && self.hp > 1 {
            self.steps += 1;
            self.hp -= 1;
            self.hn += 1;
            self.carry(0);
            self.cross.push((0.0, 1.0));
        } else if u < (kf + kb) * dt && self.hn > 1 {
            self.steps -= 1;
            self.hp += 1;
            self.hn -= 1;
            self.carry(1);
            self.cross.push((0.0, -1.0));
        }
        let after = (self.steps * 3).div_euclid(10);
        if after > before {
            self.atp += 1;
            self.last = now;
            let a = after as f32 * std::f32::consts::TAU / 3.0;
            self.made.push([1.3 * a.cos(), 3.9, 1.3 * a.sin()]);
        } else if after < before {
            // run backwards a step: the motor hydrolyses one
            self.atp -= 1;
            self.made.pop();
        }
        self.shown += (self.steps as f32 - self.shown) * (1.0 - (-dt / 0.06).exp());
        for c in self.cross.iter_mut() { c.0 += dt; }
        self.cross.retain(|c| c.0 < 1.2);
        let s = (2.0 * DIFF * dt).sqrt();
        for (p, side) in self.h.iter_mut() {
            let q = add(*p, [gauss(&mut self.rng) * s, gauss(&mut self.rng) * s, gauss(&mut self.rng) * s]);
            let ok = q[0].abs() < BOX && q[2].abs() < BOX && if *side == 0 { q[1] < -1.0 && q[1] > -BOX } else { q[1] > 1.0 && q[1] < BOX };
            if ok { *p = q; }
        }
        for m in self.made.iter_mut() {
            *m = add(*m, [gauss(&mut self.rng) * s * 0.6, s * 0.4 + gauss(&mut self.rng) * s * 0.6, gauss(&mut self.rng) * s * 0.6]);
        }
    }
    fn draw(&self, o: &mut Out) {
        o.push(self.shown);
        o.push(self.steps as f32);
        o.push(self.atp as f32);
        o.push(self.dg);
        o.push(self.cross.len().min(8) as f32);
        o.push(self.made.len().min(30) as f32);
        o.at(8);
        for c in self.cross.iter().rev().take(8) {
            o.push(c.0);
            o.push(c.1);
        }
        o.at(30);
        for m in self.made.iter().rev().take(30) {
            o.v3(*m);
        }
        o.at(130);
        for (p, s) in &self.h {
            o.v3(*p);
            o.push(*s as f32);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        Metrics { loss: (self.dg / 1.5).clamp(0.0, 1.0), accuracy: (self.atp as f32 / 20.0).clamp(0.0, 1.0), step: self.atp as f32, event: pulse(now, self.last), extra: [self.shown, self.hp as f32, self.hn as f32, self.dg] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Synthase>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn protons_make_atp_three_a_turn() {
        let (a, b) = super::super::s00::check::<super::Synthase>(20.0);
        assert!(b.loss < a.loss);
        let turns = b.extra[0] / 10.0;
        eprintln!("turns {turns} atp {}", b.step);
        assert!(b.step >= 6.0);
        assert!((b.step - 3.0 * turns).abs() <= 1.5);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
