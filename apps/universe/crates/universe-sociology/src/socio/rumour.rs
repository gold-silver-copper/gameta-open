use crate::Switch;
use crate::algebra::Algebra;
use crate::math::{Coin, Crowded, crowded};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};
use std::f64::consts::TAU;

/// News in a ring of people: each who knows tells someone, a neighbour or (by a shortcut)
/// anyone. With enough shortcuts it spreads as the logistic curve.
#[derive(Clone)]
pub struct Rumour {
    /// Whether each who knows tells someone in this short while: a coin thrown for each.
    pub tell: Coin,
    /// The town all mixed: the law it is read against.
    pub mixed: Algebra,
    pub shortcuts: f64,
    pub telling: f64,
    pub open: bool,
    pub knows: Vec<bool>,
    pub time: f64,
    /// When half knew.
    pub half: Option<f64>,
    pub curve: Vec<[f64; 2]>,
    /// The latest tellings by shortcut: from whom to whom.
    pub hops: crate::Tape<(usize, usize)>,
    pub rest: f64,
    pub dice: Dice,
}

pub const RUMOUR_PARAMS: &[Param] = &[
    Param::new("tellings that go to anyone", 0., 1., 1.).word("share"),
    Param::new("tellings a day, each who knows", 0.2, 2., 1.).of::<PerDay>(),
];
pub(crate) const TOWN: usize = 300;

impl Rumour {
    pub fn new(seed: u64) -> Self {
        let mut r = Self {
            tell: Coin::new(seed ^ 7),
            mixed: crowded(),
            shortcuts: 1.,
            telling: 1.,
            open: true,
            knows: Vec::new(),
            time: 0.,
            half: None,
            curve: Vec::new(),
            hops: crate::Tape::new(14),
            rest: 0.,
            dice: Dice::new(seed),
        };
        r.fresh();
        r
    }
    pub fn fresh(&mut self) {
        self.knows = (0..TOWN).map(|i| i < 3).collect();
        (self.time, self.half, self.rest) = (0., None, 0.);
        self.curve.clear();
        self.hops.clear();
        self.mixed.grows(self.telling, TOWN as f64, 3., true);
    }
    pub fn count(&self) -> usize {
        self.knows.iter().filter(|k| **k).count()
    }
    /// The law, all mixed: half know after ln(N/3 − 1) / β days.
    pub fn law_half(&self) -> f64 {
        (TOWN as f64 / 3. - 1.).ln() / self.telling
    }
    /// The chance spread of the day half knew: while few know, each telling is a new chance
    /// (a birth process from 3), whose start fixes the time to half by its log, with a
    /// standard deviation of the square root of the trigamma function at 3, over the rate.
    pub fn half_spread(&self) -> f64 {
        let trigamma_3 = std::f64::consts::PI.powi(2) / 6. - 1. - 0.25;
        trigamma_3.sqrt() / self.telling
    }
    /// Run `days`.
    pub fn advance(&mut self, days: crate::Dt) {
        let mut left = crate::bounded(days, crate::step!(0.02));
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            let far = if self.open { self.shortcuts } else { 0. };
            let tellers: Vec<usize> = (0..TOWN)
                .filter(|i| self.knows.get(*i).copied().unwrap_or(false))
                .collect();
            self.tell.p = (self.telling * h.s()).clamp(0., 1.);
            for i in tellers {
                if !self.tell.flip() {
                    continue;
                }
                let to = if self.dice.chance(far) {
                    let j = self.dice.below(TOWN);
                    self.hops.push((i, j));
                    j
                } else if self.dice.chance(0.5) {
                    (i + 1) % TOWN
                } else {
                    (i + TOWN - 1) % TOWN
                };
                if let Some(k) = self.knows.get_mut(to) {
                    *k = true;
                }
            }
            self.time += h.s();
            self.mixed.advance(h);
            if self.half.is_none() && self.count() * 2 >= TOWN {
                self.half = Some(self.time);
            }
        }
        let now = [self.time, self.count() as f64];
        crate::kit::timed(&mut self.curve, now);
    }
}

impl Model for Rumour {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, RUMOUR_PARAMS);
        if v != [self.shortcuts, self.telling] {
            [self.shortcuts, self.telling] = v;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.open {
            self.open = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.count() < TOWN && self.time < 60. / self.telling {
            self.advance(dt * 2.);
        } else {
            self.rest += dt.s();
            if self.rest > 2. {
                self.fresh();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Observable::new("know it", self.count() as f64).against(self.mixed.law(self.time)),
            Observable::new("days", self.time),
        ];
        if let Some(t) = self.half {
            out.insert(
                1,
                Observable::new("half knew after", t)
                    .of::<Day>()
                    .against(self.law_half())
                    .spread(self.half_spread()),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let at = |i: usize| {
            let a = TAU as f32 * i as f32 / TOWN as f32;
            [0.8 + 0.4 * a.cos(), 0.52 + 0.4 * a.sin()]
        };
        for (from, to) in self.hops.iter() {
            stage.line(at(*from), at(*to), 0.0012, ink::GOLD, 0.5, 0.1);
        }
        for (i, k) in self.knows.iter().enumerate() {
            stage.disc(
                at(i),
                0.006,
                if *k { ink::GOLD } else { ink::DIM },
                if *k { 1. } else { 0.7 },
                if *k { 0.5 } else { 0. },
            );
        }
        stage.tag(
            [0.1, 0.08],
            format!(
                "day {}: {} of {TOWN} know",
                crate::short(self.time),
                self.count()
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = (2.2 * self.law_half()).max(self.time);
        Plot {
            x: Axis::new("days", 0., end),
            y: Axis::new("know it", 0., TOWN as f64 * 1.05),
            series: vec![
                Series::measured("the ring", Trace::Line, self.curve.clone(), ink::GOLD),
                Series::law("all mixed", 0., end, 80, |t| self.mixed.law(t)),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.tell)]
    }
    // Its chance is set from the telling rate each step: no hand inside.
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.tell as &mut dyn Model)
    }
    /// The town in three dimensions: its people standing in a ring, each tied to the next,
    /// lit once they know; the latest tellings by shortcut as glowing lines across.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = crate::socio::town::ring(&self.knows, &self.hops.to_vec());
        s.flat.tag(
            [0.06, 0.07],
            format!("{} of {TOWN} know", self.count()),
            ink::GOLD,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.93],
            format!("day {}", crate::short(self.time)),
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.1, 0.])];
        Some(s)
    }
}

pub const RUMOUR: Lens = Lens {
    scale: Some(3),
    built_from: &["coin"],
    params: RUMOUR_PARAMS,
    switches: &[Switch::term("shortcuts across the ring", &["know it"])],
    poke: Some("Tell it again"),
    ..Lens::new(
        "rumour",
        "News spreads round a ring",
        Level::Sociology,
        "8C",
        |seed| Box::new(Rumour::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_lights_who_knows_and_draws_the_latest_shortcuts() {
        use crate::socio::town::{HOPS, SLOTS};
        let mut r = Rumour::new(1);
        for _ in 0..30 {
            r.step(crate::dt!(0.1));
            let s = r.solid().unwrap();
            let lit: Vec<bool> = s.data[SLOTS..SLOTS + TOWN]
                .iter()
                .map(|v| *v == 1.)
                .collect();
            assert_eq!(lit, r.knows);
            let n = s.data[5] as usize;
            assert_eq!(n, r.hops.len().min(HOPS));
            for (j, (from, to)) in r.hops.iter().rev().take(n).enumerate() {
                assert_eq!(s.data[SLOTS + TOWN + 2 * j], *from as f32);
                assert_eq!(s.data[SLOTS + TOWN + 2 * j + 1], *to as f32);
            }
        }
    }
    #[test]
    fn the_day_half_knew_scatters_by_its_stated_spread() {
        let days: Vec<f64> = (0..80)
            .filter_map(|seed| {
                let mut r = Rumour::new(100 + seed);
                while r.half.is_none() && r.time < 60. {
                    r.advance(crate::dt!(0.1));
                }
                r.half
            })
            .collect();
        let n = days.len() as f64;
        let mean = days.iter().sum::<f64>() / n;
        let sd = (days.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
        let want = Rumour::new(0).half_spread();
        assert!((sd / want - 1.).abs() < 0.3, "{sd} against {want}");
    }
    #[test]
    fn news_follows_the_logistic_when_anyone_can_be_told_and_crawls_on_a_bare_ring() {
        let half = |shortcuts: f64| {
            let mut sum = 0.;
            for seed in 0..12 {
                let mut r = Rumour::new(seed);
                r.set(&[shortcuts, 1.]);
                while r.half.is_none() && r.time < 400. {
                    r.advance(crate::dt!(0.1));
                }
                sum += r.half.unwrap_or(400.) / 12.;
            }
            sum
        };
        let law = Rumour::new(0).law_half();
        let mixed = half(1.);
        assert!((mixed / law - 1.).abs() < 0.15, "{mixed} {law}");
        assert!(half(0.) > 4. * law);
    }
}
