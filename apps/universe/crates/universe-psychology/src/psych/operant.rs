use crate::Switch;
use crate::kit;
use crate::math::Counts;
use crate::psych::learning::Learning;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace,
    ink,
};

/// A lever and its schedule: presses come at moments of steady chance, at a rate that grows
/// with what pressing has learned; each reward is a trial of that learning.
#[derive(Clone)]
pub struct Operant {
    pub learn: Learning,
    /// Without it, the presses teach nothing: what pressing has learned stays where it began.
    pub learning: bool,
    /// Presses counted second by second.
    pub presses_counted: Counts,
    pub kind: usize,
    pub n: f64,
    pub presses: u64,
    pub rewards: u64,
    pub since_presses: u64,
    pub since: f64,
    pub wait: f64,
    pub t: f64,
    pub owed: f64,
    pub record: Tape,
    pub marks: Vec<[f64; 2]>,
    pub flash: f64,
    pub dice: Dice,
}

pub const OPERANT_PARAMS: &[Param] = &[
    Param::new("schedule", 0., 3., 1.).whole(),
    Param::new("n presses or seconds", 2., 20., 5.),
];
pub const SCHEDULES: [&str; 4] = [
    "fixed ratio",
    "variable ratio",
    "fixed interval",
    "variable interval",
];
/// Presses a second with nothing learned, and with everything; the learning rate.
pub const LOW: f64 = 0.3;
pub const HIGH: f64 = 3.;
/// The small step the presses are drawn in, s, and seconds of the model a viewer's second.
pub const PRESS_TICK: f64 = 0.01;
pub const PRESS_PACE: f64 = 4.;

impl Operant {
    pub fn new(seed: u64) -> Self {
        let mut learn = Learning::new(seed ^ 9);
        learn.chance = 1.;
        learn.rate = 0.2;
        let mut o = Self {
            learn,
            learning: true,
            presses_counted: Counts::new(seed ^ 3, crate::rate!(0.), crate::step!(1.), false),
            kind: 1,
            n: 5.,
            presses: 0,
            rewards: 0,
            since_presses: 0,
            since: 0.,
            wait: 5.,
            t: 0.,
            owed: 0.,
            record: Tape::new(800),
            marks: Vec::new(),
            flash: 0.,
            dice: Dice::new(seed),
        };
        o.fresh();
        o
    }
    pub fn fresh(&mut self) {
        self.learn.s.restart(vec![0.]);
        self.learn.again();
        self.presses = 0;
        self.rewards = 0;
        self.since_presses = 0;
        self.since = 0.;
        self.t = 0.;
        self.record.clear();
        self.marks.clear();
        self.presses_counted.clear();
        self.wait = self.next_wait();
    }
    pub fn next_wait(&mut self) -> f64 {
        if self.kind == 3 {
            self.dice.wait(crate::Rate::or_none(1. / self.n))
        } else {
            self.n
        }
    }
    pub fn strength(&self) -> f64 {
        self.learn.s.first().clamp(0., 1.)
    }
    pub fn rate(&self) -> f64 {
        LOW + (HIGH - LOW) * self.strength()
    }
    pub fn paid(&mut self) -> bool {
        match self.kind {
            0 => self.since_presses >= self.n.round() as u64,
            1 => self.dice.chance(1. / self.n.max(1.)),
            _ => self.since >= self.wait,
        }
    }
    pub fn tick(&mut self) {
        let h = PRESS_TICK;
        let pressed = self.dice.chance(self.rate() * h);
        if pressed {
            self.presses += 1;
            self.since_presses += 1;
            if self.paid() {
                // Without the food the schedule still comes round, and the trial learns nothing is there.
                if self.learning {
                    self.learn.trial();
                }
                if self.learn.rewarded {
                    self.rewards += 1;
                    self.marks.push([self.t, self.presses as f64]);
                    self.flash = 0.3;
                }
                self.since_presses = 0;
                self.since = 0.;
                self.wait = self.next_wait();
            }
        }
        self.presses_counted
            .feed(usize::from(pressed), crate::Dt::new(h).unwrap_or_default());
        self.since += h;
        self.t += h;
        self.flash = (self.flash - h).max(0.);
        if ((self.t / h).round() as u64).is_multiple_of(10) {
            self.record.push([self.t, self.presses as f64]);
        }
    }
    /// What the schedule pays by its arithmetic: rewards a press for ratios; a second for
    /// intervals (the wait, then the next press, on average 1/rate later).
    pub fn law(&self) -> f64 {
        if self.kind < 2 {
            1. / self.n.max(1.)
        } else {
            1. / (self.n + 1. / self.rate())
        }
    }
    /// What pressing has learned by the law of learning, after as many rewards as came, each
    /// a trial with food: 1 − (1 − α)^rewards, from nothing.
    pub fn learned_law(&self) -> f64 {
        1. - (1. - self.learn.rate).powf(self.rewards as f64)
    }
    /// Rewards a press or a second, once the schedule has had time to pay three times.
    pub fn measured(&self) -> Option<f64> {
        let due = if self.kind < 2 {
            self.presses as f64 >= 3. * self.n.max(1.)
        } else {
            self.t >= 3. * self.n
        };
        due.then(|| {
            if self.kind < 2 {
                self.rewards as f64 / self.presses.max(1) as f64
            } else {
                self.rewards as f64 / self.t.max(1e-9)
            }
        })
    }
}

impl Model for Operant {
    fn set(&mut self, values: &[f64]) {
        let [kind, n] = kit::read(values, OPERANT_PARAMS);
        let kind = kind as usize;
        if (kind, n) != (self.kind, self.n) {
            (self.kind, self.n) = (kind, n);
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.learn.switch(0, on);
        } else if index == 1 && on != self.learning {
            self.learning = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.owed += dt.at_most(0.1).s() * PRESS_PACE;
        while self.owed >= PRESS_TICK {
            self.owed -= PRESS_TICK;
            self.tick();
        }
        if self.t > 200. {
            self.fresh();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let unit = if self.kind < 2 {
            Measure::word("per press")
        } else {
            measure::<PerSecond>()
        };
        let mut out = vec![
            Observable::new(
                "presses a second, now",
                self.presses_counted.recent_rate().per(),
            )
            .of::<PerSecond>(),
        ];
        let paid = Observable::new("rewards", self.measured().unwrap_or(0.)).unit(unit);
        out.push(match self.measured() {
            Some(_) => {
                let spread = if self.kind < 2 {
                    let p = self.law();
                    (p * (1. - p) / self.presses.max(1) as f64).sqrt()
                } else {
                    (self.law() * self.t).sqrt() / self.t.max(1e-9)
                };
                paid.against(self.law()).spread(spread)
            }
            _ => paid,
        });
        out.push(
            Observable::new("what pressing has learned", self.strength())
                .against(self.learned_law()),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The lever and the food cup, then the running record: presses climbing with time.
        // The rat in its chamber at the lever, pressing as often as it does now; a pellet
        // in the cup while a reward has just come.
        let press = self.presses_counted.recent_rate().per().min(3.) as f32 / 3.;
        let mut box_ = kit::Chamber::new([0.04, 0.4], [0.46, 0.86]);
        box_.lever = Some(press);
        box_.pellets = usize::from(self.flash > 0.);
        box_.rat = 0.95;
        box_.rear = 0.25 + 0.35 * press;
        box_.draw(stage);
        stage.tag(
            [0.25, 0.34],
            SCHEDULES.get(self.kind).copied().unwrap_or(""),
            ink::INK,
            Anchor::Middle,
        );
        let t0 = (self.t - 60.).max(0.);
        let shown: Vec<[f64; 2]> = self
            .record
            .to_vec()
            .into_iter()
            .filter(|p| p[0] >= t0)
            .collect();
        let base = shown.first().map_or(0., |p| p[1]);
        let top = base + (self.presses as f64 - base).max(20.) * 1.15;
        let f = kit::Frame::in_box([0.5, 0.14], [1.52, 0.9], (t0, t0 + 60.), (base, top));
        f.axes_plain(stage);
        f.curve(stage, &shown, 0.003, ink::COOL, 1.);
        for m in self.marks.iter().filter(|m| m[0] >= t0) {
            let [x, y] = f.at(*m);
            stage.line([x, y], [x + 0.012, y + 0.02], 0.003, ink::GOLD, 1., 0.6);
        }
        stage.tag(
            [0.5, 0.08],
            "presses, the last minute; gold: a reward",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // Rewards so far against presses (ratios) or seconds (intervals): the schedule's pay
        // is the slope.
        let ratio = self.kind < 2;
        let pts: Vec<[f64; 2]> = self
            .marks
            .iter()
            .enumerate()
            .map(|(i, m)| [if ratio { m[1] } else { m[0] }, i as f64 + 1.])
            .collect();
        let end = if ratio { self.presses as f64 } else { self.t }.max(10.);
        let law = self.law();
        Plot {
            x: if ratio {
                Axis::new("presses", 0., end)
            } else {
                Axis::new("time", 0., end).of::<crate::units::Second>()
            },
            y: Axis::new(
                "rewards so far",
                0.,
                (law * end * 1.2).max(pts.len() as f64 * 1.1).max(2.),
            ),
            series: vec![
                Series::measured("rewards", Trace::Dots, pts, ink::GOLD),
                Series::law("the schedule's pay", 0., end, 2, |x| law * x),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.22, 0.78])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("learning", &self.learn)]
    }
    crate::inside!(learn);
}

pub const OPERANT: Lens = Lens {
    scale: Some(0),
    built_from: &["learning"],
    params: OPERANT_PARAMS,
    switches: &[
        Switch::term("the food", &["rewards"]),
        Switch::part(
            "learning from the rewards",
            "learning",
            &["what pressing has learned"],
        ),
    ],
    poke: Some("From the start"),
    ..Lens::new(
        "operant",
        "A lever and its schedule",
        Level::Psychology,
        "7C",
        |seed| Box::new(Operant::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratio_schedules_pay_per_press_and_interval_schedules_per_second() {
        for kind in 0..4 {
            let mut o = Operant::new(7);
            o.set(&[kind as f64, 5.]);
            while o.t < 3000. {
                o.tick();
            }
            let (m, law) = (o.measured().unwrap_or(0.), o.law());
            assert!((m / law - 1.).abs() < 0.08, "{kind}: {m} {law}");
            assert!(o.strength() > 0.9, "{kind}: {}", o.strength());
        }
        // Without the food, what was learned wears away and the presses slow.
        let mut o = Operant::new(8);
        while o.t < 200. {
            o.tick();
        }
        o.switch(0, false);
        let mut t = 0.;
        while t < 600. {
            o.tick();
            t += PRESS_TICK;
        }
        assert!(o.strength() < 0.2, "{}", o.strength());
    }
}
