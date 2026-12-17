use crate::kit;
use crate::psych::forgetting::Forgetting;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("control interview delay", 0., 4., 2.).of::<Day>()];
const ROW: &str = "exposure reporting gap";
const RAIL: kit::Rail = kit::Rail::new(0, [0.13, 1.45], 0.93, 0.86, (0., 4.));
/// Respondents on an interview form.
const FORM: usize = 40;
// Matched cohorts, half exposed by construction. Cases are interviewed immediately;
// controls are interviewed after the selected interval. No false recollections.
struct Interviews {
    memory: Forgetting,
    delay: f64,
    elapsed: f64,
    rounds: u64,
    reported: f64,
    on: bool,
}
impl Interviews {
    fn restart(&mut self) {
        self.memory.again();
        self.elapsed = 0.;
        self.rounds = 0;
        self.reported = 0.;
    }
    fn gap(&self) -> f64 {
        if self.rounds == 0 {
            0.
        } else {
            0.5 - self.reported / self.rounds as f64
        }
    }
    /// The lines ticked "yes" on a form of `FORM` respondents for a reported share.
    fn ticked(share: f64) -> usize {
        ((FORM as f64 * share).round() as usize).min(FORM)
    }
    fn prediction(&self, d: f64) -> f64 {
        0.5 * (1. - (-d / self.memory.strength).exp())
    }
}
impl Model for Interviews {
    fn set(&mut self, v: &[f64]) {
        let d = value(v, P, 0);
        if self.delay != d {
            self.delay = d;
            self.restart();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let h = dt.at_most(0.1) * 2.;
        if self.on {
            self.memory.advance(h.at_most(self.delay - self.elapsed));
        }
        self.elapsed += h.s();
        if self.elapsed >= self.delay.max(0.25) {
            self.reported += 0.5 * self.memory.share();
            self.rounds += 1;
            self.memory.again();
            self.elapsed = 0.;
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let gap = Observable::new(ROW, self.gap())
            .word("share")
            .against(self.prediction(self.delay));
        vec![
            // No pair interviewed yet: no gap measured.
            gap.waiting_if(self.rounds == 0),
            Observable::new("interview pairs", self.rounds as f64).word("cohorts"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // Two interviews at two desks: the case asked at once, the control after the delay
        // (its calendar's days crossed off as they pass). On each form, a line for each of
        // forty respondents, half of them truly exposed: ticked "yes" for each exposure
        // reported (the controls' fewer, as their memory has faded).
        s.tag(
            [0.12, 0.07],
            "Exposure interviews",
            ink::COOL,
            Anchor::Start,
        );
        for (j, (label, share)) in [
            ("Case · asked at once", 0.5),
            ("Control · asked later", 0.5 * self.memory.share()),
        ]
        .into_iter()
        .enumerate()
        {
            let x0 = 0.1 + 0.72 * j as f32;
            s.tag([x0, 0.15], label, ink::COOL, Anchor::Start);
            s.rect(
                [x0, 0.56],
                [x0 + 0.42, 0.6],
                0.006,
                [0.45, 0.32, 0.22],
                1.,
                0.,
            );
            kit::Figure::new([x0 + 0.06, 0.6], 0.2, ink::MUTED).draw(s);
            kit::Figure::new(
                [x0 + 0.36, 0.6],
                0.2,
                if j == 0 { ink::HOT } else { ink::COOL },
            )
            .draw(s);
            let ticks = Self::ticked(share);
            let (fx, fy) = (x0 + 0.47, 0.2);
            s.rect(
                [fx, fy],
                [fx + 0.18, fy + 0.62],
                0.006,
                [0.94, 0.94, 0.9],
                1.,
                0.,
            );
            for r in 0..FORM {
                let y = fy + 0.03 + 0.0145 * r as f32;
                s.line(
                    [fx + 0.05, y],
                    [fx + 0.16, y],
                    0.0015,
                    [0.6, 0.6, 0.62],
                    1.,
                    0.,
                );
                if r < ticks {
                    s.line(
                        [fx + 0.015, y],
                        [fx + 0.035, y],
                        0.004,
                        [0.15, 0.4, 0.2],
                        1.,
                        0.,
                    );
                }
            }
            s.tag(
                [fx + 0.09, 0.86],
                format!("yes {ticks} of {FORM}"),
                ink::GOLD,
                Anchor::Middle,
            );
        }
        // The control's calendar: a box for each half day of the delay, crossed as it passes.
        let halves = (self.delay * 2.).round() as usize;
        let done = ((self.elapsed.min(self.delay)) * 2.).floor() as usize;
        for d in 0..halves {
            let x = 0.84 + 0.05 * d as f32;
            s.rect([x, 0.66], [x + 0.04, 0.7], 0.004, [0.9, 0.9, 0.88], 1., 0.);
            if d < done {
                s.line(
                    [x + 0.005, 0.665],
                    [x + 0.035, 0.695],
                    0.003,
                    ink::HOT,
                    1.,
                    0.,
                );
            }
        }
        s.tag(
            [0.84, 0.75],
            format!("delay {} days", crate::short(self.delay)),
            ink::MUTED,
            Anchor::Start,
        );
        RAIL.draw(s, self.delay, 0.021, ink::COOL);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("interview delay", 0., 4.).of::<crate::units::Day>(),
            y: Axis::new(ROW, 0., 0.5).word("share"),
            series: vec![
                Series::law("matched exposures", 0., 4., 40, |d| self.prediction(d)),
                Series::measured(
                    "interviews",
                    Trace::Dots,
                    vec![[self.delay, self.gap()]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("forgetting", &self.memory)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.13 + 0.66 * self.memory.share() as f32, 0.65])]
    }
    fn poke(&mut self) {
        self.restart();
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    built_from: &["forgetting"],
    params: P,
    switches: &[Switch::part(
        "forgetting before interview",
        "forgetting",
        &[ROW],
    )],
    poke: Some("New interviews"),
    ..Lens::new(
        "recall-bias",
        "Recall bias in matched interviews",
        Level::Sociology,
        "9B",
        |seed| {
            let mut memory = Forgetting::new(seed);
            memory.reviews = false;
            Box::new(Interviews {
                memory,
                delay: 2.,
                elapsed: 0.,
                rounds: 0,
                reported: 0.,
                on: true,
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_forms_tick_as_many_yes_as_each_reports() {
        let mut memory = Forgetting::new(4);
        memory.reviews = false;
        let mut m = Interviews {
            memory,
            delay: 3.,
            elapsed: 0.,
            rounds: 0,
            reported: 0.,
            on: true,
        };
        for _ in 0..300 {
            m.step(crate::dt!(1. / 60.));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let text: Vec<&str> = stage.tags.iter().map(|t| t.text.as_str()).collect();
            let case = format!("yes {} of {FORM}", Interviews::ticked(0.5));
            let control = format!(
                "yes {} of {FORM}",
                Interviews::ticked(0.5 * m.memory.share())
            );
            assert!(text.contains(&case.as_str()));
            assert!(text.contains(&control.as_str()));
            let ticks = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Line && p.color == [0.15, 0.4, 0.2])
                .count();
            assert_eq!(
                ticks,
                Interviews::ticked(0.5) + Interviews::ticked(0.5 * m.memory.share())
            );
        }
    }
    #[test]
    fn simultaneous_interviews_remove_the_gap() {
        let mut m = LENS.start(23);
        m.set(&[0.]);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        assert_eq!(m.observables()[0].value(), 0.);
        m.set(&[1.5 * 2_f64.ln()]);
        for _ in 0..3000 {
            m.step(crate::dt!(0.05));
        }
        assert!((m.observables()[0].value() - 0.25).abs() < 0.015);
    }
}
