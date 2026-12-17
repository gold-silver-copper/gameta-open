use crate::Switch;
use crate::algebra::Algebra;
use crate::math::{Crowded, crowded};
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// An idea catching on: some take it up from outside (an advertisement), some from those
/// who already have (word of mouth).
#[derive(Clone)]
pub struct Idea {
    /// Word of mouth alone: the logistic curve beneath.
    pub mouth: Algebra,
    pub outside: f64,
    pub word: f64,
    pub advertised: bool,
    pub spoken: bool,
    pub has: Vec<bool>,
    pub time: f64,
    pub curve: Vec<[f64; 2]>,
    /// New takers in each week so far.
    pub weeks: Vec<f64>,
    pub rest: f64,
    pub dice: Dice,
}

pub const IDEA_PARAMS: &[Param] = &[
    Param::new("taken up from outside, a week", 0.005, 0.1, 0.02)
        .word("share")
        .log(),
    Param::new("taken up by word of mouth, a week", 0.1, 1.2, 0.5),
];
pub const MARKET: usize = 600;

impl Idea {
    pub fn new(seed: u64) -> Self {
        let mut i = Self {
            mouth: crowded(),
            outside: 0.02,
            word: 0.5,
            advertised: true,
            spoken: true,
            has: Vec::new(),
            time: 0.,
            curve: Vec::new(),
            weeks: Vec::new(),
            rest: 0.,
            dice: Dice::new(seed),
        };
        i.fresh();
        i
    }
    pub fn fresh(&mut self) {
        self.has = vec![false; MARKET];
        (self.time, self.rest) = (0., 0.);
        self.curve.clear();
        self.weeks = vec![0.];
        self.mouth.grows(self.word, MARKET as f64, 6., true);
    }
    pub fn count(&self) -> usize {
        self.has.iter().filter(|h| **h).count()
    }
    /// The law (Bass): the share that have it after t weeks.
    pub fn law(&self, t: f64) -> f64 {
        let (p, q) = (self.outside, self.word);
        let e = (-(p + q) * t).exp();
        (1. - e) / (1. + q / p * e)
    }
    /// The law's week of most new takers: ln(q/p) / (p + q).
    pub fn law_peak(&self) -> f64 {
        (self.word / self.outside).ln() / (self.outside + self.word)
    }
    pub fn advance(&mut self, weeks: crate::Dt) {
        let mut left = crate::bounded(weeks, crate::step!(0.02));
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            let share = self.count() as f64 / MARKET as f64;
            let p = if self.advertised { self.outside } else { 0. };
            let q = if self.spoken { self.word } else { 0. };
            let chance = (p + q * share) * h.s();
            let mut new = 0.;
            for slot in &mut self.has {
                if !*slot && self.dice.chance(chance) {
                    *slot = true;
                    new += 1.;
                }
            }
            self.time += h.s();
            self.mouth.advance(h);
            while self.weeks.len() < self.time.ceil().max(1.) as usize {
                self.weeks.push(0.);
            }
            if let Some(w) = self.weeks.last_mut() {
                *w += new;
            }
        }
        let now = [self.time, self.count() as f64 / MARKET as f64];
        crate::kit::timed(&mut self.curve, now);
    }
    /// The week with the most new takers so far.
    pub fn peak(&self) -> f64 {
        self.weeks
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0., |(i, _)| i as f64 + 0.5)
    }
}

impl Model for Idea {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, IDEA_PARAMS);
        if v != [self.outside, self.word] {
            [self.outside, self.word] = v;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.advertised,
            1 => &mut self.spoken,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.fresh();
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.time < 2.6 * self.law_peak().max(4.) {
            self.advance(dt * 2.5);
        } else {
            self.rest += dt.s();
            if self.rest > 2. {
                self.fresh();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let share = self.count() as f64 / MARKET as f64;
        let law = self.law(self.time);
        let mut out = vec![
            Observable::new("have taken it up", share)
                .word("share")
                .against(law)
                .spread((law * (1. - law) / MARKET as f64).sqrt().max(0.02)),
            Observable::new("weeks", self.time),
        ];
        if self.time > 1.6 * self.law_peak() {
            out.insert(
                1,
                Observable::new("most new takers in week", self.peak())
                    .against(self.law_peak())
                    .spread(1.5),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The people, lit once they have it; under them each week's new takers.
        stage.grid([0.15, 0.14], [1.45, 0.6], MARKET, |i| {
            let has = *self.has.get((i * 211) % MARKET)?;
            Some(if has {
                (ink::GOLD, 1., 0.4)
            } else {
                (ink::DIM, 0.7, 0.)
            })
        });
        let top = self.weeks.iter().copied().fold(1., f64::max) as f32;
        let n = (2.6 * self.law_peak().max(4.)).ceil() as usize;
        let w = 1.3 / n.max(1) as f32;
        for (i, new) in self.weeks.iter().enumerate() {
            let x = 0.15 + i as f32 * w;
            let h = 0.22 * *new as f32 / top;
            stage.rect(
                [x + 0.003, 0.92 - h],
                [x + w - 0.003, 0.92],
                0.003,
                ink::WARM,
                0.9,
                0.3,
            );
        }
        stage.line([0.15, 0.92], [1.45, 0.92], 0.002, ink::WALL, 1., 0.);
        stage.tag(
            [0.15, 0.08],
            "gold: has taken it up",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.15, 0.67],
            "new takers, week by week",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = 2.6 * self.law_peak().max(4.);
        Plot {
            x: Axis::new("weeks", 0., end),
            y: Axis::new("have taken it up", 0., 1.05).word("share"),
            series: vec![
                Series::measured("counted", Trace::Line, self.curve.clone(), ink::GOLD),
                Series::law("the law", 0., end, 80, |t| self.law(t)),
                Series::law("word of mouth alone", 0., end, 80, |t| {
                    self.mouth.law(t) / MARKET as f64
                })
                .tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("logistic", &self.mouth)]
    }
    crate::inside!(mouth);
    /// The market at night in three dimensions: a house a person, its window lit once that
    /// person has taken the idea up.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let [cols, rows] = STREETS;
        let mut s = crate::socio::town::windows(cols, rows, &self.has);
        s.flat.tag(
            [0.06, 0.07],
            format!("{} of {MARKET} have taken it up", self.count()),
            ink::GOLD,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.93],
            format!("week {}", crate::short(self.time)),
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.3, 0.])];
        Some(s)
    }
}

/// The market's houses, columns by rows: one a person.
pub const STREETS: [usize; 2] = [30, 20];

pub const IDEA: Lens = Lens {
    scale: Some(4),
    built_from: &["logistic"],
    params: IDEA_PARAMS,
    switches: &[
        Switch::term("taking it up from outside", &["have taken it up"]),
        Switch::part("word of mouth", "logistic", &["have taken it up"]),
    ],
    poke: Some("From nobody"),
    ..Lens::new(
        "idea",
        "An idea catches on",
        Level::Sociology,
        "7B",
        |seed| Box::new(Idea::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_idea_catches_on_as_bass_says() {
        let mut share = 0.;
        let mut peak = 0.;
        let law = Idea::new(0);
        for seed in 0..10 {
            let mut i = Idea::new(seed);
            i.advance(crate::Dt::new(law.law_peak()).unwrap());
            share += i.count() as f64 / MARKET as f64 / 10.;
            i.advance(crate::Dt::new(law.law_peak() * 1.5).unwrap());
            peak += i.peak() / 10.;
        }
        assert!((share - law.law(law.law_peak())).abs() < 0.05, "{share}");
        assert!(
            (peak - law.law_peak()).abs() < 1.5,
            "{peak} {}",
            law.law_peak()
        );
    }

    #[test]
    fn a_window_is_lit_for_each_person_who_has_taken_it_up() {
        let mut i = Idea::new(5);
        assert_eq!(STREETS[0] * STREETS[1], MARKET);
        for _ in 0..30 {
            i.step(crate::dt!(0.1));
            let s = i.solid().unwrap();
            let shown = crate::socio::town::shown(&s);
            assert_eq!(shown.len(), MARKET);
            for (v, has) in shown.iter().zip(&i.has) {
                assert_eq!(*v == 1., *has);
            }
        }
        assert!(i.count() > 0);
    }
}
