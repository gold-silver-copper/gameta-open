//! How fine a lens can see, made of its formulas: two small lights a distance s apart, L away,
//! seen through a round opening of width D on a lens of focal length f. The lens brings each
//! light to a point of its image plane, x/f the angle it came at; the round opening spreads
//! each into rings, the square of 2·J₁(u)/u with u = (πD/λ)·(x/f − θ) and
//! J₁(u) = (1/π)·∫₀^π cos(τ − u·sin τ) dτ: the opening's light summed over it. The first dark
//! ring is where J₁ is first nothing, an angle 1.22·λ/D from the middle: two lights closer
//! than that run together.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::fourier_pde::transform_of;
use crate::math::number::squared;
use crate::math::trigonometry::{cos, cosine, sine};
use crate::math::vector_calculus::over_disc;
use crate::phys::optics::{lens_power, spread_of};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const APART: Slider<Millimetre> = Slider::new(0, Range::new("lights apart", 4., 40., 13.));
const OPENING: Slider<Millimetre> = Slider::new(1, Range::new("opening", 2., 10., 5.));
const WAVELENGTH: Slider<Nanometre> = Slider::new(2, Range::new("wavelength", 400., 700., 550.));

pub const RESOLUTION_PARAMS: &[Param] = &[APART.param, OPENING.param, WAVELENGTH.param];

/// How far the lights are, m; the lens's focal length, m; the image plane looked along, µm
/// either side of the middle.
const AWAY: f64 = 100.;
const FOCAL: f64 = 1.;
const WIDE: f64 = 400.;

/// The letters of the form, each with the unit it is read in.
const S: Letter<Millimetre> = Letter::new("s");
const D: Letter<Millimetre> = Letter::new("D");
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const L: Letter<Metre> = Letter::new("L");
const F: Letter<Metre> = Letter::new("f");
const ANGLE: Letter<Pure> = Letter::new("x/f");
const SPREAD: Letter<Pure> = Letter::new("πD/λ");
const THETA: Letter<Pure> = Letter::new("θ = s/2L");
const J1: Letter<Pure> = Letter::new("J₁(u₁)");
const J2: Letter<Pure> = Letter::new("J₁(u₂)");
const U1: Letter<Pure> = Letter::new("u₁");
const U2: Letter<Pure> = Letter::new("u₂");
const TWO: Letter<Pure> = Letter::new("I₂");
const ONE: Letter<Pure> = Letter::new("I₁");
const I: Letter<Pure> = Letter::new("I");
const LEAST: Letter<Radian> = Letter::new("θ");

/// J₁(u) by its power series, Σ (−1)ᵏ (u/2)^(2k+1)/(k!(k+1)!).
pub fn bessel_j1(u: f64) -> f64 {
    let half = u / 2.;
    let mut term = half;
    let mut sum = term;
    for k in 1..60 {
        term *= -half * half / (k as f64 * (k + 1) as f64);
        sum += term;
    }
    sum
}

/// The brightness of a round opening's image at `u`, of its middle's: (2·J₁(u)/u)².
pub fn airy(u: f64) -> f64 {
    if u.abs() < 1e-9 {
        1.
    } else {
        (2. * bessel_j1(u) / u).powi(2)
    }
}

/// Rayleigh's least angle for an opening `d` at `lambda`: 1.22·λ/D, as where it falls on the
/// image plane, µm.
pub fn rayleigh(d: Q<Millimetre>, lambda: Q<Nanometre>) -> Q<Micrometre> {
    (Q::<Metre>::new(FOCAL) * (lambda / d).to::<Pure>() * 1.22).to()
}

/// A micrometre on the image plane, and a light's middle's brightness: the units a place
/// and a brightness are read in.
const MICROMETRE: Q<Micrometre> = Q::new(1.);
const MIDDLE: Q<Pure> = Q::new(1.);

/// u = (πD/λ)(x/f ∓ θ), each light's (2J₁(u)/u)², and their sum.
pub fn resolution_form() -> Form {
    let b = Build::<Second>::new();
    let s = b.slider(APART, S);
    let d = b.slider(OPENING, D);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let away = b.constant_as(AWAY, L);
    let f = b.constant_as(FOCAL, F);
    let x = b.axis::<Micrometre>(0);
    let tau = b.axis::<Pure>(1);
    // The lens brings each direction to a point: x·P, its power by a thin lens's own law.
    let power = b.constant::<Dioptre>(lens_power(Q::new(FOCAL)).value(), "P");
    b.hush(power);
    let _ = f;
    let angle = b.named(b.mul(x, power), ANGLE);
    // The opening's half turn for each sine of the angle, π·D/λ (a slit's own law).
    let spread = b.named(spread_of(&b, d, lambda), SPREAD);
    // mm over m: a thousandth; half of it each side.
    let theta = b.named(
        b.mul(b.number(0.5), b.mul(s / away, b.convert(1e-3))),
        THETA,
    );
    let edge = b.number(1e-9);
    let (zero, top) = (b.number(0.), b.number(PI));
    // J₁(u) = (1/π)∫₀^π cos(τ − u·sin τ) dτ: the cosine and sine by their own laws, the
    // area by the integral's; each light's brightness, (2J₁(u)/u)², by power's.
    let ring = |u| {
        let sn = sine(&b, tau);
        let inner = cosine(&b, tau - b.mul(u, sn));
        let area = area_under(&b, inner, tau, zero, top);
        let j1 = b.mul(b.number(1. / PI), area);
        // (2J₁(u) + ε)/(u + ε): 1 at the middle, as 2J₁(u)/u comes to there.
        let bright = squared(
            &b,
            b.sum(&[b.mul(b.number(2.), j1), edge]) / b.sum(&[u, edge]),
        );
        (j1, bright, [sn, inner, area, bright])
    };
    let u1 = b.named(b.mul(spread, angle - theta), U1);
    let u2 = b.named(b.mul(spread, b.sum(&[angle, theta])), U2);
    let (j1, first, parts1) = ring(u1);
    b.named(j1, J1);
    let first = b.named(first, ONE);
    let (j2, second, parts2) = ring(u2);
    // Each part one switch for both lights, and one card: the first light's sine, cosine and
    // area stand for the second's.
    for (k, (n, of)) in parts2.into_iter().zip(parts1).enumerate() {
        b.join(n, of);
        if k < 3 {
            b.hush(n);
        }
    }
    b.named(j2, J2);
    b.hush(j2);
    let second = b.named(second, TWO);
    let i = b.named(b.sum(&[first, second]), I);
    // Rayleigh's least angle apart, θ = 1.22 λ/D (nm over mm: a millionth).
    b.named(
        b.mul(b.number(1.22), b.mul(lambda / d, b.convert(1e-6))),
        LEAST,
    );
    b.root(i);
    b.finish()
}

/// Where the first light's image is, µm.
fn image_of_first(run: &Run) -> f64 {
    run.get_param(APART.index) * 1e-3 / AWAY / 2. * FOCAL * 1e6
}

/// The first light's brightness at `x` µm, of its middle's.
fn first_at(run: &Run, x: f64) -> f64 {
    run.form
        .named(ONE.name)
        .map_or(0., |i| run.value_at(i, [x, 0., 0.]))
}

/// The first dark ring of the first light: where its brightness first stops falling, going out
/// from its middle (as far as three times the plane's half), µm from the middle.
fn first_dark(run: &Run) -> Option<f64> {
    let c = image_of_first(run);
    let step = 0.5;
    let at = |i: usize| first_at(run, c + i as f64 * step);
    let (mut a, mut b) = (at(0), at(1));
    for i in 1..(3. * WIDE / step) as usize {
        let next = at(i + 1);
        if b <= a && b < next {
            let bend = a - 2. * b + next;
            let off = if bend.abs() > 1e-15 {
                0.5 * (a - next) / bend
            } else {
                0.
            };
            return Some((i as f64 + off) * step);
        }
        (a, b) = (b, next);
    }
    None
}

/// The brightness between the two images, of the brighter of their middles'.
fn dip(run: &Run) -> f64 {
    let c = image_of_first(run);
    let at = |x: f64| run.value_at(run.form.root, [x, 0., 0.]);
    at(0.) / at(c).max(at(-c)).max(1e-12)
}

/// The same by the law: from J₁'s series.
fn dip_law(run: &Run) -> f64 {
    let (d, lambda) = (
        run.get_param(OPENING.index),
        run.get_param(WAVELENGTH.index),
    );
    let k = PI * d * 1e-3 / (lambda * 1e-9);
    let theta = run.get_param(APART.index) * 1e-3 / AWAY / 2.;
    let middle = 2. * airy(k * theta);
    let peak = 1. + airy(2. * k * theta);
    middle / peak
}

/// The cards are read at the middle of the first light's image.
fn after(run: &mut Run) {
    run.here = [image_of_first(run), 0., 0.];
}

/// The opening's light at `x` µm from the first light's middle, two ways: the round opening
/// added up over it in rings and spokes (a change of coordinates, its own law), and as the
/// Fourier transform of its width at each height across it (the transform's own law); each
/// over the opening's area, squared.
fn opening_at(run: &Run, x: f64) -> (f64, f64) {
    let (d, lambda) = (
        run.slider(OPENING).to::<Metre>().value(),
        run.slider(WAVELENGTH).to::<Metre>().value(),
    );
    let radius = d / 2.;
    let k = std::f64::consts::TAU / lambda * (x * 1e-6 / FOCAL);
    let whole = PI * radius * radius;
    let rings = over_disc(|r, th| cos(k * r * cos(th)), radius, 48) / whole;
    let [across, _] = transform_of(
        |y| 2. * (radius * radius - y * y).max(0.).sqrt(),
        -radius,
        radius,
        k,
        128,
    );
    (rings * rings, (across / whole).powi(2))
}

fn rows(run: &Run) -> Vec<Observable> {
    // The laws read the sliders, not the form.
    let d = run.slider(OPENING);
    let lambda = run.slider(WAVELENGTH);
    let least = rayleigh(d, lambda);
    let apart = 2. * image_of_first(run);
    // Halfway to the first dark ring, its brightness by the form and by the opening itself.
    let off = 0.5 * least.value();
    let here = first_at(run, image_of_first(run) + off);
    let (rings, transform) = opening_at(run, off);
    vec![
        Row::new("halfway out, the opening summed round", MIDDLE * rings)
            .against(MIDDLE * here)
            .row(),
        Row::new("halfway out, the opening's transform", MIDDLE * transform)
            .against(MIDDLE * here)
            .row(),
        Row::new(
            "first dark ring, from a light's middle",
            MICROMETRE * first_dark(run).unwrap_or(0.),
        )
        .against(least)
        .row(),
        Row::new("brightness between, of a middle's", MIDDLE * dip(run))
            .against(MIDDLE * dip_law(run))
            .row(),
        Row::new(
            "images apart, of Rayleigh's least",
            MIDDLE * (apart / least.value()),
        )
        .row(),
    ]
}

/// The stage: the lights, the lens, the image plane.
const LIGHTS_X: f32 = 0.12;
const LENS_X: f32 = 0.55;
const IMAGE_X: f32 = 1.2;
const MID_Y: f32 = 0.5;
const PER_UM: f32 = 0.18 / WIDE as f32;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let c = image_of_first(run) as f32 * PER_UM;
    algebra::places(
        run,
        &[
            S.at([LIGHTS_X - 0.05, MID_Y]),
            L.at([(LIGHTS_X + LENS_X) / 2., MID_Y + 0.08]),
            D.at([LENS_X, MID_Y - 0.2]),
            LAMBDA.at([LIGHTS_X, MID_Y + 0.15]),
            F.at([(LENS_X + IMAGE_X) / 2., MID_Y + 0.12]),
            ANGLE.at([(LENS_X + IMAGE_X) / 2., MID_Y - 0.12]),
            SPREAD.at([LENS_X, MID_Y + 0.2]),
            THETA.at([(LIGHTS_X + LENS_X) / 2., MID_Y - 0.08]),
            J1.at([IMAGE_X + 0.12, MID_Y - c - 0.06]),
            ONE.at([IMAGE_X + 0.12, MID_Y - c]),
            U1.at([IMAGE_X - 0.08, MID_Y - c]),
            U2.at([IMAGE_X - 0.08, MID_Y + c]),
            TWO.at([IMAGE_X + 0.12, MID_Y + c]),
            I.at([IMAGE_X + 0.25, MID_Y]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Two lights at the left, their light through the lens's opening to the image plane, where
    // the form's brightness is drawn across it, a bar for each place looked at.
    let colour = super::wavelength_color(run.get_param(WAVELENGTH.index));
    let c = image_of_first(run) as f32 * PER_UM;
    let open = 0.02 + 0.012 * run.get_param(OPENING.index) as f32;
    for sign in [1f32, -1.] {
        let light = [LIGHTS_X, MID_Y - sign * (0.02 + 0.4 * c)];
        kit::ball(stage, light, 0.012, colour, 0.8);
        let image = [IMAGE_X, MID_Y - sign * c];
        for edge in [-open, open] {
            stage.line(
                light,
                [LENS_X, MID_Y + edge],
                kit::pen::HAIR,
                colour,
                0.35,
                0.,
            );
            stage.line(
                [LENS_X, MID_Y + edge],
                image,
                kit::pen::HAIR,
                colour,
                0.35,
                0.,
            );
        }
    }
    stage.line(
        [LENS_X, MID_Y - 0.16],
        [LENS_X, MID_Y - open],
        kit::pen::BOLD,
        ink::WALL,
        1.,
        0.,
    );
    stage.line(
        [LENS_X, MID_Y + open],
        [LENS_X, MID_Y + 0.16],
        kit::pen::BOLD,
        ink::WALL,
        1.,
        0.,
    );
    stage.line(
        [LENS_X, MID_Y - open],
        [LENS_X, MID_Y + open],
        kit::pen::FINE,
        ink::COOL,
        0.8,
        0.3,
    );
    let looks = 240;
    let peak = run
        .value_at(run.form.root, [image_of_first(run), 0., 0.])
        .max(1e-12);
    for k in 0..=looks {
        let x = -WIDE + 2. * WIDE * k as f64 / looks as f64;
        let b = (run.value_at(run.form.root, [x, 0., 0.]) / peak).clamp(0., 1.) as f32;
        let y = MID_Y - x as f32 * PER_UM;
        stage.line(
            [IMAGE_X, y],
            [IMAGE_X + 0.1 * b + 0.004, y],
            kit::pen::FINE,
            colour,
            0.15 + 0.8 * b,
            b,
        );
    }
    stage.tag(
        [IMAGE_X + 0.05, MID_Y + 0.22],
        format!("{} µm across", crate::short(2. * WIDE)),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    // The brightness along the image plane, and by the law (J₁'s series).
    let (d, lambda) = (
        run.get_param(OPENING.index),
        run.get_param(WAVELENGTH.index),
    );
    let k = PI * d * 1e-3 / (lambda * 1e-9);
    let theta = run.get_param(APART.index) * 1e-3 / AWAY / 2.;
    let law = move |x: Q<Micrometre>| {
        let a = x.value() * 1e-6 / FOCAL;
        MIDDLE * (airy(k * (a - theta)) + airy(k * (a + theta)))
    };
    let looks = 400;
    Graph::<Micrometre, Pure>::new(
        Axis::new("across the image", -WIDE, WIDE),
        Axis::new("brightness, of a middle's", 0., 2.1),
    )
    .law(law)
    .measured(
        "the image",
        Trace::Line,
        (0..=looks).map(|i| {
            let x = -WIDE + 2. * WIDE * i as f64 / looks as f64;
            (
                MICROMETRE * x,
                MIDDLE * run.value_at(run.form.root, [x, 0., 0.]),
            )
        }),
        ink::GOLD,
    )
    .done()
}

pub static RESOLUTION_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(resolution_form, rows, draw, plot, places)
};

pub const RESOLUTION: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("rayleigh-criterion"),
    params: RESOLUTION_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("resolution", "4D", |_| {
        Box::new(Algebra::new(&RESOLUTION_SPEC, RESOLUTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&RESOLUTION_SPEC, RESOLUTION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn the_first_dark_ring_is_1_22_lambda_over_d_and_the_dip_follows_j1() {
        // J₁'s series against its known values: J₁(1) = 0.440051, J₁(3.8317) = 0.
        assert!((bessel_j1(1.) - 0.440_050_585_7).abs() < 1e-9);
        assert!(bessel_j1(3.831_705_97).abs() < 1e-8);
        for v in [[13., 5., 550.], [40., 2., 700.], [4., 10., 400.]] {
            let a = run(&v, None);
            // The first zero of J₁, 3.8317, as an angle: 3.8317/π·λ/D, on the image plane.
            let want = 3.831_705_97 / PI * v[2] * 1e-9 / (v[1] * 1e-3) * FOCAL * 1e6;
            let dark = first_dark(&a.run).unwrap_or(0.);
            assert!((dark / want - 1.).abs() < 2e-3, "{v:?}: {dark} {want}");
            assert!((dip(&a.run) / dip_law(&a.run) - 1.).abs() < 2e-3, "{v:?}");
        }
        // At Rayleigh's separation the brightness between is 0.735 of a middle's.
        let lambda: f64 = 550.;
        let d: f64 = 5.;
        let s = 1.2197 * lambda * 1e-9 / (d * 1e-3) * AWAY * 1e3;
        let a = run(&[s, d, lambda], None);
        assert!((dip(&a.run) - 0.735).abs() < 0.005, "{}", dip(&a.run));
    }

    #[test]
    fn without_the_lens_the_opening_or_the_transform_a_row_breaks() {
        let v = [13., 5., 550.];
        let name = "first dark ring, from a light's middle";
        assert!(off(&run(&v, None), name) < 3e-3);
        // Marks in order: x/f, πD/λ, J₁.
        for i in 0..3 {
            assert!(off(&run(&v, Some(i)), name) > 0.5, "{i}");
        }
    }
}
