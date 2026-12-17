use crate::Switch;
use crate::phys::Brownian;
use crate::phys::constants::ELEMENTARY;
use crate::phys::electricity::field_of_drop;
use crate::phys::fluids::stokes_drag;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};
use std::f64::consts::PI;

/// Two kinds of molecule pulled through a gel by a field: each drifts as fast as the pull
/// over its drag, and spreads as the diffusion beneath says; the small run ahead.
#[derive(Clone)]
pub struct Gel {
    pub small: Brownian,
    pub large: Brownian,
    pub volts: Q<Volt>,
    pub radii: (Q<Nanometre>, Q<Nanometre>),
    pub field: bool,
    /// The diffusion's steps already carried along by the field.
    pub carried: u64,
}

const VOLTS: Slider<Volt> = Slider::new(0, Range::new("voltage along the gel", 20., 200., 100.));
const SMALL: Slider<Nanometre> = Slider::new(
    1,
    Range::new("small molecule's radius", 1., 4., 2.).sym("r"),
);
const LARGE: Slider<Nanometre> = Slider::new(2, Range::new("large molecule's radius", 4., 10., 6.));
pub const GEL_PARAMS: &[Param] = &[VOLTS.param, SMALL.param, LARGE.param];
/// The gel's length; the charges each molecule carries; the liquid's viscosity.
pub const GEL_LENGTH: Q<Metre> = Q::new(0.1);
pub const GEL_CHARGES: f64 = 10.;
pub const GEL_VISCOSITY: Q<MilliPascalSecond> = Q::new(1.);
const UM: Q<Micrometre> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const SPEED: Q<MetrePerSecond> = Q::new(1.);

impl Gel {
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            small: Brownian::new(seed),
            large: Brownian::new(seed + 1),
            volts: VOLTS.start(),
            radii: (SMALL.start(), LARGE.start()),
            field: true,
            carried: 0,
        };
        g.load();
        g
    }
    /// Both kinds in the well, at rest.
    pub fn load(&mut self) {
        for (b, r) in [
            (&mut self.small, self.radii.0),
            (&mut self.large, self.radii.1),
        ] {
            b.kelvin = Q::new(298.);
            b.radius = r;
            b.viscosity = GEL_VISCOSITY;
            b.tau = SECOND;
            b.held = true;
            b.walk.limit = u64::MAX;
            b.walk.free = false;
            b.walk.rate = crate::rate!(120.);
            // Its step set from Stokes-Einstein for this radius (its kicks kept as they are),
            // and everything back at the start.
            b.tune();
            b.walk.poke();
        }
        self.carried = 0;
    }
    /// A molecule's drift: the field's pull over its drag. The field is the voltage's even
    /// fall along the gel (the potential's own law), the pull its charges times it; the drag
    /// at a metre a second is Stokes's (viscosity's own law), and grows with the speed.
    pub fn drift(&self, radius: Q<Nanometre>) -> Q<MetrePerSecond> {
        let field = field_of_drop(self.volts, GEL_LENGTH);
        let pull: Q<Newton> = (ELEMENTARY * GEL_CHARGES * field).to();
        let held = stokes_drag(GEL_VISCOSITY.to(), radius.to(), SPEED);
        SPEED * (pull / held).to::<Pure>().value()
    }
    /// The law worked apart, never through the calls the model makes: a molecule's drift
    /// q (V/L) / (6π η r).
    pub fn law(&self, radius: Q<Nanometre>) -> Q<MetrePerSecond> {
        let q = ELEMENTARY.value() * GEL_CHARGES;
        let e = self.volts.value() / GEL_LENGTH.value();
        SPEED * (q * e / (6. * PI * GEL_VISCOSITY.si() * radius.si()))
    }
    pub fn time(&self) -> Q<Second> {
        self.small.elapsed()
    }
    /// A band's middle and width along the gel.
    pub fn band(b: &Brownian) -> (Q<Micrometre>, Q<Micrometre>) {
        let n = b.walk.walkers.pos.len().max(1) as f64;
        let mean = b.walk.walkers.pos.iter().map(|p| p[0]).sum::<f64>() / n;
        let var = b
            .walk
            .walkers
            .pos
            .iter()
            .map(|p| (p[0] - mean).powi(2))
            .sum::<f64>()
            / n;
        (UM * mean, UM * var.sqrt())
    }
    /// The law: a band's width after this long, √(2Dt).
    pub fn width(b: &Brownian) -> Q<Micrometre> {
        let dt: Q<SquareMicrometre> = (b.d() * b.elapsed()).to();
        (dt * 2.).sqrt().to()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.small.step(dt);
        self.large.step(dt);
        // The field carries every molecule along for each step the diffusion took.
        let steps = self.small.walk.walkers.steps;
        let fresh = steps.saturating_sub(self.carried) as f64;
        self.carried = steps;
        if self.field && fresh > 0. {
            let um = |v: Q<MetrePerSecond>, b: &Brownian| {
                let gone: Q<Micrometre> = (v * b.step_time()).to();
                gone.value() * fresh
            };
            let (ds, dl) = (
                um(self.drift(self.radii.0), &self.small),
                um(self.drift(self.radii.1), &self.large),
            );
            for p in &mut self.small.walk.walkers.pos {
                p[0] += ds;
            }
            for p in &mut self.large.walk.walkers.pos {
                p[0] += dl;
            }
        }
    }
    /// How far a band drifting at `v` has gone by now, by the law.
    fn gone(&self, v: Q<MetrePerSecond>) -> Q<Millimetre> {
        (v * self.time()).to()
    }
}

impl Model for Gel {
    fn set(&mut self, values: &[f64]) {
        let (volts, a, b) = (VOLTS.read(values), SMALL.read(values), LARGE.read(values));
        if (a, b) != self.radii || volts != self.volts {
            self.volts = volts;
            self.radii = (a, b);
            self.load();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.field {
            self.field = on;
            self.load();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt);
        let end: Q<Micrometre> = (GEL_LENGTH * 0.92).to();
        if Self::band(&self.small).0 > end || self.time() > SECOND * 6000. {
            self.load();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (ms, ws) = Self::band(&self.small);
        let (ml, _) = Self::band(&self.large);
        let n = (self.small.walk.walkers.pos.len() as f64).sqrt();
        let (ls, ll) = (
            self.gone(self.law(self.radii.0)),
            self.gone(self.law(self.radii.1)),
        );
        let mm = |q: Q<Micrometre>| q.to::<Millimetre>();
        vec![
            Row::new("small band has gone", mm(ms))
                .against(ls)
                .spread(mm(Self::width(&self.small) / n))
                .row(),
            Row::new("large band has gone", mm(ml))
                .against(ll)
                .spread(mm(Self::width(&self.large) / n))
                .row(),
            Row::new("small band's width", ws)
                .against(Self::width(&self.small))
                .row(),
            Row::new("time", self.time()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The gel from its well at the top; the field pulls downward.
        let (x0, x1, top, bottom) = (0.55f32, 1.05f32, 0.14f32, 0.92f32);
        // The tank of buffer the gel lies in, an electrode at each end, wired to the supply.
        crate::kit::liquid(stage, [0.47, 0.1], [1.13, 0.96], ink::COOL, 0.2);
        crate::kit::glass(stage, [0.46, 0.08], [1.14, 0.97]);
        for (y, c) in [(0.11f32, ink::INK), (0.945, ink::HOT)] {
            stage.line([0.5, y], [1.1, y], 0.004, crate::kit::shade(c, 0.3), 1., 0.);
        }
        let volts = if self.field { self.volts.value() } else { 0. };
        stage.rect(
            [0.08, 0.4],
            [0.3, 0.6],
            0.012,
            crate::kit::shade(ink::MUTED, 0.6),
            1.,
            0.,
        );
        stage.rect([0.1, 0.43], [0.28, 0.5], 0.004, [0.08, 0.04, 0.03], 1., 0.);
        stage.tag(
            [0.19, 0.48],
            format!("{volts} V", volts = crate::short(volts)),
            ink::HOT,
            Anchor::Middle,
        );
        stage.tag([0.19, 0.57], "power supply", ink::MUTED, Anchor::Middle);
        stage.path(
            &[[0.12, 0.4], [0.12, 0.11], [0.5, 0.11]],
            0.003,
            ink::DIM,
            1.,
            0.,
        );
        stage.path(
            &[[0.26, 0.6], [0.26, 0.945], [0.5, 0.945]],
            0.003,
            ink::HOT,
            0.8,
            0.,
        );
        stage.rect([x0, top], [x1, bottom], 0.01, ink::INK, 0.14, 0.);
        stage.rect(
            [x0 + 0.15, top - 0.03],
            [x1 - 0.15, top + 0.01],
            0.004,
            ink::WALL,
            1.,
            0.,
        );
        let k = (bottom - top) / GEL_LENGTH.to::<Micrometre>().value() as f32;
        for (b, c) in [(&self.large, ink::WARM), (&self.small, ink::GREEN)] {
            for (i, p) in b.walk.walkers.pos.iter().enumerate().step_by(2) {
                // Across the lane each molecule keeps a place of its own.
                let x = x0 + 0.17 + 0.16 * ((i * 61) % 97) as f32 / 97.;
                let y = top + p[0] as f32 * k;
                if (top..bottom).contains(&y) {
                    stage.disc([x, y], 0.004, c, 0.9, 0.4);
                }
            }
        }
        for mm in (0..=100).step_by(25) {
            let y = top + mm as f32 * 1000. * k;
            stage.line([1.14, y], [1.16, y], 0.002, ink::MUTED, 0.8, 0.);
            stage.tag(
                [1.17, y + 0.012],
                format!("{mm} mm"),
                ink::DIM,
                Anchor::Start,
            );
        }
        stage.tag([x0 - 0.03, top + 0.012], "−", ink::COOL, Anchor::End);
        stage.tag([x0 - 0.03, bottom + 0.012], "+", ink::HOT, Anchor::End);
        if self.field {
            stage.arrow(
                [x0 - 0.05, 0.35],
                [x0 - 0.05, 0.7],
                0.003,
                ink::DIM,
                0.8,
                0.,
            );
        }
        for (k, (t, c)) in [
            ("green: the small kind", ink::GREEN),
            ("orange: the large", ink::WARM),
            ("each with ten charges", ink::MUTED),
        ]
        .into_iter()
        .enumerate()
        {
            stage.tag([0.06, 0.76 + 0.05 * k as f32], t, c, Anchor::Start);
        }
    }
    fn plot(&self) -> Plot {
        let span = self.time().max(SECOND * 60.);
        let t = span.value();
        let mm = |q: Q<Micrometre>| q.to::<Millimetre>().value();
        let (ms, ml) = (mm(Self::band(&self.small).0), mm(Self::band(&self.large).0));
        let law = |v: Q<MetrePerSecond>| (v * span).to::<Millimetre>().value();
        let (vs, vl) = (law(self.law(self.radii.0)), law(self.law(self.radii.1)));
        let now = self.time().value();
        Plot {
            x: Axis::new("time", 0., t).of::<crate::units::Second>(),
            y: Axis::new("gone along the gel", 0., vs.max(1.) * 1.15)
                .of::<crate::units::Millimetre>(),
            series: vec![
                Series::measured("small", Trace::Dots, vec![[now, ms]], ink::GREEN),
                Series::measured("large", Trace::Dots, vec![[now, ml]], ink::WARM),
                Series::theory("the law", Trace::Line, vec![[0., 0.], [t, vs]]),
                Series::theory("the law", Trace::Line, vec![[0., 0.], [t, vl]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.load();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let k = 0.78 / GEL_LENGTH.to::<Micrometre>().value() as f32;
        let at = |b: &Brownian| {
            let y = 0.14 + Self::band(b).0.value() as f32 * k;
            Some([0.68, y.clamp(0.14, 0.92)])
        };
        vec![at(&self.small), at(&self.large)]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("diffusion", &self.small), ("diffusion", &self.large)]
    }
    crate::inside!(small, large);
}

pub const GEL: Lens = Lens {
    scale: Some(-2),
    formula: Some("stokes-drag"),
    params: GEL_PARAMS,
    switches: &[Switch::term(
        "the field",
        &["small band has gone", "large band has gone"],
    )],
    inside: &[crate::Inside::new("diffusion", 0, &["small band's width"])],
    poke: Some("Load the well again"),
    ..super::spine::lens_of("gel", "5C", |seed| Box::new(Gel::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A gel loaded again owes nothing of the last run's step: 0.9 of a step, the push, then
    /// 0.15 of one: no step.
    #[test]
    fn a_gel_loaded_again_owes_no_part_of_a_step() {
        let mut g = Gel::new(1);
        let rate = g.small.walk.rate.per();
        g.step(crate::Dt::new(0.9 / rate).unwrap());
        g.poke();
        g.step(crate::Dt::new(0.15 / rate).unwrap());
        assert_eq!(g.small.walk.walkers.steps, 0);
    }
    #[test]
    fn bands_drift_at_the_pull_over_the_drag_and_spread_as_diffusion_says() {
        let mut g = Gel::new(5);
        for _ in 0..600 {
            g.advance(crate::dt!(1. / 60.));
        }
        let t = g.time().value();
        assert!(t > 500.);
        let (ms, ws) = Gel::band(&g.small);
        let (ms, ws, ml) = (ms.value(), ws.value(), Gel::band(&g.large).0.value());
        let um = |r: f64| g.drift(Q::new(r)).value() * 1e6;
        let width = Gel::width(&g.small).value();
        let n = (g.small.walk.walkers.pos.len() as f64).sqrt();
        assert!((ms - um(2.) * t).abs() < 4. * width / n, "{ms}");
        assert!((ws / width - 1.).abs() < 0.1, "{ws}");
        assert!((ms / ml - 3.).abs() < 0.05, "{}", ms / ml);
        // Worked apart: q E / (6π η r) = 10 e (100 V / 0.1 m) / (6π 1 mPa s 2 nm), µm/s.
        let apart = 10. * 1.602_176_634e-19 * 1000. / (6. * PI * 1e-3 * 2e-9) * 1e6;
        assert!((um(2.) - apart).abs() < 1e-6 * apart, "{} {apart}", um(2.));
        assert!((g.law(Q::new(2.)).value() * 1e6 - apart).abs() < 1e-6 * apart);
        assert!((apart - 42.5).abs() < 0.5, "{apart}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_supply_reads_the_models_voltage_and_none_without_the_field() {
        let mut g = Gel::new(2);
        let mut stage = Stage::default();
        g.draw(&mut stage);
        assert!(
            stage
                .tags
                .iter()
                .any(|t| t.text == format!("{} V", crate::short(g.volts.value())))
        );
        g.switch(0, false);
        let mut stage = Stage::default();
        g.draw(&mut stage);
        assert!(stage.tags.iter().any(|t| t.text == "0 V"));
    }
}
