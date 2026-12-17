use crate::Switch;
use crate::kit;
use crate::math::{Method, Stepper};
use crate::psych::learning::Learning;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};
use std::f64::consts::LN_2;

/// The same sound again and again: each time, getting used to it is a trial of learning
/// toward all the way; between times the habit fades in small steps in proportion to itself.
#[derive(Clone)]
pub struct Habituation {
    pub learn: Learning,
    /// The habit fading between sounds.
    pub fade: Stepper,
    pub every: f64,
    pub half_life: f64,
    pub fading: bool,
    pub since_sound: f64,
    pub after: f64,
    pub owed: f64,
    pub time: f64,
    pub startles: Tape,
    pub habit: Tape,
}

pub const HABIT_PARAMS: &[Param] = &[
    Param::new("learning rate α", 0.05, 0.5, 0.2),
    Param::new("between sounds", 0.5, 20., 2.).of::<Second>(),
    Param::new("the habit's half-life", 2., 60., 10.).of::<Second>(),
];
/// The fading's step, s, and seconds of the model a second of the viewer's.
pub const TICK: f64 = 0.01;
pub const PACE: f64 = 3.;

impl Habituation {
    pub fn new(seed: u64) -> Self {
        let mut learn = Learning::new(seed);
        learn.chance = 1.;
        learn.rate = 0.2;
        let mut fade = Stepper::new(vec![0.], crate::step!(TICK), Method::Euler);
        fade.what = ("habit", crate::units::Measure::PURE);
        Self {
            learn,
            fade,
            every: 2.,
            half_life: 10.,
            fading: true,
            since_sound: 2.,
            after: 0.,
            owed: 0.,
            time: 0.,
            startles: Tape::new(200),
            habit: Tape::new(3000),
        }
    }
    pub fn h(&self) -> f64 {
        self.fade.first()
    }
    pub fn k(&self) -> f64 {
        LN_2 / self.half_life
    }
    /// The law's habit just before each sound, once settled: αe^(−kT) / (1 − (1 − α)e^(−kT)).
    pub fn settled(&self) -> f64 {
        let e = (-self.k() * self.every).exp();
        self.learn.rate * e / (1. - (1. - self.learn.rate) * e)
    }
    /// One sound: the startle it gets, then a trial of learning from where the habit has faded.
    pub fn sound(&mut self) {
        let before = self.h();
        self.startles.push([self.time, 1. - before]);
        self.learn.s.restart(vec![before]);
        self.learn.again();
        self.learn.trial();
        self.after = self.learn.s.first();
        self.fade.restart(vec![self.after]);
        self.since_sound = 0.;
    }
    pub fn tick(&mut self) {
        if self.since_sound >= self.every - 1e-9 {
            self.sound();
        }
        let k = if self.fading { self.k() } else { 0. };
        self.fade.once(&|_, y, d| {
            if let (Some(h), Some(d)) = (y.first(), d.first_mut()) {
                *d = -k * h;
            }
        });
        self.since_sound += TICK;
        self.fade
            .exact(self.after * (-self.k() * self.since_sound).exp());
        self.time += TICK;
        if ((self.time / TICK).round() as u64).is_multiple_of(5) {
            self.habit.push([self.time, self.h()]);
        }
    }
    pub fn fresh(&mut self) {
        self.fade.restart(vec![0.]);
        self.after = 0.;
        self.since_sound = self.every;
        self.time = 0.;
        self.startles.clear();
        self.habit.clear();
    }
}

impl Model for Habituation {
    fn set(&mut self, values: &[f64]) {
        let [a, every, half] = kit::read(values, HABIT_PARAMS);
        if (a, every, half) != (self.learn.rate, self.every, self.half_life) {
            (self.learn.rate, self.every, self.half_life) = (a, every, half);
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.fading {
            self.fading = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.owed += dt.at_most(0.1).s() * PACE;
        while self.owed >= TICK {
            self.owed -= TICK;
            self.tick();
        }
        if self.time > 120. {
            self.fresh();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let last = self.startles.last().map_or(1., |p| p[1]);
        let habit = Observable::new("habit just before a sound", 1. - last);
        vec![
            Observable::new("startle at the last sound", last),
            if self.startles.len() >= 12 {
                habit.against(self.settled())
            } else {
                habit
            },
            Observable::new("sounds", self.startles.len() as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The startles, one bar a sound, the newest on the right.
        let bars = self.startles.to_vec();
        let shown = bars
            .get(bars.len().saturating_sub(30)..)
            .unwrap_or_default();
        for (i, p) in shown.iter().enumerate() {
            let x = 0.58 + 0.031 * i as f32;
            let h = 0.42 * p[1] as f32;
            stage.rect([x, 0.52 - h], [x + 0.022, 0.52], 0.004, ink::GOLD, 0.9, 0.3);
        }
        stage.line([0.56, 0.52], [1.52, 0.52], 0.0015, ink::WALL, 1., 0.);
        let settle = 0.52 - 0.42 * (1. - self.settled()) as f32;
        stage.line([0.56, settle], [1.52, settle], 0.002, ink::INK, 0.5, 0.);
        stage.tag(
            [1.5, settle - 0.03],
            "the law's settled startle",
            ink::MUTED,
            Anchor::End,
        );
        // The habit itself over the last seconds, below.
        let now = self.time;
        let f = kit::Frame::in_box([0.15, 0.63], [1.5, 0.93], (now - 30., now), (0., 1.));
        let recent: Vec<[f64; 2]> = self
            .habit
            .to_vec()
            .into_iter()
            .filter(|p| now - p[0] < 30.)
            .collect();
        f.curve(stage, &recent, 0.003, ink::COOL, 1.);
        stage.line([0.15, 0.93], [1.5, 0.93], 0.0015, ink::WALL, 1., 0.);
        stage.tag(
            [0.15, 0.6],
            "habit, the last 30 s",
            ink::COOL,
            Anchor::Start,
        );
        stage.tag(
            [0.58, 0.06],
            "startle at each sound",
            ink::GOLD,
            Anchor::Start,
        );
        // The rat in its chamber: at each sound the speaker sounds and it rears up as far as
        // its startle at that sound.
        let flash = (1. - self.since_sound / 0.3).max(0.) as f32;
        let last = self.startles.last().map_or(0., |p| p[1]) as f32;
        let mut box_ = kit::Chamber::new([0.04, 0.1], [0.5, 0.52]);
        box_.tone = flash;
        box_.rat = 0.45;
        box_.rear = last * flash;
        box_.draw(stage);
    }
    fn plot(&self) -> Plot {
        let pts: Vec<[f64; 2]> = self
            .startles
            .to_vec()
            .iter()
            .enumerate()
            .map(|(i, p)| [i as f64 + 1., p[1]])
            .collect();
        let (a, e) = (self.learn.rate, (-self.k() * self.every).exp());
        // Before sound n+1 the habit is h_n e^(−kT), with h_(n+1) = h_n e^(−kT) + α(1 − h_n e^(−kT)).
        let mut law = Vec::new();
        let mut h = 0.;
        for n in 1..=40 {
            law.push([f64::from(n), 1. - h]);
            h = (h + a * (1. - h)) * e;
        }
        Plot {
            x: Axis::new("sound", 0., 40.),
            y: Axis::new("startle", 0., 1.05),
            series: vec![
                Series::measured("each sound", Trace::Dots, pts, ink::GOLD),
                Series::theory("the law", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.0, 0.35]), Some([1.2, 0.8])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("learning", &self.learn), ("small-step", &self.fade)]
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        match at {
            0 => Some(&mut self.learn),
            1 => Some(&mut self.fade),
            _ => None,
        }
    }
    // The learning's sliders; the fading is stepped by this lens's own rule, so none on it.
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Set)
    }
}

pub const HABITUATION: Lens = Lens {
    scale: Some(0),
    built_from: &["learning", "small-step"],
    params: HABIT_PARAMS,
    switches: &[Switch::term(
        "fading between sounds",
        &["habit just before a sound"],
    )],
    inside: &[crate::Inside::new(
        "learning",
        0,
        &["habit just before a sound"],
    )],
    poke: Some("From the start"),
    ..Lens::new(
        "habituation",
        "Getting used to a sound",
        Level::Psychology,
        "7C",
        |seed| Box::new(Habituation::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_habit_settles_where_learning_and_fading_balance() {
        let mut h = Habituation::new(2);
        h.set(&[0.2, 2., 10.]);
        while h.startles.len() < 60 {
            h.tick();
        }
        let before = 1. - h.startles.last().map_or(1., |p| p[1]);
        assert!(
            (before - h.settled()).abs() < 0.003,
            "{before} {}",
            h.settled()
        );
        // Sounds far apart: the habit fades between them and settles lower.
        let near = h.settled();
        h.set(&[0.2, 15., 10.]);
        assert!(h.settled() < 0.5 * near);
        // Without fading it climbs toward all the way.
        h.switch(0, false);
        while h.startles.len() < 40 {
            h.tick();
        }
        assert!(h.h() > 0.99);
    }
}
