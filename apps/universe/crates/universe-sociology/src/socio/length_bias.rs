use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("long-course mean duration", 1., 5., 3.).of::<Day>()];
const ROW: &str = "long-course survey share";
use crate::math::Decays;
use crate::units::*;
// Equal incident cohorts enter together. Sampling person-time uniformly in a
// 24-day follow-up weights each incident episode by the time it was observable.
const WINDOW: f64 = 24.;
struct Study {
    groups: [Decays; 2],
    area: [f64; 2],
    /// The person-time of the follow-ups completed, each course's.
    done: [f64; 2],
    age: f64,
    setting: f64,
    on: bool,
    rounds: u64,
}
impl Study {
    fn new(seed: u64) -> Self {
        let mut groups = [
            Decays::new(seed, 80, crate::rate!(1.)),
            Decays::new(seed ^ 95, 80, crate::rate!(1. / 3.)),
        ];
        for g in &mut groups {
            g.unit = crate::units::Given::of::<crate::units::Day>();
        }
        Self {
            groups,
            area: [0.; 2],
            done: [0.; 2],
            age: 0.,
            setting: 3.,
            on: true,
            rounds: 0,
        }
    }
    /// The long course's share of the person-time of the follow-ups completed: a survey on a
    /// day at random in a whole window (part of one would weigh its first days).
    fn share(&self) -> f64 {
        let [a, b] = self.done;
        b / (a + b).max(1e-12)
    }
    /// Each bed of a ward: whether its patient is still in it.
    fn beds(g: &Decays) -> Vec<bool> {
        (0..g.count()).map(|j| g.is_left(j)).collect()
    }
    fn law(d: f64) -> f64 {
        let short = 1. - (-WINDOW).exp();
        let long = d * (1. - (-WINDOW / d).exp());
        long / (short + long)
    }
}
/// The slider drawn under the picture.
const RAIL: crate::kit::Rail = crate::kit::Rail::new(0, [0.13, 1.47], 0.93, 0.86, (1., 5.));

impl Model for Study {
    fn set(&mut self, v: &[f64]) {
        let d = value(v, P, 0);
        if d != self.setting {
            self.setting = d;
            let [_, g] = &mut self.groups;
            g.rate = crate::Rate::or_none(1. / d);
            self.poke();
        }
    }
    fn poke(&mut self) {
        for g in &mut self.groups {
            g.fresh();
        }
        self.area = [0.; 2];
        self.done = [0.; 2];
        self.age = 0.;
        self.rounds = 0;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let mut left = dt.at_most(0.1) * 12.;
        while left.s() > 1e-9 {
            let h = left.at_most(0.1).at_most(WINDOW - self.age);
            for (g, area) in self.groups.iter_mut().zip(&mut self.area) {
                let before = g.left();
                if self.on {
                    g.advance(h);
                }
                *area += 0.5 * h.s() * (before + g.left()) as f64;
            }
            self.age += h.s();
            left -= h;
            if self.age >= WINDOW - 1e-9 {
                for g in &mut self.groups {
                    g.fresh();
                }
                self.age = 0.;
                self.rounds += 1;
                self.done = self.area;
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let share = Observable::new(ROW, self.share())
            .word("share")
            .against(Self::law(self.setting));
        vec![
            // No follow-up completed yet: no share measured.
            share.waiting_if(self.rounds == 0),
            Observable::new("completed follow-ups", self.rounds as f64).word("cohorts"),
            Observable::new("time since onset", self.age).of::<Day>(),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.groups
            .iter()
            .map(|g| ("exponential", g as &dyn Model))
            .collect()
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.43, 0.4]), Some([1.16, 0.4])]
    }
    fn draw(&self, s: &mut Stage) {
        // Two wards seen from above, a bed for each of the cohort: a patient in it while the
        // episode lasts, the bed empty once it has resolved. Under them, the person-days a
        // survey on a day at random would find, split by course.
        for (i, (g, label)) in self
            .groups
            .iter()
            .zip(["Short course", "Long course"])
            .enumerate()
        {
            let x0 = 0.08 + 0.74 * i as f32;
            s.rect(
                [x0, 0.15],
                [x0 + 0.7, 0.66],
                0.01,
                [0.17, 0.18, 0.22],
                1.,
                0.,
            );
            s.tag(
                [x0, 0.1],
                format!("{label}: {} of {} in bed", g.left(), g.count()),
                if i == 0 { ink::COOL } else { ink::GOLD },
                Anchor::Start,
            );
            for (j, occupied) in Self::beds(g).into_iter().enumerate() {
                let (row, col) = (j / 20, j % 20);
                let x = x0 + 0.04 + 0.0326 * col as f32;
                // Rows in pairs, foot to foot across an aisle.
                let (y, head_up) = match row {
                    0 => (0.17, true),
                    1 => (0.32, false),
                    2 => (0.42, true),
                    _ => (0.57, false),
                };
                let pillow = if head_up { y + 0.012 } else { y + 0.058 };
                s.rect(
                    [x - 0.013, y],
                    [x + 0.013, y + 0.07],
                    0.004,
                    [0.72, 0.74, 0.78],
                    1.,
                    0.,
                );
                s.rect(
                    [x - 0.01, pillow - 0.006],
                    [x + 0.01, pillow + 0.006],
                    0.003,
                    [0.92, 0.93, 0.95],
                    1.,
                    0.,
                );
                if occupied {
                    let col = if i == 0 { ink::COOL } else { ink::GOLD };
                    let (b0, b1) = if head_up {
                        (y + 0.024, y + 0.068)
                    } else {
                        (y + 0.002, y + 0.046)
                    };
                    s.rect([x - 0.012, b0], [x + 0.012, b1], 0.006, col, 1., 0.25);
                    s.disc([x, pillow], 0.008, [0.86, 0.7, 0.58], 1., 0.);
                }
            }
        }
        let share = self.share() as f32;
        let (x0, x1, y) = (0.12f32, 1.48f32, 0.75f32);
        let split = x0 + (x1 - x0) * (1. - share);
        s.line([x0, y], [split, y], 0.03, ink::COOL, 1., 0.);
        s.line([split, y], [x1, y], 0.03, ink::GOLD, 1., 0.2);
        s.tag(
            [x0, y - 0.035],
            format!(
                "person-days in bed, short {} %",
                crate::short(100. * (1. - share))
            ),
            ink::COOL,
            Anchor::Start,
        );
        s.tag(
            [x1, y - 0.035],
            format!("long {} %", crate::short(100. * share)),
            ink::GOLD,
            Anchor::End,
        );
        s.tag(
            [x1, 0.1],
            format!(
                "day {} of {WINDOW}",
                crate::short(self.age),
                WINDOW = crate::short(WINDOW)
            ),
            ink::DIM,
            Anchor::End,
        );
        RAIL.draw(s, self.setting, 0.022, ink::GOLD);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("long-course duration", 1., 5.).of::<crate::units::Day>(),
            y: Axis::new(ROW, 0., 1.).word("share"),
            series: vec![
                Series::law("uniform survey time", 1., 5., 40, Self::law),
                Series::measured(
                    "observed person-days",
                    Trace::Dots,
                    vec![[self.setting, self.share()]],
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["exponential"],
    switches: &[Switch::part("episode resolution", "exponential", &[ROW])],
    poke: Some("New sample"),
    ..Lens::new(
        "length-bias",
        "Long episodes in a cross-sectional survey",
        Level::Sociology,
        "9B",
        |seed| Box::new(Study::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_durations_recover_incident_mix_but_threefold_duration_enriches_surveys() {
        let mut m = Study::new(319);
        for (d, p) in [(1., 0.5), (3., 0.75)] {
            m.set(&[d]);
            for _ in 0..2400 {
                m.step(crate::dt!(0.05));
            }
            assert!((m.share() - p).abs() < 0.022);
        }
    }
    #[test]
    fn a_patient_in_bed_for_every_episode_not_yet_resolved() {
        let mut m = Study::new(7);
        for _ in 0..400 {
            m.step(crate::dt!(0.05));
            for g in &m.groups {
                let beds = Study::beds(g);
                assert_eq!(beds.len(), g.count());
                assert_eq!(beds.iter().filter(|b| **b).count(), g.left());
            }
        }
    }
}
