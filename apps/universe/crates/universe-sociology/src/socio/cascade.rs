use crate::Switch;
use crate::math::Gaussian;
use crate::math::share_below;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// A crowd in which each joins in once enough others have: thresholds spread as a bell
/// curve, and the crowd ends where the share at or under a level equals that level.
#[derive(Clone)]
pub struct Cascade {
    /// Everyone's threshold (less the mean), against the bell curve.
    pub thresholds: Gaussian,
    pub mean: f64,
    pub spread: f64,
    pub watching: bool,
    /// Thresholds differ person to person (the bell curve); off, all stand at the mean.
    pub differing: bool,
    pub limits: Vec<f64>,
    /// The share joined, round by round.
    pub rounds: Vec<f64>,
    pub clock: crate::Carry,
    /// The share joined at the end of each crowd so far.
    pub ends: crate::Tape<f64>,
    pub dice: Dice,
}

pub const CASCADE_PARAMS: &[Param] = &[
    Param::new("mean threshold", 0.1, 0.6, 0.25).word("share of the crowd"),
    Param::new("spread of thresholds", 0.05, 0.4, 0.2),
];
const CROWD: usize = 400;

impl Cascade {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            thresholds: Gaussian::fed((
                "threshold, from the mean",
                crate::units::Given::of::<crate::units::Pure>(),
            )),
            mean: 0.25,
            spread: 0.2,
            watching: true,
            differing: true,
            limits: Vec::new(),
            rounds: Vec::new(),
            clock: crate::Carry::default(),
            ends: crate::Tape::new(200),
            dice: Dice::new(seed),
        };
        c.gather();
        c
    }
    /// A run started again by the student: owing nothing of the last run's trial.
    fn restart(&mut self) {
        self.clock = crate::Carry::default();
        self.gather();
    }
    /// A new crowd: thresholds drawn from the bell curve.
    pub fn gather(&mut self) {
        self.limits = (0..CROWD)
            .map(|_| {
                if self.differing {
                    self.mean + self.spread * self.dice.normal()
                } else {
                    self.mean
                }
            })
            .collect();
        self.thresholds.show(
            self.limits.iter().map(|t| t - self.mean).collect(),
            self.spread,
        );
        self.rounds = vec![0.];
    }
    /// The share whose threshold is at or under `level`.
    pub fn at_or_under(&self, level: f64) -> f64 {
        self.limits.iter().filter(|t| **t <= level).count() as f64 / CROWD as f64
    }
    /// The law: where a crowd of such thresholds ends, the first level r with
    /// (share of the bell curve below r) = r, climbing from nobody.
    pub fn law(&self) -> f64 {
        let mut r = 0.;
        for _ in 0..2000 {
            let next = share_below((r - self.mean) / self.spread);
            if (next - r).abs() < 1e-9 {
                break;
            }
            r = next;
        }
        r
    }
    /// One round: everyone whose threshold is met joins. True when nothing changed.
    pub fn round(&mut self) -> bool {
        let now = self.rounds.last().copied().unwrap_or(0.);
        let next = if self.watching {
            self.at_or_under(now)
        } else {
            self.at_or_under(0.)
        };
        self.rounds.push(next);
        next == now
    }
    pub fn joined(&self) -> f64 {
        self.rounds.last().copied().unwrap_or(0.)
    }
}

impl Model for Cascade {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, CASCADE_PARAMS);
        if v != [self.mean, self.spread] {
            [self.mean, self.spread] = v;
            self.ends.clear();
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.watching => self.watching = on,
            1 if on != self.differing => self.differing = on,
            _ => return,
        }
        self.ends.clear();
        self.restart();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(5.)) {
            if self.round() {
                // Settled: stand a moment, then a new crowd.
                if self.rounds.len() > 6 {
                    self.ends.push(self.joined());
                    self.gather();
                }
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Observable::new("joined, this crowd", self.joined()).word("share")];
        if !self.ends.is_empty() {
            let mean = self.ends.iter().sum::<f64>() / self.ends.len() as f64;
            out.insert(
                0,
                Observable::new("joined in the end, crowds so far", mean)
                    .word("share")
                    .against(self.law())
                    .spread(0.04),
            );
        }
        out.push(Observable::new("crowds", self.ends.len() as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The crowd in order of threshold, left the readiest: lit when joined.
        let joined = self.joined();
        let mut order: Vec<f64> = self.limits.clone();
        order.sort_by(f64::total_cmp);
        stage.grid([0.15, 0.16], [1.45, 0.86], CROWD, |i| {
            let t = *order.get(i)?;
            let on = self.has_joined(t);
            Some(if on {
                (ink::GOLD, 1., 0.5)
            } else {
                (ink::DIM, 0.7, 0.)
            })
        });
        stage.tag(
            [0.15, 0.09],
            format!(
                "round {}: {} % have joined",
                self.rounds.len() - 1,
                crate::short(joined * 100.)
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.15, 0.94],
            "the readiest first",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (m, s) = (self.mean, self.spread);
        // Each round as a step from the diagonal up to the curve.
        let steps: Vec<[f64; 2]> = self
            .rounds
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some([*a, *b]),
                _ => None,
            })
            .collect();
        Plot {
            x: Axis::new("share already joined", 0., 1.),
            y: Axis::new("share whose threshold that meets", 0., 1.),
            series: vec![
                Series::measured("this crowd, round by round", Trace::Dots, steps, ink::GOLD),
                Series::law("the bell curve's share below", 0., 1., 100, move |r| {
                    share_below((r - m) / s)
                }),
                Series::theory("equal", Trace::Line, vec![[0., 0.], [1., 1.]]).tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gaussian", &self.thresholds)]
    }
    /// The crowd on a square in three dimensions, the readiest (lowest threshold) in the
    /// front row and the least ready at the back; each who has joined raises both arms.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::socio::town::{Stance, crowd};
        let [cols, rows] = SQUARE;
        let mut order: Vec<f64> = self.limits.clone();
        order.sort_by(f64::total_cmp);
        let n = cols * rows;
        let mut stances = vec![Stance::Waiting; n];
        for (rank, t) in order.iter().enumerate().take(n) {
            if let Some(slot) = stances.get_mut(n - 1 - rank) {
                *slot = if self.has_joined(*t) {
                    Stance::Joined
                } else {
                    Stance::Waiting
                };
            }
        }
        let mut s = crowd(cols, rows, 0.16, &stances);
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "round {}: {} % have joined",
                self.rounds.len() - 1,
                crate::short(self.joined() * 100.)
            ),
            ink::GOLD,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.93],
            "the readiest in front",
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.15, 0.])];
        Some(s)
    }
}

/// The crowd on its square: columns by rows.
pub const SQUARE: [usize; 2] = [20, 20];

impl Cascade {
    /// Whether one with threshold `t` has joined by now.
    /// Each round, those whose threshold the share joined before it meets (or, not
    /// watching, those ready alone) are the ones in.
    pub fn has_joined(&self, t: f64) -> bool {
        match self.rounds.iter().rev().nth(1) {
            None => false,
            Some(seen) => t <= if self.watching { *seen } else { 0. },
        }
    }
}

pub const CASCADE: Lens = Lens {
    scale: Some(2),
    built_from: &["gaussian"],
    params: CASCADE_PARAMS,
    switches: &[
        Switch::term("watching the others", &["joined in the end, crowds so far"]),
        Switch::part(
            "thresholds that differ",
            "gaussian",
            &["joined in the end, crowds so far"],
        ),
    ],
    poke: Some("A new crowd"),
    ..Lens::new("cascade", "A crowd tips", Level::Sociology, "7B", |seed| {
        Box::new(Cascade::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_square_raises_as_many_arms_as_have_joined_readiest_in_front() {
        let mut c = Cascade::new(4);
        for _ in 0..40 {
            c.step(crate::dt!(0.1));
            let s = c.solid().unwrap();
            let shown = crate::socio::town::shown(&s);
            let raised = shown.iter().filter(|v| **v == 1.).count();
            assert_eq!(raised as f64, (c.joined() * CROWD as f64).round());
            // Those who joined are the front rows: no one waits in front of one who joined.
            let first = shown.iter().position(|v| *v == 1.).unwrap_or(shown.len());
            assert!(
                shown
                    .get(first..)
                    .is_some_and(|r| r.iter().all(|v| *v == 1.))
            );
        }
    }
    #[test]
    fn a_crowd_ends_where_the_bell_curves_share_meets_the_level() {
        let end = |mean: f64, spread: f64| {
            let mut c = Cascade::new(7);
            c.set(&[mean, spread]);
            let mut sum = 0.;
            for _ in 0..40 {
                c.gather();
                while !c.round() {}
                sum += c.joined() / 40.;
            }
            (sum, c.law())
        };
        // A wide spread tips everyone in; a narrow one leaves almost no one.
        let (all, law_all) = end(0.25, 0.2);
        let (few, law_few) = end(0.25, 0.08);
        assert!(
            law_all > 0.95 && (all - law_all).abs() < 0.08,
            "{all} {law_all}"
        );
        assert!(law_few < 0.01 && few < 0.05, "{few} {law_few}");
    }
}
