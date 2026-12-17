//! Haemoglobin, molecule by molecule: four sites each, two shapes, oxygen
//! binding more tightly to the relaxed shape; counted, the sites fill along a
//! sigmoid (Monod, Wyman and Changeux). And a neuron listening to its
//! synapses: small currents that add, until together they cross threshold.

use crate::Switch;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Oxygen's dissociation constant from the relaxed shape, mmHg, and the tense shape's over it.
pub const K_R: f64 = 2.5;
pub const C: f64 = 0.01;
/// Binding a mmHg a second; shape changes a second at no preference.
pub const K_ON: f64 = 0.2;
pub const K_SHAPE: f64 = 20.;
pub(crate) const MOLECULES: u64 = 200;
/// The share filled's running mean's window, s.
const AVERAGED: f64 = 1.5;

/// The share of sites filled by the MWC law at `p` mmHg, with `l` tense over relaxed when empty.
pub fn mwc(p: f64, l: f64, c: f64) -> f64 {
    let a = p / K_R;
    (a * (1. + a).powi(3) + l * c * a * (1. + c * a).powi(3))
        / ((1. + a).powi(4) + l * (1. + c * a).powi(4))
}

/// Kinds: T0..T4 then R0..R4.
#[derive(Clone)]
pub struct Haemoglobin {
    pub m: MassAction,
    pub p: f64,
    pub l: f64,
    /// The relaxed shape's dissociation constant over the tense shape's.
    pub c: f64,
    pub tense: bool,
    /// Sites filled, a running mean (from the first count, not from zero); and at each
    /// pressure tried.
    pub y: f64,
    mean: crate::kit::Running,
    pub tried: Vec<[f64; 2]>,
    /// The share filled summed over the present half second (its time, its sum), the last
    /// half second's mean, and how long the share has stood still within chance.
    block: [f64; 2],
    last: Option<f64>,
    steady_for: Option<f64>,
}

pub const HB_PARAMS: &[Param] = &[
    Param::new("oxygen", 1., 120., 26.)
        .of::<MillimetreMercury>()
        .log(),
    Param::new("tense over relaxed, empty", 1000., 100_000., 9000.)
        .log()
        .sym("L"),
    Param::new("tense site's hold over relaxed", 0.002, 1., C)
        .log()
        .sym("c"),
];

impl Haemoglobin {
    pub fn new(seed: u64) -> Self {
        let names = [
            ("T0", ink::COOL),
            ("T1", ink::COOL),
            ("T2", ink::COOL),
            ("T3", ink::COOL),
            ("T4", ink::COOL),
            ("R0", ink::HOT),
            ("R1", ink::HOT),
            ("R2", ink::HOT),
            ("R3", ink::HOT),
            ("R4", ink::HOT),
        ];
        let mut counts = [0u64; 10];
        if let Some(c) = counts.first_mut() {
            *c = MOLECULES;
        }
        let mut h = Self {
            m: MassAction::new(seed, &names, &counts, Vec::new()),
            p: 26.,
            l: 9000.,
            c: C,
            tense: true,
            y: 0.,
            mean: crate::kit::Running::default(),
            tried: Vec::new(),
            block: [0.; 2],
            last: None,
            steady_for: None,
        };
        h.rates();
        h
    }
    /// The events: sites filling and emptying in each shape, and each shape turning to the other.
    pub fn rates(&mut self) {
        let l = if self.tense { self.l } else { 1e-6 };
        let mut r = Vec::new();
        for (base, k_off) in [(0usize, K_R / self.c * K_ON), (5, K_R * K_ON)] {
            for i in 0..4usize {
                r.push(Reaction::new(
                    &[base + i],
                    &[base + i + 1],
                    (4 - i) as f64 * K_ON * self.p,
                ));
                r.push(Reaction::new(
                    &[base + i + 1],
                    &[base + i],
                    (i + 1) as f64 * k_off,
                ));
            }
        }
        for i in 0..5usize {
            let ratio = (l * self.c.powi(i as i32)).sqrt();
            r.push(Reaction::new(&[i], &[5 + i], K_SHAPE / ratio));
            r.push(Reaction::new(&[5 + i], &[i], K_SHAPE * ratio));
        }
        self.m.e.reactions = r;
        self.m.e.fired = vec![0; self.m.e.reactions.len()];
        // Settling is looked for afresh.
        (self.block, self.last, self.steady_for) = ([0.; 2], None, None);
    }
    /// The share filled taken into half-second blocks: it has settled once a block's mean is
    /// within chance of the one before (twice the spread of their difference, a snapshot's
    /// spread √(y(1 − y)/(4N)) for each); from then the time it has stood still is counted.
    fn settle(&mut self, dt: f64) {
        if let Some(t) = self.steady_for.as_mut() {
            *t += dt;
            return;
        }
        let filled = self.filled();
        let [time, sum] = &mut self.block;
        *time += dt;
        *sum += filled * dt;
        if *time < 0.5 {
            return;
        }
        let mean = *sum / *time;
        self.block = [0.; 2];
        let spread = (mean * (1. - mean) / (4. * MOLECULES as f64)).sqrt();
        if self
            .last
            .is_some_and(|prev| (mean - prev).abs() < 2. * std::f64::consts::SQRT_2 * spread)
        {
            self.steady_for = Some(0.);
        }
        self.last = Some(mean);
    }
    /// The share of sites filled now.
    pub fn filled(&self) -> f64 {
        let sites: f64 = (0..10)
            .map(|k| (k % 5) as f64 * self.m.count(k) as f64)
            .sum();
        sites / (4. * MOLECULES as f64)
    }
    pub fn relaxed(&self) -> f64 {
        (5..10).map(|k| self.m.count(k) as f64).sum::<f64>() / MOLECULES as f64
    }
    pub fn law(&self) -> f64 {
        mwc(self.p, self.l, self.c)
    }
}

impl Model for Haemoglobin {
    fn set(&mut self, values: &[f64]) {
        let [p, l, c] = crate::kit::read(values, HB_PARAMS);
        if (l, c) != (self.l, self.c) {
            self.tried.clear();
        }
        if (p, l, c) != (self.p, self.l, self.c) {
            (self.p, self.l, self.c) = (p, l, c);
            self.rates();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.tense {
            self.tense = on;
            self.rates();
            self.tried.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.m.advance(dt);
        // The share filled is averaged once it has settled (not over the climb to it).
        self.settle(dt.s());
        if self.steady_for.is_some() {
            self.mean.add(self.filled(), dt, crate::step!(AVERAGED));
        } else {
            self.mean = crate::kit::Running::default();
        }
        self.y = self.mean.value;
        let (p, y) = (self.p, self.y);
        self.tried.retain(|q| (q[0] / p - 1.).abs() > 0.04);
        self.tried.push([p, y]);
    }
    fn observables(&self) -> Vec<Observable> {
        let filled = Observable::new("sites filled", self.y)
            .word("share")
            .against(self.law());
        vec![
            // Not yet run, or not yet a window of the mean since the chain settled: no share
            // measured.
            filled.waiting_if(self.m.e.time <= 0. || self.steady_for.is_none_or(|t| t < AVERAGED)),
            Observable::new("molecules relaxed", self.relaxed()).word("share"),
            Observable::new("oxygen", self.p).of::<MillimetreMercury>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Each molecule four sites round its middle: square when tense, round when relaxed.
        let cols = 20;
        let mut idx = 0usize;
        for k in 0..10usize {
            let relaxed = k >= 5;
            let bound = k % 5;
            for _ in 0..self.m.count(k) {
                let (c, r) = (idx % cols, idx / cols);
                idx += 1;
                let at = [0.14 + 0.068 * c as f32, 0.14 + 0.078 * r as f32];
                let body = if relaxed { ink::HOT } else { ink::COOL };
                if relaxed {
                    stage.ring(at, 0.02, 0.004, body, 0.9, 0.3);
                } else {
                    stage.rect(
                        [at[0] - 0.019, at[1] - 0.019],
                        [at[0] + 0.019, at[1] + 0.019],
                        0.004,
                        body,
                        0.25,
                        0.,
                    );
                }
                for s in 0..4usize {
                    let a = std::f32::consts::FRAC_PI_2 * s as f32 + 0.785;
                    let q = [at[0] + 0.011 * a.cos(), at[1] + 0.011 * a.sin()];
                    if s < bound {
                        stage.disc(q, 0.006, ink::GOLD, 1., 0.8);
                    } else {
                        stage.disc(q, 0.004, ink::DIM, 0.8, 0.);
                    }
                }
            }
        }
        stage.tag(
            [0.1, 0.07],
            "square: tense; round: relaxed; gold: oxygen",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (l, c) = (self.l, self.c);
        let mut tried = self.tried.clone();
        tried.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Plot {
            x: Axis::new("oxygen", 0., 120.).of::<crate::units::MillimetreMercury>(),
            y: Axis::new("sites filled", 0., 1.05).word("share"),
            series: vec![
                Series::measured("counted", Trace::Dots, tried, ink::HOT),
                Series::law("MWC", 0., 120., 120, |p| mwc(p, l, c)),
                Series::law("one shape", 0., 120., 120, |p| p / (K_R + p)),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.m)]
    }
    /// The molecules in three dimensions, each in its place on a grid: tense (compact, blue)
    /// or relaxed (its halves turned, red), with as many of its four haems holding oxygen as
    /// the model counts; as many of each kind as the model holds. `D(0)` molecules, `D(1)`
    /// the oxygen, mmHg; `D(HB_SLOTS + k)` molecule k's kind: 5 if relaxed, plus its oxygens.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "haemoglobin",
            View {
                at: [0.3, 0., 0.3],
                distance: 4.4,
                yaw: 0.35,
                pitch: 0.6,
            },
        );
        let n: u64 = (0..10).map(|k| self.m.count(k)).sum();
        let n = n as usize;
        s.put(0, n as f32);
        s.put(1, self.p as f32);
        let runs: Vec<_> = (0..10)
            .map(|k| (k as f32, self.m.count(k) as usize))
            .collect();
        s.put_scattered(HB_SLOTS, n, &runs);
        let tense: u64 = (0..5).map(|k| self.m.count(k)).sum();
        let held: u64 = (0..10).map(|k| self.m.count(k) * (k as u64 % 5)).sum();
        s.key(&[
            (format!("{tense} tense"), ink::COOL),
            (format!("{} relaxed", n as u64 - tense), ink::HOT),
            (
                format!("{held} of {} sites holding oxygen", 4 * n),
                ink::GOLD,
            ),
        ]);
        s.flat.tag(
            [0.06, 0.93],
            format!("oxygen {} mmHg", crate::short(self.p)),
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.5, 0.])];
        Some(s)
    }
}

/// The molecules' grid in three dimensions, columns by rows, and where their kinds are read.
pub const HB_GRID: [usize; 2] = [20, 10];
pub const HB_SLOTS: usize = 8;

pub const HAEMOGLOBIN: crate::Lens = crate::Lens {
    scale: Some(-8),
    built_from: &["mass-action"],
    formula: Some("mwc"),
    params: HB_PARAMS,
    switches: &[Switch::term("the tense shape", &["sites filled"])],
    poke: Some("Clear the curve"),
    ..crate::Lens::new(
        "haemoglobin",
        "Haemoglobin takes up oxygen",
        crate::Level::Biology,
        "3B",
        |seed| Box::new(Haemoglobin::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_holds_each_kind_as_often_as_the_model_counts_it() {
        let mut h = Haemoglobin::new(6);
        for _ in 0..20 {
            h.step(crate::dt!(0.1));
            let s = h.solid().unwrap();
            let n: u64 = (0..10).map(|k| h.m.count(k)).sum();
            assert_eq!(s.data.first().copied(), Some(n as f32));
            let kinds = s.data.get(HB_SLOTS..).unwrap_or(&[]);
            assert_eq!(kinds.len() as u64, n);
            for k in 0..10 {
                let shown = kinds.iter().filter(|v| **v == k as f32).count() as u64;
                assert_eq!(shown, h.m.count(k), "kind {k}");
            }
        }
        assert!(HB_GRID[0] * HB_GRID[1] >= MOLECULES as usize);
    }

    #[test]
    fn counted_sites_fill_along_the_mwc_sigmoid_and_one_shape_gives_a_hyperbola() {
        let mut h = Haemoglobin::new(1);
        for p in [10., 26., 60.] {
            h.set(&[p, 9000.]);
            h.m.advance(crate::dt!(5.));
            let mut y = 0.;
            for _ in 0..200 {
                h.m.advance(crate::dt!(0.1));
                y += h.filled() / 200.;
            }
            assert!((y - h.law()).abs() < 0.04, "{p}: {y} {}", h.law());
        }
        // The law: half filled near 24 mmHg, and steeper than one shape's hyperbola.
        assert!((mwc(24.3, 9000., C) - 0.5).abs() < 0.01);
        assert!(mwc(10., 9000., C) < 10. / (K_R + 10.) * 0.2);
    }
}
