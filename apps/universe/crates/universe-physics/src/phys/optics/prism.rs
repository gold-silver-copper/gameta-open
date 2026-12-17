//! A prism, made of its formulas: glass whose index falls with the wavelength,
//! n = a + b/λ² (Cauchy's two terms, here a crown glass's), bends a ray at each face by
//! Snell's law. In at θ₁: sin θ₂ = sin θ₁/n; across the glass the ray meets the second face
//! at θ₃ = A − θ₂; out at sin θ₄ = n·sin θ₃. It is turned through δ = θ₁ + θ₄ − A, more for
//! violet than for red: the colours part.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{square_root, squared};
use crate::math::trigonometry::{angle_to, sine};
use crate::phys::constants::LIGHT;
use crate::phys::optics::bent_sine;
use crate::phys::waves::wave_speeds;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const APEX: Slider<Degree> = Slider::new(0, Range::new("prism's angle", 30., 60., 60.));
const INCIDENCE: Slider<Degree> = Slider::new(1, Range::new("ray comes in at", 40., 80., 50.));
const WAVELENGTH: Slider<Nanometre> = Slider::new(2, Range::new("wavelength", 400., 700., 450.));

pub const PRISM_PARAMS: &[Param] = &[APEX.param, INCIDENCE.param, WAVELENGTH.param];

/// Cauchy's two terms for a crown glass: a, and b in nm²; the red the colours are measured
/// from, nm.
const CAUCHY_A: f64 = 1.5046;
const CAUCHY_B: f64 = 4200.;
const RED: f64 = 700.;

/// The letters of the form, each with the unit it is read in.
const A: Letter<Degree> = Letter::new("A");
const T1: Letter<Degree> = Letter::new("θ₁");
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const B: Letter<Nanometre> = Letter::new("√b");
const FALLING: Letter<Pure> = Letter::new("b/λ²");
const N: Letter<Pure> = Letter::new("n");
const T2: Letter<Degree> = Letter::new("θ₂");
const T3: Letter<Degree> = Letter::new("θ₃");
const T4: Letter<Degree> = Letter::new("θ₄");
const DELTA: Letter<Degree> = Letter::new("δ");
const SPREAD: Letter<Degree> = Letter::new("δ − δ(700 nm)");

/// The glass's index at `lambda`: a + b/λ².
pub fn crown_index(lambda: Q<Nanometre>) -> f64 {
    CAUCHY_A + CAUCHY_B / lambda.value().powi(2)
}

/// The turn of a ray through a prism of angle `apex` and index `n`, in at `theta1`, degrees.
pub fn prism_turn(apex: Q<Degree>, theta1: Q<Degree>, n: f64) -> Q<Degree> {
    let (a, t1) = (apex.to::<Radian>().value(), theta1.to::<Radian>().value());
    let t2 = (t1.sin() / n).asin();
    let t4 = (n * (a - t2).sin()).asin();
    Q::<Radian>::from_si(t1 + t4 - a).to()
}

/// A ray through one face, from index `from` to `to`, at `at` (radians) from the normal: its
/// sine (the sine's own law), bent by Snell's law (refraction's), and the angle back from the
/// bent sine s, as the angle of (√(1 − s²), s) (power, roots, the inverse tangent); the
/// angle out and each part's node.
fn face<'b>(
    b: &'b Build<Second>,
    from: N<'b, One>,
    to: N<'b, One>,
    at: N<'b, One>,
) -> (N<'b, One>, [N<'b, One>; 5]) {
    let s = sine(b, at);
    let t = bent_sine(b, from, to, s);
    let sq = squared(b, t);
    let c = square_root(b, b.number(1.) - sq);
    let out = angle_to(b, t, c);
    (out, [s, t, sq, c, out])
}

/// n = a + b/λ²; θ₂ = asin(sin θ₁/n); θ₃ = A − θ₂; θ₄ = asin(n·sin θ₃); δ = θ₁ + θ₄ − A; and
/// the same for 700 nm.
pub fn prism_form() -> Form {
    let b = Build::<Second>::new();
    let apex = b.slider(APEX, A);
    let theta1 = b.slider(INCIDENCE, T1);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let root_b = b.constant_as(CAUCHY_B.sqrt(), B);
    let fall = squared(&b, root_b / lambda);
    let falling = b.named(fall, FALLING);
    let n = b.named(b.sum(&[b.number(CAUCHY_A), falling]), N);
    let air = b.number(1.);
    // Degrees as radians and back.
    let rad = std::f64::consts::PI / 180.;
    let to_rad = |d| b.mul(d, b.convert(rad));
    let to_deg = |r| b.mul(r, b.convert(1. / rad));
    let t1 = to_rad(theta1);
    let (in2, first) = face(&b, air, n, t1);
    let t2 = b.named(to_deg(in2), T2);
    let t3 = b.named(apex - t2, T3);
    let (out4, second) = face(&b, n, air, to_rad(t3));
    let t4 = b.named(to_deg(out4), T4);
    let delta = b.named(b.sum(&[theta1, t4]) - apex, DELTA);
    // The same ray in red.
    let red_falling = squared(&b, root_b / b.constant::<Nanometre>(RED, "red"));
    let n_red = b.sum(&[b.number(CAUCHY_A), red_falling]);
    let (r2, third) = face(&b, air, n_red, t1);
    let (r4, fourth) = face(&b, n_red, air, to_rad(apex) - r2);
    let red_delta = b.sum(&[t1, r4]) - to_rad(apex);
    let spread = b.named(delta - to_deg(red_delta), SPREAD);
    // Each part one switch, however many faces it works at.
    b.join(red_falling, fall);
    for nodes in [second, third, fourth] {
        for (n, of) in nodes.into_iter().zip(first) {
            b.join(n, of);
            b.hush(n);
        }
    }
    b.hush(red_falling);
    for n in first.into_iter().skip(2) {
        b.hush(n);
    }
    b.root(spread);
    b.finish()
}

/// The crests' speed in the glass at the wavelength `lambda`, by dispersion's own law.
fn crest_speed(lambda: Q<Nanometre>) -> Q<MegametrePerSecond> {
    let k = std::f64::consts::TAU / lambda.to::<Metre>().value();
    let rate = |k: f64| {
        let wavelength = Q::<Metre>::from_si(std::f64::consts::TAU / k).to::<Nanometre>();
        LIGHT.value() * k / crown_index(wavelength)
    };
    let [crests, _] = wave_speeds(rate, k);
    Q::<MetrePerSecond>::from_si(crests).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The laws read the sliders, not the form.
    let apex = run.slider(APEX);
    let t1 = run.slider(INCIDENCE);
    let lambda = run.slider(WAVELENGTH);
    let n = crown_index(lambda);
    let red = prism_turn(apex, t1, crown_index(Q::new(RED)));
    vec![
        Row::new("turned through", run.q(DELTA))
            .against(prism_turn(apex, t1, n))
            .row(),
        Row::new("more than red, by", run.q(SPREAD))
            .against(prism_turn(apex, t1, n) - red)
            .row(),
        Row::new("index of the glass", run.q(N)).row(),
        // The light's crests in the glass, ω/k of a light whose ω(k) is c·k over the glass's
        // index at its wavelength 2π/k (dispersion's own law), against c/n.
        Row::new("light's speed in the glass", crest_speed(lambda))
            .against((LIGHT / n).to())
            .row(),
    ]
}

/// The prism on the stage: its apex, its height, where the ray meets the first face.
const TOP: [f32; 2] = [0.75, 0.18];
const HEIGHT: f32 = 0.62;

/// A direction on the stage at `deg` degrees from the stage's x axis (y up).
fn dir(deg: f64) -> [f32; 2] {
    let r = deg.to_radians();
    [r.cos() as f32, -r.sin() as f32]
}

fn add(p: [f32; 2], d: [f32; 2], k: f32) -> [f32; 2] {
    [p[0] + k * d[0], p[1] + k * d[1]]
}

/// The lower corners, and the two faces' outward normals' angles (degrees from the stage's x
/// axis, y up), for an apex angle `a` degrees.
fn faces(a: f64) -> ([f32; 2], [f32; 2], f64, f64) {
    let half = (a / 2.).to_radians() as f32;
    let side = HEIGHT / half.cos();
    let left = [TOP[0] - side * half.sin(), TOP[1] + HEIGHT];
    let right = [TOP[0] + side * half.sin(), TOP[1] + HEIGHT];
    (left, right, 180. - a / 2., a / 2.)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.q(A).value();
    let (left, right, _, _) = faces(a);
    let first = [(TOP[0] + left[0]) / 2., (TOP[1] + left[1]) / 2.];
    let second = [(TOP[0] + right[0]) / 2., (TOP[1] + right[1]) / 2.];
    algebra::places(
        run,
        &[
            A.at([TOP[0], TOP[1] + 0.08]),
            T1.at([first[0] - 0.12, first[1]]),
            LAMBDA.at([0.1, first[1] - 0.1]),
            B.at([TOP[0] - 0.05, TOP[1] + HEIGHT - 0.05]),
            FALLING.at([TOP[0], TOP[1] + HEIGHT - 0.12]),
            N.at([TOP[0], TOP[1] + HEIGHT * 0.6]),
            T2.at([first[0] + 0.08, first[1] + 0.03]),
            T3.at([second[0] - 0.08, second[1] + 0.03]),
            T4.at([second[0] + 0.12, second[1]]),
            DELTA.at([1.35, 0.6]),
            SPREAD.at([1.35, 0.7]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The prism, the ray in from the left, across the glass and out, each leg along the angles
    // the form gives, coloured as its wavelength; the red ray's way out faint beside it.
    let a = run.q(A).value();
    let (left, right, n1, n2) = faces(a);
    let glass = [TOP, right, left, TOP];
    for w in glass.windows(2) {
        if let [p, q] = w {
            stage.line(*p, *q, kit::pen::FINE, ink::COOL, 0.9, 0.2);
        }
    }
    let colour = super::wavelength_color(run.q(LAMBDA).value());
    let first = [(TOP[0] + left[0]) / 2., (TOP[1] + left[1]) / 2.];
    // In: θ₁ from the first face's inward normal, n1 + 180°, the ray coming up from below.
    let inward = n1 - 180.;
    let t1 = run.q(T1).value();
    let d_in = dir(inward + t1);
    stage.line(
        add(first, d_in, -0.45),
        first,
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.3,
    );
    // Across: θ₂ from the same normal.
    let t2 = run.q(T2).value();
    let d_across = dir(inward + t2);
    // Where it meets the second face: along d_across until the line TOP–right.
    let (p, r) = (first, d_across);
    let (q, s) = (TOP, [right[0] - TOP[0], right[1] - TOP[1]]);
    let cross = r[0] * s[1] - r[1] * s[0];
    let k = if cross.abs() > 1e-6 {
        ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / cross
    } else {
        0.3
    };
    let second = add(first, d_across, k.clamp(0., 1.));
    stage.line(first, second, kit::pen::LINE, colour, 0.9, 0.3);
    // Out: θ₄ from the second face's outward normal, on the side away from the apex.
    let t4 = run.q(T4).value();
    stage.line(
        second,
        add(second, dir(n2 - t4), 0.6),
        kit::pen::LINE,
        colour,
        0.95,
        0.5,
    );
    stage.tag(
        add(second, dir(n2 - t4), 0.62),
        format!("δ {}°", crate::short(run.q(DELTA).value())),
        colour,
        Anchor::Start,
    );
    let red = run.q(DELTA).value() - run.q(SPREAD).value();
    let red_out = t4 - (run.q(DELTA).value() - red);
    stage.line(
        second,
        add(second, dir(n2 - red_out), 0.6),
        kit::pen::HAIR,
        super::wavelength_color(RED),
        0.6,
        0.,
    );
    kit::note(
        stage,
        format!(
            "n {} at {} nm",
            crate::short(run.q(N).value()),
            crate::short(run.q(LAMBDA).value())
        ),
    );
}

fn plot(run: &Run) -> Plot {
    // The turn against the wavelength, by the law, and the ray now.
    let apex = run.slider(APEX);
    let t1 = run.slider(INCIDENCE);
    let law = move |l: Q<Nanometre>| prism_turn(apex, t1, crown_index(l));
    let (lo, hi) = (law(Q::new(700.)).value(), law(Q::new(400.)).value());
    let pad = 0.1 * (hi - lo).max(0.1);
    Graph::<Nanometre, Degree>::new(
        Axis::new("wavelength", 400., 700.),
        Axis::new("turned through", lo - pad, hi + pad),
    )
    .law(law)
    .measured(
        "the ray",
        Trace::Dots,
        [(run.q(LAMBDA), run.q(DELTA))],
        ink::GOLD,
    )
    .done()
}

pub static PRISM_SPEC: Spec = Spec::new(prism_form, rows, draw, plot, places);

pub const PRISM: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: PRISM_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("prism", "4D", |_| {
        Box::new(Algebra::new(&PRISM_SPEC, PRISM_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    use std::f64::consts::PI;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&PRISM_SPEC, PRISM_PARAMS);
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
    fn the_turn_is_snells_at_both_faces_and_violet_turns_most() {
        for v in [[60., 50., 450.], [30., 80., 700.], [45., 40., 400.]] {
            let a = run(&v, None);
            // Worked apart: n, then Snell twice.
            let n = 1.5046 + 4200. / (v[2] * v[2]);
            let (ap, t1) = (v[0] * PI / 180., v[1] * PI / 180.);
            let t2 = (t1.sin() / n).asin();
            let t4 = (n * (ap - t2).sin()).asin();
            let delta = (t1 + t4 - ap) * 180. / PI;
            assert!((a.run.q(DELTA).value() - delta).abs() < 1e-9, "{v:?}");
            assert!((a.run.q(N).value() - n).abs() < 1e-12);
            let red = prism_turn(Q::new(v[0]), Q::new(v[1]), 1.5046 + 4200. / 490_000.).value();
            assert!((a.run.q(SPREAD).value() - (delta - red)).abs() < 1e-9);
            assert!(delta - red >= -1e-12);
        }
        // At the least turn the ray crosses the prism level: n = sin((A + δ)/2)/sin(A/2).
        let n = crown_index(Q::new(550.));
        let a = 60f64.to_radians();
        let least = (0..4000)
            .map(|i| prism_turn(Q::new(60.), Q::new(40. + i as f64 * 0.01), n).value())
            .fold(f64::MAX, f64::min)
            .to_radians();
        assert!((((a + least) / 2.).sin() / (a / 2.).sin() - n).abs() < 1e-4);
    }

    #[test]
    fn without_the_bending_or_the_falling_index_a_row_breaks() {
        let v = [60., 50., 450.];
        assert!(off(&run(&v, None), "turned through") < 1e-9);
        // Parts in order: λ's square, the sine, Snell's bending.
        assert!(off(&run(&v, Some(0)), "more than red, by") > 0.5);
        assert!(off(&run(&v, Some(2)), "turned through") > 0.5);
    }
}
