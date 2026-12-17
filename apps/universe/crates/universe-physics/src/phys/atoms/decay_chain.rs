use super::alpha_decay::{self, half_life_of};
use super::beta_decay::{self, half_life, half_life_apart};
use super::binding_energy::name;
use super::kernel;
use crate::kit::Graph;
use crate::math::Decays;
use crate::math::differential::linear_flow;
use crate::math::functions::ln;
use crate::nuclides::{Nuclide, nuclide};
use crate::phys::Sample;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace,
    curve, ink,
};

/// A nucleus of radon's chain and how it decays: by alpha (its half-life by tunnelling) or by
/// beta (by Fermi's rule).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub nuclide: Nuclide,
    pub alpha: bool,
    /// Its half-life by its model, and the same worked apart.
    pub half_life: Q<Minute>,
    pub apart: Q<Minute>,
}

impl Member {
    fn of(z: u32, a: u32, alpha: bool) -> Option<Self> {
        let (half, apart): (Q<Second>, Q<Second>) = if alpha {
            let e = alpha_decay::Emitter::of(z, a)?;
            (half_life_of(&e), alpha_decay::apart(&e).half_life)
        } else {
            let e = beta_decay::Emitter { z, a };
            (half_life(&e)?, half_life_apart(&e)?)
        };
        Some(Self {
            nuclide: nuclide(z, a)?,
            alpha,
            half_life: half.to(),
            apart: apart.to(),
        })
    }
}

/// The pairs of radon's daughters the lens runs, by the parent's A: polonium-218 (alpha) into
/// lead-214, and lead-214 (beta) into bismuth-214.
/// A member as (Z, A, whether it decays by alpha).
type Nucleus = (u32, u32, bool);

const PAIRS: &[(Nucleus, Nucleus)] = &[
    ((84, 218, true), (82, 214, false)),
    ((82, 214, false), (83, 214, false)),
];

/// The pair whose parent's A is nearest `a`.
fn pair_near(a: f64) -> Option<(Member, Member)> {
    let ((pz, pa, palpha), (dz, da, dalpha)) = PAIRS.iter().copied().min_by(|x, y| {
        (f64::from(x.0.1) - a)
            .abs()
            .total_cmp(&(f64::from(y.0.1) - a).abs())
    })?;
    Some((Member::of(pz, pa, palpha)?, Member::of(dz, da, dalpha)?))
}

/// Nuclei that decay into nuclei that decay too: the daughters build up, then die away.
#[derive(Clone)]
pub struct Chain {
    /// The parents: a sample of radioactive nuclei.
    pub parents: Sample,
    pub daughters: Decays,
    /// The parent and the daughter, each with its half-life by its model.
    pub pair: Option<(Member, Member)>,
    /// The parent's and the daughter's half-lives.
    pub half: (Q<Minute>, Q<Minute>),
    /// The parent nuclei at the start.
    pub count: Q<count::Nuclei>,
    /// The minutes run each second.
    pub pace: Q<Minute>,
    /// The most daughters there have been, and when.
    most: (f64, Q<Minute>),
    curve: Vec<[f64; 2]>,
}

/// The sliders, each in its unit.
const PARENT: Slider<count::Nucleons> = Slider::new(
    0,
    Range::new("the parent's nucleons, A", 214., 218., 218.)
        .whole()
        .sym("A"),
);
const PACE: Slider<Minute> = Slider::new(1, Range::new("minutes run each second", 1., 10., 4.));
const COUNT: Slider<count::Nuclei> = Slider::new(
    2,
    Range::new("parent nuclei at the start", 300., 1500., 900.)
        .whole()
        .sym("N_0"),
);

const ONE: Q<Pure> = Q::new(1.);
const MINUTE: Q<Minute> = Q::new(1.);

pub const CHAIN_PARAMS: &[Param] = &[PARENT.param, PACE.param, COUNT.param];

impl Chain {
    pub fn new(seed: u64) -> Self {
        let pair = pair_near(PARENT.start().value());
        let mut parents = Sample::new(seed);
        parents.nuclei.unit = crate::units::Given::of::<Minute>();
        let mut c = Self {
            parents,
            daughters: Decays::new(seed + 1, 0, crate::rate!(1.)),
            half: pair.map_or((Q::new(f64::NAN), Q::new(f64::NAN)), |(p, d)| {
                (p.half_life, d.half_life)
            }),
            pair,
            count: COUNT.start(),
            pace: PACE.start(),
            most: (0., Q::new(0.)),
            curve: Vec::new(),
        };
        c.again();
        c
    }
    pub fn again(&mut self) {
        let (a, b) = self.rates();
        self.parents.nuclei.rate = crate::Rate::or_none(a.value());
        self.parents.nuclei.restart(self.count.value() as usize);
        self.parents.afresh();
        self.daughters.rate = crate::Rate::or_none(b.value());
        self.daughters.restart(0);
        self.most = (0., Q::new(0.));
        self.curve.clear();
    }
    /// The decay constants λ₁ = ln 2 / t½ of the parent and λ₂ of the daughter.
    fn rates(&self) -> (Q<PerMinute>, Q<PerMinute>) {
        let ln2 = ONE * ln(2.);
        ((ln2 / self.half.0).to(), (ln2 / self.half.1).to())
    }
    /// The law: the daughters after t minutes, N₀ λ₁/(λ₂ − λ₁) (e^(−λ₁t) − e^(−λ₂t)).
    pub fn law(&self, t: f64) -> f64 {
        let (a, b) = self.rates();
        let (a, b, n0) = (a.value(), b.value(), self.count.value());
        if (a - b).abs() < 1e-9 {
            n0 * a * t * (-a * t).exp()
        } else {
            n0 * a / (b - a) * ((-a * t).exp() - (-b * t).exp())
        }
    }
    /// The daughters after t minutes by the linear system's own law: e^(At) on (N₀, 0).
    fn by_equations(&self, t: f64) -> f64 {
        let (a, b) = self.rates();
        let (a, b) = (a.value(), b.value());
        let [_, daughters] = linear_flow([[-a, 0.], [a, -b]], [self.count.value(), 0.], t);
        daughters
    }
    /// The law: when the daughters are most, ln(λ₂/λ₁) / (λ₂ − λ₁).
    pub fn law_most(&self) -> Q<Minute> {
        let (a, b) = self.rates();
        if (a - b).abs().value() < 1e-9 {
            (ONE / a).to()
        } else {
            let ratio: Q<Pure> = (b / a).to();
            (ONE * ratio.value().ln() / (b - a)).to()
        }
    }
    /// The chance spread of when the daughters seem most: the top is where they come as fast
    /// as they go, λ₁P = λ₂D, so its time moves by the chance spread of λ₁P − λ₂D there (the
    /// parents left a binomial count, the daughters about Poisson's) over how fast that falls,
    /// |D''|.
    pub fn most_spread(&self) -> Q<Minute> {
        let t = self.law_most().value();
        let top = self.law(t).max(1.);
        let e = 1e-3 * t.max(1e-3);
        let bend = ((self.law(t + e) - 2. * top + self.law(t - e)) / (e * e)).abs();
        if bend < 1e-12 {
            return self.law_most();
        }
        let (a, b) = self.rates();
        let (a, b, n0) = (a.value(), b.value(), self.count.value());
        let left = (-a * t).exp();
        let wander = a * a * n0 * left * (1. - left) + b * b * top;
        MINUTE * (wander.sqrt() / bend)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.02));
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            let ended = self.parents.advance(h);
            self.daughters.advance(h);
            if ended > 0 {
                self.daughters.add(ended);
            }
        }
        let (t, n) = (self.parents.nuclei.time(), self.daughters.left() as f64);
        // Smoothed over a little while, so one nucleus more or less does not move the peak.
        crate::kit::timed(&mut self.curve, [t, n]);
        let recent: Vec<f64> = self.curve.iter().rev().take(20).map(|p| p[1]).collect();
        let mean = recent.iter().sum::<f64>() / recent.len().max(1) as f64;
        if mean > self.most.0 {
            self.most = (mean, MINUTE * (t - 10. * dt.s().max(1e-9)));
        }
    }
}

impl Chain {
    /// Each parent's place as the scene shows it: the parent while it is there; once it has
    /// decayed, the daughter it became (the daughters taken in the order the parents
    /// decayed), gold while that is there and dark once it too has decayed; each decay's flash.
    pub fn kinds(&self) -> Vec<(u8, f64)> {
        let parents = crate::phys::nucleus_kinds(&self.parents.nuclei, 1);
        let daughters = crate::phys::nucleus_kinds(&self.daughters, 2);
        let mut decayed: Vec<usize> = (0..parents.len())
            .filter(|i| parents.get(*i).is_some_and(|p| p.0 == 3))
            .collect();
        // Longest ago first: the order the daughters were added in.
        let ago = |i: &usize| self.parents.nuclei.ended().get(*i).copied().unwrap_or(0.);
        decayed.sort_by(|a, b| ago(b).total_cmp(&ago(a)));
        let mut out = parents.clone();
        for (j, i) in decayed.into_iter().enumerate() {
            if let (Some(slot), Some(d), Some(p)) =
                (out.get_mut(i), daughters.get(j), parents.get(i))
            {
                // The parent's own flash while it lasts, then the daughter's.
                *slot = (d.0, if d.0 == 3 { d.1 } else { p.1 });
            }
        }
        out
    }
}

impl Model for Chain {
    fn set(&mut self, values: &[f64]) {
        self.pace = PACE.read(values);
        let pair = pair_near(PARENT.read(values).value());
        let count = COUNT.read(values);
        if pair != self.pair || count != self.count {
            if let Some((p, d)) = pair {
                self.half = (p.half_life, d.half_life);
            }
            self.pair = pair;
            self.count = count;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * self.pace.value());
        if kernel::run_time::<Minute>(&self.parents.nuclei) > self.half.0.max(self.half.1) * 5. {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let time = kernel::run_time::<Minute>(&self.parents.nuclei);
        let t = time.value();
        let (rate, _) = self.rates();
        let kept: Q<Pure> = (rate * time).to();
        let mut out = vec![
            // Daughters made and lost by chance: about Poisson's spread.
            Count::new("daughter nuclei", self.daughters.left() as u64, "nuclei")
                .expected(self.law(t))
                .row(),
            Row::new("time since the sample began", time).row(),
            // The daughters the rate equations give, N₁′ = −λ₁N₁, N₂′ = λ₁N₁ − λ₂N₂, by the
            // linear systems' own law, against the closed form apart.
            Row::new(
                "daughters, by the rate equations",
                ONE * self.by_equations(t),
            )
            .against(ONE * self.law(t))
            .row(),
        ];
        // Each parent is still there with the chance e^(−λ₁t): binomial; once less than half
        // a parent is expected, every one has gone and the row has nothing left to count.
        let still = (-kept.value()).exp();
        if self.count.value() * still >= 0.5 {
            out.insert(
                1,
                Count::new("parent nuclei", self.parents.nuclei.left() as u64, "nuclei")
                    .of_trials(self.count.value() as u64, still)
                    .row(),
            );
        }
        // Each half-life by its model (tunnelling, or Fermi's rule), against it worked apart.
        if let Some((p, d)) = self.pair {
            out.push(
                Row::new("parent's half-life", p.half_life)
                    .against(p.apart)
                    .row(),
            );
            out.push(
                Row::new("daughter's half-life", d.half_life)
                    .against(d.apart)
                    .row(),
            );
        }
        if time > self.law_most() * 1.6 {
            out.insert(
                1,
                Row::new("daughters were most at", self.most.1)
                    .against(self.law_most())
                    .spread(self.most_spread())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.parents
            .nuclei
            .draw_units(stage, [0.1, 0.18], [0.72, 0.9], [ink::GREEN, ink::DIM]);
        // The daughters still there, as many discs.
        stage.rect([0.86, 0.18], [1.5, 0.9], 0.02, ink::WALL, 0.4, 0.);
        stage.pile(
            [0.88, 0.2],
            [1.48, 0.88],
            self.daughters.left(),
            0.024,
            ink::GOLD,
        );
        stage.arrow([0.74, 0.54], [0.84, 0.54], 0.003, ink::MUTED, 0.9, 0.);
        let Some((p, d)) = self.pair else { return };
        let by = |m: &Member| if m.alpha { "α" } else { "β" };
        stage.tag(
            [0.1, 0.12],
            format!(
                "{} ({}, t½ {} min; dim: decayed)",
                name(&p.nuclide),
                by(&p),
                crate::short(p.half_life.value())
            ),
            ink::GREEN,
            Anchor::Start,
        );
        stage.tag(
            [0.86, 0.12],
            format!(
                "{} still there ({}, t½ {} min)",
                name(&d.nuclide),
                by(&d),
                crate::short(d.half_life.value())
            ),
            ink::GOLD,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = 5. * self.half.0.max(self.half.1).value();
        let law = curve(0., end, 120, |t| self.law(t));
        Graph::<Minute, Pure>::new(
            Axis::new("time", 0., end),
            Axis::fit(
                "daughter nuclei",
                law.iter().chain(&self.curve).map(|p| p[1]),
            ),
        )
        .measured(
            "counted",
            Trace::Line,
            self.curve.iter().map(|p| (MINUTE * p[0], ONE * p[1])),
            ink::GOLD,
        )
        .law(|t| ONE * self.law(t.value()))
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.41, 0.54]), Some([1.18, 0.54])]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.vial())
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("radioactive-decay", &self.parents),
            ("exponential", &self.daughters),
        ]
    }
    crate::inside!(parents, daughters);
}

/// Where the nuclei start in the scene `vial`'s data, two floats each, room for [`MOST`]; then
/// the rows of a layer, two floats a row (its first cell and its cells either side).
const AT: usize = crate::phys::NUC_AT;
const MOST: usize = 1500;
const ROWS_AT: usize = AT + 2 * MOST;
/// The radius the lattice keeps inside (the scene's `VIAL_LATTICE`), and the height it may
/// fill from the vial's foot.
const LATTICE: f64 = 0.62;
const ROOM: f64 = 2.08;

/// The vial's lattice for `n` nuclei, its cells as large as still hold them: their size, the
/// layers, the cells a layer and a layer's rows.
fn vial_cells(n: usize) -> (f64, usize, usize, Vec<[usize; 2]>) {
    let mut g = 0.3f64;
    loop {
        let (rows, per) = super::dating::rows_in(LATTICE, g);
        let layers = (ROOM / g).floor() as usize;
        if per * layers >= n || g < 0.02 {
            return (g, layers, per, rows);
        }
        g *= 0.98;
    }
}

impl Chain {
    /// The sample in three dimensions: a sealed vial of solution, each nucleus a bead where it
    /// stays, green while a parent, gold once the daughter it became, dark once that has
    /// decayed too; the parent's decay flashing hot, the daughter's blue.
    pub fn vial(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let kinds = self.kinds();
        let n = kinds.len().min(MOST);
        let (g, layers, per, rows) = vial_cells(n);
        let mut s = Solid::new(
            "vial",
            View {
                at: [0., 0.95, 0.],
                distance: 4.6,
                yaw: 0.4,
                pitch: 0.32,
            },
        );
        s.put(0, n as f32);
        s.put(1, rows.len() as f32);
        s.put(2, g as f32);
        s.put(3, layers as f32);
        s.put(4, per as f32);
        for (i, (k, f)) in kinds.iter().take(n).enumerate() {
            s.put(AT + 2 * i, f32::from(*k));
            s.put(AT + 2 * i + 1, f.min(9.) as f32);
        }
        for (j, [first, half]) in rows.iter().enumerate() {
            s.put(ROWS_AT + 2 * j, *first as f32);
            s.put(ROWS_AT + 2 * j + 1, *half as f32);
        }
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{} {} left",
                self.parents.nuclei.left(),
                self.pair.map_or(String::new(), |(p, _)| name(&p.nuclide))
            ),
            ink::GREEN,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.14],
            format!(
                "{} {} there",
                self.daughters.left(),
                self.pair.map_or(String::new(), |(_, d)| name(&d.nuclide))
            ),
            ink::GOLD,
            Anchor::Start,
        );
        s.flat
            .tag([0.06, 0.86], "green: parent", ink::GREEN, Anchor::Start);
        s.flat
            .tag([0.06, 0.91], "gold: daughter", ink::GOLD, Anchor::Start);
        s.flat.tag(
            [0.06, 0.96],
            "dark: daughter decayed",
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([-0.25, 0.7, 0.3]), Some([0.25, 1.3, 0.3])];
        s
    }
}

pub const CHAIN: Lens = Lens {
    scale: Some(-14),
    params: CHAIN_PARAMS,
    inside: &[
        // Three minutes in, polonium-218's two half-lives: where parents that wear out stray.
        crate::Inside::new(
            "radioactive-decay",
            0,
            &["daughter nuclei", "parent nuclei"],
        )
        .after(0.75),
        crate::Inside::new("exponential", 0, &["daughter nuclei"]).after(4.),
    ],
    poke: Some("A fresh sample"),
    ..crate::phys::spine::lens_of("decay-chain", "4E", |seed| Box::new(Chain::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_shows_each_parent_and_daughter_as_the_model_counts_them() {
        let mut c = Chain::new(5);
        for _ in 0..80 {
            c.step(crate::dt!(0.1));
            let s = c.solid().unwrap_or_else(|| {
                crate::solid::Solid::new(
                    "nuclei",
                    crate::solid::View {
                        at: [0.; 3],
                        distance: 1.,
                        yaw: 0.,
                        pitch: 0.,
                    },
                )
            });
            let n = c.parents.nuclei.units().len();
            assert_eq!(s.data.first().copied(), Some(n as f32));
            let kinds: Vec<f32> = (0..n)
                .map(|i| {
                    s.data
                        .get(crate::phys::NUC_AT + 2 * i)
                        .copied()
                        .unwrap_or(0.)
                })
                .collect();
            let count = |k: f32| kinds.iter().filter(|v| **v == k).count();
            assert_eq!(count(1.), c.parents.nuclei.left());
            assert_eq!(count(2.), c.daughters.left());
            assert_eq!(count(3.), n - c.parents.nuclei.left() - c.daughters.left());
        }
        // A lone sample: each bead is its own nucleus, there or decayed, and flashes as it decays.
        let mut d = crate::phys::Sample::new(2);
        d.step(crate::dt!(0.5));
        let k = crate::phys::nucleus_kinds(&d.nuclei, 1);
        for (i, (kind, flash)) in k.iter().enumerate() {
            assert_eq!(*kind == 1, d.nuclei.is_left(i));
            assert!(*kind == 1 || *flash < f64::INFINITY);
        }
    }
    #[test]
    fn the_vial_holds_every_nucleus_in_its_own_cell() {
        for n in [300, 900, 1500] {
            let (g, layers, per, rows) = vial_cells(n);
            assert!(per * layers >= n && layers as f64 * g <= ROOM + 1e-9, "{n}");
            assert_eq!(rows.iter().map(|r| 2 * r[1]).sum::<usize>(), per);
            let mut c = Chain::new(1);
            c.set(&[218., 4., n as f64]);
            let s = c.vial();
            assert_eq!(s.data.get(4).copied(), Some(per as f32));
            for (j, [first, half]) in rows.iter().enumerate() {
                assert_eq!(s.data.get(ROWS_AT + 2 * j).copied(), Some(*first as f32));
                assert_eq!(s.data.get(ROWS_AT + 2 * j + 1).copied(), Some(*half as f32));
                let z = (j as f64 + 0.5 - rows.len() as f64 / 2.) * g;
                let corner = (*half as f64 * g).hypot(z.abs() + g / 2.);
                assert!(corner <= LATTICE + 1e-9);
            }
        }
    }
    #[test]
    fn parents_that_wear_out_break_the_chain_law() {
        // The held sample's nuclei given a memory (a chance rising with age): three minutes
        // in (polonium-218's 1.3 min half-life twice over) the parents left are far from
        // N₀e^(−λt) (the daughters, fed by them, stray less).
        let off = |memoryless: bool| {
            let mut c = Chain::new(3);
            crate::change_inside(
                &mut c,
                &[0],
                crate::Change::Switch {
                    index: 0,
                    on: memoryless,
                },
            );
            for _ in 0..(3. * 60. / 4.) as usize {
                c.step(crate::dt!(1. / 60.));
            }
            let rows = c.observables();
            let off = |name: &str| {
                rows.iter()
                    .find(|o| o.name() == name)
                    .and_then(|o| o.off())
                    .unwrap_or(f64::NAN)
            };
            (off("parent nuclei"), off("daughter nuclei"))
        };
        let (p, d) = off(true);
        assert!(p < 0.15 && d < 0.15, "{p} {d}");
        let (p, _) = off(false);
        assert!(p > 0.2, "{p}");
        // The daughters that wear out instead (none decays young): ten minutes in (lead-214's
        // half-life is 24) more are there than the law gives; over eight samples, far beyond
        // chance.
        let daughters = |seed: u64, memoryless: bool| {
            let mut c = Chain::new(seed);
            crate::change_inside(
                &mut c,
                &[1],
                crate::Change::Switch {
                    index: 0,
                    on: memoryless,
                },
            );
            for _ in 0..(10. * 60. / 4.) as usize {
                c.step(crate::dt!(1. / 60.));
            }
            c.observables()
                .iter()
                .find(|o| o.name() == "daughter nuclei")
                .and_then(|o| o.off())
                .unwrap_or(f64::NAN)
                / 8.
        };
        let on: f64 = (0..8).map(|s| daughters(s, true)).sum();
        let off: f64 = (0..8).map(|s| daughters(s, false)).sum();
        assert!(on < 0.05 && off > 0.1f64.max(4. * on), "{on} {off}");
    }

    #[test]
    fn daughters_build_up_and_die_away_as_the_chain_law_says() {
        let mut sum_peak = 0.;
        let mut sum_at = 0.;
        let mut sum_at2 = 0.;
        let rounds = 8;
        for seed in 0..rounds {
            let mut c = Chain::new(seed);
            let peak = c.law_most().value();
            while c.parents.nuclei.time() < peak {
                c.advance(crate::dt!(1. / 60.));
            }
            sum_peak += c.daughters.left() as f64 / rounds as f64;
            while c.parents.nuclei.time() < 3. * peak {
                c.advance(crate::dt!(1. / 60.));
            }
            let at = c.most.1.value();
            sum_at += at / rounds as f64;
            sum_at2 += at * at / rounds as f64;
        }
        let c = Chain::new(0);
        let (most, spread) = (c.law_most().value(), c.most_spread().value());
        assert!((sum_peak / c.law(most) - 1.).abs() < 0.06, "{sum_peak}");
        assert!((sum_at / most - 1.).abs() < 0.2, "{sum_at} {most}");
        // The peak's time scatters from sample to sample by about its chance spread.
        let sd = (sum_at2 - sum_at * sum_at).max(0.).sqrt();
        assert!(sd < 2. * spread && sd > 0.25 * spread, "{sd} {spread}");
    }
}
