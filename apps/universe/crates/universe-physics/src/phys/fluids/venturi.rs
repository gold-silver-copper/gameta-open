use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::{power_of, ratio};
use crate::math::trigonometry::cos;
use crate::math::{Method, Stepper};
use crate::phys::fluids::pressure_drop;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const SPEED: Slider<MetrePerSecond> = Slider::new(
    0,
    Range::new("speed in the wide pipe", 0.5, 3., 1.5).sym("v"),
);
const SHARE: Slider<Pure> = Slider::new(
    1,
    Range::new("narrow place's share of the area", 0.3, 1., 0.5),
);
const DENSITY: Slider<KilogramPerCubicMetre> = Slider::new(
    2,
    Range::new("liquid's density", 700., 1300., 1000.).sym("ρ"),
);

/// A liquid through a pipe with a narrow place: it must speed up there, and what speeds it
/// up is the pressure falling.
#[derive(Clone)]
struct Venturi {
    /// The pressure against the wide pipe's, Pa, stepped along the pipe.
    pub s: Stepper,
    pub speed: Q<MetrePerSecond>,
    pub share: Q<Pure>,
    pub density: Q<KilogramPerCubicMetre>,
    pub narrow: bool,
    /// The pressure at the middle of the narrow place, once the stepping has passed it.
    pub throat: Option<Q<Pascal>>,
    /// The last whole run's pressures along the pipe.
    profile: Vec<[f64; 2]>,
    tracers: Vec<f64>,
    /// The time a finished run has rested before the next.
    pub rest: Q<Second>,
}

pub const VENT_PARAMS: &[Param] = &[SPEED.param, SHARE.param, DENSITY.param];

/// The pipe's area at `x` (0 to 1 m along it) over its wide area, narrowed to `share` at
/// its middle (a cosine's square: the cosine's and power's own).
fn area_with(share: f64, x: f64) -> f64 {
    let u = (x - 0.5) / 0.2;
    if u.abs() < 1. {
        1. - (1. - share) * power_of(cos(PI * u / 2.), 2)
    } else {
        1.
    }
}

impl Venturi {
    pub fn new() -> Self {
        let mut v = Self {
            s: Stepper::new(vec![0.], crate::step!(0.002), Method::Euler),
            speed: SPEED.start(),
            share: SHARE.start(),
            density: DENSITY.start(),
            narrow: true,
            throat: None,
            profile: Vec::new(),
            tracers: (0..36).map(|i| f64::from(i) / 36.).collect(),
            rest: Q::new(0.),
        };
        v.s.what = (
            "pressure against the wide pipe's",
            crate::units::measure::<crate::units::Pascal>(),
        );
        v
    }
    /// The pipe's area at `x` (0 to 1 m along it) over its wide area.
    pub fn area(&self, x: f64) -> f64 {
        area_with(if self.narrow { self.share.value() } else { 1. }, x)
    }
    /// The liquid's speed at `x`: what passes one place a second passes every place, so the
    /// speed in times the wide area over the area there (the ratio's own).
    pub fn speed_at(&self, x: f64) -> Q<MetrePerSecond> {
        self.speed * ratio(1., self.area(x))
    }
    /// The law (Bernoulli): the pressure at `x` against the wide pipe's, ½ρ(v₁² − v₂²), for
    /// the narrowing set (it does not read the switch).
    pub fn law_at(&self, x: Q<Metre>) -> Q<Pascal> {
        let v2 = self.speed / area_with(self.share.value(), x.value());
        (self.density * (self.speed * self.speed - v2 * v2) * 0.5).to()
    }
    /// The law in the narrow place's middle, apart: there the area is the share set.
    pub fn law(&self) -> Q<Pascal> {
        let v2 = self.speed / self.share.value();
        (self.density * (self.speed * self.speed - v2 * v2) * 0.5).to()
    }
    /// The pressure where the stepping is, against the wide pipe's.
    pub fn pressure(&self) -> Q<Pascal> {
        // The stepper adds pascals along the pipe's metre.
        Q::from_si(self.s.first())
    }
    /// The stepping moves `dx` along the pipe: each short stretch, the pressure falls by
    /// what it takes to speed the liquid up there.
    pub fn advance(&mut self, dx: f64) {
        let me = self.clone();
        let before = self.s.t;
        let rho = self.density.value();
        self.s.advance(
            crate::Dt::new(dx.min(1. - self.s.t)).unwrap_or_default(),
            &|x, _, d| {
                if let Some(d) = d.first_mut() {
                    // Over a short stretch the pressure falls by Bernoulli's ½ρ(v₂² − v₁²).
                    let e = 1e-4;
                    let v = |x: f64| me.speed_at(x).value();
                    *d = -pressure_drop(rho, v(x - e), v(x + e)) / (2. * e);
                }
            },
        );
        if before < 0.5 && self.s.t >= 0.5 {
            self.throat = Some(self.pressure());
        }
    }
    pub fn again(&mut self) {
        self.profile = self.s.trace();
        self.s.restart(vec![0.]);
        self.throat = None;
        self.rest = Q::new(0.);
    }
    pub fn fresh(&mut self) {
        self.s.restart(vec![0.]);
        self.profile.clear();
        self.throat = None;
        self.rest = Q::new(0.);
    }
    /// The pressure drawn at `x`: from this run where it has got to, else from the last.
    pub fn pressure_at(&self, x: f64) -> Option<f64> {
        let read = |pts: &[[f64; 2]]| {
            pts.iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
                .filter(|p| (p[0] - x).abs() < 0.02)
                .map(|p| p[1])
        };
        read(&self.s.trace()).or_else(|| read(&self.profile))
    }
    /// Scene units a pascal for the gauges: the law's drop (or the wide pipe's ρv²) 0.6 tall.
    pub fn gauge_scale(&self) -> f64 {
        let wide: Q<Pascal> = (self.density * self.speed * self.speed).to();
        0.6 / self.law().abs().max(wide).value().max(1.)
    }
}

impl Model for Venturi {
    fn set(&mut self, values: &[f64]) {
        let v = (SPEED.read(values), SHARE.read(values), DENSITY.read(values));
        if v != (self.speed, self.share, self.density) {
            (self.speed, self.share, self.density) = v;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.narrow {
            self.narrow = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        // The tracers ride the liquid, shown a quarter as fast as life.
        let moved: Vec<f64> = self
            .tracers
            .iter()
            .map(|x| (x + self.speed_at(*x).value() * dt.s() * 0.25).rem_euclid(1.))
            .collect();
        self.tracers = moved;
        if self.s.t < 1. {
            self.advance((dt * 0.4).s());
        } else {
            // The kernel's number is in SI by construction.
            self.rest = self.rest + Q::from_si(dt.s());
            if self.rest > Q::new(1.) {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(p) = self.throat {
            // The speed there as a Venturi meter reads it, from the pressure stepped there:
            // ½ρv₂² = ½ρv₁² − p; against what goes in coming out, apart: the speed in over the
            // narrow place's share of the area.
            let v1sq = self.speed * self.speed;
            let read: Q<MetrePerSecond> = (v1sq - (p * 2. / self.density).to())
                .max(Q::new(0.))
                .sqrt()
                .to();
            out.push(
                Row::new("speed in the narrow place", read)
                    .against(self.speed / self.share.value())
                    .row(),
            );
            out.push(
                Row::new(
                    "pressure there, against the wide pipe's",
                    p.to::<Kilopascal>(),
                )
                .against(self.law().to())
                .row(),
            );
        }
        out.push(
            Row::new(
                "pressure where the stepping is",
                self.pressure().to::<Kilopascal>(),
            )
            .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let at = |x: f64| 0.15 + 1.3 * x as f32;
        let half = |x: f64| 0.16 * self.area(x) as f32;
        let y = 0.62f32;
        // The liquid in the pipe, warmer where it runs faster (its speed at each place from
        // the model: the same flow through a narrower pipe).
        let fastest = (0..=100)
            .map(|i| self.speed_at(f64::from(i) / 100.).value())
            .fold(1e-9, f64::max);
        for i in 0..100 {
            let x = (f64::from(i) + 0.5) / 100.;
            let h = half(x);
            let v = (self.speed_at(x).value() / fastest) as f32;
            stage.rect(
                [at(f64::from(i) / 100.), y - h],
                [at(f64::from(i + 1) / 100.) + 0.001, y + h],
                0.,
                ink::mix(ink::COOL, ink::HOT, v * v),
                0.32,
                0.,
            );
        }
        for side in [-1f32, 1.] {
            let wall: Vec<[f32; 2]> = (0..=80)
                .map(|i| {
                    let x = f64::from(i) / 80.;
                    [at(x), y + side * half(x)]
                })
                .collect();
            stage.path(&wall, 0.007, kit::shade(ink::MUTED, 0.3), 1., 0.);
            stage.path(&wall, 0.0025, kit::light(ink::MUTED, 0.2), 0.8, 0.);
        }
        for (i, x) in self.tracers.iter().enumerate() {
            let lane = ((i * 7) % 9) as f32 / 4. - 1.;
            stage.disc(
                [at(*x), y + lane * half(*x) * 0.8],
                0.006,
                ink::COOL,
                0.9,
                0.4,
            );
        }
        // Three gauge tubes: the liquid stands in each as high as the pressure under it.
        let scale = (self.gauge_scale() / 3.) as f32;
        for x in [0.15, 0.5, 0.85] {
            let foot = y - half(x);
            let top = 0.14;
            if let Some(p) = self.pressure_at(x) {
                let level = (0.3 - p as f32 * scale).clamp(top, foot);
                kit::liquid(
                    stage,
                    [at(x) - 0.011, level],
                    [at(x) + 0.011, foot],
                    ink::COOL,
                    0.9,
                );
            }
        }
        for x in [0.15, 0.5, 0.85] {
            kit::glass(stage, [at(x) - 0.014, 0.13], [at(x) + 0.014, y - half(x)]);
        }
        let now = at(self.s.t.min(1.));
        stage.line([now, y - 0.2], [now, y + 0.2], 0.0015, ink::GOLD, 0.8, 0.3);
        stage.tag(
            [0.15, 0.08],
            "the liquid stands in each tube as high as the pressure under it",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let law = |x: Q<Metre>| self.law_at(x).to::<Kilopascal>();
        Graph::<Metre, Kilopascal>::new(
            Axis::new("along the pipe", 0., 1.),
            Axis::around(
                "pressure against the wide pipe's",
                (0..=100)
                    // The kernel's number is in SI by construction.
                    .map(|i| law(Q::from_si(f64::from(i) / 100.)).value())
                    .chain([0.5, -0.5]),
            ),
        )
        .measured(
            "stretch by stretch",
            Trace::Line,
            self.s
                .trace()
                .iter()
                // The kernel's number, in pascals (SI by construction).
                .map(|p| (Q::from_si(p[0]), Q::<Pascal>::from_si(p[1]).to())),
            ink::COOL,
        )
        .law(law)
        .done()
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.15 + 1.3 * self.s.t.min(1.) as f32, 0.62])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    /// The meter in three dimensions: a round glass pipe as wide as the model's area at each
    /// place (radius as √area), the liquid in it coloured by its speed there; the tracers
    /// riding it where the model has them; three gauge tubes with the liquid standing in
    /// each as high as the pressure under it.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let sx = |x: f64| (x - 0.5) * VENT_LENGTH;
        let radius = |x: f64| VENT_RADIUS * self.area(x).sqrt();
        let mut s = Solid::new(
            "venturi",
            View {
                at: [0., 0.35, 0.],
                distance: 4.2,
                yaw: 0.3,
                pitch: 0.22,
            },
        );
        let fastest = (0..=100)
            .map(|i| self.speed_at(f64::from(i) / 100.).value())
            .fold(1e-9, f64::max);
        let slowest = (0..=100)
            .map(|i| self.speed_at(f64::from(i) / 100.).value())
            .fold(f64::INFINITY, f64::min);
        s.put(0, VENT_SAMPLES as f32);
        for i in 0..VENT_SAMPLES {
            let x = i as f64 / (VENT_SAMPLES - 1) as f64;
            s.put(16 + i, radius(x) as f32);
            let v = (self.speed_at(x).value() - slowest) / (fastest - slowest).max(1e-9);
            s.put(80 + i, v as f32);
        }
        let tracers: Vec<[f64; 3]> = self
            .tracers
            .iter()
            .enumerate()
            .take(48)
            .map(|(i, x)| {
                let turn = i as f64 * 2.399_963;
                let out = 0.65 * radius(*x) * (((i * 7) % 9) as f64 / 8.).sqrt();
                [sx(*x), out * turn.cos(), out * turn.sin()]
            })
            .collect();
        s.put(2, tracers.len() as f32);
        for (j, t) in tracers.iter().enumerate() {
            for (k, v) in t.iter().enumerate() {
                s.put(144 + 3 * j + k, *v as f32);
            }
        }
        let k = self.gauge_scale();
        for (i, x) in VENT_GAUGES.iter().enumerate() {
            s.put(10 + i, sx(*x) as f32);
            if let Some(p) = self.pressure_at(*x) {
                s.put(3 + i, (VENT_HEAD + p * k) as f32);
                s.put(6 + i, 1.);
                s.label(
                    [sx(*x) as f32 + 0.1, (VENT_HEAD + p * k) as f32, 0.],
                    format!(
                        "{} kPa",
                        crate::signed(if p.abs() < 5. { 0. } else { p / 1000. })
                    ),
                    ink::COOL,
                );
            }
        }
        s.put(9, sx(self.s.t.min(1.)) as f32);
        s.label(
            [sx(0.5) as f32, -0.38, 0.2],
            format!("{} m/s", crate::short(self.speed_at(0.5).value())),
            ink::HOT,
        );
        s.label(
            [sx(0.1) as f32, -0.38, 0.2],
            format!("{} m/s", crate::short(self.speed.value())),
            ink::COOL,
        );
        kit::note(
            &mut s.flat,
            "the liquid stands in each tube as high as the pressure under it; warm: faster",
        );
        s.spots = vec![Some([sx(self.s.t.min(1.)) as f32, 0., 0.])];
        Some(s)
    }
}

/// The meter's scene: scene units a metre of pipe (centred), the wide pipe's radius, how
/// many places the radius and speed are given at, where the gauge tubes stand (m along),
/// and how high the liquid stands in a tube over the pipe's axis at the wide pipe's
/// pressure.
pub const VENT_LENGTH: f64 = 3.;
pub const VENT_RADIUS: f64 = 0.28;
pub const VENT_SAMPLES: usize = 49;
pub const VENT_GAUGES: [f64; 3] = [0.15, 0.5, 0.85];
pub const VENT_HEAD: f64 = 1.05;

pub const VENTURI: Lens = Lens {
    scale: Some(-1),
    formula: Some("bernoulli"),
    params: VENT_PARAMS,
    switches: &[Switch::term(
        "the narrowing",
        &[
            "speed in the narrow place",
            "pressure there, against the wide pipe's",
        ],
    )],
    poke: Some("Step along again"),
    ..crate::phys::spine::lens_of("venturi", "4B", |_| Box::new(Venturi::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_meter_holds_the_pipe_the_tracers_and_the_gauges_the_model_has() {
        let mut v = Venturi::new();
        for _ in 0..240 {
            v.step(crate::dt!(1. / 60.));
        }
        let s = v.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        // The pipe's radius as the root of the model's area; fastest where narrowest.
        let mid = (VENT_SAMPLES - 1) / 2;
        assert!((d(16 + mid) - VENT_RADIUS * v.area(0.5).sqrt()).abs() < 1e-6);
        assert!((d(80 + mid) - 1.).abs() < 1e-6 && d(80) < 1e-6);
        // Every tracer at the model's place along.
        for (j, x) in v.tracers.iter().take(48).enumerate() {
            assert!((d(144 + 3 * j) - (x - 0.5) * VENT_LENGTH).abs() < 1e-5);
        }
        // Each gauge's liquid as high as the pressure under it; lower in the narrow place by the
        // model's pressure difference.
        let k = v.gauge_scale();
        for (i, x) in VENT_GAUGES.iter().enumerate() {
            let p = v.pressure_at(*x).unwrap_or(f64::NAN);
            assert!((d(3 + i) - (VENT_HEAD + p * k)).abs() < 1e-5 && d(6 + i) == 1.);
        }
        assert!(d(4) < d(3));
    }
    #[test]
    fn the_speed_in_the_narrow_place_is_scored_by_continuity() {
        let speed = |v: &Venturi| {
            v.observables()
                .into_iter()
                .find(|o| o.name() == "speed in the narrow place")
        };
        let mut v = Venturi::new();
        v.set(&[2., 0.4, 1000.]);
        for _ in 0..250 {
            v.advance(0.004);
        }
        // Apart: what goes in comes out, v₁ over the share of the area, 2/0.4 = 5 m/s.
        let o = speed(&v);
        assert!(
            o.and_then(|o| o.predicted())
                .is_some_and(|p| (p - 5.).abs() < 1e-9),
            "{o:?}"
        );
        assert!(o.and_then(|o| o.off()).is_some_and(|x| x < 0.01));
        v.switch(0, false);
        for _ in 0..250 {
            v.advance(0.004);
        }
        assert!(speed(&v).and_then(|o| o.off()).is_some_and(|x| x > 0.3));
    }
    #[test]
    fn the_pressure_falls_in_the_narrow_place_by_bernoulli_and_comes_back_after() {
        let mut v = Venturi::new();
        for _ in 0..250 {
            v.advance(0.004);
        }
        let p = v.throat.map_or(f64::NAN, Q::value);
        // Bernoulli computed apart: ½ρ(v₁² − v₂²), v₂ = v₁/0.5 = 3 m/s, so −3375 Pa.
        let law = 0.5 * 1000. * (1.5f64 * 1.5 - 3. * 3.);
        assert!((p / law - 1.).abs() < 0.01, "{p} {law}");
        assert!(v.s.first().abs() < 0.01 * law.abs(), "{}", v.s.first());
        assert!((v.speed_at(0.5).value() / 3. - 1.).abs() < 1e-9);
        // Without the narrowing the pressure does not fall: the row leaves its law.
        let mut wide = Venturi::new();
        wide.switch(0, false);
        for _ in 0..250 {
            wide.advance(0.004);
        }
        let row = wide
            .observables()
            .into_iter()
            .find(|o| o.name() == "pressure there, against the wide pipe's");
        assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.5));
    }
}
