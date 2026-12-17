//! The diffraction grating, made of its formulas: N slits a distance d apart, each sending
//! light of wavelength λ; seen at an angle θ each slit's light is a turn φ = 2π·d·sin θ/λ
//! further along than the last's, and the N waves add as N turning arrows,
//! Σ_{k<N} e^(i·k·φ). Where φ is a whole number of turns they line up, N times one slit's
//! height and N² its brightness: the bright lines d·sin θ = mλ. Between them the arrows close
//! up, the first time when Nφ is a whole turn.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::summed;
use crate::math::number::squared;
use crate::math::series::geometric_sum_complex;
use crate::math::trigonometry::{sine, turned};
use crate::phys::optics::pair_of;
use crate::units::count::Slits;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const SLITS: Slider<Slits> = Slider::new(0, Range::new("slits", 2., 16., 6.).whole());
const SPACING: Slider<Micrometre> = Slider::new(1, Range::new("slits apart", 1., 5., 2.));
const WAVELENGTH: Slider<Nanometre> = Slider::new(2, Range::new("wavelength", 400., 700., 550.));

pub const GRATING_PARAMS: &[Param] = &[SLITS.param, SPACING.param, WAVELENGTH.param];

/// The angles looked along, degrees, and how many.
const WIDEST: f64 = 80.;
const LOOKS: usize = 2000;

/// A degree, and one slit's (or all in step's) brightness: the units an angle and a
/// brightness are read in.
const DEGREE: Q<Degree> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// The letters of the form, each with the unit it is read in.
const N: Letter<Slits> = Letter::new("N");
const D: Letter<Micrometre> = Letter::new("d");
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const PHI: Letter<Pure> = Letter::new("φ");
const SIN: Letter<Pure> = Letter::new("sin θ");
const FIRST: Letter<Pure> = Letter::new("λ/d");
const COS_SUM: Letter<Pure> = Letter::new("Σ cos kφ");
const SIN_SUM: Letter<Pure> = Letter::new("Σ sin kφ");
const RE: Letter<Pure> = Letter::new("Re");
const IM: Letter<Pure> = Letter::new("Im");
const MORE: Letter<Pure> = Letter::new("slits past two");
const PAIR_RE: Letter<Pure> = Letter::new("1 + cos φ");
const ANGLE: Letter<Degree> = Letter::new("θ");
const ORDER: Letter<Pure> = Letter::new("m");
const PAIR_IM: Letter<Pure> = Letter::new("sin φ");
const I: Letter<Pure> = Letter::new("I");

/// The angle of the `m`-th bright line, degrees: sin θ = mλ/d (none past 90°).
pub fn bright_line(m: f64, d: Q<Micrometre>, lambda: Q<Nanometre>) -> Option<Q<Degree>> {
    let s = m * (lambda / d).to::<Pure>().value();
    (s.abs() <= 1.).then(|| Q::<Radian>::from_si(s.asin()).to())
}

type Ld = <Metre as Unit>::D;

/// The sine of the first bright line's angle, λ/d: where the next slit's light is one whole
/// wave further on.
fn first_sine<'b, T: Unit>(b: &'b Build<T>, lambda: N<'b, Ld>, d: N<'b, Ld>) -> N<'b, One> {
    b.named(lambda / d, FIRST)
}

/// The grating's own law, as a part of another lens's form: the sine of its first bright
/// line, sin θ = λ/d, for the wavelength `lambda` and the slits `d` apart, marked there as
/// this lens.
pub fn bright_sine<'b, T: Unit>(b: &'b Build<T>, lambda: N<'b, Ld>, d: N<'b, Ld>) -> N<'b, One> {
    b.entry("grating", || {
        let s = first_sine(b, lambda, d);
        b.mark(s, "the first bright line's sine", 0., Some("grating"));
        s
    })
}

/// [`bright_sine`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    bright_sine(
        &b,
        b.constant::<Nanometre>(550., "λ"),
        b.constant::<Micrometre>(2., "d"),
    );
    b.finish()
}

/// φ = 2π·sin θ/(λ/d); I = |Σ_{k<N} e^(ikφ)|², the arrows' sum's square, one slit's 1.
pub fn grating_form() -> Form {
    let b = Build::<Second>::new();
    let count = b.slider(SLITS, N);
    let d = b.slider(SPACING, D);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let theta = b.named(b.axis::<Degree>(0), ANGLE);
    // Degrees as radians; micrometres over nanometres, a thousand.
    let s = b.named(
        sine(&b, b.mul(theta, b.convert(std::f64::consts::PI / 180.))),
        SIN,
    );
    let first = first_sine(&b, lambda, d);
    let phi = b.named(b.mul(b.number(TAU), s) / first, PHI);
    // The order of the line at θ, m = d·sin θ/λ: a whole number where the arrows line up.
    b.named(s / first, ORDER);
    // The first two slits' arrows added: a double slit (its law, two waves made one).
    let one = b.number(1.);
    let (pair_re, pair_im) = pair_of(&b, one, b.number(0.), one, phi);
    let pair_re = b.named(pair_re, PAIR_RE);
    let pair_im = b.named(pair_im, PAIR_IM);
    let (mut re, mut im) = (vec![pair_re], vec![pair_im]);
    // Each slit past two, the (k + 1)-th, a turn (k + 1)·φ on: e^(i(k+1)φ), turned k + 1 times
    // (the roots of unity's law), the N − 2 of them added (the sum's own law).
    let k = b.index();
    let (c, sn) = turned(&b, k + one, phi);
    let past_two = count - b.number(2.);
    let more_re = b.named(summed(&b, past_two, c), COS_SUM);
    let more_im = b.named(summed(&b, past_two, sn), SIN_SUM);
    b.join(more_im, more_re);
    b.hush(more_re);
    b.hush(more_im);
    let more = b.constant_as(1., MORE);
    b.term(more, "the slits past two");
    re.push(b.mul(more, more_re));
    im.push(b.mul(more, more_im));
    let (re, im) = (b.named(b.sum(&re), RE), b.named(b.sum(&im), IM));
    let (re2, im2) = (squared(&b, re), squared(&b, im));
    b.join(im2, re2);
    let i = b.named(b.sum(&[re2, im2]), I);
    b.root(i);
    b.finish()
}

/// The brightness at `theta` degrees, of one slit's.
fn bright(run: &Run, theta: f64) -> f64 {
    run.value_at(run.form.root, [theta, 0., 0.])
}

/// The first bright line past the middle, (angle, brightness): the first top higher than
/// half the brightest, set at the parabola's top through it and its neighbours; and the
/// first dark angle past it, the bottom of the dip that follows.
fn first_line(run: &Run) -> Option<(f64, f64, f64)> {
    let step = WIDEST / LOOKS as f64;
    let ys: Vec<f64> = (0..=LOOKS).map(|i| bright(run, i as f64 * step)).collect();
    let most = ys.iter().copied().fold(0., f64::max);
    let top = |i: usize| -> Option<(f64, f64)> {
        let (a, b, c) = (*ys.get(i - 1)?, *ys.get(i)?, *ys.get(i + 1)?);
        let bend = a - 2. * b + c;
        let off = if bend.abs() > 1e-12 {
            0.5 * (a - c) / bend
        } else {
            0.
        };
        Some(((i as f64 + off) * step, b - 0.25 * (a - c) * off))
    };
    // Past the middle's own line: from where it has first fallen below half.
    let from = ys.iter().position(|y| *y < 0.5 * most)?;
    // Each sample with its two neighbours, by the middle one's place.
    let threes = || ys.windows(3).enumerate().map(|(i, w)| (i + 1, w));
    let peak = threes()
        .skip(from.saturating_sub(1))
        .find(|(_, w)| matches!(w, [a, b, c] if *b > 0.5 * most && b >= a && b >= c))?
        .0;
    let (at, height) = top(peak)?;
    let dip = threes()
        .skip(peak)
        .find(|(_, w)| matches!(w, [a, b, c] if b <= a && b <= c))?
        .0;
    let (dark, _) = top(dip)?;
    Some((at, height, dark))
}

/// The cards are read along the first bright line (or straight ahead when none is found).
fn after(run: &mut Run) {
    let at = first_line(run).map_or(0., |(at, _, _)| at);
    run.here = [at, 0., 0.];
}

fn rows(run: &Run) -> Vec<Observable> {
    // The laws read the sliders, not the form.
    let n = run.get_param(SLITS.index).round();
    let d = run.slider(SPACING);
    let lambda = run.slider(WAVELENGTH);
    let (at, height, dark) = first_line(run).unwrap_or((0., 0., 0.));
    let mut out = Vec::new();
    if let Some(law) = bright_line(1., d, lambda) {
        out.push(
            Row::new("first bright line at", DEGREE * at)
                .against(law)
                .row(),
        );
    }
    out.push(
        Row::new("its brightness, of one slit's", ONE * height)
            .against(ONE * (n * n))
            .row(),
    );
    if let Some(law) = bright_line(1. + 1. / n, d, lambda) {
        out.push(Row::new("dark again at", DEGREE * dark).against(law).row());
    }
    // The N slits' arrows halfway from the bright line to the dark, all at once: the
    // geometric series of the turn e^(iφ), its sum's size squared, against the form's
    // brightness there.
    let half = (at + dark) / 2.;
    let phi = TAU * half.to_radians().sin() / (lambda / d).to::<Pure>().value();
    let [x, y] = geometric_sum_complex([phi.cos(), phi.sin()], n as usize);
    out.push(
        Row::new(
            "halfway to dark, the geometric sum's",
            ONE * (x * x + y * y),
        )
        .against(ONE * bright(run, half))
        .row(),
    );
    // Past the line found by half a slit's step in sin θ, λ/(2Nd) (where the turn φ is), each
    // slit's arrow π/N past the last: the form's brightness there. Apart: sin²(Nφ/2)/sin²(φ/2)
    // at φ = π/N, 1/sin²(π/2N).
    let mid = at.to_radians().sin() + (lambda / d).to::<Pure>().value() / (2. * n);
    if dark > at && mid < 1. {
        let mid = mid.asin().to_degrees();
        out.push(
            Row::new(
                "halfway to dark in the sine, of one slit's",
                ONE * bright(run, mid),
            )
            .against(ONE / (std::f64::consts::PI / (2. * n)).sin().powi(2))
            .row(),
        );
    }
    out
}

/// The grating and the screen on the stage.
const GRATING_X: f32 = 0.3;
const SCREEN_X: f32 = 1.35;
const MIDDLE_Y: f32 = 0.5;

/// Where light leaving at `theta` degrees meets the screen.
fn on_screen(theta: f64) -> [f32; 2] {
    let reach = SCREEN_X - GRATING_X;
    let y = MIDDLE_Y - reach * (theta.to_radians().tan() as f32).clamp(-1.2, 1.2) * 0.17;
    [SCREEN_X, y]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (at, _, _) = first_line(run).unwrap_or((20., 0., 0.));
    let at_screen = on_screen(at);
    // A part's card, by what it is: the slits' turns by the grating, the squares by the screen.
    let part = |what: &str, q: [f32; 2]| {
        let is = |n: &algebra::Node| n.part.is_some_and(|p| p.name == what && p.with.is_none());
        run.form.nodes.iter().position(is).map(|i| (i, q))
    };
    let parts = [
        part("turned k times", [GRATING_X + 0.1, MIDDLE_Y + 0.3]),
        part("multiplied by itself", [at_screen[0] - 0.18, at_screen[1]]),
    ];
    let named = algebra::places(
        run,
        &[
            N.at([GRATING_X, MIDDLE_Y + 0.2]),
            D.at([GRATING_X - 0.06, MIDDLE_Y]),
            LAMBDA.at([0.1, MIDDLE_Y - 0.08]),
            PHI.at([
                (GRATING_X + SCREEN_X) / 2.,
                (MIDDLE_Y + at_screen[1]) / 2. - 0.04,
            ]),
            MORE.at([GRATING_X + 0.06, MIDDLE_Y + 0.16]),
            SIN.at([
                (GRATING_X + SCREEN_X) / 2.,
                (MIDDLE_Y + at_screen[1]) / 2. + 0.04,
            ]),
            FIRST.at([GRATING_X + 0.04, MIDDLE_Y - 0.15]),
            RE.at([at_screen[0] - 0.1, at_screen[1] - 0.04]),
            IM.at([at_screen[0] - 0.1, at_screen[1] + 0.04]),
            I.at([at_screen[0] - 0.06, at_screen[1]]),
        ],
    );
    parts.into_iter().flatten().chain(named).collect()
}

fn draw(run: &Run, stage: &mut Stage) {
    // Light from the left on the grating, its slits drawn as many as set; on the screen the
    // brightness the form gives at each angle; rays to the first bright lines each side.
    let n = run.get_param(SLITS.index).round() as usize;
    let lambda = run.get_param(WAVELENGTH.index);
    let colour = super::wavelength_color(lambda);
    stage.line(
        [0.05, MIDDLE_Y],
        [GRATING_X, MIDDLE_Y],
        kit::pen::LINE,
        colour,
        0.8,
        0.4,
    );
    let gap = 0.2 / n.max(1) as f32;
    stage.rect(
        [GRATING_X - 0.01, MIDDLE_Y - 0.13],
        [GRATING_X + 0.01, MIDDLE_Y + 0.13],
        0.,
        ink::WALL,
        1.,
        0.,
    );
    for k in 0..n {
        let y = MIDDLE_Y - 0.1 + (k as f32 + 0.5) * gap;
        stage.rect(
            [GRATING_X - 0.012, y - gap * 0.15],
            [GRATING_X + 0.012, y + gap * 0.15],
            0.,
            colour,
            0.9,
            0.3,
        );
    }
    let most = (n * n).max(1) as f64;
    let steps = 300;
    for i in 0..steps {
        let theta = -60. + 120. * i as f64 / steps as f64;
        let b = (bright(run, theta) / most).clamp(0., 1.) as f32;
        let p = on_screen(theta);
        stage.line(
            [p[0], p[1]],
            [p[0] + 0.06, p[1]],
            kit::pen::LINE,
            colour,
            0.08 + 0.9 * b,
            b,
        );
    }
    stage.line(
        [SCREEN_X, MIDDLE_Y - 0.22],
        [SCREEN_X, MIDDLE_Y + 0.22],
        kit::pen::HAIR,
        ink::DIM,
        1.,
        0.,
    );
    if let Some((at, _, _)) = first_line(run) {
        for sign in [1., -1.] {
            let p = on_screen(sign * at);
            stage.line([GRATING_X, MIDDLE_Y], p, kit::pen::HAIR, colour, 0.7, 0.2);
        }
        stage.tag(
            [on_screen(at)[0] + 0.08, on_screen(at)[1]],
            format!("{at}°", at = crate::short(at)),
            colour,
            Anchor::Start,
        );
    }
}

fn plot(run: &Run) -> Plot {
    // The brightness against the angle, and where d·sin θ = mλ puts the lines.
    let n = run.get_param(SLITS.index).round();
    let d = run.slider(SPACING);
    let lambda = run.slider(WAVELENGTH);
    let looks = 1200;
    let mut plot = Graph::<Degree, Pure>::new(
        Axis::new("angle", -WIDEST, WIDEST),
        Axis::new("brightness, of one slit's", 0., n * n * 1.1),
    )
    .measured(
        "the slits",
        Trace::Line,
        (0..=looks).map(|i| {
            let theta = -WIDEST + 2. * WIDEST * i as f64 / looks as f64;
            (DEGREE * theta, ONE * bright(run, theta))
        }),
        ink::GOLD,
    )
    .done();
    let lines: Vec<[f64; 2]> = (-6..=6)
        .filter_map(|m| bright_line(f64::from(m), d, lambda))
        .filter(|a| a.value().abs() <= WIDEST)
        .map(|a| [a.value(), n * n])
        .collect();
    plot.series
        .push(Series::theory("d sin θ = mλ", Trace::Dots, lines));
    plot
}

pub static GRATING_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(grating_form, rows, draw, plot, places)
};

pub const GRATING: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("grating"),
    params: GRATING_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("grating", "4D", |_| {
        Box::new(Algebra::new(&GRATING_SPEC, GRATING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&GRATING_SPEC, GRATING_PARAMS);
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
    fn the_lines_stand_where_d_sin_theta_is_m_lambda_n_squared_bright() {
        for v in [[6., 2., 550.], [2., 1.6, 700.], [16., 5., 400.]] {
            let a = run(&v, None);
            // Closed forms: sin θ₁ = λ/d, the first dark beyond at sin θ = λ/d·(1 + 1/N), and
            // the sum of N arrows in line N, its square N².
            let s = v[2] / (1000. * v[1]);
            let (at, height, dark) = first_line(&a.run).unwrap_or((0., 0., 0.));
            assert!((at - s.asin().to_degrees()).abs() < 0.01, "{v:?}: {at}");
            assert!(
                (height / (v[0] * v[0]) - 1.).abs() < 5e-3,
                "{v:?}: {height}"
            );
            assert!(
                (dark - (s * (1. + 1. / v[0])).asin().to_degrees()).abs() < 0.03,
                "{v:?}: {dark}"
            );
            // The geometric series: |Σ e^(ikφ)|² = sin²(Nφ/2)/sin²(φ/2).
            let theta = 7.3f64;
            let phi = TAU * 1000. * v[1] / v[2] * theta.to_radians().sin();
            let want = ((v[0] * phi / 2.).sin() / (phi / 2.).sin()).powi(2);
            assert!(
                (bright(&a.run, theta) - want).abs() < 1e-9 * want.max(1.),
                "{v:?}"
            );
        }
    }

    #[test]
    fn without_the_turn_the_first_pair_or_the_slits_past_two_a_row_breaks() {
        let v = [6., 2., 550.];
        assert!(off(&run(&v, None), "first bright line at") < 1e-3);
        // Marks in order: φ, the first two slits (a double slit), the slits past two.
        assert!(off(&run(&v, Some(0)), "first bright line at") > 0.5);
        assert!(off(&run(&v, Some(1)), "its brightness, of one slit's") > 0.5);
        assert!(off(&run(&v, Some(2)), "its brightness, of one slit's") > 0.5);
    }
}
