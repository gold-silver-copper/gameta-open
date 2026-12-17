use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::kit::Graph;
use crate::math::calculus::area_of;
use crate::math::fourier_pde::transform_of;
use crate::math::linear::{components, sum_of_arrows};
use crate::math::number::power_of;
use crate::math::trigonometry::{arcsine, cos, sin};
use crate::math::{Arrows, arrows};
use crate::phys::optics::{wavelet, wavelet_turns};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Light through one slit: every part of the slit sends a wave, and at each place on the
/// screen their turning vectors are added head to tail.
#[derive(Clone)]
pub struct SingleSlit {
    /// The waves from across the slit, at the probe.
    pub sum: Algebra,
    pub width: Q<Micrometre>,
    pub wavelength: Q<Nanometre>,
    /// The probe's angle from straight on.
    pub probe: Q<Degree>,
    pub many: bool,
    pub clock: Q<Second>,
    /// The picture's table of brightness and the width, wavelength and waves it was made for.
    table: (Q<Micrometre>, Q<Nanometre>, bool, Vec<f64>),
}

/// The sliders, each in its unit.
const WIDTH: Slider<Micrometre> = Slider::new(0, Range::new("slit's width", 1., 20., 5.).sym("a"));
const WAVELENGTH: Slider<Nanometre> =
    Slider::new(1, Range::new("wavelength", 400., 700., 550.).sym("λ"));
const PROBE: Slider<Degree> = Slider::new(2, Range::new("probe's angle", -15., 15., 3.).sym("θ"));

/// The middle's brightness, and a degree: the units a brightness and an angle are read in.
const MIDDLE: Q<Pure> = Q::new(1.);
const DEGREE: Q<Degree> = Q::new(1.);

const SLIT_PARAMS: &[Param] = &[WIDTH.param, WAVELENGTH.param, PROBE.param];

/// The first dark place past one slit of width `a`: a sin θ = λ (none when λ ≥ a).
pub fn first_dark(a: Q<Micrometre>, lambda: Q<Nanometre>) -> Option<Q<Degree>> {
    let s: Q<Pure> = (lambda / a).to();
    (s.value() < 1.).then(|| Q::<Radian>::from_si(s.value().asin()).to())
}
type Ld = <Metre as crate::units::Unit>::D;

/// A slit's own law, as a part of another lens's form: half the turns across an opening `a`
/// wide for each sine of the angle it is seen at, π·a/λ, its far edge's wavelet against its
/// near edge's (Huygens' principle), halved, marked there as this lens.
pub fn spread_of<'b>(
    b: &'b crate::algebra::Build<Second>,
    a: crate::algebra::N<'b, Ld>,
    lambda: crate::algebra::N<'b, Ld>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.entry("single-slit", || {
        let half = wavelet(b, a, lambda) / b.number(2.);
        b.mark(half, "the opening's half turn", 0., Some("single-slit"));
        half
    })
}

/// [`spread_of`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<Second>::new();
    spread_of(
        &b,
        b.constant::<Metre>(5e-6, "a"),
        b.constant::<Metre>(5.5e-7, "λ"),
    );
    b.finish()
}

/// How many places across the slit send a wave.
pub const SOURCES: usize = 24;

impl SingleSlit {
    pub(crate) fn new() -> Self {
        let mut s = Self {
            sum: arrows(crate::units::Measure::PURE),
            width: WIDTH.start(),
            wavelength: WAVELENGTH.start(),
            probe: PROBE.start(),
            many: true,
            clock: Q::new(0.),
            table: (Q::new(0.), Q::new(0.), false, Vec::new()),
        };
        s.read();
        s.tabulate();
        s
    }
    /// Half the phase across the whole slit at this angle: the turns the far edge's wavelet
    /// has made more than the near edge's, its path a·sin θ (Huygens' principle), halved:
    /// π a sin θ / λ.
    pub fn half_phase(&self, degrees: f64) -> f64 {
        let path = self.width.to::<Metre>().value() * sin(degrees.to_radians());
        wavelet_turns(path, self.wavelength.to::<Metre>().value()) / 2.
    }
    /// The brightness at an angle, as a share of the middle's: the waves added, squared.
    pub fn brightness(&self, degrees: f64) -> f64 {
        let n = if self.many { SOURCES } else { 1 };
        let b = self.half_phase(degrees);
        // Each part's wave an arrow (the vector's own law), added head to tail (the vector
        // sum's), its length squared (power's).
        let arrows: Vec<[f64; 2]> = (0..n)
            .map(|j| components(1., 2. * b * (j as f64 + 0.5) / n as f64))
            .collect();
        let [x, y] = sum_of_arrows(&arrows);
        (power_of(x, 2) + power_of(y, 2)) / (n * n) as f64
    }
    /// The angle, degrees, of the direction from the slit through stage point `p`, as the
    /// picture draws angles (±15° at the screen's ends).
    pub fn angle_at(&self, p: [f32; 2]) -> f64 {
        let along = f64::from(p[0] - 0.25).max(1e-6) / 1.05;
        -f64::from(p[1] - 0.5) / 0.42 * 15. / along
    }
    /// The law: (sin β / β)², β = π a sin θ / λ.
    pub fn law(&self, degrees: f64) -> f64 {
        let b = self.half_phase(degrees);
        if b.abs() < 1e-9 {
            1.
        } else {
            (b.sin() / b).powi(2)
        }
    }
    /// The law's first dark place: sin θ = λ / a, degrees (none if the slit is narrower than a wave).
    pub fn law_dark(&self) -> Option<Q<Degree>> {
        first_dark(self.width, self.wavelength)
    }
    /// The first dark place found by walking out from the middle, degrees.
    pub fn dark(&self) -> Option<f64> {
        let mut last = self.brightness(0.);
        let mut a = 0.02;
        while a < 60. {
            let b = self.brightness(a);
            if b > last && last < 0.02 {
                return Some(a - 0.02);
            }
            last = b;
            a += 0.02;
        }
        None
    }
    /// The waves at the probe, head to tail; they turn slowly together, as light's do.
    pub fn read(&mut self) {
        let n = if self.many { SOURCES } else { 1 };
        let b = self.half_phase(self.probe.value());
        // Turning at 0.6 rad a second.
        let turn = self.clock.value() * 0.6;
        let vectors: Vec<[f64; 2]> = (0..n)
            .map(|j| components(1. / n as f64, turn + 2. * b * (j as f64 + 0.5) / n as f64))
            .collect();
        // The law's sum: sin β/β long (its brightness's root), turned to the middle wave's way.
        let shrunk = if b.abs() > 1e-9 { sin(b) / b } else { 1. };
        self.sum.show(vectors, Some(components(shrunk, turn + b)));
    }
    /// The model's brightness at even steps of sin θ from −1 to 1, for the picture: every
    /// direction past the slit reads it from here instead of adding the waves again.
    pub fn tabulate(&mut self) {
        if !self.tabulated() {
            self.table = (
                self.width,
                self.wavelength,
                self.many,
                self.brightness_table(),
            );
        }
    }
    pub fn tabulated(&self) -> bool {
        let (w, l, m, _) = &self.table;
        *w == self.width && *l == self.wavelength && *m == self.many
    }
    pub fn brightness_table(&self) -> Vec<f64> {
        (0..=TABLE)
            .map(|i| {
                let s = (-1. + 2. * i as f64 / TABLE as f64).clamp(-1., 1.);
                self.brightness(arcsine(s).to_degrees())
            })
            .collect()
    }
}

/// Steps of sin θ in the picture's table of brightness.
const TABLE: usize = 4096;

/// The brightness at `degrees` from a [`SingleSlit::brightness_table`], between its steps
/// in a straight line.
pub fn looked_up(table: &[f64], degrees: f64) -> f64 {
    let x = (degrees.to_radians().sin() + 1.) / 2. * TABLE as f64;
    let i = (x.floor().max(0.) as usize).min(TABLE - 1);
    let f = x - i as f64;
    let at = |k: usize| table.get(k).copied().unwrap_or(0.);
    at(i) * (1. - f) + at(i + 1) * f
}

impl Model for SingleSlit {
    fn set(&mut self, values: &[f64]) {
        self.width = WIDTH.read(values);
        self.wavelength = WAVELENGTH.read(values);
        self.probe = PROBE.read(values);
        self.read();
        self.tabulate();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.many = on;
            self.read();
            self.tabulate();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.clock = self.clock + Q::<Second>::from_si(dt.at_most(0.1).s());
        self.read();
    }
    fn observables(&self) -> Vec<Observable> {
        // The brightness at the probe is the held sum's: the waves added head to tail, its
        // length squared.
        let [x, y] = self.sum.sum();
        let mut out = vec![
            Row::new(
                "brightness at the probe",
                MIDDLE * (power_of(x, 2) + power_of(y, 2)),
            )
            .against(MIDDLE * self.law(self.probe.value()))
            .row(),
        ];
        if let Some(law) = self.law_dark() {
            // None found walking out: the dark place is past the side, at 90°.
            let d = DEGREE * self.dark().unwrap_or(90.);
            out.push(Row::new("first dark place", d).against(law).row());
        }
        let across: Q<Pure> = (self.width / self.wavelength).to();
        out.push(Row::new("slit, in wavelengths", across).row());
        // The slit's waves added as a whole, every bit of its width at once: the area under
        // each part (the integral's own law), and the slit's Fourier transform (its own law),
        // each over the width, squared.
        let (a, l) = (
            self.width.to::<Metre>().value(),
            self.wavelength.to::<Metre>().value(),
        );
        let k = std::f64::consts::TAU * sin(self.probe.to::<Radian>().value()) / l;
        let re = area_of(|x| cos(k * x), -a / 2., a / 2., 64) / a;
        let im = area_of(|x| sin(k * x), -a / 2., a / 2., 64) / a;
        let [fr, fi] = transform_of(|_| 1., -a / 2., a / 2., k, 64);
        let law = MIDDLE * self.law(self.probe.value());
        out.push(
            Row::new(
                "brightness there, the waves added up",
                MIDDLE * (re * re + im * im),
            )
            .against(law)
            .row(),
        );
        out.push(
            Row::new(
                "brightness there, the slit's transform",
                MIDDLE * ((fr * fr + fi * fi) / (a * a)),
            )
            .against(law)
            .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A lamp's light on a wall with one slit; past it, the light going out in each
        // direction as bright as the waves from across the slit add up to there (the angles
        // drawn as on the screen); the screen at the right with the same brightness.
        let color = crate::phys::wavelength_color(self.wavelength.value());
        let y = |deg: f64| 0.5 - 0.42 * (deg / 15.) as f32;
        kit::ball(stage, [0.08, 0.5], 0.026, color, 1.1);
        kit::Beam {
            from: [0.1, 0.5],
            to: [0.25, 0.5],
            width: 0.04,
            strength: 0.8,
            color,
        }
        .draw(stage);
        let field = kit::Field {
            min: [0.26, 0.12],
            max: [1.3, 0.95],
            cell: [0.01, 0.004],
            color,
            low: None,
        };
        let fresh;
        let table = if self.tabulated() {
            &self.table.3
        } else {
            fresh = self.brightness_table();
            &fresh
        };
        field.draw_merged(stage, 0.01, |p| {
            // Four places down the cell, averaged: near the slit the lobes are finer than a cell.
            let b: f64 = (0..4)
                .map(|j| {
                    let q = [p[0], p[1] + (j as f32 - 1.5) * 0.001];
                    // No light goes back past the wall's plane.
                    let a = self.angle_at(q);
                    if a.abs() < 90. {
                        looked_up(table, a)
                    } else {
                        0.
                    }
                })
                .sum::<f64>()
                / 4.;
            let fade = ((p[0] - 0.25) / 0.4).clamp(0., 1.);
            0.9 * (b as f32).sqrt() * (0.15 + 0.85 * fade * fade)
        });
        let gap = (0.01 + 0.004 * self.width.value()) as f32;
        kit::block(stage, [0.242, 0.12], [0.258, 0.5 - gap], ink::DIM, 0.);
        kit::block(stage, [0.242, 0.5 + gap], [0.258, 0.95], ink::DIM, 0.);
        kit::readout(
            stage,
            [0.25, 0.985],
            format!("{} µm wide", crate::short(self.width.value())),
            ink::MUTED,
        );
        stage.rect([1.3, 0.12], [1.312, 0.95], 0.002, ink::WALL, 1., 0.);
        for i in 0..=150 {
            let deg = -15. + 30. * f64::from(i) / 150.;
            let b = self.brightness(deg) as f32;
            stage.line(
                [1.32, y(deg)],
                [1.32 + 0.2 * b + 0.002, y(deg)],
                0.0016,
                color,
                0.25 + 0.75 * b.sqrt(),
                0.6 * b,
            );
        }
        stage.ring(
            [1.306, y(self.probe.value())],
            0.018,
            0.003,
            ink::INK,
            1.,
            0.5,
        );
        stage.tag(
            [0.3, 0.08],
            "drag the probe along the screen",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let added = (0..=240).map(|i| {
            let a = -15. + 30. * f64::from(i) / 240.;
            (DEGREE * a, MIDDLE * self.brightness(a))
        });
        let mut plot = Graph::<Degree, Pure>::new(
            Axis::new("angle", -15., 15.),
            Axis::new("brightness", 0., 1.05),
        )
        .measured("waves added", Trace::Line, added, ink::GREEN)
        .measured(
            "waves added",
            Trace::Dots,
            [(self.probe, MIDDLE * self.brightness(self.probe.value()))],
            ink::GREEN,
        )
        .law(|a| MIDDLE * self.law(a.value()))
        .done();
        plot.y = plot.y.word("of the middle's");
        plot
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[0] > 1.1).then(|| (2, f64::from((0.5 - at[1]) / 0.42) * 15.))
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.3, 0.5 - 0.42 * (self.probe.value() / 15.) as f32])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("vector-sum", &self.sum)]
    }
    crate::inside!(sum);
}

pub const SINGLE_SLIT: Lens = Lens {
    scale: Some(-6),
    params: SLIT_PARAMS,
    switches: &[Switch::part(
        "waves from all across the slit",
        "vector-sum",
        &["brightness at the probe", "first dark place"],
    )],
    offer: Some(offered),
    ..crate::phys::spine::lens_of("single-slit", "4D", |_| Box::new(SingleSlit::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waves_from_across_a_slit_add_to_the_slits_pattern() {
        let s = SingleSlit::new();
        for a in [0., 2., 5., 9., 13.] {
            assert!((s.brightness(a) - s.law(a)).abs() < 0.004, "{a}");
        }
        let (dark, law) = (
            s.dark().unwrap_or(f64::NAN),
            s.law_dark().map_or(f64::NAN, Q::value),
        );
        assert!((law - (0.55f64 / 5.).asin().to_degrees()).abs() < 1e-9);
        assert!((dark / law - 1.).abs() < 0.01, "{dark} {law}");
        // The waves at the probe, head to tail, end where the law says.
        let (sum, want) = (s.sum.sum(), s.sum.expected().unwrap_or([f64::NAN; 2]));
        assert!((sum[0] - want[0]).abs() < 0.01 && (sum[1] - want[1]).abs() < 0.01);
        let mut one = SingleSlit::new();
        one.switch(0, false);
        assert!(one.dark().is_none() && (one.brightness(9.) - 1.).abs() < 1e-9);
    }
    #[test]
    fn the_pictures_brightness_is_the_models_in_every_direction() {
        for (w, l) in [(5., 550.), (20., 400.), (1., 700.)] {
            let mut s = SingleSlit::new();
            s.set(&[w, l, 3.]);
            assert!(s.tabulated());
            let table = &s.table.3;
            for i in 0..2000 {
                let deg = -400. + 0.4 * f64::from(i);
                let miss = (looked_up(table, deg) - s.brightness(deg)).abs();
                assert!(miss < 0.01, "{w} µm {l} nm at {deg}°: {miss}");
            }
        }
    }
}
