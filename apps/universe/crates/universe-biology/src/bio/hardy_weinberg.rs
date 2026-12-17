//! Alleles in a population, generation by generation: each new generation's
//! gametes are drawn from the last one's like balls through a row of pegs
//! (going right is drawing allele A), and paired at random into individuals.
//! Random pairing gives the Hardy-Weinberg shares; the drawing makes the
//! allele's frequency drift.

use crate::Switch;
use crate::math::Galton;
use crate::{Anchor, Axis, Dice, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

#[derive(Clone)]
pub struct Population {
    pub draw: Galton,
    pub size: usize,
    pub p0: f64,
    pub random: bool,
    /// Genotypes of the newest generation: AA, Aa, aa.
    pub genotypes: [usize; 3],
    /// Summed over generations: observed heterozygotes and the law's 2pq.
    pub het: f64,
    pub het_law: f64,
    pub hom: f64,
    pub hom_law: f64,
    /// Summed over generations: the chance variance of each generation's heterozygote and
    /// AA shares by the law, a share's p(1 − p)/N.
    pub het_var: f64,
    pub hom_var: f64,
    pub generations: usize,
    pub history: Tape,
    pub dice: Dice,
    pub seen: u64,
    /// Where the next start's allele draws are seeded from: the population's seed, stepped
    /// on at each start.
    pub seed: u64,
    /// The share of aa individuals that do not live to breed (0: none; natural selection
    /// against a, when a holder sets it).
    pub selection: f64,
    /// The share of AA individuals that do not live to breed (a holder's, as `selection`).
    pub selection_top: f64,
    /// How many times A has been lost outright, and how many times it has taken over.
    pub ended: [u64; 2],
    /// Of the newest generation, how many of each genotype did not live to breed.
    pub lost: [usize; 3],
}

pub const POP_PARAMS: &[Param] = &[
    Param::new("individuals", 10., 200., 60.).whole(),
    Param::new("A at the start", 0.1, 0.9, 0.5).word("share"),
];

impl Population {
    pub fn new(seed: u64) -> Self {
        let mut p = Self {
            draw: Galton::with(seed, 120, 1, 0.5),
            size: 60,
            p0: 0.5,
            random: true,
            genotypes: [0; 3],
            het: 0.,
            het_law: 0.,
            hom: 0.,
            hom_law: 0.,
            het_var: 0.,
            hom_var: 0.,
            generations: 0,
            history: Tape::new(400),
            dice: Dice::new(seed ^ 11),
            selection: 0.,
            selection_top: 0.,
            ended: [0; 2],
            lost: [0; 3],
            seen: 0,
            seed,
        };
        p.again();
        p
    }
    pub fn again(&mut self) {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.start();
    }
    /// From the start again on the same draws as the last start.
    fn start(&mut self) {
        self.draw = Galton::with(self.seed ^ 0x5eed, 2 * self.size, 1, self.p0);
        self.seen = 0;
        self.genotypes = [0; 3];
        self.lost = [0; 3];
        (self.het, self.het_law, self.hom, self.hom_law) = (0., 0., 0., 0.);
        (self.het_var, self.hom_var) = (0., 0.);
        self.generations = 0;
        self.history.clear();
        self.history.push([0., self.p0]);
    }
    pub fn p(&self) -> f64 {
        self.draw.walk.walkers.right
    }
    /// One generation drawn: the gametes' alleles, paired.
    pub fn breed(&mut self) {
        let p = self.p();
        let mut alleles: Vec<bool> = self.draw.rights().into_iter().map(|k| k > 0.5).collect();
        if self.random {
            // Shuffle, then pair neighbours.
            for i in (1..alleles.len()).rev() {
                let j = self.dice.below(i + 1);
                alleles.swap(i, j);
            }
        } else {
            alleles.sort();
        }
        let mut g = [0; 3];
        for pair in alleles.chunks(2) {
            if let [a, b] = pair {
                let k = usize::from(!*a) + usize::from(!*b);
                if let Some(x) = g.get_mut(k) {
                    *x += 1;
                }
            }
        }
        self.genotypes = g;
        let n = (alleles.len() / 2).max(1) as f64;
        self.het += g[1] as f64 / n;
        self.het_law += 2. * p * (1. - p);
        self.hom += g[0] as f64 / n;
        self.hom_law += p * p;
        let share_var = |q: f64| q * (1. - q) / n;
        self.het_var += share_var(2. * p * (1. - p));
        self.hom_var += share_var(p * p);
        self.generations += 1;
        // The next generation's gametes come from the alleles of those that live to breed.
        let (mut big, mut all) = (0usize, 0usize);
        self.lost = [0; 3];
        for pair in alleles.chunks(2) {
            if let [x, y] = pair {
                let lost = match (*x, *y) {
                    (true, true) => self.selection_top,
                    (false, false) => self.selection,
                    _ => 0.,
                };
                let lives = lost <= 0. || !self.dice.chance(lost);
                if lives {
                    big += usize::from(*x) + usize::from(*y);
                    all += 2;
                } else if let Some(n) = self.lost.get_mut(usize::from(!*x) + usize::from(!*y)) {
                    *n += 1;
                }
            }
        }
        let a = big as f64 / all.max(1) as f64;
        self.draw.walk.walkers.right = a;
        self.draw.empty();
        if a <= 0. {
            self.ended[0] += 1;
        } else if a >= 1. {
            self.ended[1] += 1;
        }
        if self.history.len() >= 400 || a <= 0. || a >= 1. {
            // Fixed or lost (or long enough): the allele starts again where it began.
            self.draw.walk.walkers.right = self.p0;
            self.history.clear();
            self.history.push([0., self.p0]);
        } else {
            self.history.push([self.history.len() as f64, a]);
        }
        // The gametes already falling were drawn at the old share: draw them again at the new,
        // and count the next generation from an empty row.
        self.draw.walk.home();
        self.seen = 0;
    }
    /// The newest generation as pairs of alleles side by side, A gold and a violet: `row` to a
    /// row from `at`, `pitch` apart, each allele a disc of radius `r`, each genotype (AA, Aa,
    /// aa) at its `alpha` (a row of none is a row of one).
    pub fn draw_pairs(
        &self,
        stage: &mut Stage,
        [at, pitch]: [[f32; 2]; 2],
        row: usize,
        r: f32,
        alpha: [f32; 3],
    ) {
        let inks = [
            (ink::GOLD, ink::GOLD),
            (ink::GOLD, ink::VIOLET),
            (ink::VIOLET, ink::VIOLET),
        ];
        let kinds = self.genotypes.into_iter().zip(inks.into_iter().zip(alpha));
        let pairs = kinds.flat_map(|(n, kind)| std::iter::repeat_n(kind, n));
        let row = row.max(1);
        for (k, ((a, b), alpha)) in pairs.enumerate() {
            let x = at[0] + (k % row) as f32 * pitch[0];
            let y = at[1] + (k / row) as f32 * pitch[1];
            stage.disc([x - r - 0.001, y], r, a, alpha, 0.3);
            stage.disc([x + r + 0.001, y], r, b, alpha, 0.3);
        }
    }
    /// The share of A, generation by generation, since it last started.
    pub fn history(&self) -> Vec<[f64; 2]> {
        self.history.to_vec()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.draw.step(dt);
        if self.draw.balls != self.seen {
            self.seen = self.draw.balls;
            self.breed();
        }
    }
    /// The newborns' mixed kind, its mean share a generation, against the law's 2pq. Each
    /// generation's alleles are drawn at p and paired at random, so the expected share is
    /// 2pq exactly; the spread is a binomial's over every newborn counted.
    pub fn mixed_row(&self) -> Observable {
        let (het, law) = self.shares();
        let born = (self.size * self.generations).max(1) as f64;
        Observable::new("Aa a generation, mean share", het)
            .word("share")
            .against(law)
            .spread((law * (1. - law) / born).sqrt())
    }
    pub fn shares(&self) -> (f64, f64) {
        let n = self.generations.max(1) as f64;
        (self.het / n, self.het_law / n)
    }
}

impl Model for Population {
    fn set(&mut self, values: &[f64]) {
        let [n, p0] = crate::kit::read(values, POP_PARAMS);
        if (n as usize, p0) != (self.size, self.p0) {
            (self.size, self.p0) = (n as usize, p0);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.random {
            self.random = on;
            self.start();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 3.);
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.generations.max(1) as f64;
        let (het, law) = self.shares();
        vec![
            // Each generation's shares are a draw of its pairs: their mean over the generations
            // wanders by the root of the summed chance variance over the generations.
            Observable::new("Aa, mean share", het)
                .against(law)
                .spread(self.het_var.sqrt() / n),
            Observable::new("AA, mean share", self.hom / n)
                .against(self.hom_law / n)
                .spread(self.hom_var.sqrt() / n),
            Observable::new("A now", self.p()).word("share"),
            Observable::new("generations", self.generations as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The newest generation: each individual two alleles side by side.
        self.draw_pairs(stage, [[0.12, 0.12], [0.07, 0.05]], 20, 0.011, [1.; 3]);
        // The allele's share drifting, generation by generation.
        let strip = crate::kit::Frame::in_box([0.1, 0.65], [1.5, 0.95], (0., 400.), (0., 1.));
        stage.line([0.1, 0.95], [1.5, 0.95], 0.0015, ink::DIM, 1., 0.);
        stage.line([0.1, 0.65], [1.5, 0.65], 0.0015, ink::DIM, 1., 0.);
        strip.curve(stage, &self.history.to_vec(), 0.003, ink::GOLD, 1.);
        stage.tag(
            [0.1, 0.62],
            "share of A, generation by generation",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let n = self.generations.max(1) as f64;
        let measured = vec![
            [0., self.hom / n],
            [1., self.het / n],
            [2., 1. - (self.hom + self.het) / n],
        ];
        let law = vec![
            [0., self.hom_law / n],
            [1., self.het_law / n],
            [2., 1. - (self.hom_law + self.het_law) / n],
        ];
        Plot {
            x: Axis::new("AA · Aa · aa", -0.5, 2.5),
            y: Axis::new("mean share", 0., 1.),
            series: vec![
                Series::measured("counted", Trace::Bars, measured, ink::GOLD),
                Series::theory("the law", Trace::Dots, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.13])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.draw)]
    }
    /// The draw inside, its ingredients to take away; never its sliders: the population sets
    /// its chance each generation from the alleles bred.
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.draw as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Switch)
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.garden(Organism::Flowers, 20, 0.25);
        s.flat.tag(
            [0.06, 0.07 + 0.075 * 3.],
            format!("A {}", crate::short(self.p())),
            ink::INK,
            Anchor::Start,
        );
        Some(s)
    }
}

/// The organisms a population is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Organism {
    /// AA red, Aa pink, aa white.
    Flowers,
    /// Each wing case one allele: A red, a yellow.
    Ladybirds,
    /// AA dark shells, Aa banded, aa pale; those that did not breed an empty shell.
    Snails,
}

/// Where the garden scene reads each individual.
pub const GARDEN_SLOTS: usize = 16;

impl Population {
    /// What the garden scene shows in a place, for each individual of the newest
    /// generation in turn: 1 AA, 2 Aa, 3 aa, 4 AA and 5 aa that did not live to breed.
    pub fn kinds(&self) -> Vec<f32> {
        let [aa_big, het, aa] = self.genotypes;
        let [lost_big, _, lost_small] = self.lost;
        let mut out = Vec::new();
        for (kind, n) in [
            (1., aa_big.saturating_sub(lost_big)),
            (4., lost_big.min(aa_big)),
            (2., het),
            (3., aa.saturating_sub(lost_small)),
            (5., lost_small.min(aa)),
        ] {
            out.extend(std::iter::repeat_n(kind, n));
        }
        out
    }
    /// The newest generation in three dimensions as `organism`s, one a place of a grid
    /// about 1.6 times as wide as deep (at most `cols` wide) and `gap` apart, spread over
    /// it; the genotypes' counts as labels.
    /// `D(1)` the organism, `D(2)` columns, `D(3)` the gap, `D(4)` rows,
    /// `D(GARDEN_SLOTS + place)` 0 empty or the kind of [`Population::kinds`].
    pub fn garden(&self, organism: Organism, cols: usize, gap: f32) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let kinds = self.kinds();
        let cols = ((kinds.len() as f64 * 1.6).sqrt().ceil() as usize).clamp(1, cols.max(1));
        let rows = kinds.len().div_ceil(cols).max(1);
        let places = cols * rows;
        let size = (cols as f32 * gap).max(rows as f32 * gap * 1.6);
        let mut s = Solid::new(
            "garden",
            View {
                at: [0., 0., 0.1 * size],
                distance: 0.95 * size + 0.4,
                yaw: 0.15,
                pitch: 0.75,
            },
        );
        s.put(1, organism as u8 as f32);
        s.put(2, cols as f32);
        s.put(3, gap);
        s.put(4, rows as f32);
        let runs: Vec<_> = kinds.iter().map(|kind| (*kind, 1)).collect();
        s.put_scattered(GARDEN_SLOTS, places, &runs);
        let g = self.genotypes;
        s.key(&[
            (format!("{} AA", g[0]), ink::HOT),
            (format!("{} Aa", g[1]), ink::PINK),
            (format!("{} aa", g[2]), ink::INK),
        ]);
        s.spots = vec![Some([0., 0.1, 0.])];
        s
    }
}

pub const DRIFT: crate::Lens = crate::Lens {
    scale: Some(2),
    built_from: &["binomial"],
    formula: Some("hardy-weinberg"),
    params: POP_PARAMS,
    switches: &[Switch::part(
        "random mating",
        "binomial",
        &["Aa, mean share", "AA, mean share"],
    )],
    poke: Some("Start again"),
    ..crate::Lens::new(
        "hardy-weinberg",
        "Alleles in a population",
        crate::Level::Biology,
        "1C",
        |seed| Box::new(Population::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// T5: a frame of no time breeds no generation: the population's history (recorded by
    /// `breed`, which `advance` calls) and its counts stay as they were.
    #[test]
    fn a_frame_of_no_time_breeds_nothing() {
        let mut p = Population::new(4);
        for _ in 0..600 {
            p.step(crate::dt!(1. / 60.));
        }
        let before = (p.history.to_vec(), p.generations);
        for _ in 0..20 {
            p.step(crate::dt!(0.));
        }
        assert_eq!((p.history.to_vec(), p.generations), before);
    }

    /// Pairs drawn a row of none to a row are drawn a row of one: every pair, one under the
    /// other.
    #[test]
    fn pairs_drawn_a_row_of_none_are_drawn_one_a_row() {
        let mut p = Population::new(4);
        p.genotypes = [1, 1, 1];
        let mut stage = Stage::default();
        p.draw_pairs(&mut stage, [[0., 0.], [0.1, 0.1]], 0, 0.01, [1.; 3]);
        assert_eq!(stage.sprites.len(), 6);
    }

    #[test]
    fn the_garden_holds_each_genotype_as_the_newest_generation_counts_it() {
        let mut p = Population::new(4);
        p.selection = 0.4;
        p.selection_top = 0.2;
        for _ in 0..60 {
            p.step(crate::dt!(0.1));
            let s = p.garden(Organism::Snails, 20, 0.25);
            let k = s.data.get(GARDEN_SLOTS..).unwrap_or(&[]);
            let of = |v: f32| k.iter().filter(|x| **x == v).count();
            let [a, h, b] = p.genotypes;
            let [la, lh, lb] = p.lost;
            assert_eq!(lh, 0);
            assert_eq!((of(1.), of(4.)), (a - la, la));
            assert_eq!(of(2.), h);
            assert_eq!((of(3.), of(5.)), (b - lb, lb));
        }
    }

    #[test]
    fn each_seed_draws_its_own_alleles() {
        let path = |seed: u64| {
            let mut p = Population::new(seed);
            for _ in 0..600 {
                p.step(crate::dt!(1. / 60.));
            }
            p.history()
        };
        assert_eq!(path(3), path(3));
        assert_ne!(path(3), path(4));
    }

    #[test]
    fn random_pairing_gives_hardy_weinberg_and_pairing_like_with_like_does_not() {
        let mut p = Population::new(1);
        p.set(&[200., 0.5]);
        while p.generations < 150 {
            p.advance(crate::dt!(0.1));
        }
        let (het, law) = p.shares();
        assert!((het - law).abs() < 0.02, "{het} {law}");
        let mut like = Population::new(1);
        like.set(&[200., 0.5]);
        like.switch(0, false);
        while like.generations < 50 {
            like.advance(crate::dt!(0.1));
        }
        let (het, law) = like.shares();
        assert!(het < 0.02 && law > 0.3, "{het} {law}");
    }
}
