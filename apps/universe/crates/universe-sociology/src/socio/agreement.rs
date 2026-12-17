use crate::Switch;
use crate::math::{Method, Stepper};
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
    value,
};
use std::f64::consts::TAU;

/// People in a ring, each moving its view a step toward its two neighbours': all come to
/// the view that was the town's mean at the start.
#[derive(Clone)]
pub struct Agreement {
    /// Everyone's view, stepped round by round.
    pub views: Stepper,
    pub rate: f64,
    pub listening: bool,
    pub start: Vec<f64>,
    pub clock: crate::Carry,
    pub seed: u64,
}

pub const AGREE_PARAMS: &[Param] = &[Param::new("how far a view moves, a round", 0.05, 0.5, 0.3)];
pub(crate) const PEOPLE: usize = 48;

impl Agreement {
    /// The round, and who listens to whom: over the picture, flat or in three dimensions.
    fn heading(&self, stage: &mut Stage) {
        stage.tag(
            [0.06, 0.07],
            format!("round {}", crate::short(self.views.t)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.06, 0.13],
            "each listens to the two beside it",
            ink::MUTED,
            Anchor::Start,
        );
    }
    pub fn new(seed: u64) -> Self {
        let mut a = Self {
            views: Stepper::new(vec![0.; PEOPLE], crate::step!(1.), Method::Euler),
            rate: 0.3,
            listening: true,
            start: Vec::new(),
            clock: crate::Carry::default(),
            seed,
        };
        a.views.what = ("first person's view", crate::units::Measure::PURE);
        a.fresh();
        a
    }
    /// A run started again by the student: owing nothing of the last run's trial.
    fn restart(&mut self) {
        self.clock = crate::Carry::default();
        self.fresh();
    }
    pub fn fresh(&mut self) {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let mut dice = Dice::new(self.seed);
        // Views that lean one way in some stretches of the ring and the other way in others.
        self.start = (0..PEOPLE)
            .map(|i| {
                let a = TAU * i as f64 / PEOPLE as f64;
                50. + 25. * (3. * a + dice.range(0., 0.4)).sin() + dice.range(-18., 18.)
            })
            .collect();
        self.views.restart(self.start.clone());
    }
    pub fn mean(v: &[f64]) -> f64 {
        v.iter().sum::<f64>() / v.len().max(1) as f64
    }
    pub fn spread(v: &[f64]) -> f64 {
        let m = Self::mean(v);
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt()
    }
    /// The law's spread after `rounds`: each wave round the ring shrinks by its own factor
    /// 1 − α(1 − cos(2πk/N)) a round.
    pub fn law_spread(&self, rounds: f64) -> f64 {
        let n = self.start.len();
        let mut sum = 0.;
        for k in 1..n {
            let (mut re, mut im) = (0., 0.);
            for (i, v) in self.start.iter().enumerate() {
                let a = TAU * (k * i) as f64 / n as f64;
                re += v * a.cos();
                im += v * a.sin();
            }
            let factor = 1. - self.rate * (1. - (TAU * k as f64 / n as f64).cos());
            sum += (re * re + im * im) / (n * n) as f64 * factor.abs().powf(2. * rounds);
        }
        sum.sqrt()
    }
    /// One round: everyone a step toward the mean of the two beside them.
    pub fn round(&mut self) {
        let a = if self.listening { self.rate } else { 0. };
        self.views.once(&|_, y, d| {
            let n = y.len();
            for (i, slot) in d.iter_mut().enumerate() {
                let here = y.get(i).copied().unwrap_or(0.);
                let left = y.get((i + n - 1) % n).copied().unwrap_or(here);
                let right = y.get((i + 1) % n).copied().unwrap_or(here);
                *slot = a * ((left + right) / 2. - here);
            }
        });
    }
}

impl Model for Agreement {
    fn set(&mut self, values: &[f64]) {
        let r = value(values, AGREE_PARAMS, 0);
        if r != self.rate {
            self.rate = r;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.listening {
            self.listening = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(12.)) {
            self.round();
            if self.views.t > 400. {
                self.fresh();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let law = self.law_spread(self.views.t);
        vec![
            Observable::new("how far apart the views are", Self::spread(&self.views.y))
                .against(law),
            Observable::new("the town's mean view", Self::mean(&self.views.y))
                .against(Self::mean(&self.start)),
            Observable::new("rounds", self.views.t),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The town in a ring, each person listening to the two beside it: a figure in the
        // colour of its view, and from it a ray as long as its view (a faint mark where it
        // began); the ring of where they all began's mean.
        let (c, r0) = ([0.8f32, 0.52f32], 0.16f32);
        let len = |v: f64| 0.26 * (v / 100.).clamp(0., 1.) as f32;
        let n = PEOPLE;
        let at = |i: usize, extra: f32| {
            let a = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            [c[0] + (r0 + extra) * a.cos(), c[1] + (r0 + extra) * a.sin()]
        };
        let mean = Self::mean(&self.start);
        stage.ring(c, r0 + len(mean), 0.0018, ink::INK, 0.6, 0.);
        for (i, v) in self.views.y.iter().enumerate() {
            let col = ink::mix(ink::COOL, ink::HOT, (*v / 100.).clamp(0., 1.) as f32);
            // The tie to the next person.
            stage.line(at(i, 0.), at((i + 1) % n, 0.), 0.0015, ink::DIM, 0.9, 0.);
            stage.line(at(i, 0.02), at(i, len(*v)), 0.004, col, 0.9, 0.3);
            if let Some(s) = self.start.get(i) {
                stage.disc(at(i, len(*s)), 0.004, ink::MUTED, 0.8, 0.);
            }
            stage.disc(at(i, 0.), 0.011, col, 1., 0.3);
        }
        self.heading(stage);
        stage.tag(
            [1.54, 0.93],
            format!(
                "where they began, on average: {mean}",
                mean = crate::short(mean)
            ),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let end = self.views.t.max(40.);
        Plot {
            x: Axis::new("rounds", 0., end),
            y: Axis::new(
                "how far apart the views are",
                0.,
                Self::spread(&self.start) * 1.15,
            ),
            series: vec![
                Series::measured(
                    "now",
                    Trace::Dots,
                    vec![[self.views.t, Self::spread(&self.views.y)]],
                    ink::GOLD,
                ),
                Series::law("the law", 0., end, 60, |t| self.law_spread(t)),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.views)]
    }
    /// The town in three dimensions: its people in a ring, each tied to the two beside it
    /// and standing on a column as tall as its view, glowing in its view's colour, a mark
    /// where its view began; a gold ring at the height of the mean they began with.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mean = Self::mean(&self.start);
        let mut s =
            crate::socio::town::council(&self.views.y, &self.start, mean, ink::COOL, ink::HOT);
        self.heading(&mut s.flat);
        s.flat.tag(
            [1.54, 0.93],
            format!(
                "gold ring: where they began, on average ({mean})",
                mean = crate::short(mean)
            ),
            ink::GOLD,
            Anchor::End,
        );
        s.spots = vec![Some([0., 0.5, 0.])];
        Some(s)
    }
}

pub const AGREEMENT: Lens = Lens {
    scale: Some(2),
    built_from: &["small-step"],
    params: AGREE_PARAMS,
    switches: &[Switch::term(
        "listening to neighbours",
        &["how far apart the views are"],
    )],
    poke: Some("New views"),
    ..Lens::new(
        "agreement",
        "A town comes to agree",
        Level::Sociology,
        "7B",
        |seed| Box::new(Agreement::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_person_is_a_ray_as_long_as_their_view() {
        let mut a = Agreement::new(4);
        for _ in 0..30 {
            a.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            a.draw(&mut stage);
            let rays: Vec<f32> = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Line && p.size == 0.004)
                .map(|p| ((p.b[0] - p.a[0]).powi(2) + (p.b[1] - p.a[1]).powi(2)).sqrt())
                .collect();
            assert_eq!(rays.len(), PEOPLE);
            for (r, v) in rays.iter().zip(&a.views.y) {
                let want = (0.26 * (v / 100.).clamp(0., 1.) as f32 - 0.02).abs();
                assert!((r - want).abs() < 1e-4, "{r} {want}");
            }
        }
    }
    #[test]
    fn every_person_stands_as_tall_as_their_view_with_the_mark_where_it_began() {
        use crate::socio::town::{COUNCIL_TALL, SLOTS};
        let mut a = Agreement::new(7);
        let tall = |v: f64| (v / 100.).clamp(0., 1.) as f32 * COUNCIL_TALL;
        for _ in 0..30 {
            a.step(crate::dt!(0.1));
            let s = a.solid().unwrap();
            for (k, (v, b)) in a.views.y.iter().zip(&a.start).enumerate() {
                assert_eq!(s.data[SLOTS + k], tall(*v));
                assert_eq!(s.data[SLOTS + PEOPLE + k], tall(*b));
            }
            assert_eq!(s.data[4], tall(Agreement::mean(&a.start)));
        }
    }
    #[test]
    fn averaging_keeps_the_mean_and_shrinks_the_spread_as_its_waves_say() {
        let mut a = Agreement::new(5);
        let mean = Agreement::mean(&a.start);
        assert!((a.law_spread(0.) / Agreement::spread(&a.start) - 1.).abs() < 1e-9);
        for _ in 0..60 {
            a.round();
        }
        assert!((Agreement::mean(&a.views.y) - mean).abs() < 1e-9);
        let (got, law) = (Agreement::spread(&a.views.y), a.law_spread(60.));
        assert!((got / law - 1.).abs() < 1e-6, "{got} {law}");
        assert!(got < 0.7 * Agreement::spread(&a.start));
    }
}
