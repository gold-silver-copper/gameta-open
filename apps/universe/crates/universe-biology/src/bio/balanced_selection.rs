//! Four more beyond the first set: two forms of a gene both kept by selection, light off
//! a thin film, a nucleus whose daughter decays too, a gas spreading into an empty half.

use crate::Switch;
use crate::bio::hardy_weinberg::Population;
use crate::{
    Anchor, Axis, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// A gene with two forms where both pure kinds fare worse than the mixed: neither form is
/// lost, and the share of each settles where the two losses balance.
#[derive(Clone)]
pub struct Balanced {
    pub population: Population,
    pub top: f64,
    pub bottom: f64,
    pub both: bool,
    /// A's share summed over the generations since each run had time to settle (25 in or
    /// later), over every run since the last start, and how many; and the last generation seen.
    pub late: (f64, f64),
    pub seen: usize,
}

pub const BAL_PARAMS: &[Param] = &[
    Param::new("AA that do not breed", 0.05, 0.5, 0.15).word("share"),
    Param::new("aa that do not breed", 0.2, 0.9, 0.6).word("share"),
];
pub const BREEDERS: f64 = 200.;

impl Balanced {
    pub fn new(seed: u64) -> Self {
        let mut population = Population::new(seed);
        population.set(&[BREEDERS, 0.5]);
        let mut b = Self {
            population,
            top: 0.15,
            bottom: 0.6,
            both: true,
            late: (0., 0.),
            seen: 0,
        };
        b.tune();
        b
    }
    pub fn tune(&mut self) {
        self.population.selection = self.bottom;
        self.population.selection_top = if self.both { self.top } else { 0. };
    }
    /// The law: A settles at the share s(aa) / (s(AA) + s(aa)).
    pub fn law(&self) -> f64 {
        self.bottom / (self.top + self.bottom)
    }
    /// A's share averaged over the generations since it had time to settle, in every run
    /// since the last start (a run ends where A is lost or takes over, or after 400).
    pub fn settled(&self) -> Option<f64> {
        let (sum, n) = self.late;
        (n >= 10.).then_some(sum / n)
    }
    pub fn afresh(&mut self) {
        self.population.poke();
        self.late = (0., 0.);
        self.seen = self.population.generations;
    }
}

impl Model for Balanced {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, BAL_PARAMS);
        if v != [self.top, self.bottom] {
            [self.top, self.bottom] = v;
            self.tune();
            self.afresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.both {
            self.both = on;
            self.tune();
            self.afresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.population.step(dt);
        if self.population.generations != self.seen {
            self.seen = self.population.generations;
            if let Some(l) = self.population.history().last()
                && l[0] >= 25.
            {
                self.late.0 += l[1];
                self.late.1 += 1.;
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let h = self.population.history();
        let (n, now) = h.last().map_or((0., 0.5), |l| (l[0], l[1]));
        let law = self.law();
        let mut out = vec![
            Observable::new("A now", now).word("share"),
            Observable::new("generation", n),
            self.population.mixed_row(),
            Observable::new("mixed kind, if A were there", 2. * law * (1. - law)).word("share"),
        ];
        if let Some(p) = self.settled() {
            // Chance in who breeds keeps the share wandering about where it settles.
            let late = self.late.1;
            let wander = (law * (1. - law) / (2. * BREEDERS) / (self.top + self.bottom)).sqrt();
            out.insert(
                0,
                Observable::new("A, over the generations since it settled", p)
                    .word("share")
                    .against(law)
                    .spread(wander / (late * (self.top + self.bottom)).sqrt().max(1.) + 0.01),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The newest generation as pairs: AA gold, the mixed kind half and half, aa violet;
        // under them A's share, generation by generation, and where the law puts it.
        let alpha = [0.5, 1., 0.5];
        self.population
            .draw_pairs(stage, [[0.14, 0.14], [0.053, 0.045]], 25, 0.008, alpha);
        let strip = crate::kit::Frame::in_box([0.14, 0.62], [1.44, 0.92], (0., 400.), (0., 1.));
        stage.line([0.14, 0.92], [1.44, 0.92], 0.001, ink::WALL, 1., 0.);
        let law = strip.at([0., self.law()])[1];
        stage.line([0.14, law], [1.44, law], 0.0015, ink::INK, 0.7, 0.);
        strip.curve(stage, &self.population.history(), 0.003, ink::GOLD, 1.);
        stage.tag(
            [0.14, 0.08],
            "each pair an individual: the mixed kind bright, the pure kinds dim",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let h = self.population.history();
        let end = h.last().map_or(40., |p| p[0]).max(40.);
        Plot {
            x: Axis::new("generation", 0., end),
            y: Axis::new("A", 0., 1.).word("share"),
            series: vec![
                Series::measured("A", Trace::Line, h, ink::GOLD),
                Series::theory(
                    "where the losses balance",
                    Trace::Level,
                    vec![[0., self.law()]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.afresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("hardy-weinberg", &self.population)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // Snails: AA dark, Aa banded, aa pale; those that did not breed an empty shell.
        let mut s = self
            .population
            .garden(crate::bio::hardy_weinberg::Organism::Snails, 20, 0.25);
        let lost = self.population.lost;
        s.flat.tag(
            [0.06, 0.07 + 0.075 * 3.],
            format!("did not breed: {} AA, {} aa", lost[0], lost[2]),
            ink::HOT,
            Anchor::Start,
        );
        Some(s)
    }
    crate::inside!(population);
}

pub const BALANCED: Lens = Lens {
    scale: Some(2),
    built_from: &["hardy-weinberg"],
    params: BAL_PARAMS,
    // Judged after about 8400 generations (42 a second): without the loss of AA, A takes
    // over run after run and the settled share averages the runs' late generations.
    switches: &[Switch::term(
        "the loss of AA",
        &["A, over the generations since it settled"],
    )
    .after(200.)],
    inside: &[Inside::new(
        "hardy-weinberg",
        0,
        &["Aa a generation, mean share"],
    )],
    poke: Some("From half and half"),
    ..Lens::new(
        "balanced-selection",
        "Two forms kept by selection",
        Level::Biology,
        "1C",
        |seed| Box::new(Balanced::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_forms_settle_where_their_losses_balance() {
        let mut sum = 0.;
        let mut n = 0.;
        for seed in 0..4 {
            let mut b = Balanced::new(seed);
            for _ in 0..12_000 {
                b.step(crate::dt!(1. / 60.));
            }
            if let Some(p) = b.settled() {
                sum += p;
                n += 1.;
            }
        }
        let law = Balanced::new(0).law();
        assert!((law - 0.8).abs() < 1e-12);
        assert!(n >= 3. && (sum / n - law).abs() < 0.04, "{} {law}", sum / n);
        // With AA unharmed, A goes on rising past it.
        let mut one = Balanced::new(1);
        one.switch(0, false);
        for _ in 0..12_000 {
            one.step(crate::dt!(1. / 60.));
        }
        assert!(one.settled().is_none_or(|p| p > law + 0.05));
    }
}
