//! Natural selection: the population of "alleles in a population" (gametes drawn through
//! pegs, paired at random), but a share of the aa individuals do not live to breed. The
//! allele A rises generation by generation as p′ = p / (1 − s q²); without selection it only
//! drifts.

use crate::Switch;
use crate::bio::hardy_weinberg::Population;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

#[derive(Clone)]
pub struct Selection {
    pub population: Population,
    pub s: f64,
    pub selecting: bool,
}

const SEL_PARAMS: &[Param] = &[
    Param::new("aa that do not breed", 0.05, 0.6, 0.3).word("share"),
    Param::new("A at the start", 0.05, 0.5, 0.1).word("share"),
];
/// Individuals: many, so that selection, not drift, leads.
const SIZE: f64 = 200.;

impl Selection {
    pub fn new(seed: u64) -> Self {
        let mut population = Population::new(seed);
        population.set(&[SIZE, 0.1]);
        population.selection = 0.3;
        Self {
            population,
            s: 0.3,
            selecting: true,
        }
    }
    /// The law's share of A after `n` generations from p₀: p′ = p / (1 − s q²) each time, at
    /// the s set (whether or not selection is switched on: the law the population is held to).
    pub fn law(&self, n: usize) -> f64 {
        let s = self.s;
        let mut p = self.population.p0;
        for _ in 0..n {
            let q = 1. - p;
            p /= 1. - s * q * q;
        }
        p
    }
    /// The spread chance gives A's share after `n` generations about [`Selection::law`]: each
    /// generation's newborns are paired from alleles drawn at p and each aa lives to breed
    /// with the chance 1 − s, so the next share, the A alleles over all the alleles of those
    /// that breed, has the variance E[(x − p′y)²] / (N E[y]²) (x and y an individual's A
    /// alleles and all its alleles that breed); what came before carries on through
    /// dp′/dp.
    pub fn law_spread(&self, n: usize) -> f64 {
        let s = self.s;
        let size = self.population.size.max(1) as f64;
        let (mut p, mut var) = (self.population.p0, 0f64);
        for _ in 0..n {
            let q = 1. - p;
            let kept = 1. - s * q * q;
            let next = p / kept;
            let ey = 2. * kept;
            let e2 = p * p * (2. - 2. * next).powi(2)
                + 2. * p * q * (1. - 2. * next).powi(2)
                + q * q * (1. - s) * (2. * next).powi(2);
            let slope = (kept - 2. * s * p * q) / (kept * kept);
            var = slope * slope * var + e2 / (size * ey * ey);
            p = next;
        }
        var.sqrt()
    }
    pub fn now(&self) -> (usize, f64) {
        let h = self.population.history();
        h.last()
            .map_or((0, self.population.p0), |l| (l[0] as usize, l[1]))
    }
}

impl Model for Selection {
    fn set(&mut self, values: &[f64]) {
        let [s, p0] = crate::kit::read(values, SEL_PARAMS);
        self.s = s;
        self.population.selection = if self.selecting { s } else { 0. };
        if p0 != self.population.p0 {
            self.population.set(&[SIZE, p0]);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.selecting {
            self.selecting = on;
            self.population.selection = if on { self.s } else { 0. };
            let p0 = self.population.p0;
            self.population.set(&[SIZE, p0]);
            self.population.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.population.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let (n, p) = self.now();
        vec![
            Observable::new("A now", p)
                .word("share")
                .against(self.law(n))
                .spread(self.law_spread(n)),
            Observable::new("generation", n as f64),
            Observable::new("aa now", (1. - p) * (1. - p)).word("share"),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The newest generation as pairs of alleles, the aa ones that do not breed dimmed;
        // below, the share of A rising.
        let total = self.population.genotypes.iter().sum::<usize>().max(1);
        let alpha = [0.95, 0.95, if self.selecting { 0.35 } else { 0.95 }];
        self.population
            .draw_pairs(stage, [[0.12, 0.1], [0.068, 0.05]], 20, 0.01, alpha);
        // A's share over the first 60 generations; later ones at the strip's right edge.
        let strip = crate::kit::Frame::in_box([0.12, 0.65], [1.48, 0.95], (0., 60.), (0., 1.));
        let h = self.population.history();
        let h: Vec<[f64; 2]> = h.iter().map(|p| [p[0].min(60.), p[1]]).collect();
        strip.curve(stage, &h, 0.003, ink::GOLD, 1.);
        stage.line([0.12, 0.95], [1.48, 0.95], 0.0015, ink::DIM, 1., 0.);
        stage.tag(
            [0.12, 0.6],
            format!(
                "gold A, violet a; {} pairs{}",
                total,
                if self.selecting { ", aa dimmed" } else { "" }
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let h = self.population.history();
        let law: Vec<[f64; 2]> = (0..=60).map(|n| [n as f64, self.law(n)]).collect();
        Plot {
            x: Axis::new("generation", 0., 60.),
            y: Axis::new("A", 0., 1.05).word("share"),
            series: vec![
                Series::measured("counted", Trace::Line, h, ink::GOLD),
                Series::theory("the law, each generation", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.population.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("hardy-weinberg", &self.population)]
    }
    /// The newest generation as moths on a sooty trunk, one a place: AA and Aa dark (one A
    /// is enough), aa pale; those that did not live to breed lie on the ground before it,
    /// as many as the model lost. `D(BK_SLOTS + place)` 0 empty, 1 AA, 2 Aa, 3 aa;
    /// `D(BK_SLOTS + BK_PLACES + place)` 1 for each lost.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "bark",
            View {
                at: [0., 1.55, 0.7],
                distance: 5.4,
                yaw: 0.,
                pitch: 0.18,
            },
        );
        let g = self.population.genotypes;
        let lost = self.population.lost;
        let runs: Vec<_> = g
            .iter()
            .enumerate()
            .map(|(k, c)| (k as f32 + 1., *c))
            .collect();
        s.put_scattered(BK_SLOTS, BK_PLACES, &runs);
        s.put_scattered(BK_SLOTS + BK_PLACES, BK_GROUND, &[(1., lost.iter().sum())]);
        let (generation, p) = self.now();
        s.key(&[
            (format!("generation {generation}"), ink::INK),
            (format!("{} dark AA, {} dark Aa", g[0], g[1]), ink::MUTED),
            (format!("{} pale aa", g[2]), ink::GOLD),
            (
                format!("{} did not breed", lost.iter().sum::<usize>()),
                ink::HOT,
            ),
            (format!("A {p}", p = crate::short(p)), ink::INK),
        ]);
        s.spots = vec![Some([0., 1.6, 1.15])];
        Some(s)
    }
    crate::inside!(population);
}

/// The trunk's places for moths, and the ground's for those that did not breed.
pub const BK_PLACES: usize = 208;
pub const BK_GROUND: usize = 100;
pub const BK_SLOTS: usize = 16;

pub const SELECTION: Lens = Lens {
    scale: Some(2),
    built_from: &["hardy-weinberg"],
    params: SEL_PARAMS,
    switches: &[Switch::term("selection against aa", &["A now"])],
    inside: &[crate::Inside::new("hardy-weinberg", 0, &["A now"])],
    poke: Some("From the start"),
    ..Lens::new(
        "selection",
        "Natural selection moves an allele",
        crate::Level::Biology,
        "1C",
        |seed| Box::new(Selection::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trunk_holds_the_newest_generation_and_the_ground_those_lost() {
        let mut sel = Selection::new(3);
        let mut seen_lost = 0;
        for _ in 0..200 {
            sel.step(crate::dt!(0.1));
            let s = sel.solid().unwrap();
            let k = s.data.get(BK_SLOTS..BK_SLOTS + BK_PLACES).unwrap_or(&[]);
            let g = sel.population.genotypes;
            for (kind, n) in g.iter().enumerate() {
                let shown = k.iter().filter(|v| **v == kind as f32 + 1.).count();
                assert_eq!(shown, *n);
            }
            let ground = s.data.get(BK_SLOTS + BK_PLACES..).unwrap_or(&[]);
            let lost: usize = sel.population.lost.iter().sum();
            assert_eq!(
                ground.iter().filter(|v| **v == 1.).count(),
                lost.min(BK_GROUND)
            );
            // Only aa are lost here.
            assert_eq!(sel.population.lost[0] + sel.population.lost[1], 0);
            seen_lost = seen_lost.max(lost);
        }
        assert!(seen_lost > 0);
    }

    #[test]
    fn the_share_of_a_spreads_about_the_recursion_as_chance_says() {
        // Over many populations, A's share at generation 30 lies about the recursion with
        // the law's spread: the z-scores have mean near 0 and standard deviation near 1.
        let (mut sum, mut sq, mut n) = (0., 0., 0.);
        for seed in 0..120 {
            let mut sel = Selection::new(seed);
            while sel.now().0 < 30 {
                sel.step(crate::dt!(0.05));
            }
            let (g, p) = sel.now();
            if g != 30 {
                continue;
            }
            let z = (p - sel.law(g)) / sel.law_spread(g);
            sum += z;
            sq += z * z;
            n += 1.;
        }
        let mean = sum / n;
        let sd = (sq / n - mean * mean).sqrt();
        assert!(n > 100., "{n}");
        assert!(
            mean.abs() < 0.35 && (0.75..1.3).contains(&sd),
            "{mean} {sd}"
        );
    }

    #[test]
    fn the_allele_rises_as_the_recursion_says_and_only_drifts_without_selection() {
        let mut sel = Selection::new(4);
        while sel.now().0 < 20 {
            sel.step(crate::dt!(0.05));
        }
        let (n, p) = sel.now();
        assert!((p - sel.law(n)).abs() < 0.08, "{n}: {p} {}", sel.law(n));
        assert!(p > 0.35, "{p}");
        let mut none = Selection::new(4);
        none.switch(0, false);
        while none.now().0 < 20 {
            none.step(crate::dt!(0.05));
        }
        assert!((none.now().1 - 0.1).abs() < 0.12, "{}", none.now().1);
    }
}
