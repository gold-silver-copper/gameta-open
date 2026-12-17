use crate::kit;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// The deciders drawn, each on its lane.
const LANES: usize = 12;

/// Deciding by gathering evidence: each walker a decision, stepping up or down by chance with a
/// lean toward the truth, until it reaches one of two bounds.
#[derive(Clone)]
pub struct Decision {
    pub walk: crate::math::Walk,
    pub lean: f64,
    pub bound: f64,
    /// Steps each walker has taken in its present decision.
    pub ages: Vec<u64>,
    pub right: f64,
    pub wrong: f64,
    pub steps: f64,
    pub times: crate::Tape<u64>,
    /// Whether each walker has reached a bound since the start or the last setting.
    decided: Vec<bool>,
    /// The part of a step carried to the next frame.
    clock: crate::Carry,
}

pub const DDM_PARAMS: &[Param] = &[
    Param::new("evidence strength", 0., 0.3, 0.1),
    Param::new("caution (bound)", 3., 20., 8.)
        .word("steps")
        .whole(),
];

impl Decision {
    pub fn new(seed: u64) -> Self {
        use crate::math::{Walk, Walkers};
        let mut walk = Walk::new(Walkers::new(seed, 120, false, 1., 0));
        walk.walkers.right = 0.55;
        walk.free = false;
        Self {
            walk,
            lean: 0.1,
            bound: 8.,
            ages: vec![0; 120],
            right: 0.,
            wrong: 0.,
            steps: 0.,
            times: crate::Tape::new(2000),
            decided: vec![false; 120],
            clock: crate::Carry::default(),
        }
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.walk.home();
        self.ages.iter_mut().for_each(|a| *a = 0);
        (self.right, self.wrong, self.steps) = (0., 0., 0.);
        self.times.clear();
        self.decided.iter_mut().for_each(|d| *d = false);
    }
    /// One step of every decision; those at a bound are counted and begin again.
    pub fn once(&mut self) {
        self.walk.walkers.step_all();
        let b = self.bound;
        let walkers = self.walk.walkers.pos.iter_mut().zip(self.ages.iter_mut());
        for ((p, age), decided) in walkers.zip(self.decided.iter_mut()) {
            *age += 1;
            if p[0].abs() >= b {
                *decided = true;
                if p[0] > 0. {
                    self.right += 1.;
                } else {
                    self.wrong += 1.;
                }
                self.steps += *age as f64;
                self.times.push(*age);
                p[0] = 0.;
                *age = 0;
            }
        }
    }
    /// The gambler's ruin: from the middle of 2a steps, with q/p the odds against each step,
    /// P(right) = 1 / (1 + (q/p)^a).
    pub fn law(&self) -> f64 {
        let p = self.walk.walkers.right;
        let r = (1. - p) / p;
        1. / (1. + r.powf(self.bound))
    }
    /// Mean steps to a bound from the middle of 2a: a/(q−p) − 2a/(q−p) · (1 − r^a)/(1 − r^{2a}),
    /// and a² with no lean.
    pub fn time_law(&self) -> f64 {
        let p = self.walk.walkers.right;
        let q = 1. - p;
        let a = self.bound;
        if (p - q).abs() < 1e-9 {
            return a * a;
        }
        let r = q / p;
        a / (q - p) - 2. * a / (q - p) * (1. - r.powf(a)) / (1. - r.powf(2. * a))
    }
    /// Whether no decision is counted yet, in fewer steps than a decision takes on the mean:
    /// nothing measured. Past that, none decided is a measurement.
    pub fn unmeasured(&self) -> bool {
        self.right + self.wrong == 0.
            && self
                .ages
                .first()
                .is_some_and(|a| (*a as f64) < self.time_law())
    }
    /// Whether every walker has decided once since the start or the last setting. Before
    /// that, the decisions counted are the quick ones only (the slow are still walking), so
    /// their mean steps fall short of the law's.
    pub fn filled(&self) -> bool {
        self.decided.iter().all(|d| *d)
    }
    pub fn accuracy(&self) -> f64 {
        self.right / (self.right + self.wrong).max(1.)
    }
}

impl Model for Decision {
    fn set(&mut self, values: &[f64]) {
        let [lean, bound] = kit::read(values, DDM_PARAMS);
        if (lean, bound) != (self.lean, self.bound) {
            (self.lean, self.bound) = (lean, bound);
            self.walk.walkers.right = (1. + lean) / 2.;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(120.)) {
            self.once();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let decided = self.right + self.wrong;
        let counted = |o: Observable| o.waiting_if(self.unmeasured());
        vec![
            counted(
                Observable::new("right", self.accuracy())
                    .word("share")
                    .against(self.law()),
            ),
            Observable::new("mean steps to decide", self.steps / decided.max(1.))
                .against(self.time_law())
                .waiting_if(!self.filled()),
            Observable::new("decisions", decided),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The first of the deciders, each on its own lane between two doors: it stands where
        // its evidence has carried it (a step a line), and goes through the green door (the
        // right choice) or the red (the wrong) when it reaches the bound; the doors count.
        let b = self.bound;
        let (x0, x1) = (0.24f32, 1.36f32);
        let at = |v: f64| (x0 + x1) / 2. + (x1 - x0) / 2. * (v / b).clamp(-1., 1.) as f32;
        let (top, foot) = (0.16f32, 0.86f32);
        for (x, col) in [(x0, ink::HOT), (x1, ink::GREEN)] {
            let (l, r) = if x < 0.8 {
                (x - 0.1, x - 0.01)
            } else {
                (x + 0.01, x + 0.1)
            };
            stage.rect(
                [l, top - 0.03],
                [r, foot + 0.01],
                0.01,
                kit::shade(col, 0.55),
                1.,
                0.,
            );
            stage.rect(
                [l + 0.012, top - 0.015],
                [r - 0.012, foot],
                0.008,
                col,
                0.35,
                0.3,
            );
        }
        for step in -(b as i64)..=(b as i64) {
            let x = at(step as f64);
            stage.line(
                [x, top],
                [x, foot],
                0.001,
                ink::DIM,
                if step == 0 { 0.9 } else { 0.35 },
                0.,
            );
        }
        let shown = self.walk.walkers.pos.iter().take(LANES);
        let gap = (foot - top) / LANES as f32;
        for (k, p) in shown.enumerate() {
            let y = top + gap * (k as f32 + 0.9);
            stage.line([x0, y], [x1, y], 0.001, ink::WALL, 0.6, 0.);
            kit::Figure::new([at(p[0]), y], gap * 1.3, ink::PINK).draw(stage);
        }
        stage.tag(
            [x0 - 0.055, top - 0.06],
            format!("wrong {}", self.wrong),
            ink::HOT,
            Anchor::Middle,
        );
        stage.tag(
            [x1 + 0.055, top - 0.06],
            format!("right {}", self.right),
            ink::GREEN,
            Anchor::Middle,
        );
        stage.tag(
            [0.8, 0.94],
            format!(
                "{LANES} of {} deciders, each line a step of evidence",
                self.walk.walkers.pos.len()
            ),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let a = self.bound;
        let law = move |lean: f64| {
            let p = (1. + lean) / 2.;
            1. / (1. + ((1. - p) / p).powf(a))
        };
        Plot {
            x: Axis::new("evidence strength", 0., 0.3),
            y: Axis::new("right", 0.45, 1.02).word("share"),
            series: vec![
                Series::law("the law", 0., 0.3, 60, law),
                Series::measured(
                    "measured",
                    Trace::Dots,
                    vec![[self.lean, self.accuracy()]],
                    ink::PINK,
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
}

pub const DECISION: Lens = Lens {
    scale: Some(0),
    built_from: &["random-walk"],
    params: DDM_PARAMS,
    inside: &[crate::Inside::new(
        "random-walk",
        0,
        &["right", "mean steps to decide"],
    )],
    poke: Some("Count again"),
    ..Lens::new(
        "decision",
        "Deciding: evidence gathered to a bound",
        crate::Level::Psychology,
        "6B",
        |seed| Box::new(Decision::new(seed)),
    )
};

#[cfg(test)]
mod decision_tests {
    use super::*;

    #[test]
    fn each_decider_drawn_stands_at_its_evidence() {
        let mut d = Decision::new(6);
        for _ in 0..60 {
            d.once();
            let mut stage = Stage::default();
            d.draw(&mut stage);
            // A figure's body: one per lane, centred over its evidence.
            let body = kit::shade(ink::PINK, 0.25);
            let heads: Vec<f32> = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Box && p.color == body)
                .map(|p| (p.a[0] + p.b[0]) / 2.)
                .collect();
            assert_eq!(heads.len(), LANES);
            for (h, p) in heads.iter().zip(&d.walk.walkers.pos) {
                let want = 0.8 + 0.56 * (p[0] / d.bound).clamp(-1., 1.) as f32;
                assert!((h - want).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn no_time_passed_takes_no_step() {
        let mut d = Decision::new(3);
        for _ in 0..50 {
            d.step(crate::dt!(0.));
        }
        assert!(d.ages.iter().all(|&a| a == 0));
    }

    #[test]
    fn evidence_walks_to_the_gamblers_ruin_odds_and_times() {
        let mut d = Decision::new(4);
        d.set(&[0.1, 8.]);
        for _ in 0..40_000 {
            d.once();
        }
        let n = d.right + d.wrong;
        assert!(n > 20_000.);
        assert!(
            (d.accuracy() - d.law()).abs() < 0.015,
            "{} {}",
            d.accuracy(),
            d.law()
        );
        let t = d.steps / n;
        assert!((t / d.time_law() - 1.).abs() < 0.04, "{t} {}", d.time_law());
        // No lean: a coin; and the time is the bound squared.
        let mut coin = Decision::new(5);
        coin.set(&[0., 6.]);
        for _ in 0..20_000 {
            coin.once();
        }
        assert!((coin.accuracy() - 0.5).abs() < 0.02);
        assert!((coin.time_law() - 36.).abs() < 1e-9);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Decision::new(1);
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }
}
