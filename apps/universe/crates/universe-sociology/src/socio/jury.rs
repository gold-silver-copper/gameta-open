use crate::Switch;
use crate::kit;
use crate::math::share_below;
use crate::math::{Galton, binomial};
use crate::psych::signal_detection::Detection;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// A jury of listeners, each hearing a faint tone as the detection lens does: the majority
/// is right more often than any one of them.
#[derive(Clone)]
pub struct Jury {
    /// One juror: a tone in noise, heard or not.
    pub juror: Detection,
    /// A jury: a ball through as many pegs as jurors, a step right for each juror right.
    pub votes: Galton,
    pub jurors: f64,
    pub alone: bool,
    /// Each juror hears the tone through its noise (the detection beneath); off, each
    /// guesses, right by half.
    pub hearing: bool,
    /// Juries whose majority was right, and juries so far.
    pub right: f64,
    pub juries: f64,
    pub recent: crate::Tape<(u8, bool)>,
    pub dice: Dice,
}

pub const JURY_PARAMS: &[Param] = &[
    Param::new("jurors (1, 3, 5 …)", 1., 8., 4.).whole(),
    Param::new("how strong the tone, d′", 0.2, 3., 1.),
];

impl Jury {
    pub fn new(seed: u64) -> Self {
        let mut juror = Detection::new(seed);
        juror.d = 1.;
        juror.criterion = 0.5;
        let mut j = Self {
            juror,
            votes: Galton::with(seed + 1, 12, 7, 0.69),
            jurors: 4.,
            alone: true,
            hearing: true,
            right: 0.,
            juries: 0.,
            recent: crate::Tape::new(60),
            dice: Dice::new(seed ^ 5),
        };
        j.tune();
        j
    }
    pub fn seats(&self) -> u64 {
        2 * self.jurors as u64 - 1
    }
    /// One juror's chance of being right, with the criterion midway: the share of a bell
    /// curve below d′/2.
    pub fn one(&self) -> f64 {
        share_below(self.juror.d / 2.)
    }
    /// The law (Condorcet): the chance a majority of n is right, the binomial's upper half.
    pub fn law(&self) -> f64 {
        self.majority(self.seats())
    }
    /// The law for a jury of `n`.
    fn majority(&self, n: u64) -> f64 {
        (n / 2 + 1..=n).map(|k| binomial(n, k, self.one())).sum()
    }
    /// A juror's chance of being right as the jury runs: by its hearing, or a guess.
    fn chance(&self) -> f64 {
        if self.hearing { self.one() } else { 0.5 }
    }
    pub fn tune(&mut self) {
        let d = self.juror.d;
        self.juror.set(&[d + 1e-9, d / 2.]);
        self.juror.set(&[d, d / 2.]);
        self.votes = Galton::with(self.votes.balls ^ 0x51, 12, self.seats(), self.chance());
        (self.right, self.juries) = (0., 0.);
        self.recent.clear();
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.juror.step(dt);
        if self.votes.fall(dt * 4.) {
            let n = self.seats() as f64;
            for p in &self.votes.walk.last {
                // Steps of a half from the middle: jurors right = place + n / 2.
                let rights = (p[0] + n / 2.).round();
                let ok = if self.alone {
                    rights > n / 2.
                } else {
                    // All follow the first: right when that one is.
                    self.dice.chance(self.chance())
                };
                self.juries += 1.;
                self.right += f64::from(u8::from(ok));
                self.recent.push((rights.clamp(0., 15.) as u8, ok));
            }
        }
    }
}

impl Model for Jury {
    fn set(&mut self, values: &[f64]) {
        let v = kit::read(values, JURY_PARAMS);
        if v != [self.jurors, self.juror.d] {
            [self.jurors, self.juror.d] = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.alone => self.alone = on,
            1 if on != self.hearing => self.hearing = on,
            _ => return,
        }
        self.tune();
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let (right, n, law) = (self.right, self.juries, self.law());
        let heard = self.juror.hits + self.juror.rejections;
        let tried = heard + self.juror.misses + self.juror.alarms;
        // None right among the juries, or a juror's trials, yet, within chance: none measured.
        vec![
            Observable::share("juries whose majority was right", "share", right, n, law),
            Observable::share("one juror right", "share", heard, tried, self.one()),
            Observable::new("juries", self.juries),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The newest jury in its box: each juror a figure, green when it heard right; the
        // majority's verdict over them. Beside it, the juries before, a row each.
        let n = self.seats() as usize;
        let wood = [0.55, 0.38, 0.25];
        let juror_right = |rights: u8, ok: bool, i: usize| {
            if self.alone {
                i < usize::from(rights)
            } else {
                ok
            }
        };
        if let Some((rights, ok)) = self.recent.last() {
            let per_row = n.div_ceil(2).max(1);
            let gap = (0.6 / per_row as f32).min(0.11);
            for row in 0..2 {
                for i in (0..n).filter(|i| i / per_row == row) {
                    let col = i % per_row;
                    let x = 0.4 - gap * (per_row as f32 - 1.) * 0.5
                        + gap * col as f32
                        + 0.03 * row as f32;
                    let y = 0.62 + 0.13 * row as f32;
                    let right = juror_right(rights, ok, i);
                    let mut f =
                        kit::Figure::new([x, y], 0.16, if right { ink::GREEN } else { ink::HOT });
                    f.glow = 0.3;
                    f.draw(stage);
                }
                if row == 0 {
                    stage.rect(
                        [0.06, 0.6],
                        [0.74, 0.66],
                        0.008,
                        kit::shade(wood, 0.35),
                        1.,
                        0.,
                    );
                }
            }
            stage.rect(
                [0.06, 0.72],
                [0.74, 0.9],
                0.012,
                kit::shade(wood, 0.25),
                1.,
                0.,
            );
            stage.rect(
                [0.08, 0.74],
                [0.72, 0.88],
                0.01,
                kit::shade(wood, 0.45),
                1.,
                0.,
            );
            stage.rect(
                [0.24, 0.2],
                [0.56, 0.3],
                0.02,
                if ok { ink::GREEN } else { ink::HOT },
                0.9,
                0.5,
            );
            stage.tag(
                [0.4, 0.25],
                if ok {
                    "the majority: right"
                } else {
                    "the majority: wrong"
                },
                [0.08, 0.06, 0.06],
                Anchor::Middle,
            );
        }
        let rows = 12usize;
        for (r, (rights, ok)) in self.recent.iter().rev().skip(1).take(rows).enumerate() {
            let y = 0.2 + 0.055 * r as f32;
            let w = (0.4 / n.max(1) as f32).min(0.03);
            for i in 0..n {
                let right = juror_right(*rights, *ok, i);
                stage.disc(
                    [0.88 + w * i as f32, y],
                    w * 0.35,
                    if right { ink::GREEN } else { ink::HOT },
                    0.7,
                    0.1,
                );
            }
            let x = 0.88 + w * n as f32 + 0.03;
            stage.rect(
                [x, y - 0.014],
                [x + 0.07, y + 0.014],
                0.006,
                if *ok { ink::GREEN } else { ink::HOT },
                0.9,
                0.3,
            );
        }
        stage.tag(
            [0.06, 0.1],
            format!("{n} jurors (green: heard right)"),
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag([0.88, 0.1], "the juries before", ink::MUTED, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let law: Vec<[f64; 2]> = (1..=15)
            .step_by(2)
            .map(|n| [n as f64, self.majority(n)])
            .collect();
        let n = self.juries.max(1.);
        Plot {
            x: Axis::new("jurors", 0., 16.),
            y: Axis::new("majority right", 0.4, 1.02).word("share"),
            series: vec![
                Series::measured(
                    "counted",
                    Trace::Dots,
                    vec![[self.seats() as f64, self.right / n]],
                    ink::GREEN,
                ),
                Series::theory("the law", Trace::Line, law),
                Series::theory("one juror", Trace::Level, vec![[0., self.one()]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.tune();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("signal-detection", &self.juror), ("binomial", &self.votes)]
    }
}

pub const JURY: Lens = Lens {
    scale: Some(1),
    built_from: &["signal-detection", "binomial"],
    params: JURY_PARAMS,
    switches: &[
        Switch::part(
            "each juror deciding alone",
            "binomial",
            &["juries whose majority was right"],
        ),
        Switch::part(
            "each juror hearing the tone",
            "signal-detection",
            &["juries whose majority was right"],
        ),
    ],
    poke: Some("Count afresh"),
    ..Lens::new(
        "jury",
        "A jury of noisy listeners",
        Level::Sociology,
        "7B",
        |seed| Box::new(Jury::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_seats_every_juror_green_when_right() {
        let mut j = Jury::new(3);
        j.switch(0, true);
        for _ in 0..30 {
            j.step(crate::dt!(0.1));
            let Some((rights, _)) = j.recent.last() else {
                continue;
            };
            let mut stage = Stage::default();
            j.draw(&mut stage);
            let heads = |c: crate::Rgb| {
                stage
                    .sprites
                    .iter()
                    .filter(|p| p.shape == crate::Shape::Disc && p.color == c && p.size > 0.012)
                    .count()
            };
            let n = j.seats() as usize;
            assert_eq!(heads(ink::GREEN) + heads(ink::HOT), n);
            if j.alone {
                assert_eq!(heads(ink::GREEN), usize::from(rights));
            }
        }
    }
    #[test]
    fn a_majority_is_right_more_often_than_one_juror() {
        let mut j = Jury::new(6);
        j.set(&[4., 1.]);
        for _ in 0..4000 {
            j.advance(crate::dt!(1. / 60.));
        }
        assert!(j.juries > 500.);
        let (got, law) = (j.right / j.juries, j.law());
        assert!((j.one() - 0.6915).abs() < 1e-3);
        assert!(law > j.one() + 0.1);
        assert!(
            (got - law).abs() < 4. * (law * (1. - law) / j.juries).sqrt(),
            "{got} {law}"
        );
        let mut led = Jury::new(6);
        led.switch(0, false);
        for _ in 0..4000 {
            led.advance(crate::dt!(1. / 60.));
        }
        assert!((led.right / led.juries - led.one()).abs() < 0.06);
    }
}
