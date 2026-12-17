use crate::Switch;
use crate::math::{Method, Stepper};
use crate::phys::Pipe;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, curve,
    ink,
};
use std::f64::consts::PI;

/// A breath: the chest pulls, air comes in through the airway as fast as its resistance
/// lets it, and the lungs' spring pushes it out again.
#[derive(Clone)]
pub struct Breath {
    /// The airway, run as the pipe beneath: its flow gives its resistance.
    pub airway: Pipe,
    /// The air in the lungs above their rest, L.
    pub v: Stepper,
    pub radius: f64,
    pub give: f64,
    pub pull: f64,
    pub recoil: bool,
    pub phase: f64,
    /// cmH₂O s/L, last measured from the pipe.
    pub resistance: f64,
    /// When this breath's air reached 63 % of what the pull can hold.
    pub reached: Option<f64>,
    pub trace: Tape,
    pub time: f64,
}

pub(crate) const BREATH_PARAMS: &[Param] = &[
    Param::new("airway's radius", 0.6, 1.4, 1.).word("mm (model)"),
    Param::new("lungs' give", 0.05, 0.3, 0.1).of::<LitrePerCentimetreWater>(),
    Param::new("chest's pull", 2., 10., 5.).of::<CentimetreWater>(),
];
/// The model airway's pressure drop over its metre, Pa, its air's stickiness as the pipe
/// counts it, mPa s, and the resistance that stands for at a radius of 1 mm, cmH₂O s/L.
pub const AIRWAY_DP: f64 = 80.;
pub const AIRWAY_ETA: f64 = 4.;
pub const AIRWAY_R: f64 = 2.;
/// Seconds breathing in, and a whole breath.
pub const IN_FOR: f64 = 2.;
pub const BREATH_FOR: f64 = 4.;

impl Breath {
    pub fn new() -> Self {
        let mut airway = Pipe::new();
        airway.set(&[1., AIRWAY_DP, AIRWAY_ETA]);
        airway.advance(crate::Dt::new(airway.settle() * 6.).unwrap_or_default());
        let mut v = Stepper::new(vec![0.], crate::step!(0.002), Method::Euler);
        v.what = (
            "air above rest",
            crate::units::measure::<crate::units::Litre>(),
        );
        let mut b = Self {
            airway,
            v,
            radius: 1.,
            give: 0.1,
            pull: 5.,
            recoil: true,
            phase: 0.,
            resistance: AIRWAY_R,
            reached: None,
            trace: Tape::new(900),
            time: 0.,
        };
        b.measure();
        b
    }
    /// Poiseuille's flow through the model airway at a radius of 1 mm, m³/s.
    pub fn reference() -> f64 {
        PI * 1e-12 * AIRWAY_DP / (8. * AIRWAY_ETA * 1e-3)
    }
    pub fn measure(&mut self) {
        if let Some(q) = self.airway.steady_flow() {
            self.resistance = AIRWAY_R * Self::reference() / q;
        }
    }
    /// The law's resistance: as the fourth power of the radius, inverted.
    pub fn law_resistance(&self) -> f64 {
        AIRWAY_R / self.radius.powi(4)
    }
    /// The law's time for a breath to come in: resistance times give, s.
    pub fn law_time(&self) -> f64 {
        self.law_resistance() * self.give
    }
    /// The law: the air in, t seconds into breathing in from rest.
    pub fn law(&self, t: f64) -> f64 {
        self.give * self.pull * (1. - (-t / self.law_time()).exp())
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.airway.step(dt * 4.);
        self.measure();
        let (r, c, recoil) = (self.resistance, self.give, self.recoil);
        let mut left = crate::bounded(dt, crate::step!(0.002));
        while left.s() > 1e-12 {
            let h = left.at_most(0.002);
            left -= h;
            let pull = if self.phase < IN_FOR { self.pull } else { 0. };
            self.v.advance(h, &|_, y, d| {
                if let (Some(v), Some(d)) = (y.first(), d.first_mut()) {
                    let back = if recoil { v / c } else { 0. };
                    *d = (pull - back) / r;
                }
            });
            self.phase += h.s();
            self.time += h.s();
            if self.reached.is_none()
                && self.phase < IN_FOR
                && self.v.first() >= 0.632 * self.give * self.pull
            {
                self.reached = Some(self.phase);
            }
            if self.phase >= BREATH_FOR {
                self.phase = 0.;
                self.reached = None;
                if !recoil {
                    self.v.restart(vec![0.]);
                }
            }
        }
        self.trace.push_timed([self.time, self.v.first()]);
    }
    pub fn flow(&self) -> f64 {
        let pull = if self.phase < IN_FOR { self.pull } else { 0. };
        let back = if self.recoil {
            self.v.first() / self.give
        } else {
            0.
        };
        (pull - back) / self.resistance
    }
}

impl Default for Breath {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Breath {
    fn set(&mut self, values: &[f64]) {
        let [radius, give, pull] = crate::kit::read(values, BREATH_PARAMS);
        if radius != self.radius {
            self.airway.set(&[radius, AIRWAY_DP, AIRWAY_ETA]);
        }
        (self.radius, self.give, self.pull) = (radius, give, pull);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.recoil {
            self.recoil = on;
            self.v.restart(vec![0.]);
            self.phase = 0.;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let air = Observable::new("air in, above rest", self.v.first()).of::<Litre>();
        let mut out = vec![
            if self.phase < IN_FOR {
                air.against(self.law(self.phase))
            } else {
                air
            },
            Observable::new("airway's resistance, from the pipe", self.resistance)
                .of::<CentimetreWaterSecondPerLitre>()
                .against(self.law_resistance()),
            Observable::new("air moving in", self.flow()).of::<LitrePerSecond>(),
        ];
        if let Some(t) = self.reached {
            out.insert(
                1,
                Observable::new("63 % in after", t)
                    .of::<Second>()
                    .against(self.law_time()),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The windpipe, two lungs that fill, the diaphragm under them.
        let full = (self.v.first() / (self.give * self.pull).max(0.05)).clamp(0., 3.) as f32;
        let wide = 0.006 + 0.012 * self.radius as f32;
        stage.rect(
            [0.8 - wide, 0.1],
            [0.8 + wide, 0.36],
            0.004,
            ink::MUTED,
            0.9,
            0.1,
        );
        for side in [-1f32, 1.] {
            let c = [0.8 + side * (0.17 + 0.02 * full), 0.56];
            let (rx, ry) = (0.13 + 0.03 * full, 0.2 + 0.04 * full);
            stage.rect(
                [c[0] - rx, c[1] - ry],
                [c[0] + rx, c[1] + ry],
                0.12,
                ink::WARM,
                0.45 + 0.1 * full,
                0.2 + 0.2 * full,
            );
            stage.line(
                [0.8, 0.36],
                [c[0], c[1] - ry + 0.06],
                0.004,
                ink::MUTED,
                0.9,
                0.,
            );
        }
        let dip = 0.82 + 0.04 * full;
        stage.path(
            &[
                [0.4, 0.84],
                [0.6, dip + 0.03],
                [0.8, dip],
                [1.0, dip + 0.03],
                [1.2, 0.84],
            ],
            0.005,
            ink::HOT,
            0.9,
            0.3,
        );
        // The air's motion in the windpipe, by the model's flow.
        let q = self.flow() as f32;
        if q.abs() > 0.02 {
            let len = (0.03 + 0.05 * q.abs()).min(0.2);
            let (from, to) = if q > 0. {
                (0.06, 0.06 + len)
            } else {
                (0.06 + len, 0.06)
            };
            stage.arrow([0.9, from], [0.9, to], 0.003, ink::COOL, 0.9, 0.4);
        }
        stage.tag(
            [0.1, 0.1],
            if self.phase < IN_FOR {
                "the chest pulls"
            } else {
                "the chest lets go"
            },
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.time.max(t0 + 1.);
        let start = self.time - self.phase;
        let law = curve(start, start + IN_FOR, 60, |t| self.law(t - start));
        Plot {
            x: Axis::new("time", t0, t1.max(start + IN_FOR)).of::<crate::units::Second>(),
            y: Axis::new("air in, above rest", 0., self.give * self.pull * 1.4)
                .of::<crate::units::Litre>(),
            series: vec![
                Series::measured("the lungs", Trace::Line, pts, ink::WARM),
                Series::theory("the law, this breath", Trace::Line, law),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.22]), Some([0.97, 0.56])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pipe-flow", &self.airway), ("small-step", &self.v)]
    }
    crate::inside!(airway, v);
    /// The chest: the windpipe as wide as the airway, the lungs grown and the diaphragm sunk
    /// by the air taken in, the air in the windpipe moved by that same volume. `D(0)` the
    /// air in above rest, L; `D(1)` the airway's radius, model mm.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "chest",
            View {
                at: [0., 0.2, 0.],
                distance: 4.3,
                yaw: 0.3,
                pitch: 0.04,
            },
        );
        let v = self.v.first();
        s.put(0, v as f32);
        s.put(1, self.radius as f32);
        s.key(&[
            (format!("air in {v} L", v = crate::short(v)), ink::WARM),
            (
                format!("moving {} L/s", crate::signed(self.flow())),
                ink::COOL,
            ),
            (
                if self.phase < IN_FOR {
                    "the chest pulls"
                } else {
                    "the chest lets go"
                }
                .into(),
                ink::MUTED,
            ),
        ]);
        s.spots = vec![Some([0., 1.2, 0.]), Some([0.6, 0.1, 0.3])];
        Some(s)
    }
}

pub const BREATH: Lens = Lens {
    scale: Some(-1),
    built_from: &["pipe-flow", "small-step"],
    formula: Some("poiseuille"),
    params: BREATH_PARAMS,
    switches: &[Switch::term("the lungs' spring back", &["63 % in after"])],
    inside: &[crate::Inside::new(
        "pipe-flow",
        0,
        &["63 % in after", "airway's resistance, from the pipe"],
    )],
    ..Lens::new("breath", "A breath drawn", Level::Biology, "3B", |_| {
        Box::new(Breath::new())
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_chest_holds_the_air_the_model_took_in() {
        let mut b = Breath::new();
        b.set(&[0.8, 0.2, 7.]);
        for _ in 0..500 {
            b.advance(crate::dt!(0.01));
            let s = b.solid().unwrap();
            assert_eq!(s.data.first().copied(), Some(b.v.first() as f32));
            assert_eq!(s.data.get(1).copied(), Some(0.8));
        }
    }
    #[test]
    fn a_breath_comes_in_over_resistance_times_give_and_a_narrow_airway_is_slow() {
        let mut b = Breath::new();
        for _ in 0..100 {
            b.advance(crate::dt!(0.01));
        }
        assert!(
            (b.resistance / b.law_resistance() - 1.).abs() < 0.03,
            "{}",
            b.resistance
        );
        let t = b.reached.unwrap_or(f64::NAN);
        assert!((t / b.law_time() - 1.).abs() < 0.05, "{t} {}", b.law_time());
        assert!((b.v.first() / b.law(1.) - 1.).abs() < 0.03);
        let mut narrow = Breath::new();
        narrow.set(&[0.7, 0.1, 5.]);
        for _ in 0..600 {
            narrow.advance(crate::dt!(0.01));
        }
        assert!((narrow.resistance / narrow.law_resistance() - 1.).abs() < 0.05);
        assert!((narrow.law_time() / b.law_time() - 0.7f64.powi(-4)).abs() < 1e-9);
    }
}
