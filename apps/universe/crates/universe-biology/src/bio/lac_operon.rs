//! The lac operon in two dozen cells: a repressor sits on each cell's operator now and then
//! and the gene is read only while it is off; an inducer binds the repressors in the medium
//! (R + L ⇌ RL), and a repressor holding an inducer no longer sits on the operator. The more
//! inducer, the fewer free repressors, the more often each operator is free, and the more
//! protein the cells make.

use crate::bio::gene_expression::{GENE_PACE, GENE_TICK, GeneExpression, cell_box};
use crate::chem::{equilibrium::Equilibrium, first_order::PER_MICROMOLAR};
use crate::math::{MassAction, Reaction, TwoState};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch,
    Tape, Trace, ink,
};

/// Repressors in the medium's volume, and the inducer's binding: on, 1/(µM s); off, 1/s.
const REPRESSORS: u64 = 600;
const BIND: f64 = 1.;
const UNBIND: f64 = 1.;
/// Seconds of the repressors' binding a model minute: it comes to balance far faster than an
/// operator hops, so it is run compressed.
const EQ_SECONDS: f64 = 2.;
/// An operator's repressor lets go, a minute.
const LET_GO: f64 = 1.;

pub const LAC_PARAMS: &[Param] = &[
    Param::new("inducer", 0., 20., 4.).of::<Micromolar>(),
    Param::new("repressor sitting down, all free", 5., 50., 20.).of::<PerMinute>(),
];

#[derive(Clone)]
pub struct LacOperon {
    pub gene: GeneExpression,
    /// The repressors and the inducer: R + L ⇌ RL, the inducer held at its level.
    pub binding: Equilibrium,
    /// The operators, one a cell: "on" is a repressor sitting on it.
    pub operators: TwoState,
    /// Which cells' operators have a repressor on them.
    pub blocked: Vec<bool>,
    pub inducer: f64,
    pub sit: f64,
    pub repression: bool,
    /// Time each cell's operator was free since the averaging began, min; and the free
    /// repressors, time-summed.
    pub free_time: Vec<f64>,
    pub free_r: f64,
    pub dice: Dice,
    pub trace: Tape,
}

impl LacOperon {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed ^ 0x1ac,
            &[("R", ink::HOT), ("L", ink::GOLD), ("RL", ink::DIM)],
            &[REPRESSORS, 0, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let mut operators = TwoState::new(seed ^ 0x0e);
        operators.held = true;
        operators.n = 24;
        operators.e.refill(&[24, 0]);
        let mut gene = GeneExpression::new(seed);
        gene.open = Some(vec![true; 24]);
        let mut l = Self {
            gene,
            binding: Equilibrium::with(m, BIND, UNBIND),
            operators,
            blocked: vec![false; 24],
            inducer: 4.,
            sit: 20.,
            repression: true,
            free_time: vec![0.; 24],
            free_r: 0.,
            dice: Dice::new(seed ^ 0xd1ce),
            trace: Tape::new(600),
        };
        l.hold();
        l.rates();
        l
    }
    /// The inducer topped back up to its level (far more of it than of repressors).
    fn hold(&mut self) {
        let want = (self.inducer * PER_MICROMOLAR).round() as i64;
        let now = self.binding.m.count(1) as i64;
        self.binding.m.add(1, want - now);
    }
    fn free_share(&self) -> f64 {
        self.binding.m.count(0) as f64 / REPRESSORS as f64
    }
    /// The operators' rates from the repressors free now.
    fn rates(&mut self) {
        let on = if self.repression {
            self.sit * self.free_share()
        } else {
            0.
        };
        self.operators.e.set_rate(0, on);
        self.operators.e.set_rate(1, LET_GO);
    }
    fn restart(&mut self) {
        self.gene.t = 0.;
        self.gene.owed = crate::Carry::default();
        self.gene.span = 0.;
        self.gene.cells.iter_mut().for_each(|c| c.sum = [0.; 2]);
        self.free_time.iter_mut().for_each(|f| *f = 0.);
        self.free_r = 0.;
        self.trace.clear();
    }
    /// Independent of the stepping: the repressors free with the inducer in excess,
    /// R/Rtot = Kd/(Kd + [L]); an operator free b/(a + b) of the time, with a the sitting
    /// rate times that share; and protein, making over breakdown, at that share of the time.
    pub fn law(&self) -> (f64, f64, f64) {
        let kd = UNBIND / BIND;
        let r = kd / (kd + self.inducer);
        let a = self.sit * r;
        let free = LET_GO / (a + LET_GO);
        let [_, p] = self.gene.law();
        (r, free, free * p)
    }
    /// One operator, chosen by chance among those that can, gets a repressor (`to`) or loses it.
    fn flip(&mut self, to: bool) {
        let can: Vec<usize> = (0..self.blocked.len())
            .filter(|k| self.blocked.get(*k) == Some(&!to))
            .collect();
        if let Some(b) = can
            .get(self.dice.below(can.len()))
            .and_then(|k| self.blocked.get_mut(*k))
        {
            *b = to;
        }
    }
    fn tick(&mut self, h: crate::Dt) {
        let mut left = h * EQ_SECONDS;
        while left.s() > 1e-12 {
            let s = left.at_most(0.01);
            left -= s;
            self.binding.m.advance(s);
            self.hold();
        }
        self.rates();
        let before = self.operators.e.fired.clone();
        self.operators.e.advance(h, 10_000);
        let fired = |i: usize, f: &[u64]| {
            self.operators.e.fired.get(i).copied().unwrap_or(0) - f.get(i).copied().unwrap_or(0)
        };
        let (sat, left) = (fired(0, &before), fired(1, &before));
        // The operators are alike: each hop is one of those that could make it, by chance;
        // within a tick the order of hops is not kept, so the last are matched to the count.
        for (n, to) in [(left, false), (sat, true)] {
            for _ in 0..n {
                self.flip(to);
            }
        }
        let held = self.operators.e.count(1) as usize;
        for _ in 0..8 {
            let now = self.blocked.iter().filter(|b| **b).count();
            if now == held {
                break;
            }
            self.flip(now < held);
        }
        self.gene.open = Some(self.blocked.iter().map(|b| !b).collect());
        let counting = self.gene.t > self.gene.settle();
        self.gene.tick(h);
        if counting {
            for (f, b) in self.free_time.iter_mut().zip(&self.blocked) {
                *f += if *b { 0. } else { h.s() };
            }
            self.free_r += self.free_share() * h.s();
        }
    }
}

impl Model for LacOperon {
    fn set(&mut self, values: &[f64]) {
        let [l, s] = crate::kit::read(values, LAC_PARAMS);
        if l != self.inducer || s != self.sit {
            self.inducer = l;
            self.sit = s;
            self.hold();
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.repression {
            self.repression = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A frame with no tick of the gene's clock records nothing.
        let ticks =
            crate::kit::trials(&mut self.gene.owed, dt, crate::rate!(GENE_PACE / GENE_TICK));
        if ticks == 0 {
            return;
        }
        for _ in 0..ticks {
            self.tick(crate::dt!(GENE_TICK));
        }
        self.gene.tidy();
        self.binding.record();
        let now = self
            .gene
            .cells
            .iter()
            .map(|c| c.protein.sample.nuclei.left() as f64)
            .sum::<f64>()
            / self.gene.cells.len().max(1) as f64;
        self.trace.push([self.gene.t, now]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (r, free, p) = self.law();
        let mut out = Vec::new();
        let span = self.gene.span;
        if let (Some([_, (ap, sp)]), true) = (self.gene.averages(), span > 1.) {
            let n = self.free_time.len() as f64;
            let each: Vec<f64> = self.free_time.iter().map(|f| f / span).collect();
            let mean = each.iter().sum::<f64>() / n;
            let var = each.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.);
            out.push(
                Observable::new("operator free, share of the time", mean)
                    .against(free)
                    .spread((var / n).sqrt().max(1e-3)),
            );
            out.push(
                Observable::new("protein a cell, averaged", ap)
                    .word("molecules")
                    .against(p)
                    .spread(sp),
            );
            out.push(Observable::new("repressors free, share", self.free_r / span).against(r));
        } else {
            out.push(Observable::new("repressors free, share", self.free_share()));
        }
        out.push(Observable::new(
            "operators with a repressor now",
            self.blocked.iter().filter(|b| **b).count() as f64,
        ));
        out.push(Observable::new("time", self.gene.t).of::<Minute>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.gene.draw(stage);
        // Each cell's operator, beside its gene: a repressor sitting there, or nothing.
        for (k, b) in self.blocked.iter().enumerate() {
            let (o, _) = cell_box(k);
            let at = [o[0] + 0.05, o[1] + 0.03];
            if *b {
                stage.rect(
                    [at[0] - 0.012, at[1] - 0.01],
                    [at[0] + 0.012, at[1] + 0.01],
                    0.003,
                    ink::HOT,
                    1.,
                    0.8,
                );
            }
        }
        stage.rect([0.6, 0.04], [0.624, 0.06], 0.003, ink::HOT, 1., 0.8);
        stage.tag([0.635, 0.05], "repressor", ink::MUTED, Anchor::Start);
        let free = self.binding.m.count(0);
        stage.tag(
            [0.05, 0.95],
            format!(
                "inducer {} µM · repressors free {free} of {REPRESSORS} · operators held {} of {}",
                crate::short(self.inducer),
                self.blocked.iter().filter(|b| **b).count(),
                self.blocked.len()
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The protein a cell where it settles, against the inducer: the law's curve, and
        // the cells' mean now at the inducer set.
        let curve_at = |l: f64| {
            let mut m = self.clone();
            m.inducer = l;
            m.law().2
        };
        let pts = self.trace.to_vec();
        let now = pts.last().map_or(0., |q| q[1]);
        let (_, _, p) = self.law();
        let full = self.gene.law()[1];
        Plot {
            x: Axis::new("inducer", 0., 20.).of::<crate::units::Micromolar>(),
            y: Axis::new("protein a cell", 0., full * 1.1).of::<crate::units::MoleculeCount>(),
            series: vec![
                Series::law("where it settles", 0., 20., 80, curve_at),
                Series::theory("no repressor", Trace::Level, vec![[0., full]]).tinted(ink::DIM),
                Series::measured(
                    "the cells now",
                    Trace::Dots,
                    vec![[self.inducer, now]],
                    ink::GREEN,
                ),
                Series::theory("here", Trace::Rule, vec![[self.inducer, p]]).tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.gene.poke();
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.13, 0.22]), Some([0.6, 0.95]), Some([0.09, 0.13])]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // The same cells, a repressor on each blocked gene, the inducer in the medium.
        let mut s = self
            .gene
            .solid_with(Some(&self.blocked), (self.inducer / 20. * 0.5) as f32);
        // Closer than the plain gene's cells, for the operon on each one's DNA.
        s.view = crate::solid::View {
            at: [-0.45, 0., 0.15],
            distance: 3.5,
            yaw: 0.,
            pitch: 0.8,
        };
        let on = self.blocked.iter().filter(|b| **b).count();
        s.flat.tag(
            [0.06, 0.22],
            format!(
                "{on} of {} genes with a repressor on them",
                self.blocked.len()
            ),
            ink::PINK,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.295],
            format!("inducer {} µM", crate::short(self.inducer)),
            ink::COOL,
            Anchor::Start,
        );
        // On a front cell, clear of the tags: its gene, the medium behind it, its operator.
        s.spots = vec![
            Some([-1.35, 0.03, 0.9]),
            Some([-1.35, 0.1, 0.6]),
            Some([-1.55, 0.06, 0.9]),
        ];
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("gene-expression", &self.gene),
            ("equilibrium", &self.binding),
            ("two-state", &self.operators),
        ]
    }
    crate::inside!(switch: gene, binding, operators);
}

pub const LAC_OPERON: Lens = Lens {
    scale: Some(-6),
    built_from: &["gene-expression", "equilibrium", "two-state"],
    params: LAC_PARAMS,
    switches: &[Switch::part(
        "the repressor sitting on the operator",
        "two-state",
        &[
            "operator free, share of the time",
            "protein a cell, averaged",
        ],
    )
    .after(40.)],
    inside: &[
        Inside::new("gene-expression", 0, &["protein a cell, averaged"]).after(40.),
        Inside::new(
            "equilibrium",
            0,
            &["repressors free, share", "operator free, share of the time"],
        )
        .after(40.),
    ],
    poke: Some("Start from no mRNA"),
    ..Lens::new(
        "lac-operon",
        "The lac operon: a repressor and its inducer",
        Level::Biology,
        "1B",
        |seed| Box::new(LacOperon::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with no tick of the gene's clock records nothing: the operon's trace, its
    /// cells' and the repressors' binding keep the run.
    #[test]
    fn a_frame_without_a_tick_keeps_history() {
        let mut m = LacOperon::new(3);
        m.step(crate::dt!(1.));
        m.gene.owed = crate::Carry::default();
        let seen = |m: &LacOperon| {
            let quotient = m.binding.quotient.to_vec();
            (m.trace.to_vec(), m.gene.trace.to_vec(), quotient)
        };
        let before = seen(&m);
        for _ in 0..5 {
            m.step(crate::dt!(0.));
            m.step(crate::dt!(1e-9));
        }
        assert!(seen(&m) == before, "recorded with no tick");
    }

    /// A run started again by a change owes nothing of the last run's tick: a little over half
    /// a tick before the change and half a tick after it make no tick under the new setting.
    #[test]
    fn a_run_started_again_owes_no_part_of_a_tick() {
        let mut m = LacOperon::new(3);
        let half = 0.5 * GENE_TICK / GENE_PACE;
        m.step(crate::Dt::new(1.2 * half).unwrap());
        m.switch(0, false);
        m.step(crate::Dt::new(half).unwrap());
        assert_eq!(m.gene.t, 0.);
    }

    /// A second of a screen of any frame rate runs the model its pace's worth, to a tick.
    #[test]
    fn a_fast_screen_runs_the_model_as_far_as_a_slow_one() {
        let mut m = LacOperon::new(3);
        for _ in 0..300 {
            m.step(crate::dt!(1. / 300.));
        }
        assert!(
            (m.gene.t - GENE_PACE).abs() <= GENE_TICK + 1e-9,
            "{}",
            m.gene.t
        );
    }

    #[test]
    fn a_repressor_sits_on_each_blocked_gene() {
        let mut l = LacOperon::new(2);
        for _ in 0..40 {
            l.step(crate::dt!(0.1));
            let Some(s) = l.solid() else {
                panic!("no solid")
            };
            for (k, b) in l.blocked.iter().enumerate() {
                let d = s
                    .data
                    .get(crate::bio::gene_expression::XP_SLOTS + 3 * k + 2)
                    .copied();
                assert_eq!(d, Some(if *b { 1. } else { 0. }));
            }
            assert_eq!(s.data.get(1).copied(), Some(1.));
        }
    }

    #[test]
    fn more_inducer_frees_the_operators_as_binding_and_hopping_predict() {
        let mut low = LacOperon::new(8);
        low.set(&[1., 20.]);
        let mut high = LacOperon::new(8);
        high.set(&[12., 20.]);
        for _ in 0..600 {
            low.step(crate::dt!(0.1));
            high.step(crate::dt!(0.1));
        }
        for l in [&low, &high] {
            let obs = l.observables();
            let row = |name: &str| obs.iter().find(|o| o.name() == name).copied();
            for name in [
                "operator free, share of the time",
                "protein a cell, averaged",
                "repressors free, share",
            ] {
                let Some(o) = row(name) else {
                    panic!("no row {name}");
                };
                let p = o.predicted().unwrap_or(f64::NAN);
                let sd = o.sd().unwrap_or(0.);
                assert!(
                    (o.value() - p).abs() < 3. * sd + 0.05 * p,
                    "[L] {}: {name} {} ± {sd} against {p}",
                    l.inducer,
                    o.value()
                );
            }
        }
        // The switch the inducer throws: several times the protein at the higher level.
        assert!(high.law().2 > 2. * low.law().2);
    }
}
