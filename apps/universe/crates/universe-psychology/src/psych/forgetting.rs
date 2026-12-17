//! Psychology from chance: memories that fade one by one (the exponential, item by item,
//! relearned at each review), and telling two weights apart through a noisy sense (the
//! Gaussian, its spread growing with the weight: Weber's law).

use crate::Switch;
use crate::math::Decays;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// Items learned, each forgotten by chance; at each review all are learned again and the
/// memory holds longer.
#[derive(Clone)]
pub struct Forgetting {
    pub items: Decays,
    /// Day the memory holds (1 / the chance a day of forgetting) when first learned.
    pub strength: f64,
    pub every: f64,
    pub gain: f64,
    pub reviews: bool,
    /// Items forgotten by chance (the exponential); off, nothing is forgotten.
    pub fading: bool,
    /// Day since first learned, and reviews done.
    pub day: f64,
    pub done: u32,
    pub kept: Tape,
}

pub const FORGET_PARAMS: &[Param] = &[
    Param::new("memory holds at first", 0.5, 5., 1.5)
        .of::<Day>()
        .log(),
    Param::new("review every", 0.5, 5., 2.).of::<Day>(),
    Param::new("each review lengthens it", 1., 4., 2.5).word("times"),
];
pub const ITEMS: usize = 240;
/// The days shown: a run starts again after this many.
pub const HORIZON: f64 = 16.;

impl Forgetting {
    pub fn new(seed: u64) -> Self {
        let mut items = Decays::new(seed, ITEMS, crate::rate!(1. / 1.5));
        items.unit = crate::units::Given::of::<crate::units::Day>();
        let mut f = Self {
            items,
            strength: 1.5,
            every: 2.,
            gain: 2.5,
            reviews: true,
            fading: true,
            day: 0.,
            done: 0,
            kept: Tape::new(900),
        };
        f.again();
        f
    }
    pub fn again(&mut self) {
        self.day = 0.;
        self.done = 0;
        self.items.rate = crate::Rate::or_none(1. / self.strength);
        self.items.fresh();
        self.kept.clear();
        self.kept.push([0., 1.]);
    }
    /// How long the memory holds now, days.
    pub fn holds(&self) -> f64 {
        1. / self.items.rate.per().max(1e-12)
    }
    pub fn share(&self) -> f64 {
        self.items.left() as f64 / ITEMS as f64
    }
    /// The law's share remembered on a day: e^(−t/S) since the last review, S lengthened
    /// by the gain at each review.
    pub fn law_at(&self, day: f64) -> f64 {
        let (mut s, mut since) = (self.strength, day);
        if self.reviews {
            let k = (day / self.every).floor().max(0.);
            s *= self.gain.powf(k);
            since = day - k * self.every;
        }
        (-since / s).exp()
    }
    pub fn advance(&mut self, days: crate::Dt) {
        let mut left = days;
        while left.s() > 1e-12 {
            let next = if self.reviews {
                (f64::from(self.done) + 1.) * self.every
            } else {
                f64::INFINITY
            };
            let h = left.at_most(next - self.day);
            if self.fading {
                self.items.advance(h);
            }
            self.day += h.s();
            left -= h;
            if self.day >= next - 1e-9 {
                // A review: every item learned again, and it holds longer.
                self.done += 1;
                self.items.rate = crate::Rate::or_none(self.items.rate.per() / self.gain);
                self.items.fresh();
            }
            self.kept.push([self.day, self.share()]);
        }
    }
}

impl Model for Forgetting {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, FORGET_PARAMS);
        if v != [self.strength, self.every, self.gain] {
            [self.strength, self.every, self.gain] = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.reviews,
            1 => &mut self.fading,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.again();
    }
    fn step(&mut self, dt: crate::Dt) {
        // A day in about three quarters of a second.
        self.advance(dt.at_most(0.1) * 1.3);
        if self.day >= HORIZON {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("remembered", self.share())
                .word("share")
                .against(self.law_at(self.day)),
            Observable::new("day", self.day),
            Observable::new("reviews so far", f64::from(self.done)),
            Observable::new("the memory holds now", self.holds()).of::<Day>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The items as cards on a shelf: lit while remembered.
        let (cols, rows) = (24usize, 10usize);
        let (x0, y0, w, h) = (0.12f32, 0.1f32, 1.36f32, 0.5f32);
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        for i in 0..cols * rows {
            let (c, r) = ((i % cols) as f32, (i / cols) as f32);
            let min = [x0 + c * cw + cw * 0.12, y0 + r * ch + ch * 0.14];
            let max = [
                x0 + (c + 1.) * cw - cw * 0.12,
                y0 + (r + 1.) * ch - ch * 0.14,
            ];
            // A study card: written on while remembered, blank once forgotten.
            let held = self.items.is_left(i);
            let paper = if held {
                [0.93, 0.9, 0.82]
            } else {
                ink::mix(ink::DIM, [0.93, 0.9, 0.82], 0.2)
            };
            stage.rect(min, max, 0.003, paper, if held { 0.95 } else { 0.4 }, 0.);
            let (lw, lh) = (max[0] - min[0], max[1] - min[1]);
            stage.line(
                [min[0], min[1] + lh * 0.22],
                [max[0], min[1] + lh * 0.22],
                0.0008,
                ink::HOT,
                if held { 0.7 } else { 0.25 },
                0.,
            );
            if held {
                for (j, len) in [0.8f32, 0.6, 0.7].iter().enumerate() {
                    let y = min[1] + lh * (0.42 + 0.18 * j as f32);
                    stage.line(
                        [min[0] + lw * 0.12, y],
                        [min[0] + lw * (0.12 + 0.76 * len), y],
                        0.0012,
                        [0.25, 0.3, 0.55],
                        0.9,
                        0.,
                    );
                }
            }
        }
        // The days below: each review a mark, the share remembered as a line.
        let f = crate::kit::Frame::in_box([0.12, 0.7], [1.48, 0.9], (0., HORIZON), (0., 1.));
        stage.line(f.at([0., 0.]), f.at([HORIZON, 0.]), 0.002, ink::DIM, 1., 0.);
        if self.reviews {
            let mut d = self.every;
            while d < HORIZON {
                let lit = d <= self.day;
                stage.line(
                    f.at([d, 1.]),
                    f.at([d, -0.05]),
                    0.002,
                    if lit { ink::GOLD } else { ink::DIM },
                    if lit { 0.9 } else { 0.4 },
                    if lit { 0.3 } else { 0. },
                );
                d += self.every;
            }
        }
        f.curve(stage, &self.kept.to_vec(), 0.003, ink::PINK, 1.);
        stage.tag(
            [0.12, 0.07],
            format!(
                "day {}: {} of {ITEMS} remembered",
                crate::short(self.day),
                self.items.left()
            ),
            ink::INK,
            Anchor::Start,
        );
        if self.reviews {
            stage.tag([1.48, 0.64], "reviews", ink::GOLD, Anchor::End);
        }
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("day", 0., HORIZON),
            y: Axis::new("remembered", 0., 1.05).word("share"),
            series: vec![
                Series::measured("items", Trace::Line, self.kept.to_vec(), ink::PINK),
                Series::law("the law", 0., HORIZON, 400, |d| self.law_at(d)),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("exponential", &self.items)]
    }
    crate::inside!(items);
}

pub const FORGETTING: Lens = Lens {
    scale: Some(0),
    built_from: &["exponential"],
    params: FORGET_PARAMS,
    switches: &[
        Switch::term("reviews", &["remembered"]),
        // Judged early in the first fading, before the first review, while most remain (so
        // one item more or less is a small share).
        Switch::part("forgetting by chance", "exponential", &["remembered"]).after(0.4),
    ],
    poke: Some("Learn them again"),
    ..Lens::new(
        "forgetting",
        "Forgetting, and reviewing",
        crate::Level::Psychology,
        "6B",
        |seed| Box::new(Forgetting::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_written_on_for_every_item_remembered() {
        let mut f = Forgetting::new(2);
        for _ in 0..40 {
            f.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            f.draw(&mut stage);
            let lines = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Line && p.color == [0.25, 0.3, 0.55])
                .count();
            assert_eq!(lines, 3 * f.items.left());
        }
    }

    #[test]
    fn items_fade_as_the_exponential_and_reviews_make_them_last() {
        let mut once = Forgetting::new(3);
        once.switch(0, false);
        once.advance(crate::dt!(1.5));
        // One strength: e^(−1) of them left.
        assert!(
            (once.share() - (-1f64).exp()).abs() < 0.07,
            "{}",
            once.share()
        );
        let mut kept = Forgetting::new(3);
        kept.advance(crate::dt!(2.));
        assert_eq!(kept.done, 1);
        assert!((kept.holds() - 1.5 * 2.5).abs() < 1e-9);
        kept.advance(crate::dt!(1.5));
        assert!((kept.share() - kept.law_at(3.5)).abs() < 0.08);
        assert!(kept.share() > 0.6, "{}", kept.share());
    }
}
