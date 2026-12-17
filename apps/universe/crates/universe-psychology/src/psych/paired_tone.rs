use crate::math::share_below;
use crate::psych::signal_detection::Detection;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("tone separation", 0., 3., 1.5).word("noise SD")];
const ROW: &str = "correct interval";
const RAIL: crate::kit::Rail = crate::kit::Rail::new(0, [0.16, 1.44], 0.94, 0.85, (0., 3.));
struct Pair {
    ear: Detection,
    first: Option<(bool, f64)>,
    last: Option<[(bool, f64); 2]>,
    correct: u64,
    pairs: u64,
    clock: crate::Carry,
    on: bool,
}
impl Pair {
    fn rate(&self) -> f64 {
        self.correct as f64 / self.pairs.max(1) as f64
    }
    fn trial(&mut self) {
        self.ear.trial();
        let Some((tone, x)) = self.ear.last else {
            return;
        };
        let Some((a, v)) = self.first else {
            self.first = Some((tone, x));
            return;
        };
        if a == tone {
            return;
        }
        self.first = None;
        self.last = Some([(a, v), (tone, x)]);
        let chose_first = !self.on || v > x;
        self.correct += u64::from(chose_first == a);
        self.pairs += 1;
    }
}
impl Model for Pair {
    fn set(&mut self, v: &[f64]) {
        let d = value(v, P, 0);
        if d != self.ear.d {
            self.ear.d = d;
            self.poke()
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke()
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        self.first = None;
        self.last = None;
        self.correct = 0;
        self.pairs = 0;
        self.ear.clear();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(240.)) {
            self.trial();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let law = share_below(self.ear.d / 2_f64.sqrt());
        vec![
            // No pair answered right yet, within chance: none measured.
            Observable::share(ROW, "share", self.correct as f64, self.pairs as f64, law),
            Observable::new("completed pairs", self.pairs as f64).word("trials"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The latest pair of intervals, each a stretch of sound: noise (a band one noise SD
        // each way) and, in one of them, the tone (its wave as strong as the separation).
        // Under each, the listener's response to it on a scale in noise SDs; the listener
        // answers the interval whose response was larger, and is right or wrong.
        let k = 0.05f32;
        let pair = self.last;
        let chose_first = pair.map(|[(_, v), (_, x)]| !self.on || v > x);
        for i in 0..2 {
            let x0 = 0.12 + 0.74 * i as f32;
            let (w, mid) = (0.62f32, 0.36f32);
            let chosen = chose_first.map(|f| f == (i == 0));
            let frame = if chosen == Some(true) {
                ink::GOLD
            } else {
                ink::WALL
            };
            s.rect([x0, 0.16], [x0 + w, 0.56], 0.02, [0.13, 0.13, 0.17], 1., 0.);
            s.rect([x0, 0.16], [x0 + w, 0.2], 0.0, frame, 0.8, 0.);
            s.disc([x0 + 0.04, 0.1], 0.018, ink::GOLD, 0.9, 0.6);
            s.tag(
                [x0 + 0.07, 0.1],
                format!("interval {}", i + 1),
                ink::COOL,
                Anchor::Start,
            );
            s.rect(
                [x0 + 0.03, mid - k],
                [x0 + w - 0.03, mid + k],
                0.006,
                ink::MUTED,
                0.3,
                0.,
            );
            let Some(&(tone, v)) = pair.as_ref().and_then(|p| p.get(i)) else {
                continue;
            };
            if tone {
                let amp = k * self.ear.d as f32;
                let wave: Vec<[f32; 2]> = (0..=80)
                    .map(|j| {
                        let t = j as f32 / 80.;
                        [
                            x0 + 0.03 + (w - 0.06) * t,
                            mid - amp * (std::f32::consts::TAU * 6. * t).sin(),
                        ]
                    })
                    .collect();
                s.path(&wave, 0.004, ink::PINK, 1., 0.4);
            }
            s.tag(
                [x0 + w / 2., 0.53],
                if tone { "tone + noise" } else { "noise" },
                if tone { ink::PINK } else { ink::MUTED },
                Anchor::Middle,
            );
            // The response scale: −3 to 6 noise SDs.
            let to_x = |r: f64| x0 + 0.03 + (w - 0.06) * ((r + 3.) / 9.).clamp(0., 1.) as f32;
            let y = 0.68;
            s.line([to_x(-3.), y], [to_x(6.), y], 0.004, ink::WALL, 1., 0.);
            for t in -3..=6 {
                s.line(
                    [to_x(t as f64), y - 0.012],
                    [to_x(t as f64), y + 0.012],
                    0.002,
                    ink::DIM,
                    1.,
                    0.,
                );
            }
            let col = if chosen == Some(true) {
                ink::GOLD
            } else {
                ink::COOL
            };
            s.line(
                [to_x(v), y - 0.05],
                [to_x(v), y + 0.03],
                0.006,
                col,
                1.,
                0.5,
            );
            s.tag(
                [to_x(v), y + 0.07],
                format!("response {v}", v = crate::short(v)),
                col,
                Anchor::Middle,
            );
        }
        if let (Some(first), Some([(a, _), _])) = (chose_first, pair) {
            let right = first == a;
            s.tag(
                [0.8, 0.84],
                format!(
                    "answered interval {}: {}",
                    if first { 1 } else { 2 },
                    if right { "right" } else { "wrong" }
                ),
                if right { ink::GREEN } else { ink::HOT },
                Anchor::Middle,
            );
        }
        RAIL.draw(s, self.ear.d, 0.022, ink::GOLD);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("tone separation", 0., 3.).word("noise SD"),
            y: Axis::new(ROW, 0., 1.).word("share"),
            series: vec![
                Series::law("paired samples", 0., 3., 30, |d| {
                    share_below(d / 2_f64.sqrt())
                }),
                Series::measured(
                    "choices",
                    Trace::Dots,
                    vec![[self.ear.d, self.rate()]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("signal-detection", &self.ear)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.43, 0.36])]
    }
    crate::inside!(ear);
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["signal-detection"],
    switches: &[Switch::part(
        "compare sensory responses",
        "signal-detection",
        &[ROW],
    )],
    poke: Some("New pairs"),
    ..Lens::new(
        "paired-tone",
        "A tone in one of two intervals",
        Level::Psychology,
        "6A",
        |seed| {
            Box::new(Pair {
                ear: Detection::new(seed),
                first: None,
                last: None,
                correct: 0,
                pairs: 0,
                clock: crate::Carry::default(),
                on: true,
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Pair {
            ear: Detection::new(1),
            first: None,
            last: None,
            correct: 0,
            pairs: 0,
            clock: crate::Carry::default(),
            on: true,
        };
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }
    #[test]
    fn the_answer_shown_is_the_larger_response_and_judged_by_the_tone() {
        let mut m = Pair {
            ear: Detection::new(3),
            first: None,
            last: None,
            correct: 0,
            pairs: 0,
            clock: crate::Carry::default(),
            on: true,
        };
        for _ in 0..200 {
            let (before, right_before) = (m.pairs, m.correct);
            m.step(crate::dt!(1. / 240.));
            let Some([(a, v), (_, x)]) = m.last else {
                continue;
            };
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let first = v > x;
            let right = first == a;
            let want = format!(
                "answered interval {}: {}",
                if first { 1 } else { 2 },
                if right { "right" } else { "wrong" }
            );
            assert!(stage.tags.iter().any(|t| t.text == want));
            if m.pairs > before {
                assert_eq!(m.correct - right_before, u64::from(right));
            }
        }
    }
    #[test]
    fn indistinguishable_intervals_give_chance_but_separated_intervals_do_not() {
        let mut m = LENS.start(67);
        for (d, expected) in [(0., 0.5), (3., 0.983)] {
            m.set(&[d]);
            for _ in 0..3000 {
                m.step(crate::dt!(0.05));
            }
            assert!((m.observables()[0].value() - expected).abs() < 0.02);
        }
    }
}
