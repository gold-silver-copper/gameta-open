use crate::Switch;
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value,
};

/// Two streams side by side, one warm and one cold, passing warmth through the wall
/// between them: flowing opposite ways they can swap nearly all of it.
#[derive(Clone)]
pub struct Countercurrent {
    /// The warmth of every stretch of both streams (0 cold, 1 warm), stepped in time.
    pub streams: Stepper,
    pub strength: f64,
    pub opposite: bool,
}

pub const COUNTER_PARAMS: &[Param] = &[Param::new(
    "the wall's ease, times its length, over the flow",
    0.5,
    8.,
    4.,
)];
pub const STRETCHES: usize = 40;
/// The streams' warmth as they come in, °C.
pub const WARM: f64 = 37.;
pub const COLD: f64 = 5.;

impl Countercurrent {
    pub fn new() -> Self {
        let mut c = Self {
            streams: Stepper::new(vec![0.; 2 * STRETCHES], crate::step!(0.002), Method::Euler),
            strength: 4.,
            opposite: true,
        };
        c.streams.what = ("warm stream's first stretch", crate::units::Measure::PURE);
        c.again();
        c
    }
    pub fn again(&mut self) {
        let mut y = vec![1.; STRETCHES];
        y.extend(vec![0.; STRETCHES]);
        self.streams.restart(y);
    }
    /// The law: the share of the difference the warm stream gives up: N/(1 + N) flowing
    /// opposite ways, (1 − e^(−2N))/2 flowing the same way.
    pub fn law(&self) -> f64 {
        let n = self.strength;
        n / (1. + n)
    }
    /// The warm stream's warmth as it leaves.
    pub fn leaving(&self) -> f64 {
        self.streams.y.get(STRETCHES - 1).copied().unwrap_or(1.)
    }
    /// The share of the difference the warm stream has given up by the time it leaves.
    pub fn given(&self) -> f64 {
        1. - self.leaving()
    }
    /// Run `dt` of the streams' time (one unit: a stream's passage along the whole wall).
    pub fn advance(&mut self, dt: crate::Dt) {
        let (n, opposite) = (self.strength, self.opposite);
        let cells = STRETCHES as f64;
        self.streams.advance(dt, &|_, y, d| {
            let get = |i: usize| y.get(i).copied().unwrap_or(0.);
            for i in 0..STRETCHES {
                let (a, b) = (get(i), get(STRETCHES + i));
                // Each stretch is pushed on by the one upstream of it, and trades with the
                // stretch across the wall.
                let a_up = if i == 0 { 1. } else { get(i - 1) };
                let b_up = if opposite {
                    if i + 1 == STRETCHES {
                        0.
                    } else {
                        get(STRETCHES + i + 1)
                    }
                } else if i == 0 {
                    0.
                } else {
                    get(STRETCHES + i - 1)
                };
                if let Some(slot) = d.get_mut(i) {
                    *slot = cells * (a_up - a) + n * (b - a);
                }
                if let Some(slot) = d.get_mut(STRETCHES + i) {
                    *slot = cells * (b_up - b) + n * (a - b);
                }
            }
        });
    }
}

impl Default for Countercurrent {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Countercurrent {
    fn set(&mut self, values: &[f64]) {
        let s = value(values, COUNTER_PARAMS, 0);
        if s != self.strength {
            self.strength = s;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.opposite {
            self.opposite = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 1.5);
    }
    fn observables(&self) -> Vec<Observable> {
        let settled = self.streams.t > 5.;
        let given =
            Observable::new("the warm stream gives up", self.given()).word("of the difference");
        let degrees = |w: f64| COLD + (WARM - COLD) * w;
        let cold_out = if self.opposite {
            self.streams.y.get(STRETCHES).copied().unwrap_or(0.)
        } else {
            self.streams.y.last().copied().unwrap_or(0.)
        };
        vec![
            if settled {
                given.against(self.law())
            } else {
                given
            },
            Observable::new("warm stream leaves at", degrees(self.leaving())).of::<DegreeCelsius>(),
            Observable::new("cold stream leaves at", degrees(cold_out)).of::<DegreeCelsius>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let w = 1.2 / STRETCHES as f32;
        for i in 0..STRETCHES {
            let x = 0.2 + i as f32 * w;
            let a = self.streams.y.get(i).copied().unwrap_or(0.) as f32;
            let b = self.streams.y.get(STRETCHES + i).copied().unwrap_or(0.) as f32;
            stage.rect([x, 0.3], [x + w, 0.46], 0., ink::heat(a), 0.9, 0.1);
            stage.rect([x, 0.5], [x + w, 0.66], 0., ink::heat(b), 0.9, 0.1);
        }
        stage.line([0.2, 0.48], [1.4, 0.48], 0.003, ink::GOLD, 0.9, 0.3);
        stage.arrow([0.3, 0.22], [0.6, 0.22], 0.003, ink::INK, 0.9, 0.2);
        if self.opposite {
            stage.arrow([1.3, 0.74], [1., 0.74], 0.003, ink::INK, 0.9, 0.2);
        } else {
            stage.arrow([0.3, 0.74], [0.6, 0.74], 0.003, ink::INK, 0.9, 0.2);
        }
        let degrees = |w: f64| COLD + (WARM - COLD) * w;
        stage.tag(
            [0.18, 0.39],
            format!("{WARM} °C", WARM = crate::short(WARM)),
            ink::INK,
            Anchor::End,
        );
        stage.tag(
            [1.42, 0.39],
            format!("{} °C", crate::short(degrees(self.leaving()))),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.2, 0.1],
            "two streams and the wall between them (gold); red warm, blue cold",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let warm: Vec<[f64; 2]> = (0..STRETCHES)
            .map(|i| {
                [
                    (i as f64 + 0.5) / STRETCHES as f64,
                    self.streams.y.get(i).copied().unwrap_or(0.),
                ]
            })
            .collect();
        let cold: Vec<[f64; 2]> = (0..STRETCHES)
            .map(|i| {
                [
                    (i as f64 + 0.5) / STRETCHES as f64,
                    self.streams.y.get(STRETCHES + i).copied().unwrap_or(0.),
                ]
            })
            .collect();
        // The law's warm stream, flowing opposite ways: a straight fall to 1 − N/(1 + N).
        let n = self.strength;
        Plot {
            x: Axis::new("along the wall", 0., 1.).word("share of its length"),
            y: Axis::new("warmth", 0., 1.05).word("0 cold, 1 warm"),
            series: vec![
                Series::measured("warm stream", Trace::Line, warm, ink::HOT),
                Series::measured("cold stream", Trace::Line, cold, ink::COOL),
                Series::theory(
                    "the law",
                    Trace::Line,
                    vec![[0., 1.], [1., 1. - n / (1. + n)]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.streams)]
    }
    /// The two vessels side by side in three dimensions, cut open, each stretch of blood lit
    /// by the model's warmth there, red cells drifting each stream's way a wall's length a
    /// unit of the streams' time. `D(1)` 1 flowing opposite ways, `D(2)` the fraction of
    /// the streams' time, `D(16 + i)` the warm stream's stretch i, `D(16 + STRETCHES + i)`
    /// the cold stream's.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "exchange",
            View {
                at: [0.3, 0.2, 0.1],
                distance: 5.3,
                yaw: 0.5,
                pitch: 0.62,
            },
        );
        s.put(1, if self.opposite { 1. } else { 0. });
        s.put(2, self.streams.t.rem_euclid(1.) as f32);
        for (i, w) in self.streams.y.iter().enumerate().take(2 * STRETCHES) {
            s.put(16 + i, *w as f32);
        }
        let deg = |w: f64| COLD + (WARM - COLD) * w;
        let warm_out = deg(self.leaving());
        let cold_out = if self.opposite {
            self.streams.y.get(STRETCHES).copied().unwrap_or(0.)
        } else {
            self.streams.y.get(2 * STRETCHES - 1).copied().unwrap_or(0.)
        };
        s.label(
            [-2.6, 0.65, -0.55],
            format!("in {WARM} °C", WARM = crate::short(WARM)),
            ink::HOT,
        );
        s.label(
            [2.6, 0.65, -0.55],
            format!("out {warm_out} °C", warm_out = crate::short(warm_out)),
            ink::HOT,
        );
        let (cin, cout) = if self.opposite {
            (2.5, -2.5)
        } else {
            (-2.5, 2.5)
        };
        s.label(
            [cin, 0.05, 0.8],
            format!("in {COLD} °C", COLD = crate::short(COLD)),
            ink::COOL,
        );
        s.label(
            [cout, 0.05, 0.8],
            format!("out {} °C", crate::short(deg(cold_out))),
            ink::COOL,
        );
        s.spots = vec![Some([0., 0.3, 0.])];
        Some(s)
    }
}

pub const COUNTERCURRENT: Lens = Lens {
    scale: Some(-2),
    built_from: &["small-step"],
    params: COUNTER_PARAMS,
    switches: &[Switch::term(
        "flowing opposite ways",
        &["the warm stream gives up"],
    )],
    poke: Some("Start the flow again"),
    ..Lens::new(
        "countercurrent",
        "Two streams pass each other",
        Level::Biology,
        "3B",
        |_| Box::new(Countercurrent::new()),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stretch_is_lit_by_its_warmth_and_the_chevrons_follow_the_switch() {
        let mut c = Countercurrent::new();
        for opposite in [true, false] {
            c.switch(0, opposite);
            for _ in 0..20 {
                c.step(crate::dt!(0.05));
                let s = c.solid().unwrap();
                assert_eq!(s.data.get(1).copied(), Some(if opposite { 1. } else { 0. }));
                assert_eq!(
                    s.data.get(2).copied(),
                    Some(c.streams.t.rem_euclid(1.) as f32)
                );
                for (i, w) in c.streams.y.iter().enumerate() {
                    assert_eq!(s.data.get(16 + i).copied(), Some(*w as f32));
                }
            }
        }
    }
    #[test]
    fn opposite_streams_swap_more_than_half_and_same_way_streams_cannot() {
        let run = |strength: f64, opposite: bool| {
            let mut c = Countercurrent::new();
            c.set(&[strength]);
            c.switch(0, opposite);
            c.advance(crate::dt!(25.));
            c.given()
        };
        let against = run(4., true);
        assert!((against / (4. / 5.) - 1.).abs() < 0.04, "{against}");
        let with = run(4., false);
        assert!(
            (with / ((1. - (-8f64).exp()) / 2.) - 1.).abs() < 0.04 && with < 0.5,
            "{with}"
        );
        assert!(run(8., true) > 0.85);
    }
}
