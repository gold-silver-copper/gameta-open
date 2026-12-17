//! More of mind and society on what is beneath them: choosing among many by halving,
//! neighbours copying neighbours, views averaged, news on a ring with shortcuts, an idea
//! catching on, a town's births and deaths, a jury, a crowd tipping, a town sorting itself.

use crate::Switch;
use crate::psych::decision::Decision;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// Choosing one of many by halving: each halving is one decision of the lens beneath.
#[derive(Clone)]
pub struct Hick {
    pub decisions: Decision,
    /// How many halvings find one among the choices.
    pub halvings: f64,
    pub halving: bool,
    /// Without it, each halving is taken at once, in one step, with no evidence weighed.
    pub weighing: bool,
    /// The choice being made: decisions it still needs, steps it has taken.
    pub needs: f64,
    pub spent: f64,
    pub seen: (f64, f64),
    /// Steps each finished choice took.
    pub times: crate::Tape<f64>,
    pub tried: Vec<[f64; 2]>,
    pub dice: Dice,
    clock: crate::Carry,
}

pub const HICK_PARAMS: &[Param] = &[
    Param::new("halvings to one (2, 4, 8 … choices)", 1., 5., 3.).whole(),
    Param::new("evidence strength", 0.05, 0.3, 0.15),
];

impl Hick {
    pub fn new(seed: u64) -> Self {
        let mut decisions = Decision::new(seed);
        decisions.set(&[0.15, 8.]);
        let mut h = Self {
            decisions,
            halvings: 3.,
            halving: true,
            weighing: true,
            needs: 3.,
            spent: 0.,
            seen: (0., 0.),
            times: crate::Tape::new(600),
            tried: Vec::new(),
            dice: Dice::new(seed ^ 3),
            clock: crate::Carry::default(),
        };
        h.begin();
        h
    }
    pub fn choices(&self) -> f64 {
        2f64.powf(self.halvings)
    }
    pub fn begin(&mut self) {
        // Halving: as many decisions as halvings. One by one: until the right one turns up.
        self.needs = if self.halving {
            self.halvings
        } else {
            1. + self.dice.below(self.choices() as usize - 1) as f64
        };
        self.spent = 0.;
    }
    /// The law (Hick): the time to choose grows as the halvings, each one decision long.
    pub fn law(&self) -> f64 {
        self.halvings * self.decisions.time_law()
    }
    pub fn mean(&self) -> Option<f64> {
        (self.times.len() >= 20).then(|| self.times.iter().sum::<f64>() / self.times.len() as f64)
    }
    /// One step of every decision beneath; each that ends is the chooser's next halving.
    pub fn once(&mut self) {
        if !self.weighing {
            self.spend(1.);
            return;
        }
        self.decisions.once();
        let done = self.decisions.right + self.decisions.wrong;
        let (fresh, steps) = (done - self.seen.0, self.decisions.steps - self.seen.1);
        self.seen = (done, self.decisions.steps);
        if fresh <= 0. {
            return;
        }
        let each = steps / fresh;
        for _ in 0..fresh as usize {
            self.spend(each);
        }
    }
    /// One halving's steps spent; when the choice is made, its time is kept (the last 600).
    fn spend(&mut self, steps: f64) {
        self.spent += steps;
        self.needs -= 1.;
        if self.needs <= 0. {
            self.times.push(self.spent);
            self.begin();
        }
    }
    /// The choices still in the running: halved at each decision, or, one by one, those not
    /// yet looked at.
    pub fn running(&self) -> usize {
        let n = self.choices() as usize;
        if self.halving {
            2f64.powf(self.needs.max(0.)) as usize
        } else {
            (self.needs.max(1.) as usize).min(n)
        }
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.times.clear();
        self.begin();
    }
}

impl Model for Hick {
    fn set(&mut self, values: &[f64]) {
        let [halvings, lean] = crate::kit::read(values, HICK_PARAMS);
        if lean != self.decisions.lean {
            self.decisions.set(&[lean, 8.]);
            self.seen = (0., 0.);
            self.tried.clear();
            self.clear();
        }
        if halvings != self.halvings {
            self.halvings = halvings;
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.halving {
            self.halving = on;
            self.tried.clear();
            self.clear();
        } else if index == 1 && on != self.weighing {
            self.weighing = on;
            self.tried.clear();
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(240.)) {
            self.once();
        }
        if let Some(m) = self.mean().filter(|_| self.times.len() >= 200) {
            let k = self.halvings;
            crate::kit::keep(&mut self.tried, [k, m], 0.1);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.decisions.right + self.decisions.wrong;
        let halving = Observable::new("steps a halving", self.decisions.steps / n.max(1.))
            .against(self.decisions.time_law());
        let mut out = vec![
            Observable::new("choices", self.choices()),
            // Not every decider has decided once: the decisions counted are the quick ones
            // only, so no mean is measured yet.
            halving.waiting_if(!self.decisions.filled()),
        ];
        if let Some(m) = self.mean() {
            out.insert(
                0,
                Observable::new("steps to choose", m)
                    .against(self.law())
                    .waiting_if(self.weighing && !self.decisions.filled()),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The choice apparatus: a lamp for each choice on an arc, a key under each, the lamp
        // to be found marked by its red key; the lamps still in the running lit, halved at
        // each decision. Under them, the decision in hand: its evidence between the bound for
        // this half (green) and the other (red).
        let n = self.choices() as usize;
        let left = self.running();
        let (c, r) = ([0.8f32, 0.78f32], 0.56f32);
        stage.rect([0.14, 0.1], [1.46, 0.62], 0.04, [0.16, 0.15, 0.2], 1., 0.);
        let span = 2.5f32;
        let size = (r * span / n as f32 * 0.36).min(0.04);
        for i in 0..n {
            let a = -std::f32::consts::FRAC_PI_2 - span / 2. + span * (i as f32 + 0.5) / n as f32;
            let at = [c[0] + r * a.cos(), c[1] + r * a.sin()];
            let key = [c[0] + (r - 0.13) * a.cos(), c[1] + (r - 0.13) * a.sin()];
            let lit = i < left;
            stage.rect(
                [at[0] - size * 0.5, at[1] + size * 0.7],
                [at[0] + size * 0.5, at[1] + size * 1.3],
                0.004,
                [0.55, 0.55, 0.58],
                1.,
                0.,
            );
            stage.disc(
                at,
                size,
                if lit {
                    [1.0, 0.86, 0.5]
                } else {
                    [0.32, 0.32, 0.36]
                },
                1.,
                if lit { 1. } else { 0. },
            );
            stage.disc(
                [at[0] - size * 0.35, at[1] - size * 0.35],
                size * 0.25,
                [1., 1., 1.],
                if lit { 0.9 } else { 0.35 },
                0.,
            );
            let kc = if i == 0 { ink::HOT } else { [0.82, 0.82, 0.8] };
            stage.rect(
                [key[0] - size * 0.6, key[1] - size * 0.35],
                [key[0] + size * 0.6, key[1] + size * 0.35],
                0.004,
                kc,
                1.,
                0.,
            );
        }
        stage.tag(
            [0.16, 0.06],
            format!("{n} choices: {left} still in the running"),
            ink::INK,
            Anchor::Start,
        );
        let b = self.decisions.bound as f32;
        let place = self.decisions.walk.walkers.pos.first().map_or(0., |p| p[0]) as f32;
        let (x0, x1, y) = (0.4f32, 1.2f32, 0.8f32);
        stage.line([x0, y], [x1, y], 0.006, ink::WALL, 1., 0.);
        stage.line([x1, y - 0.04], [x1, y + 0.04], 0.006, ink::GREEN, 1., 0.4);
        stage.line([x0, y - 0.04], [x0, y + 0.04], 0.006, ink::HOT, 1., 0.4);
        let x = (x0 + x1) / 2. + (x1 - x0) / 2. * (place / b).clamp(-1., 1.);
        stage.disc([x, y], 0.016, ink::PINK, 1., 1.);
        stage.tag([x0, y + 0.08], "the other half", ink::HOT, Anchor::Start);
        stage.tag([x1, y + 0.08], "this half", ink::GREEN, Anchor::End);
        stage.tag(
            [0.8, y - 0.07],
            format!("evidence, {} steps so far", self.spent.round()),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let each = self.decisions.time_law();
        let mut pts = self.tried.clone();
        if let Some(m) = self.mean() {
            pts.push([self.halvings, m]);
        }
        Plot {
            x: Axis::new("halvings (the logarithm of the choices)", 0., 5.5),
            y: Axis::fit(
                "steps to choose",
                pts.iter().map(|p| p[1]).chain([each * 5.5]),
            ),
            series: vec![
                Series::measured("measured", Trace::Dots, pts, ink::PINK),
                Series::theory("the law", Trace::Line, vec![[0., 0.], [5.5, each * 5.5]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.8])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("decision", &self.decisions)]
    }
    crate::inside!(decisions);
}

pub const HICK: Lens = Lens {
    scale: Some(0),
    built_from: &["decision"],
    params: HICK_PARAMS,
    switches: &[
        Switch::term("halving the choices", &["steps to choose"]),
        Switch::part(
            "weighing evidence for each halving",
            "decision",
            &["steps to choose"],
        ),
    ],
    poke: Some("Time afresh"),
    ..Lens::new(
        "hick",
        "Choosing among many takes longer",
        Level::Psychology,
        "6B",
        |seed| Box::new(Hick::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Hick::new(1);
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }

    /// A second's trials are the same however many steps a screen draws it in: a step too
    /// short for a whole trial keeps its part of one for the next.
    #[test]
    fn a_seconds_trials_are_the_same_in_steps_of_any_length() {
        let run = |n: u32| {
            let mut h = Hick::new(5);
            for _ in 0..n {
                h.step(crate::Dt::new(1. / f64::from(n)).unwrap());
            }
            (h.decisions.steps, h.decisions.right, h.decisions.wrong)
        };
        let tenths = {
            let mut h = Hick::new(5);
            for _ in 0..10 {
                h.step(crate::dt!(0.1));
            }
            (h.decisions.steps, h.decisions.right, h.decisions.wrong)
        };
        for n in [128, 1024] {
            assert_eq!(run(n), tenths, "{n} steps");
        }
    }

    #[test]
    fn as_many_lamps_lit_as_choices_still_in_the_running() {
        let mut h = Hick::new(8);
        for k in 0..400 {
            if k == 200 {
                h.switch(0, false);
            }
            h.step(crate::dt!(1. / 60.));
            let mut stage = Stage::default();
            h.draw(&mut stage);
            let lit = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.color == [1.0, 0.86, 0.5])
                .count();
            assert_eq!(lit, h.running());
            assert!(h.running() <= h.choices() as usize);
        }
    }

    #[test]
    fn the_bell_curves_share_below_is_right() {
        assert!((crate::math::share_below(0.) - 0.5).abs() < 1e-7);
        assert!((crate::math::share_below(1.) - 0.841_344_7).abs() < 1e-6);
        assert!((crate::math::share_below(-1.96) - 0.025).abs() < 1e-5);
    }

    #[test]
    fn choosing_takes_as_long_as_its_halvings_and_one_by_one_far_longer() {
        let run = |halvings: f64, halving: bool| {
            let mut h = Hick::new(3);
            h.switch(0, halving);
            h.set(&[halvings, 0.15]);
            for _ in 0..12_000 {
                h.once();
            }
            (h.mean().unwrap_or(f64::NAN), h.law())
        };
        let (two, law_two) = run(2., true);
        let (five, law_five) = run(5., true);
        assert!((two / law_two - 1.).abs() < 0.1, "{two} {law_two}");
        assert!((five / law_five - 1.).abs() < 0.1, "{five} {law_five}");
        assert!((law_five / law_two - 2.5).abs() < 1e-9);
        let (serial, law) = run(5., false);
        assert!(serial > 2. * law, "{serial} {law}");
    }
}
