use crate::kit;
use crate::math::Coin;
use crate::math::share_below;
use crate::psych::signal_detection::Detection;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink,
};

/// A test for an illness: the ill mostly test positive, the well sometimes do, and when the
/// illness is rare most who test positive are well.
#[derive(Clone)]
pub struct Screening {
    /// The test: a sign in noise, read against a cut-off.
    pub test: Detection,
    /// Who is ill: a coin as unfair as the illness is rare.
    pub ill: Coin,
    pub common: f64,
    /// Counted: ill and positive, ill and negative, well and positive, well and negative.
    pub counts: [u64; 4],
    pub recent: crate::Tape<u8>,
    pub clock: crate::Carry,
    pub dice: Dice,
    /// The test reads each person's sign (the detection beneath); off, it cannot tell the ill
    /// from the well and flags everyone alike, at its rate for the well.
    pub reading: bool,
}

const ROW: &str = "of those who test positive, truly ill";

pub const SCREEN_PARAMS: &[Param] = &[
    Param::new("how common the illness is", 0.005, 0.5, 0.02)
        .word("share")
        .log(),
    Param::new("how strong the sign, d′", 0.5, 3., 2.5),
    Param::new("cut-off for a positive", 0., 3., 1.25),
];

impl Screening {
    pub fn new(seed: u64) -> Self {
        let mut test = Detection::new(seed);
        test.set(&[2.5, 1.25]);
        let mut ill = Coin::new(seed + 1);
        ill.p = 0.02;
        Self {
            test,
            ill,
            common: 0.02,
            counts: [0; 4],
            recent: crate::Tape::new(600),
            clock: crate::Carry::default(),
            dice: Dice::new(seed ^ 23),
            reading: true,
        }
    }
    /// The law: the test catches this share of the ill, and wrongly flags this share of the well.
    pub fn rates(&self) -> (f64, f64) {
        (
            1. - share_below(self.test.criterion - self.test.d),
            1. - share_below(self.test.criterion),
        )
    }
    /// The law (Bayes): of those who test positive, the share truly ill.
    pub fn law(&self) -> f64 {
        self.law_at(self.common)
    }
    /// The law with the illness as common as `p`.
    fn law_at(&self, p: f64) -> f64 {
        let (catch, flag) = self.rates();
        p * catch / (p * catch + (1. - p) * flag)
    }
    /// One person: ill or well by the coin; their sign read against the cut-off.
    pub fn person(&mut self) {
        let ill = self.ill.flip();
        // Positive by the test's own counted rates, once it has been tried enough to count on.
        let tried = self.test.hits + self.test.misses + self.test.alarms + self.test.rejections;
        let (catch, flag) = if tried >= 400. {
            (self.test.hit_rate(), self.test.alarm_rate())
        } else {
            self.rates()
        };
        let positive = self
            .dice
            .chance(if ill && self.reading { catch } else { flag });
        let kind = match (ill, positive) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        if let Some(c) = self.counts.get_mut(kind) {
            *c += 1;
        }
        self.recent.push(kind as u8);
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.counts = [0; 4];
        self.recent.clear();
        self.ill.clear();
    }
    /// Of those counted positive, the share ill.
    pub fn truly(&self) -> f64 {
        let [a, _, c, _] = self.counts.map(|c| c as f64);
        a / (a + c).max(1.)
    }
}

impl Model for Screening {
    fn set(&mut self, values: &[f64]) {
        let [common, d, criterion] = kit::read(values, SCREEN_PARAMS);
        if [common, d, criterion] != [self.common, self.test.d, self.test.criterion] {
            self.common = common;
            self.ill.p = common;
            self.test.set(&[d, criterion]);
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.reading {
            self.reading = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.test.step(dt);
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(400.)) {
            self.person();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [a, b, c, d] = self.counts.map(|c| c as f64);
        let (catch, flag) = self.rates();
        let law = self.law();
        let bin = |p: f64, n: f64| (p * (1. - p) / n.max(1.)).sqrt().max(1e-4);
        // Once tried enough, people are flagged by the test's counted rates, which are
        // themselves a sample: their chance spread adds to the people's own.
        let t = &self.test;
        let tried = t.hits + t.misses + t.alarms + t.rejections;
        let counted = |p: f64, people: f64, trials: f64| {
            let own = bin(p, people);
            if tried >= 400. {
                own.hypot(bin(p, trials))
            } else {
                own
            }
        };
        // None of a kind among those counted yet, within chance: none measured.
        vec![
            Observable::share(ROW, "share", a, a + c, law).spread(bin(law, a + c)),
            Observable::new("of the ill, caught", a / (a + b).max(1.))
                .word("share")
                .against(catch)
                .spread(counted(catch, a + b, t.hits + t.misses))
                .waiting_if(crate::none_yet(a, catch, a + b)),
            Observable::new("of the well, wrongly flagged", c / (c + d).max(1.))
                .word("share")
                .against(flag)
                .spread(counted(flag, c + d, t.alarms + t.rejections))
                .waiting_if(crate::none_yet(c, flag, c + d)),
            Observable::new("people tested", a + b + c + d),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The latest people tested, sorted by their result: the negative in the left pen,
        // the positive in the right; in each, the ill first (red; pale red the ill the test
        // missed), then the well (blue; gold the well the test flagged).
        let count = |k: u8| self.recent.iter().filter(|r| **r == k).count();
        let pens = [
            (
                [0.06f32, 0.2f32],
                [1.0f32, 0.9f32],
                [
                    (1u8, ink::mix(ink::HOT, ink::DIM, 0.45), 0.),
                    (3, ink::COOL, 0.),
                ],
            ),
            (
                [1.06, 0.2],
                [1.54, 0.9],
                [(0, ink::HOT, 0.8), (2, ink::GOLD, 0.4)],
            ),
        ];
        for (min, max, kinds) in pens {
            kit::frame(stage, min, max);
            let n: usize = kinds.iter().map(|(k, _, _)| count(*k)).sum();
            let (w, h) = (max[0] - min[0] - 0.02, max[1] - min[1] - 0.02);
            // Each person a cell 0.55 as wide as it is high.
            let gap = ((w * h / (0.55 * n.max(1) as f32)).sqrt() * 0.94).min(0.09);
            let across = gap * 0.55;
            let cols = (w / across).floor().max(1.) as usize;
            let mut i = 0usize;
            for (k, col, glow) in kinds {
                for _ in 0..count(k) {
                    let at = [
                        min[0] + 0.01 + (i % cols) as f32 * across + across * 0.5,
                        min[1] + 0.01 + (i / cols + 1) as f32 * gap,
                    ];
                    let mut f = kit::Figure::new(at, gap * 0.9, col);
                    f.glow = glow;
                    f.draw(stage);
                    i += 1;
                }
            }
        }
        let [ill_pos, ill_neg, well_pos, well_neg] = [0u8, 1, 2, 3].map(count);
        stage.tag(
            [0.06, 0.16],
            format!(
                "tested negative: {} ({ill_neg} of them ill)",
                ill_neg + well_neg
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [1.06, 0.16],
            format!("positive: {}", ill_pos + well_pos),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [1.06, 0.95],
            format!("{ill_pos} ill, {well_pos} well"),
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag(
            [0.06, 0.08],
            format!("the last {} tested", self.recent.len()),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // Against how common it is, on a scale of tenfolds.
        Plot {
            x: Axis::new("how common the illness is, as a power of ten", -2.4, -0.3),
            y: Axis::new("of the positive, truly ill", 0., 1.05).word("share"),
            series: vec![
                Series::measured(
                    "counted",
                    Trace::Dots,
                    vec![[self.common.log10(), self.truly()]],
                    ink::HOT,
                ),
                Series::law("the law", -2.4, -0.3, 80, |e| self.law_at(10f64.powf(e))),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("signal-detection", &self.test), ("coin", &self.ill)]
    }
}

pub const SCREENING: Lens = Lens {
    scale: Some(0),
    built_from: &["signal-detection", "coin"],
    params: SCREEN_PARAMS,
    switches: &[Switch::part(
        "the test reading the sign",
        "signal-detection",
        &[ROW, "of the ill, caught"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "screening",
        "A test for a rare illness",
        Level::Psychology,
        "6B",
        |seed| Box::new(Screening::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_positive_share_keeps_its_spread_floor() {
        // So many positives that chance's spread falls below 1e-4: the row keeps 1e-4, as
        // every row of the lens does (it had it before the share rows were shared).
        let mut m = Screening::new(1);
        m.counts = [500_000_000, 1, 500_000_000, 1];
        assert_eq!(m.observables()[0].sd(), Some(1e-4));
    }

    #[test]
    fn the_flagged_share_scatters_by_its_stated_spread() {
        // The well are flagged by the test's counted rate, a sample itself: the row's spread
        // must hold both, so its misses in spreads scatter by about one.
        let z: Vec<f64> = (0..40)
            .map(|seed| {
                let mut m = Screening::new(1000 + seed);
                for _ in 0..1200 {
                    m.step(crate::dt!(1. / 60.));
                }
                let row = m.observables()[2];
                (row.value() - row.predicted().unwrap_or(0.)) / row.sd().unwrap_or(1.)
            })
            .collect();
        let sd = (z.iter().map(|v| v * v).sum::<f64>() / z.len() as f64).sqrt();
        assert!((0.6..1.5).contains(&sd), "{sd}");
    }

    #[test]
    fn every_person_tested_stands_in_the_pen_of_their_result_in_their_colour() {
        let mut s = Screening::new(4);
        s.set(&[0.1, 2., 1.]);
        for _ in 0..30 {
            s.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            s.draw(&mut stage);
            let figures = |c: crate::Rgb| {
                stage
                    .sprites
                    .iter()
                    .filter(|p| p.shape == crate::Shape::Disc && p.color == c)
                    .count()
            };
            let count = |k: u8| s.recent.iter().filter(|r| **r == k).count();
            assert_eq!(figures(ink::HOT), count(0));
            assert_eq!(figures(ink::mix(ink::HOT, ink::DIM, 0.45)), count(1));
            assert_eq!(figures(ink::GOLD), count(2));
            assert_eq!(figures(ink::COOL), count(3));
        }
    }
    #[test]
    fn most_who_test_positive_for_a_rare_illness_are_well() {
        let mut s = Screening::new(5);
        for _ in 0..200_000 {
            s.person();
        }
        let (catch, flag) = s.rates();
        assert!((catch - 0.8944).abs() < 1e-3 && (flag - 0.1056).abs() < 1e-3);
        let law = s.law();
        assert!(law < 0.2, "{law}");
        assert!((s.truly() - law).abs() < 0.01, "{} {law}", s.truly());
        s.set(&[0.5, 2.5, 1.25]);
        for _ in 0..50_000 {
            s.person();
        }
        assert!(s.truly() > 0.85);
    }
}
