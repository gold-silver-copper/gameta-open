use crate::kit;
use crate::psych::learning::Learning;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("extinction block", 1., 24., 10.)
    .word("trials")
    .whole()];
const ROW: &str = "return to A, response recovery";
const RAIL: kit::Rail = kit::Rail::new(0, [0.12, 1.48], 0.93, 0.85, (1., 24.));
// Ideal context discrimination. Extinction starts from the acquired expectation;
// testing without reinforcement reads the association for the selected chamber.
struct Chambers {
    a: Learning,
    b: Learning,
    n: u32,
    at: u32,
    clock: crate::Carry,
    on: bool,
    /// A minus B at the end of the latest block; none before a block has ended.
    last: Option<f64>,
}
impl Chambers {
    fn begin(&mut self) {
        for m in [&mut self.a, &mut self.b] {
            m.s.restart(vec![0.]);
            m.again();
        }
        self.at = 0;
    }
    fn trial(&mut self) {
        if self.at >= 12 + self.n {
            self.begin();
        }
        if self.at < 12 {
            if self.on {
                self.a.trial();
            }
        } else {
            if self.at == 12 {
                self.b.s.restart(vec![self.a.s.first()]);
                self.b.again();
            }
            if self.on {
                self.b.trial();
            }
        }
        self.at += 1;
        if self.at == 12 + self.n {
            self.last = Some(self.a.s.first() - self.b.s.first());
        }
    }
    fn prediction(&self, n: u32) -> f64 {
        (1. - (1. - self.a.rate).powi(12)) * (1. - (1. - self.b.rate).powi(n as i32))
    }
}
impl Model for Chambers {
    fn set(&mut self, v: &[f64]) {
        let n = value(v, P, 0).round() as u32;
        if n != self.n {
            self.n = n;
            self.poke();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        self.last = None;
        self.begin();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(10.)) {
            self.trial();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            // No block ended yet: no recovery measured.
            match self.last {
                Some(last) => Observable::new(ROW, last)
                    .word("response share")
                    .against(self.prediction(self.n)),
                None => Observable::new(ROW, 0.)
                    .word("response share")
                    .against(self.prediction(self.n))
                    .waiting(),
            },
            Observable::new("block progress", self.at as f64).word("trials"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // Two chambers, two contexts: acquisition in A (warm walls), extinction in B (cool
        // walls), then back to A. The rat is in the chamber where this trial is, waiting as
        // near the cup as that context's association; the other stands empty.
        for (i, (m, label, walls)) in [
            (&self.a, "A · acquisition", ink::WARM),
            (&self.b, "B · extinction", ink::COOL),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 0.04 + 0.78 * i as f32;
            let active = if i == 0 {
                self.at < 12 || self.at == 12 + self.n
            } else {
                self.at >= 12 && self.at < 12 + self.n
            };
            let (min, max) = ([x, 0.2], [x + 0.74, 0.76]);
            kit::wash(s, min, max, walls, 0.35);
            let mut room = kit::Chamber::new(min, max);
            room.rat = m.s.first().clamp(0., 1.) as f32;
            room.empty = !active;
            room.draw(s);
            s.tag(
                [x + 0.37, 0.13],
                label,
                if active { ink::GOLD } else { ink::MUTED },
                Anchor::Middle,
            );
            s.tag(
                [x + 0.37, 0.82],
                format!("association {}", crate::short(m.s.first())),
                walls,
                Anchor::Middle,
            );
        }
        RAIL.draw(s, self.n as f64, 0.022, ink::GOLD);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("extinction block", 1., 24.).word("trials"),
            y: Axis::new("response recovery", 0., 1.).word("share"),
            series: vec![
                Series::theory(
                    "distinct contexts",
                    Trace::Line,
                    (1..=24).map(|n| [n as f64, self.prediction(n)]).collect(),
                ),
                Series::measured(
                    "A minus B",
                    Trace::Dots,
                    self.last.map(|l| [self.n as f64, l]).into_iter().collect(),
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("learning", &self.a), ("learning", &self.b)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.5]), Some([1.18, 0.5])]
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    built_from: &["learning"],
    params: P,
    switches: &[Switch::part("contextual associations", "learning", &[ROW])],
    poke: Some("New conditioning block"),
    ..Lens::new(
        "renewal",
        "Return to the conditioning chamber",
        Level::Psychology,
        "7C",
        |seed| {
            let mut a = Learning::new(seed);
            a.chance = 1.;
            let mut b = a.clone();
            b.rewarded = false;
            Box::new(Chambers {
                a,
                b,
                n: 10,
                at: 0,
                clock: crate::Carry::default(),
                on: true,
                last: None,
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rat_is_in_the_chamber_of_this_trials_context() {
        let mut a = Learning::new(1);
        a.chance = 1.;
        let mut b = a.clone();
        b.rewarded = false;
        let mut c = Chambers {
            a,
            b,
            n: 10,
            at: 0,
            clock: crate::Carry::default(),
            on: true,
            last: None,
        };
        for _ in 0..200 {
            c.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            c.draw(&mut stage);
            // The rat's eye: one small dark disc, in A's half or B's.
            let eyes: Vec<f32> = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.color == [0.08, 0.05, 0.05])
                .map(|p| p.a[0])
                .collect();
            assert_eq!(eyes.len(), 1);
            let in_a = c.at < 12 || c.at == 12 + c.n;
            assert_eq!(eyes[0] < 0.8, in_a);
        }
    }
    #[test]
    fn prolonged_extinction_spares_acquisition_context() {
        let mut m = LENS.start(3);
        m.set(&[24.]);
        for _ in 0..36 {
            m.step(crate::dt!(0.1));
        }
        let p = m.parts();
        assert!(p[0].1.observables()[0].value() > 0.85);
        assert!(p[1].1.observables()[0].value() < 0.025);
        assert!(m.observables()[0].value() > 0.83);
    }
}
