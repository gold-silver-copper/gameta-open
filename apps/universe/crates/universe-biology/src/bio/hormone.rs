//! A hormone holding its level: a gland lets molecules out by chance (steady chance, like
//! Poisson's), more slowly the more there is (negative feedback), and each molecule is
//! cleared on its own (the first-order reaction beneath, the very molecules). The level
//! settles where letting out equals clearing; with the feedback it barely moves when the
//! clearance changes, without it, it moves in inverse proportion.

use crate::Switch;
use crate::chem::first_order::{Clock, FirstOrder};
use crate::units::*;
use crate::{Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

#[derive(Clone)]
pub struct Hormone {
    pub blood: FirstOrder,
    /// Clearance, 1/min; the gland's most, ng/L a minute; the level halving it, ng/L.
    pub clearance: f64,
    pub most: f64,
    pub half: f64,
    /// How steeply the level shuts the gland (a Hill exponent), set by the student.
    pub steep: i32,
    pub feedback: bool,
    /// Whether each molecule is cleared on its own (the first-order reaction beneath);
    /// without it none is cleared.
    pub clearing: bool,
    /// The level, a running mean, ng/L, and the minutes it has had at this clearance.
    pub level: f64,
    settled: f64,
    dice: Dice,
    tried: Vec<[f64; 2]>,
}

const HORMONE_PARAMS: &[Param] = &[
    // The lens starts at twice the usual clearance, where the feedback holds the level.
    Param::new("clearance", 0.02, 0.2, 0.1)
        .of::<PerMinute>()
        .log(),
    Param::new("the gland's most", 1., 4., 2.).of::<NanogramPerLitrePerMinute>(),
    Param::new("feedback steepness", 1., 6., 4.).whole(),
    Param::new("level halving the gland", 4., 20., 10.).of::<NanogramPerLitre>(),
];
/// Molecules a ng/L; the feedback's steepness and half level at the start; minutes a second
/// of the viewer's time.
const PER: f64 = 30.;
const STEEP: i32 = 4;
const HALF: f64 = 10.;
const PACE: f64 = 6.;

impl Hormone {
    pub fn new(seed: u64) -> Self {
        let blood = FirstOrder::of(
            seed,
            0,
            0.05,
            PER,
            (crate::units::Given::of::<NanogramPerLitre>(), Clock::Minute),
        );
        let mut h = Self {
            blood,
            clearance: 0.05,
            most: 2.,
            half: HALF,
            steep: STEEP,
            feedback: true,
            clearing: true,
            level: 0.,
            settled: 0.,
            dice: Dice::new(seed ^ 0x4040),
            tried: Vec::new(),
        };
        let law = h.law(h.clearance);
        h.blood.sample.nuclei.add((law * PER).round() as usize);
        h.level = law;
        h
    }
    /// What the gland lets out at a level, ng/L a minute.
    pub fn secretion(&self, level: f64) -> f64 {
        if self.feedback {
            self.most / (1. + (level / self.half).powi(self.steep))
        } else {
            // Open loop: the rate it has at the level it would hold at the usual clearance.
            self.most / (1. + (self.open_level() / self.half).powi(self.steep))
        }
    }
    /// The level the loop holds at the usual clearance (0.05 / min).
    fn open_level(&self) -> f64 {
        self.balance(0.05, true)
    }
    /// Where letting out equals clearing: S(H) = k H, by halving.
    fn balance(&self, k: f64, feedback: bool) -> f64 {
        let s = |h: f64| {
            if feedback {
                self.most / (1. + (h / self.half).powi(self.steep))
            } else {
                self.most / (1. + (self.open_level() / self.half).powi(self.steep))
            }
        };
        crate::kit::bisect(0., 1000., 80, |m| s(m) > k * m)
    }
    /// The law: the level where the gland's output equals the clearance.
    pub fn law(&self, k: f64) -> f64 {
        self.balance(k, self.feedback)
    }
    /// The law the loop holds: where the gland, slowed by the level, lets out what is
    /// cleared (whatever the switches).
    pub fn law_held(&self, k: f64) -> f64 {
        self.balance(k, true)
    }
    pub fn now(&self) -> f64 {
        self.blood.conc()
    }
    pub fn advance(&mut self, minutes: crate::Dt) {
        let mut left = crate::bounded(minutes, crate::step!(0.05));
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            // Molecules let out by chance at the rate the level now allows.
            let mean = self.secretion(self.now()) * PER * h.s();
            let out = self.dice.poisson(mean);
            if out > 0 {
                self.blood.sample.nuclei.add(out);
            }
            if self.clearing {
                self.blood.sample.advance(h);
            }
            let k = (-h.s() / 20.).exp();
            self.level = self.level * k + self.now() * (1. - k);
            self.settled += h.s();
        }
        // Ended molecules let go of, the clock of the first-order reaction started over.
        let n = &mut self.blood.sample.nuclei;
        if n.count() > 4 * n.left() + 2000 {
            n.start_over();
        }
        if self.settled > 120. {
            let (k, l) = (self.clearance, self.level);
            self.tried.retain(|q| (q[0] / k - 1.).abs() > 0.03);
            self.tried.push([k, l]);
        }
    }
}

impl Model for Hormone {
    fn set(&mut self, values: &[f64]) {
        let [k, m, n, half] = crate::kit::read(values, HORMONE_PARAMS);
        let n = n.round().clamp(1., 6.) as i32;
        if (k, m, n, half) != (self.clearance, self.most, self.steep, self.half) {
            if (m, n, half) != (self.most, self.steep, self.half) {
                self.tried.clear();
            }
            (self.clearance, self.most, self.steep, self.half) = (k, m, n, half);
            self.blood.k = k;
            self.blood.sample.nuclei.rate = crate::Rate::or_none(k);
            self.settled = 0.;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.feedback = on;
            self.tried.clear();
            self.settled = 0.;
        }
        if index == 1 {
            self.clearing = on;
            self.tried.clear();
            self.settled = 0.;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Observable::new("level now", self.now()).of::<NanogramPerLitre>()];
        if self.settled > 120. {
            out.push(
                Observable::new("level, settled", self.level)
                    .of::<NanogramPerLitre>()
                    .against(self.law_held(self.clearance)),
            );
        }
        out.push(
            Observable::new("gland lets out", self.secretion(self.now()))
                .of::<NanogramPerLitrePerMinute>(),
        );
        out.push(
            Observable::new(
                "half-life in the blood",
                std::f64::consts::LN_2 / self.clearance,
            )
            .of::<Minute>(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The gland at the left, the blood as a vessel of molecules, the clearing organ at
        // the right; the gland's glow as strong as what it lets out.
        let s = (self.secretion(self.now()) / self.most) as f32;
        stage.disc([0.2, 0.5], 0.09, ink::PINK, 0.4 + 0.6 * s, 0.3 + 1.2 * s);
        stage.tag([0.2, 0.65], "gland", ink::MUTED, Anchor::Middle);
        stage.rect([0.34, 0.25], [1.26, 0.75], 0.06, ink::HOT, 0.12, 0.);
        let n = self.blood.sample.nuclei.left().min(900);
        // Spread evenly (a low-discrepancy sequence), one dot a molecule.
        for k in 0..n {
            let x = 0.37 + (k as f32 * 0.754_877_7).fract() * 0.86;
            let y = 0.28 + (k as f32 * 0.569_840_3).fract() * 0.44;
            stage.disc([x, y], 0.005, ink::GOLD, 0.9, 0.4);
        }
        let c = (self.clearance / 0.2) as f32;
        stage.rect(
            [1.34, 0.4],
            [1.5, 0.6],
            0.03,
            ink::GREEN,
            0.3 + 0.6 * c,
            0.3 * c,
        );
        stage.tag([1.42, 0.65], "clearing", ink::MUTED, Anchor::Middle);
        if self.feedback {
            stage.arrow([0.8, 0.2], [0.24, 0.38], 0.003, ink::PINK, 0.7, 0.3);
            stage.tag(
                [0.52, 0.15],
                "the level slows the gland",
                ink::PINK,
                Anchor::Middle,
            );
        }
        stage.tag(
            [0.06, 0.07],
            format!("{} ng/L", crate::short(self.now())),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("clearance", 0., 0.21).of::<crate::units::PerMinute>(),
            y: Axis::new("level, settled", 0., 60.).of::<crate::units::NanogramPerLitre>(),
            series: vec![
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::PINK),
                Series::law("with the feedback", 0.02, 0.2, 60, |k| self.law_held(k)),
                Series::law("without it", 0.02, 0.2, 60, |k| self.balance(k, false))
                    .tinted(ink::COOL),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("first-order", &self.blood)]
    }
    /// The gland and the vessel it lets into, in three dimensions: the gland glowing as
    /// strongly as it lets out now (a share of its most), the hormone in the blood as dense
    /// as its level. `D(1)` 1 gland, `D(2)` its share, `D(4)` the level over twice
    /// [`LEVEL_HALF`].
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "glands",
            View {
                at: [-0.3, 0.55, 0.],
                distance: 4.,
                yaw: 0.3,
                pitch: 0.35,
            },
        );
        let level = self.now();
        let out = self.secretion(level);
        s.put(1, 1.);
        s.put(2, (out / self.most.max(1e-9)) as f32);
        s.put(4, (level / LEVEL_HALF * 0.5) as f32);
        s.label(
            [-1.3, 1.6, 0.],
            format!("gland {out} ng/L a min", out = crate::short(out)),
            ink::VIOLET,
        );
        s.label(
            [0.9, 0.7, 0.],
            format!("blood {level} ng/L", level = crate::short(level)),
            ink::INK,
        );
        s.spots = vec![Some([1.0, 0.25, 0.])];
        Some(s)
    }
    crate::inside!(blood);
}

/// The level, ng/L, at which half the vessel's places hold a molecule in the glands scene.
pub const LEVEL_HALF: f64 = 40.;

pub const HORMONE: Lens = Lens {
    scale: Some(0),
    built_from: &["first-order"],
    params: HORMONE_PARAMS,
    // Judged once the level has settled after the switch (a running mean of 20 minutes,
    // six minutes a second).
    switches: &[
        Switch::term("the feedback", &["level, settled"]).after(40.),
        Switch::part(
            "each molecule cleared on its own",
            "first-order",
            &["level, settled"],
        )
        .after(40.),
    ],
    poke: Some("Clear the points"),
    ..Lens::new(
        "hormone",
        "A hormone holds its level",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Hormone::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gland_glows_with_its_output_and_the_blood_holds_its_level() {
        let mut h = Hormone::new(2);
        for _ in 0..20 {
            h.step(crate::dt!(0.1));
            let s = h.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            assert!((d(2) - h.secretion(h.now()) / h.most).abs() < 1e-6);
            assert!((d(4) - h.now() / LEVEL_HALF * 0.5).abs() < 1e-6);
        }
    }

    fn settle(h: &mut Hormone, k: f64) -> f64 {
        h.set(&[k, 2.]);
        h.advance(crate::dt!(200.));
        h.level = h.now();
        let mut sum = 0.;
        for _ in 0..200 {
            h.advance(crate::dt!(2.));
            sum += h.now();
        }
        sum / 200.
    }

    #[test]
    fn the_level_settles_where_output_meets_clearance_and_feedback_holds_it() {
        let mut h = Hormone::new(3);
        let a = settle(&mut h, 0.05);
        assert!((a / h.law(0.05) - 1.).abs() < 0.05, "{a} {}", h.law(0.05));
        let b = settle(&mut h, 0.1);
        assert!((b / h.law(0.1) - 1.).abs() < 0.05, "{b}");
        let mut open = Hormone::new(3);
        open.switch(0, false);
        let c = settle(&mut open, 0.05);
        let d = settle(&mut open, 0.1);
        // Doubling the clearance: open, the level halves; held, it falls by under a fifth.
        assert!((d / c - 0.5).abs() < 0.06, "{c} {d}");
        assert!(b / a > 0.78, "{a} {b}");
        // Open at twice the usual clearance, the level falls far below the held one; with
        // nothing cleared it climbs far above it, however the gland slows.
        assert!(d < 0.7 * open.law_held(0.1), "{d}");
        let mut full = Hormone::new(4);
        full.set(&[0.1, 2.]);
        full.switch(1, false);
        full.advance(crate::dt!(240.));
        assert!(full.level > 1.5 * full.law_held(0.1), "{}", full.level);
    }
}
