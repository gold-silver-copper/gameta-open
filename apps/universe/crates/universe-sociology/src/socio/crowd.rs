//! A crowd's guess: each person guesses a weight with an error of their own (the Gaussian
//! beneath, their errors its values), and the crowd's guess is their average. Independent,
//! its error shrinks as one over the square root of the crowd; when each leans on the first
//! guess heard, that shared part never averages away.

use crate::Switch;
use crate::kit;
use crate::math::Gaussian;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value,
};

#[derive(Clone)]
pub struct Crowd {
    /// Each guesser's error, in spreads.
    pub errors: Gaussian,
    pub size: usize,
    pub spread: f64,
    pub independent: bool,
    /// Each guess misses by an error of its own (the Gaussian); off, everyone guesses true.
    pub erring: bool,
    /// How much each leans on the first guess heard, when guesses are not independent.
    pub copying: f64,
    /// The truth, kg, and each crowd's error so far (at each size tried).
    pub truth: f64,
    pub crowds: Vec<(usize, f64, f64)>,
    pub last: Vec<f64>,
    pub clock: crate::Carry,
    pub dice: Dice,
}

pub const CROWD_PARAMS: &[Param] = &[
    Param::new("people in the crowd", 1., 400., 100.).whole(),
    Param::new("one person's typical miss", 20., 200., 100.).of::<Kilogram>(),
];
/// The share of a guess copied from those before, when guesses are not independent.
pub const COPY: f64 = 0.5;

impl Crowd {
    pub fn new(seed: u64) -> Self {
        Self {
            errors: Gaussian::fed((
                "a guess's miss",
                crate::units::Given::untyped(crate::units::Measure::word("spreads")),
            )),
            size: 100,
            spread: 100.,
            independent: true,
            erring: true,
            copying: COPY,
            truth: 543.,
            crowds: Vec::new(),
            last: Vec::new(),
            clock: crate::Carry::default(),
            dice: Dice::new(seed),
        }
    }
    /// One crowd guesses: each person the truth plus their own miss (and, when they lean, a
    /// share of the first guess heard); the crowd's guess the mean.
    pub fn guess(&mut self) -> f64 {
        let mut guesses = Vec::with_capacity(self.size);
        let mut sum = 0.;
        let mut first = self.truth;
        for i in 0..self.size {
            let own = if self.erring { self.dice.normal() } else { 0. };
            let mine = self.truth + self.spread * own;
            let g = if self.independent || i == 0 {
                mine
            } else {
                (1. - self.copying) * mine + self.copying * first
            };
            if i == 0 {
                first = g;
            }
            sum += g;
            guesses.push(g);
            self.errors.values.push(own);
        }
        self.errors.sigma = 1.;
        let mean = sum / self.size.max(1) as f64;
        self.last = guesses;
        let n = self.size;
        let e = (mean - self.truth).powi(2);
        match self.crowds.iter_mut().find(|c| c.0 == n) {
            Some(c) => {
                c.1 += e;
                c.2 += 1.;
            }
            None => self.crowds.push((n, e, 1.)),
        }
        mean
    }
    /// The crowd's typical miss measured at its size, kg (root mean square over the crowds).
    pub fn measured(&self) -> Option<f64> {
        self.crowds
            .iter()
            .find(|c| c.0 == self.size && c.2 >= 20.)
            .map(|c| (c.1 / c.2).sqrt())
    }
    /// The law: σ / √N.
    pub fn law(&self, n: f64) -> f64 {
        self.spread / n.max(1.).sqrt()
    }
}

impl Model for Crowd {
    fn set(&mut self, values: &[f64]) {
        let n = value(values, CROWD_PARAMS, 0) as usize;
        let s = value(values, CROWD_PARAMS, 1);
        if s != self.spread {
            self.spread = s;
            self.poke();
        }
        self.size = n.max(1);
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.independent,
            1 => &mut self.erring,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.poke();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(30.)) {
            self.guess();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mean = self.last.iter().sum::<f64>() / self.last.len().max(1) as f64;
        let mut out = vec![
            Observable::new("the crowd's guess", mean).of::<Kilogram>(),
            Observable::new("the truth", self.truth).of::<Kilogram>(),
        ];
        if let Some(m) = self.measured() {
            out.push(
                Observable::new("the crowd's typical miss", m)
                    .of::<Kilogram>()
                    .against(self.law(self.size as f64)),
            );
        }
        out.push(Observable::new("one person's typical miss", self.spread).of::<Kilogram>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The guesses as marks along a scale, the truth a gold line, the crowd's mean a bright one.
        let (x0, x1) = (0.1f32, 1.5f32);
        let lo = self.truth - 3.5 * self.spread;
        let hi = self.truth + 3.5 * self.spread;
        let x = |v: f64| x0 + (x1 - x0) * ((v - lo) / (hi - lo)).clamp(0., 1.) as f32;
        stage.line([x0, 0.8], [x1, 0.8], 0.002, ink::DIM, 1., 0.);
        // Each guesser a figure standing over its guess, stacked where guesses crowd.
        const BINS: usize = 42;
        let bin =
            |v: f64| (((v - lo) / (hi - lo) * BINS as f64).floor().max(0.) as usize).min(BINS - 1);
        let mut stacks = [0usize; BINS];
        for g in &self.last {
            if let Some(n) = stacks.get_mut(bin(*g)) {
                *n += 1;
            }
        }
        let tallest = stacks.iter().copied().max().unwrap_or(1).max(1);
        let step = (0.62 / tallest as f32).min(0.06);
        let mut placed = [0usize; BINS];
        for g in &self.last {
            let b = bin(*g);
            let k = placed.get(b).copied().unwrap_or(0);
            if let Some(n) = placed.get_mut(b) {
                *n += 1;
            }
            let cx = x0 + (x1 - x0) * (b as f32 + 0.5) / BINS as f32;
            kit::Figure::new([cx, 0.8 - step * k as f32], step * 0.95, ink::GOLD).draw(stage);
        }
        stage.line(
            [x(self.truth), 0.15],
            [x(self.truth), 0.82],
            0.003,
            ink::GREEN,
            0.9,
            0.4,
        );
        let mean = self.last.iter().sum::<f64>() / self.last.len().max(1) as f64;
        stage.line([x(mean), 0.12], [x(mean), 0.85], 0.004, ink::INK, 1., 0.8);
        stage.tag(
            [x(self.truth), 0.88],
            "the truth",
            ink::GREEN,
            Anchor::Middle,
        );
        stage.tag([x(mean), 0.07], "the crowd", ink::INK, Anchor::Middle);
        stage.tag(
            [0.1, 0.94],
            format!("{} kg", crate::short(lo)),
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [1.5, 0.94],
            format!("{} kg", crate::short(hi)),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let pts: Vec<[f64; 2]> = self
            .crowds
            .iter()
            .filter(|c| c.2 >= 20.)
            .map(|c| [c.0 as f64, (c.1 / c.2).sqrt()])
            .collect();
        let s = self.spread;
        Plot {
            x: Axis::new("people in the crowd", 0., 410.),
            y: Axis::new("the crowd's typical miss", 0., s * 1.05).of::<crate::units::Kilogram>(),
            series: vec![
                Series::measured("measured", Trace::Dots, pts, ink::GOLD),
                Series::law("the law", 1., 410., 120, move |n| s / n.sqrt()),
            ],
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        self.crowds.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gaussian", &self.errors)]
    }
    // Its counted errors only: no hand inside (its sliders would move nothing).
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.errors as &mut dyn Model)
    }
}

pub const CROWD: Lens = Lens {
    scale: Some(2),
    built_from: &["gaussian"],
    params: CROWD_PARAMS,
    switches: &[
        Switch::term("independent guesses", &["the crowd's typical miss"]),
        Switch::part(
            "each guess's own error",
            "gaussian",
            &["the crowd's typical miss"],
        ),
    ],
    poke: Some("Ask again"),
    ..Lens::new(
        "crowd",
        "A crowd's guess",
        crate::Level::Sociology,
        "7B",
        |seed| Box::new(Crowd::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guesser_stands_over_its_guess() {
        let mut c = Crowd::new(1);
        for _ in 0..30 {
            c.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            c.draw(&mut stage);
            let figures = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.color == ink::GOLD)
                .count();
            assert_eq!(figures, c.last.len());
        }
    }

    #[test]
    fn independent_errors_average_away_as_one_over_root_n_and_copied_ones_do_not() {
        let mut c = Crowd::new(2);
        for n in [4usize, 100] {
            c.size = n;
            for _ in 0..600 {
                c.guess();
            }
            let m = c.measured().unwrap_or(0.);
            assert!((m / c.law(n as f64) - 1.).abs() < 0.1, "{n}: {m}");
        }
        let mut copied = Crowd::new(2);
        copied.switch(0, false);
        copied.size = 400;
        for _ in 0..300 {
            copied.guess();
        }
        let m = copied.measured().unwrap_or(0.);
        assert!(m > 2. * copied.law(400.), "{m}");
    }
}
