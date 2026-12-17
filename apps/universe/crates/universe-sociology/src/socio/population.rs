use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::math::Decays;
use crate::math::{Sequence, sequence};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, curve,
    ink,
};

/// A town's people, year by year: each life ends by a steady chance, each person brings
/// births by another; the count is multiplied by one ratio every year.
pub struct Population {
    /// The people: each a unit whose life ends by chance.
    pub people: Decays,
    /// The count by the law: times (1 + births − deaths) a year.
    pub yearly: Algebra,
    pub births: f64,
    pub deaths: f64,
    pub born: bool,
    /// Lives end by chance (the exponential); off, nobody dies.
    pub dying: bool,
    pub owed: f64,
    pub counts: Vec<[f64; 2]>,
    pub dice: Dice,
}

pub const POP_PARAMS: &[Param] = &[
    Param::new("births a thousand a year", 5., 45., 24.),
    Param::new("deaths a thousand a year", 5., 30., 8.),
];
pub const SETTLERS: usize = 500;
/// The most people a run holds: past it the run starts again.
const MOST: usize = 4000;
/// The age pyramid's bands: so many, each so many years.
pub const BANDS: usize = 16;
pub const BAND_YEARS: usize = 5;

impl Population {
    pub fn new(seed: u64) -> Self {
        let mut people = Decays::new(seed, SETTLERS, crate::rate!(0.008));
        people.unit = crate::units::Given::of::<crate::units::Year>();
        let mut p = Self {
            people,
            yearly: sequence(SETTLERS as f64, 1.016),
            births: 24.,
            deaths: 8.,
            born: true,
            dying: true,
            owed: 0.,
            counts: Vec::new(),
            dice: Dice::new(seed ^ 9),
        };
        p.fresh();
        p
    }
    pub fn birth_rate(&self) -> f64 {
        if self.born { self.births / 1000. } else { 0. }
    }
    pub fn fresh(&mut self) {
        let rate = if self.dying { self.deaths / 1000. } else { 0. };
        self.people.rate = crate::Rate::or_none(rate);
        self.people.restart(SETTLERS);
        self.yearly = sequence(SETTLERS as f64, 1. + (self.births - self.deaths) / 1000.);
        self.owed = 0.;
        self.counts = vec![[0., SETTLERS as f64]];
    }
    /// The law: the count after t years, N₀ (1 + b − d)^t.
    pub fn law(&self, years: f64) -> f64 {
        SETTLERS as f64 * (1. + (self.births - self.deaths) / 1000.).powf(years)
    }
    /// The living by age, a band each `BAND_YEARS` years, youngest first.
    pub fn ages(&self) -> [usize; BANDS] {
        let mut bands = [0; BANDS];
        for age in self.people.units().iter().flatten() {
            let b = ((*age / BAND_YEARS as f64).floor().max(0.) as usize).min(BANDS - 1);
            if let Some(n) = bands.get_mut(b) {
                *n += 1;
            }
        }
        bands
    }
    pub fn advance(&mut self, years: crate::Dt) {
        let mut left = crate::bounded(years, crate::step!(0.25));
        // A run past the most people it holds is over: no more of it is run.
        while left.s() > 1e-12 && self.people.left() <= MOST {
            let h = left.at_most(0.25);
            left -= h;
            // Births: each person a chance; the newborn join the living.
            let living = self.people.left();
            let mean = self.birth_rate() * living as f64 * h.s();
            let whole = mean.floor();
            let n = whole as usize + usize::from(self.dice.chance(mean - whole));
            self.people.advance(h);
            if n > 0 {
                self.people.add(n);
            }
            self.owed += h.s();
            while self.owed >= 1. {
                self.owed -= 1.;
                self.yearly.grow();
                self.counts
                    .push([self.people.time(), self.people.left() as f64]);
            }
        }
    }
}

impl Model for Population {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, POP_PARAMS);
        if v != [self.births, self.deaths] {
            [self.births, self.deaths] = v;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.born => self.born = on,
            1 if on != self.dying => self.dying = on,
            _ => return,
        }
        self.fresh();
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 6.);
        if self.people.time() >= 80. || self.people.left() > MOST {
            self.fresh();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let t = self.people.time();
        let law = self.law(t);
        let growth = (self.births - self.deaths) / 1000.;
        let mut out = vec![
            Observable::new("people", self.people.left() as f64)
                .against(law)
                .spread(
                    (law * (self.births + self.deaths) / 1000. * t)
                        .sqrt()
                        .max(1.),
                ),
            Observable::new("years", t),
            Observable::new("each year multiplies by", 1. + growth),
        ];
        if growth > 0. {
            out.push(
                Observable::new("doubles in", std::f64::consts::LN_2 / (1. + growth).ln())
                    .of::<Year>(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The town's people by age, youngest at the foot: a figure for `each` people.
        let bands = self.ages();
        let most = bands.iter().copied().max().unwrap_or(0);
        let (left, right, foot, top) = (0.16f32, 0.96f32, 0.9f32, 0.2f32);
        let row = (foot - top) / BANDS as f32;
        let gap = row * 0.62;
        let room = ((right - left) / gap).floor().max(1.) as usize;
        let each = most.div_ceil(room).max(1);
        let mid = (left + right) * 0.5;
        for (b, n) in bands.iter().enumerate() {
            let y = foot - row * b as f32;
            let figures = (*n as f64 / each as f64).round() as usize;
            let x0 = mid - gap * figures as f32 * 0.5;
            for k in 0..figures {
                let c = if b == 0 { ink::GOLD } else { ink::WARM };
                kit::Figure::new([x0 + gap * (k as f32 + 0.5), y - row * 0.08], row * 0.8, c)
                    .draw(stage);
            }
            if b % 4 == 0 {
                stage.tag(
                    [left - 0.02, y - row * 0.35],
                    format!("{}", b * BAND_YEARS),
                    ink::MUTED,
                    Anchor::End,
                );
            }
        }
        stage.tag([0.06, top - 0.02], "age, years", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.94, 0.95],
            format!("each figure: {each} people"),
            ink::MUTED,
            Anchor::End,
        );
        // Beside the town, the count year by year against the law's.
        let top = self.law(80.).max(SETTLERS as f64 * 1.2);
        let f = kit::Frame::in_box([1.02, 0.3], [1.47, 0.9], (0., 80.), (0., top));
        for p in &self.counts {
            let (foot, head) = (f.at([p[0], 0.]), f.at([p[0], p[1].min(1.2 * top)]));
            stage.line(foot, head, 0.002, ink::GOLD, 0.8, 0.2);
        }
        let law = curve(0., 80., 40, |t| self.law(t));
        f.curve(stage, &law, 0.002, ink::INK, 0.8);
        stage.tag(
            [0.12, 0.09],
            format!(
                "year {}: {} living, {} lives ended",
                crate::short(self.people.time()),
                self.people.left(),
                self.people.count() - self.people.left()
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let law = curve(0., 80., 80, |t| self.law(t));
        Plot {
            x: Axis::new("years", 0., 80.),
            y: Axis::fit("people", law.iter().chain(&self.counts).map(|p| p[1])),
            series: vec![
                Series::measured("counted", Trace::Dots, self.counts.clone(), ink::GOLD),
                Series::theory("the law", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.53, 0.53]), Some([1.25, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("exponential", &self.people), ("geometric", &self.yearly)]
    }
}

pub const POPULATION: Lens = Lens {
    scale: Some(3),
    built_from: &["exponential", "geometric"],
    params: POP_PARAMS,
    switches: &[
        Switch::part("births", "geometric", &["people"]),
        Switch::part("deaths", "exponential", &["people"]),
    ],
    poke: Some("Found it again"),
    ..Lens::new(
        "population",
        "A town's people, year by year",
        Level::Sociology,
        "9B",
        |seed| Box::new(Population::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pyramid_holds_every_living_person_at_their_age() {
        let mut p = Population::new(3);
        for _ in 0..40 {
            p.advance(crate::dt!(1.));
            let bands = p.ages();
            assert_eq!(bands.iter().sum::<usize>(), p.people.left());
            // No one is older than the town.
            let oldest = (p.people.time() / BAND_YEARS as f64).floor() as usize;
            assert!(bands.iter().skip(oldest + 1).all(|n| *n == 0));
        }
    }
}

#[cfg(test)]
mod town_tests {
    use super::{Population, SETTLERS};
    use crate::Model;

    #[test]
    fn a_town_grows_by_one_ratio_a_year_and_only_dies_without_births() {
        let mut sum = 0.;
        for seed in 0..8 {
            let mut p = Population::new(seed);
            p.advance(crate::dt!(40.));
            sum += p.people.left() as f64 / 8.;
            assert!((crate::math::Sequence::last(&p.yearly) / p.law(40.) - 1.).abs() < 1e-9);
        }
        let law = Population::new(0).law(40.);
        // Births and deaths through the year compound a little faster than once a year.
        assert!((sum / law - 1.).abs() < 0.06, "{sum} {law}");
        let mut old = Population::new(1);
        old.switch(0, false);
        old.advance(crate::dt!(40.));
        let left = SETTLERS as f64 * (-0.008f64 * 40.).exp();
        assert!((old.people.left() as f64 / left - 1.).abs() < 0.1);
    }
}
