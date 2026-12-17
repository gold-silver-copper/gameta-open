//! Two more: insulin holding blood sugar steady, and two protons sharing one electron.

use crate::Switch;
use crate::bio::enzyme::Enzyme;
use crate::chem::first_order::{Clock, FirstOrder};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};
use std::f64::consts::LN_2;

/// Blood sugar held by insulin: each meal is a first-order reaction in the gut, its sugar
/// passing into the blood in proportion to what is left; the pancreas makes insulin at a
/// rate that saturates with the sugar as an enzyme's rate does with its substrate; insulin
/// is cleared in proportion to itself, and the more there is, the faster sugar is taken up.
#[derive(Clone)]
pub struct Insulin {
    /// The meals in the gut, the newest last.
    pub meals: Vec<FirstOrder>,
    /// The pancreas sensing the sugar.
    pub pancreas: Enzyme,
    pub meal: f64,
    pub sensitivity: f64,
    pub every: f64,
    /// Whether insulin speeds the uptake at all.
    pub effect: bool,
    /// Whether the pancreas's making saturates with the sugar (the enzyme's law); without
    /// it, the making goes on rising as its start does, `Vmax S/Km`.
    pub saturating: bool,
    /// Whether each gram in the gut passes on its own (first-order); without it, a meal
    /// passes at its starting rate until the gut is empty.
    pub first_order: bool,
    /// The blood sugar just before the last meal, mg/dL, and the law's balance then.
    pub before_meal: Option<(f64, f64)>,
    pub glucose: f64,
    pub insulin: f64,
    pub time: f64,
    pub next_meal: f64,
    pub peak: f64,
    pub sugar: Tape,
    pub hormone: Tape,
    pub seed: u64,
}

pub const INSULIN_PARAMS: &[Param] = &[
    Param::new("sugar in a meal", 10., 100., 60.).of::<Gram>(),
    Param::new("insulin's effect", 0.01, 0.1, 0.05).word("1/h per µU/mL"),
    Param::new("a meal every", 4., 12., 6.).of::<Hour>(),
];
/// The sugar's volume, dL; the liver's making, mg/dL/h; uptake with no insulin, 1/h; most
/// insulin made, µU/mL/h; insulin's clearance, 1/h; a meal's half-life in the gut, h.
pub const SUGAR_DL: f64 = 150.;
pub const LIVER: f64 = 120.;
pub const BASAL: f64 = 0.4;
pub(crate) const MOST: f64 = 200.;
pub const CLEAR: f64 = 4.;
pub const GUT_HALF: f64 = 1.;
/// The sugar the pancreas senses half its most at, mg/dL.
pub const HALF_SENSED: f64 = 100.;
/// A tick, h; the longest stretch between meal updates, h; hours a viewer's second; shown, h.
pub const TICK_H: f64 = 0.002;
pub const CHUNK: f64 = 0.025;
pub const HOURS: f64 = 1.5;
pub const SHOWN: f64 = 24.;
/// Counted molecules a gram of sugar in the gut.
pub const PER_GRAM: f64 = 10.;

impl Insulin {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            meals: Vec::new(),
            pancreas: Enzyme::new(seed ^ 13),
            meal: 60.,
            sensitivity: 0.05,
            every: 6.,
            effect: true,
            saturating: true,
            first_order: true,
            before_meal: None,
            glucose: 0.,
            insulin: 0.,
            time: 0.,
            next_meal: 0.,
            peak: 0.,
            sugar: Tape::new(2000),
            hormone: Tape::new(2000),
            seed,
        };
        s.fresh();
        s
    }
    pub fn fresh(&mut self) {
        self.meals.clear();
        self.time = 0.;
        self.next_meal = 1.;
        self.sugar.clear();
        self.hormone.clear();
        self.before_meal = None;
        self.glucose = self.fasting();
        self.insulin = self.made(self.glucose) / CLEAR;
        self.peak = self.glucose;
        self.eat();
        self.next_meal = self.every;
    }
    pub fn eat(&mut self) {
        self.seed += 1;
        let mut m = FirstOrder::of(
            self.seed,
            (self.meal * PER_GRAM).round() as usize,
            LN_2 / GUT_HALF,
            PER_GRAM,
            (crate::units::Given::of::<Gram>(), Clock::Hour),
        );
        m.sample.nuclei.memoryless = true;
        self.meals.push(m);
        if self.meals.len() > 3 {
            self.meals.remove(0);
        }
    }
    /// The pancreas's share of its most at this sugar: the enzyme's own law, its substrate
    /// the sugar scaled so that `HALF_SENSED` sits at its Km.
    pub fn sensed(&self, glucose: f64) -> f64 {
        let s = glucose * self.pancreas.km() / HALF_SENSED;
        self.pancreas.law(s) / self.pancreas.vmax()
    }
    pub fn made(&self, glucose: f64) -> f64 {
        if self.saturating {
            MOST * self.sensed(glucose)
        } else {
            MOST * glucose / HALF_SENSED
        }
    }
    pub fn uptake(&self) -> f64 {
        BASAL
            + if self.effect {
                self.sensitivity * self.insulin
            } else {
                0.
            }
    }
    /// Sugar coming in from the gut now, mg/dL/h: each meal's first-order loss counted, or
    /// without first-order, each meal at its starting rate until it is gone.
    pub fn absorbed(&self) -> f64 {
        let grams_an_hour: f64 = self
            .meals
            .iter()
            .map(|m| {
                if self.first_order {
                    m.k * m.conc()
                } else if m.sample.nuclei.time() * m.k < 1. {
                    m.k * m.start()
                } else {
                    0.
                }
            })
            .sum();
        grams_an_hour * 1000. / SUGAR_DL
    }
    /// The first-order law's sugar from the gut, mg/dL/h, and its spread by chance: each
    /// meal's molecules each still in the gut with the chance e^(−kt).
    pub fn absorbed_law(&self) -> (f64, f64) {
        let (mut rate, mut var) = (0., 0.);
        for m in &self.meals {
            let p = (-m.k * m.sample.nuclei.time()).exp();
            let n = m.sample.nuclei.count() as f64;
            let to = m.k / m.per * 1000. / SUGAR_DL;
            rate += n * p * to;
            var += n * p * (1. - p) * to * to;
        }
        (rate, var.sqrt())
    }
    /// The law's balance, mg/dL: the liver's making and `gut` mg/dL/h from the gut met by the
    /// uptake, insulin speeding it and at its own balance of making and clearing, the
    /// pancreas saturating as Michaelis and Menten's law has it; whatever the switches.
    pub fn balance_law(&self, gut: f64) -> f64 {
        crate::kit::bisect(1., 1000., 80, |g| {
            let i = MOST * g / (HALF_SENSED + g) / CLEAR;
            LIVER + gut - (BASAL + self.sensitivity * i) * g > 0.
        })
    }
    /// The law's fasting sugar: the liver's making met by uptake, with insulin at its own
    /// balance of making and clearing.
    pub fn fasting(&self) -> f64 {
        crate::kit::bisect(1., 1000., 80, |g| {
            let i = self.made(g) / CLEAR;
            let take = BASAL
                + if self.effect {
                    self.sensitivity * i
                } else {
                    0.
                };
            LIVER - take * g > 0.
        })
    }
    pub fn advance(&mut self, hours: crate::Dt) {
        let mut left = crate::bounded(hours, crate::step!(CHUNK));
        while left.s() > 1e-12 {
            let h = left
                .at_most(CHUNK)
                .at_most((self.next_meal - self.time).max(1e-9));
            left -= h;
            let gut = self.absorbed();
            let mut t = 0.;
            while t < h.s() - 1e-12 {
                let dt = TICK_H.min(h.s() - t);
                let made = self.made(self.glucose);
                let uptake = self.uptake() * self.glucose;
                self.glucose += (LIVER + gut - uptake) * dt;
                self.insulin += (made - CLEAR * self.insulin) * dt;
                t += dt;
            }
            for m in &mut self.meals {
                m.sample.advance(h);
            }
            self.time += h.s();
            self.peak = self.peak.max(self.glucose);
            self.sugar.push([self.time, self.glucose]);
            self.hormone.push([self.time, self.insulin]);
            if self.time >= self.next_meal - 1e-9 {
                // The gut's last trickle by the first-order law, not by the counts.
                let law = self.balance_law(self.absorbed_law().0);
                self.before_meal = Some((self.glucose, law));
                self.eat();
                self.next_meal += self.every;
            }
        }
    }
}

/// The uptake one carrier in the muscle cell's membrane stands for, 1/h: a third of the
/// uptake with no insulin, so a fasting cell shows three.
pub const PER_CARRIER: f64 = BASAL / 3.;
/// The most carriers the muscle cell shows.
pub const CARRIERS_SHOWN: usize = 39;

impl Insulin {
    /// Sugar in the gut, g.
    pub fn gut(&self) -> f64 {
        if self.first_order {
            return self.meals.iter().map(FirstOrder::conc).sum();
        }
        self.meals
            .iter()
            .map(|m| (m.start() * (1. - m.k * m.sample.nuclei.time())).max(0.))
            .sum()
    }
    /// Carriers in the muscle cell's membrane: the uptake now over [`PER_CARRIER`].
    pub fn carriers(&self) -> usize {
        ((self.uptake() / PER_CARRIER).round() as usize).min(CARRIERS_SHOWN)
    }
}

impl Model for Insulin {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, INSULIN_PARAMS);
        if v != [self.meal, self.sensitivity, self.every] {
            [self.meal, self.sensitivity, self.every] = v;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.effect,
            1 => &mut self.saturating,
            2 => &mut self.first_order,
            _ => return,
        };
        if *flag != on {
            *flag = on;
            self.peak = self.glucose;
            self.before_meal = None;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.advance(dt * HOURS);
        self.pancreas.s = (self.glucose * self.pancreas.km() / HALF_SENSED).clamp(1., 100.);
        self.pancreas.step(dt);
        if self.time > 3. * SHOWN {
            let (g, i) = (self.glucose, self.insulin);
            self.fresh();
            (self.glucose, self.insulin) = (g, i);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (law, spread) = self.absorbed_law();
        let mut out = vec![
            Observable::new("blood sugar", self.glucose).of::<MilligramPerDecilitre>(),
            Observable::new("insulin", self.insulin).word("µU/mL"),
            Observable::new("highest sugar so far", self.peak).of::<MilligramPerDecilitre>(),
            Observable::new("the law's fasting sugar", self.fasting())
                .of::<MilligramPerDecilitre>(),
            Observable::new("sugar from the gut", self.absorbed())
                .of::<MilligramPerDecilitreHour>()
                .against(law)
                .spread(spread),
        ];
        if let Some((g, law)) = self.before_meal {
            out.push(
                Observable::new("sugar before a meal", g)
                    .of::<MilligramPerDecilitre>()
                    .against(law),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The gut with the meals' sugar, the pancreas, and the day's sugar and insulin.
        let gut: f64 = self.meals.iter().map(FirstOrder::conc).sum();
        let dots = (gut / 2.).round() as usize;
        for k in 0..dots.min(60) {
            let a = 2.4 * k as f32;
            let d = 0.08 * ((k as f32 + 0.5) / 60.).sqrt();
            stage.disc(
                [0.2 + d * a.cos(), 0.3 + d * a.sin()],
                0.008,
                ink::GOLD,
                0.9,
                0.3,
            );
        }
        stage.ring([0.2, 0.3], 0.1, 0.003, ink::MUTED, 0.7, 0.);
        stage.tag(
            [0.2, 0.46],
            format!("gut {gut} g", gut = crate::short(gut)),
            ink::GOLD,
            Anchor::Middle,
        );
        let share = self.sensed(self.glucose) as f32;
        stage.disc([0.2, 0.72], 0.05, ink::COOL, 0.4 + 0.6 * share, 0.5 + share);
        stage.tag([0.2, 0.84], "pancreas", ink::COOL, Anchor::Middle);
        let (x0, x1, y0, y1) = (0.45f32, 1.5f32, 0.9f32, 0.15f32);
        stage.line([x0, y0], [x1, y0], 0.0015, ink::WALL, 1., 0.);
        let t0 = (self.time - SHOWN).max(0.);
        // The last day, sugar to 300 mg/dL and insulin to 150 µU/mL up the same box.
        let chart =
            |top| crate::kit::Frame::in_box([x0, y1], [x1, y0], (t0, t0 + SHOWN), (0., top));
        let recent = |tape: &Tape| -> Vec<[f64; 2]> {
            tape.to_vec().into_iter().filter(|p| p[0] >= t0).collect()
        };
        chart(300.).curve(stage, &recent(&self.sugar), 0.003, ink::GOLD, 1.);
        chart(150.).curve(stage, &recent(&self.hormone), 0.003, ink::COOL, 1.);
        let f = chart(300.).at([t0, self.fasting()]);
        stage.line([x0, f[1]], [x1, f[1]], 0.0015, ink::INK, 0.4, 0.);
        stage.tag(
            [x0, 0.1],
            "sugar (gold, to 300 mg/dL) and insulin (blue, to 150 µU/mL), the last 24 h",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let t0 = (self.time - SHOWN).max(0.);
        Plot {
            x: Axis::new("time", t0, t0 + SHOWN).of::<crate::units::Hour>(),
            y: Axis::new("blood sugar", 0., 300.).of::<crate::units::MilligramPerDecilitre>(),
            series: vec![
                Series::measured("sugar", Trace::Line, self.sugar.to_vec(), ink::GOLD),
                Series::theory(
                    "the law's fasting sugar",
                    Trace::Level,
                    vec![[0., self.fasting()]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.2, 0.3]), Some([0.2, 0.72])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        let mut out: Vec<(&'static str, &dyn Model)> = Vec::new();
        if let Some(m) = self.meals.last() {
            out.push(("first-order", m));
        }
        out.push(("enzyme", &self.pancreas));
        out
    }
    /// The gut, the vessel, the islet and a muscle cell: the gut's sugar, the blood's sugar
    /// and insulin as dense as the model's, the islet glowing with its share of its most,
    /// the muscle cell with [`Insulin::carriers`] carriers. `D(0..5)` those, in that order.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "islet",
            View {
                at: [-0.3, 0., 0.],
                distance: 5.0,
                yaw: 0.,
                pitch: 0.75,
            },
        );
        s.put(0, (self.gut() / 100.).clamp(0., 1.) as f32);
        s.put(1, (self.glucose / 300.).clamp(0., 1.) as f32);
        s.put(2, (self.insulin / 150.).clamp(0., 1.) as f32);
        s.put(3, self.sensed(self.glucose) as f32);
        s.put(4, self.carriers() as f32);
        s.label(
            [-2., 0.3, -0.5],
            format!("gut {} g", crate::short(self.gut())),
            ink::GOLD,
        );
        s.label([0.9, 0.55, 0.95], "pancreas", ink::INK);
        s.label(
            [0.6, 0.45, -1.2],
            format!("muscle: uptake {} /h", crate::short(self.uptake())),
            ink::WARM,
        );
        s.key(&[
            (
                format!("blood sugar {} mg/dL", crate::short(self.glucose)),
                ink::GOLD,
            ),
            (
                format!("insulin {} µU/mL", crate::short(self.insulin)),
                ink::COOL,
            ),
        ]);
        let mut spots = Vec::new();
        if !self.meals.is_empty() {
            spots.push(Some([-2., -0.1, 0.45]));
        }
        spots.push(Some([0.9, 0.1, 0.95]));
        s.spots = spots;
        Some(s)
    }
}

pub const INSULIN: Lens = Lens {
    scale: Some(0),
    built_from: &["first-order", "enzyme"],
    params: INSULIN_PARAMS,
    // Judged at 25.5 h, a meal 1.5 h in, three meals after the start.
    switches: &[
        Switch::term("insulin speeding the uptake", &["sugar before a meal"]).after(17.),
        Switch::part(
            "the pancreas saturating",
            "enzyme",
            &["sugar before a meal"],
        )
        .after(17.),
        Switch::part(
            "each gram absorbed on its own",
            "first-order",
            &["sugar from the gut"],
        )
        .after(17.),
    ],
    poke: Some("From the morning"),
    ..Lens::new(
        "insulin",
        "Insulin holds blood sugar steady",
        Level::Biology,
        "3A",
        |seed| Box::new(Insulin::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_holds_the_sugar_and_insulin_and_the_carriers_follow_the_uptake() {
        let mut m = Insulin::new(3);
        let mut most = 0;
        for _ in 0..300 {
            m.step(crate::dt!(0.05));
            let s = m.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(1), (m.glucose / 300.).clamp(0., 1.) as f32);
            assert_eq!(d(2), (m.insulin / 150.).clamp(0., 1.) as f32);
            assert_eq!(d(4) as usize, m.carriers());
            assert!(
                (m.carriers() as f64 * PER_CARRIER - m.uptake()).abs() <= PER_CARRIER / 2. + 1e-9
                    || m.carriers() == CARRIERS_SHOWN
            );
            most = most.max(m.carriers());
        }
        assert!(most > 3, "{most}");
        m.switch(0, false);
        assert_eq!(m.carriers(), 3);
    }

    #[test]
    fn without_meals_the_sugar_settles_at_the_fasting_balance_and_insulin_keeps_peaks_down() {
        let mut s = Insulin::new(1);
        s.set(&[10., 0.05, 12.]);
        let law = s.fasting();
        assert!((60. ..130.).contains(&law), "{law}");
        s.meals.clear();
        s.glucose = 2. * law;
        s.next_meal = 1e9;
        s.advance(crate::dt!(12.));
        assert!((s.glucose - law).abs() < 0.01 * law, "{} {law}", s.glucose);
        let rise = |sens: f64| {
            let mut s = Insulin::new(2);
            s.set(&[75., sens, 12.]);
            s.advance(crate::dt!(5.));
            s.peak - s.fasting()
        };
        assert!(rise(0.08) < rise(0.02));
        // Without insulin's effect the sugar climbs to the liver's making over the basal uptake.
        let mut s = Insulin::new(3);
        s.switch(0, false);
        s.meals.clear();
        s.next_meal = 1e9;
        s.advance(crate::dt!(40.));
        assert!((s.glucose - LIVER / BASAL).abs() < 3., "{}", s.glucose);
    }
}
