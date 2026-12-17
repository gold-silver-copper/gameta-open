use crate::Switch;
use crate::kit;
use crate::{Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Learning that a tone means food: on each trial the tone comes, the food comes (or not, by
/// chance), and the strength of the association moves a step toward what happened (Rescorla and
/// Wagner's rule, a small step each trial). It climbs toward the share of trials rewarded, along
/// a curve that slows as it nears; take the food away and it falls (extinction).
#[derive(Clone)]
pub struct Learning {
    pub s: crate::math::Stepper,
    pub rate: f64,
    pub chance: f64,
    pub rewarded: bool,
    pub clock: crate::Carry,
    pub dice: Dice,
    pub trials: u64,
    pub start: f64,
    /// Whether the last trial brought food.
    pub last_food: bool,
}

pub const LEARN_PARAMS: &[Param] = &[
    Param::new("learning rate α", 0.02, 0.5, 0.15),
    Param::new("food after the tone", 0.2, 1., 0.8).word("share of trials"),
];

impl Learning {
    pub fn new(seed: u64) -> Self {
        let mut s =
            crate::math::Stepper::new(vec![0.], crate::step!(1.), crate::math::Method::Euler);
        s.what = ("strength of the association", crate::units::Measure::PURE);
        Self {
            s,
            rate: 0.15,
            chance: 0.8,
            rewarded: true,
            clock: crate::Carry::default(),
            dice: Dice::new(seed),
            trials: 0,
            start: 0.,
            last_food: false,
        }
    }
    /// One trial: the step toward what happened, α (λ − V), λ 1 with food and 0 without.
    pub fn trial(&mut self) {
        let food = self.rewarded && self.dice.chance(self.chance);
        let (a, lambda) = (self.rate, if food { 1. } else { 0. });
        self.s.once(&|_, y, d| {
            if let (Some(v), Some(d)) = (y.first(), d.first_mut()) {
                *d = a * (lambda - v);
            }
        });
        self.trials += 1;
        self.last_food = food;
    }
    /// The law, on average, with food after the tone a share p of trials:
    /// V_n = p + (V_0 − p)(1 − α)^n.
    pub fn law(&self) -> f64 {
        let target = self.chance;
        target + (self.start - target) * (1. - self.rate).powf(self.trials as f64)
    }
    /// The association's chance spread about the law: each trial's food comes by chance, so
    /// V_n = (1 − a) V_(n−1) + a λ_n has variance a² p (1 − p) Σ (1 − a)^(2k) over the trials
    /// so far, which settles at a p (1 − p) / (2 − a).
    pub fn law_spread(&self) -> f64 {
        let p = self.chance;
        let a = self.rate;
        let settled = a * p * (1. - p) / (2. - a);
        (settled * (1. - (1. - a).powf(2. * self.trials as f64))).sqrt()
    }
    /// Start counting trials afresh from where the association stands now.
    pub fn again(&mut self) {
        self.clock = crate::Carry::default();
        self.start = self.s.first();
        self.trials = 0;
        let v = self.s.first();
        self.s.restart(vec![v]);
    }
}

impl Model for Learning {
    fn set(&mut self, values: &[f64]) {
        let [a, c] = kit::read(values, LEARN_PARAMS);
        if (a, c) != (self.rate, self.chance) {
            (self.rate, self.chance) = (a, c);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.rewarded {
            self.rewarded = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(4.)) {
            self.trial();
            if self.trials > 80 {
                // Start over from nothing, so the curve is seen again.
                self.s.restart(vec![0.]);
                self.start = 0.;
                self.trials = 0;
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("strength of the association", self.s.first())
                .against(self.law())
                .spread(self.law_spread()),
            Observable::new("trials", self.trials as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Each trial: the tone sounds, food drops into the cup or does not; the rat waits as
        // near the cup as the association is strong. Beside it, the association's strength.
        let v = self.s.first().clamp(0., 1.) as f32;
        let mut box_ = kit::Chamber::new([0.04, 0.14], [0.98, 0.9]);
        box_.tone = (1. - self.clock.part() / 0.4).max(0.) as f32;
        box_.pellets = usize::from(self.last_food && self.clock.part() < 0.7);
        box_.rat = v;
        box_.draw(stage);
        let (gx, g0, g1) = (1.22f32, 0.86f32, 0.2f32);
        kit::gauge(stage, gx, 0.04, [g1, g0], v, ink::PINK);
        let target = if self.rewarded { self.chance } else { 0. } as f32;
        stage.line(
            [gx - 0.07, g0 - (g0 - g1) * target],
            [gx + 0.07, g0 - (g0 - g1) * target],
            0.002,
            ink::INK,
            0.9,
            0.,
        );
        stage.tag(
            [gx + 0.08, g0 - (g0 - g1) * target],
            "food's share",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [gx, g0 - (g0 - g1) * v - 0.04],
            crate::short(v),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag([gx, 0.14], "association", ink::MUTED, Anchor::Middle);
        stage.tag(
            [0.04, 0.07],
            format!(
                "trial {}: {}",
                self.trials,
                if self.rewarded {
                    "tone, then food (by chance)"
                } else {
                    "tone, no food"
                }
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let food = if self.rewarded { self.chance } else { 0. };
        let (a, v0, target) = (self.rate, self.start, self.chance);
        Plot {
            x: Axis::new("trial", 0., 80.),
            y: Axis::new("strength of the association", 0., 1.05),
            series: vec![
                Series::measured("trials", Trace::Line, self.s.trace(), ink::PINK),
                Series::law("the law, on average", 0., 80., 80, move |n| {
                    target + (v0 - target) * (1. - a).powf(n)
                }),
                Series::theory("food's share", Trace::Level, vec![[0., food]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        self.s.restart(vec![0.]);
        self.start = 0.;
        self.trials = 0;
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
}

pub const LEARNING: Lens = Lens {
    scale: Some(0),
    built_from: &["small-step"],
    params: LEARN_PARAMS,
    switches: &[Switch::term("the food", &["strength of the association"])],
    poke: Some("From nothing"),
    ..Lens::new(
        "learning",
        "Learning that a tone means food",
        crate::Level::Psychology,
        "7C",
        |seed| Box::new(Learning::new(seed)),
    )
};

#[cfg(test)]
mod learning_tests {
    use super::*;

    #[test]
    fn the_association_climbs_to_the_share_rewarded_and_falls_without_food() {
        // Averaged over many learners, the curve is the law's.
        let (mut sum, n) = (0., 400);
        for seed in 0..n {
            let mut l = Learning::new(seed);
            for _ in 0..10 {
                l.trial();
            }
            sum += l.s.first();
        }
        let law = 0.8 * (1. - 0.85f64.powi(10));
        assert!(
            (sum / n as f64 - law).abs() < 0.02,
            "{} {law}",
            sum / n as f64
        );
        let mut l = Learning::new(1);
        for _ in 0..60 {
            l.trial();
        }
        l.switch(0, false);
        for _ in 0..40 {
            l.trial();
        }
        assert!(l.s.first() < 0.01);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_association_scatters_about_its_law_by_the_stated_spread() {
        let (mut sum, n) = (0., 400);
        let mut spread = 0.;
        for seed in 0..n {
            let mut l = Learning::new(500 + seed);
            for _ in 0..60 {
                l.trial();
            }
            sum += (l.s.first() - l.law()).powi(2);
            spread = l.law_spread();
        }
        let sd = (sum / n as f64).sqrt();
        assert!((sd / spread - 1.).abs() < 0.15, "{sd} against {spread}");
    }

    #[test]
    fn a_pellet_is_in_the_cup_just_after_a_trial_that_brought_food() {
        let mut l = Learning::new(3);
        for _ in 0..200 {
            l.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            l.draw(&mut stage);
            let pellets = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.color == ink::WARM)
                .count();
            assert_eq!(pellets, usize::from(l.last_food && l.clock.part() < 0.7));
        }
    }
}
