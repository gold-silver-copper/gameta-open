use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::{power_slope, tangent_zero};
use crate::math::number::{at_x, formed, to_the_real};
use crate::math::{counted, finite, pure};
use crate::units::count::Steps;
use crate::units::{Dimension, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const NUMBER: Slider<Pure> = Slider::new(0, Range::new("the number", 0.5, 10., 2.).sym("a"));
const WHICH_ROOT: Slider<Pure> =
    Slider::new(1, Range::new("which root", 2., 4., 2.).whole().sym("m"));
const FIRST_GUESS: Slider<Pure> = Slider::new(2, Range::new("first guess", 0.5, 4., 3.).sym("x₀"));

pub(crate) const NEWTON_PARAMS: &[Param] = &[NUMBER.param, WHICH_ROOT.param, FIRST_GUESS.param];

const G_X: Letter<Pure> = Letter::new("g(x)");
const ROOT: Letter<Pure> = Letter::new("root");
const X_M: Letter<Pure> = Letter::new("x^m");
const X: Letter<Pure> = Letter::new("x");

/// Steps the picture shows, one every 0.7 s.
const SHOWN: usize = 6;

/// Newton's method as a form: the m-th root of a is where g(x) = xᵐ − a crosses zero; from a
/// guess, the tangent line there (the linearization) crosses zero at the next guess,
/// x − g(x)/g′(x), each step about squaring the miss.
pub fn newton_method_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(NUMBER, Letter::new("a"));
    let m = b.slider(WHICH_ROOT, Letter::new("m"));
    let x0 = b.slider(FIRST_GUESS, Letter::new("x₀"));
    let x = b.named(b.axis::<Pure>(0), X);
    let xm = b.named(to_the_real(&b, x, m), X_M);
    let g = b.named(xm - a, G_X);
    b.named(newton_steps(&b, g, x, x0), ROOT);
    // The same steps one by one: each guess where the tangent line at the last one (the
    // linearization's own law) crosses zero, its slope m·xᵐ⁻¹ by the power rule.
    let k = b.constant::<Pure>(0., "tangents k");
    let xk = b.prev(Letter::<Pure>::new("x(k)"));
    let xkm = to_the_real(&b, xk, m);
    b.join(xkm, xm);
    let gk = xkm - a;
    let next = tangent_zero(&b, gk, power_slope(&b, xk, m), xk);
    b.name::<Pure>(b.iterate(k, next, x0), "guess after k tangents");
    b.name::<Pure>(b.iterate(b.number(1.), next, x0), "guess after one tangent");
    b.root(g);
    b.finish()
}

/// A root of `g` in `x` (an axis of the form) by Newton's steps from `start`.
fn newton_steps<'b, T: Unit, D: Dimension, X: Dimension>(
    b: &'b Build<T>,
    g: N<'b, D>,
    x: N<'b, X>,
    start: N<'b, X>,
) -> N<'b, X> {
    b.newton(g, x, start, None)
}

fn g_at(run: &Run, x: f64) -> f64 {
    at_x(run, "g(x)", x)
}

/// Each guess the root node takes: (x, g(x), g′(x)).
fn steps(run: &Run) -> Vec<[f64; 3]> {
    run.form
        .named("root")
        .map_or(Vec::new(), |i| run.solve_steps(i))
}

fn shown_now(run: &Run) -> usize {
    ((run.t() / 0.7).floor().max(0.) as usize).min(SHOWN)
}

fn newton_after(run: &mut Run) {
    let k = shown_now(run);
    if (run.get("tangents k") - k as f64).abs() > 0.5 {
        run.set_const("tangents k", k as f64);
    }
    let x = steps(run)
        .get(k)
        .map_or(run.slider(FIRST_GUESS).value(), |s| s[0]);
    run.here = [x, 0., 0.];
}

/// Worked out apart: the root a^(1/m), and the miss's shrink e_{k+1}/e_k² → g″/(2g′) =
/// (m − 1)/(2r) there.
pub(crate) fn newton_law(a: f64, m: f64) -> (f64, f64) {
    let r = a.powf(1. / m);
    (r, (m - 1.) / (2. * r))
}

fn newton_rows(run: &Run) -> Vec<Observable> {
    let (a, m) = (run.slider(NUMBER).value(), run.slider(WHICH_ROOT).value());
    let (r, shrink) = newton_law(a, m);
    let root = finite(run.get("root"));
    let st = steps(run);
    let misses: Vec<f64> = st.iter().map(|s| finite((s[0] - root).abs())).collect();
    // The guess after the steps shown so far, worked out apart.
    let k = shown_now(run);
    let apart = (0..k).fold(run.slider(FIRST_GUESS).value(), |x, _| {
        x - (x.powf(m) - a) / (m * x.powf(m - 1.))
    });
    // Where the first tangent crosses zero, worked apart: x₀ − (x₀ᵐ − a)/(m·x₀ᵐ⁻¹).
    let x0 = run.slider(FIRST_GUESS).value();
    let one = x0 - (x0.powf(m) - a) / (m * x0.powf(m - 1.));
    let mut out = vec![
        Row::new("root", pure(root)).against(pure(r)).row(),
        Row::new(
            "the guess after one tangent",
            pure(finite(run.get("guess after one tangent"))),
        )
        .against(pure(one))
        .row(),
        Row::new(
            "the guess after k tangents",
            pure(finite(run.get("guess after k tangents"))),
        )
        .against(pure(apart))
        .row(),
    ];
    // The miss of a step against the square of the one before, once the misses are small.
    if let Some(w) = misses
        .windows(2)
        .find(|w| matches!(w, [e, _] if *e < 1e-2 && *e > 1e-6))
        && let [e0, e1] = w
    {
        out.push(
            Row::new("next miss ÷ miss²", pure(e1 / (e0 * e0)))
                .against(pure(shrink))
                .row(),
        );
    }
    let to_close = misses
        .iter()
        .position(|e| *e < 1e-12)
        .unwrap_or(misses.len());
    out.push(Row::new("steps to within 10⁻¹²", counted::<Steps>(to_close as f64)).row());
    let k = shown_now(run);
    out.push(
        Row::new(
            "miss now",
            pure(misses.get(k).or(misses.last()).copied().unwrap_or(0.)),
        )
        .row(),
    );
    out
}

fn frame(run: &Run) -> Frame {
    let (a, m, x0) = (
        run.slider(NUMBER).value(),
        run.slider(WHICH_ROOT).value(),
        run.slider(FIRST_GUESS).value(),
    );
    let r = a.powf(1. / m);
    let hi = x0.max(r) * 1.15;
    let pts = sample(0., hi, 60, |x| g_at(run, x));
    Frame::new((0., hi), room(pts.iter().map(|p| p[1]).chain([0.])))
}

fn newton_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    fr.axes(stage);
    let pts = sample(fr.x.0, fr.x.1, 160, |x| g_at(run, x));
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    let st = steps(run);
    let k = shown_now(run);
    for (j, w) in st.windows(2).take(k).enumerate() {
        let [s, next] = w else { continue };
        let fade = 0.45 + 0.55 * (j + 1) as f32 / k.max(1) as f32;
        // Up to the curve, then down its tangent to where that crosses zero.
        fr.curve(stage, &[[s[0], 0.], [s[0], s[1]]], 0.0015, ink::MUTED, fade);
        fr.curve(
            stage,
            &[[s[0], s[1]], [next[0], 0.]],
            0.0025,
            ink::GOLD,
            fade,
        );
        if s[1].is_finite() && s[0].is_finite() {
            stage.disc(fr.at([s[0], s[1]]), 0.007, ink::GOLD, fade, 0.3);
        }
    }
    if let Some(s) = st.get(k).or(st.last()).filter(|s| s[0].is_finite()) {
        let p = fr.at([s[0], 0.]);
        stage.disc(p, 0.012, ink::GOLD, 1., 0.8);
        stage.tag(
            [p[0], p[1] + 0.06],
            format!(
                "x{} = {}",
                crate::algebra::subscript(k.min(st.len().saturating_sub(1))),
                crate::short(s[0])
            ),
            ink::INK,
            Anchor::Middle,
        );
    }
}

/// The miss at each step, in powers of ten, against squaring it each time from the first.
fn newton_plot(run: &Run) -> Plot {
    let (a, m) = (run.slider(NUMBER).value(), run.slider(WHICH_ROOT).value());
    let (r, shrink) = newton_law(a, m);
    let lg = |v: f64| v.max(1e-17).log10();
    let st = steps(run);
    let measured: Vec<[f64; 2]> = st
        .iter()
        .enumerate()
        .take(8)
        .map(|(k, s)| [k as f64, lg((s[0] - r).abs())])
        .collect();
    // e_{k+1} = shrink·e_k², from the first miss.
    let mut e = st.first().map_or(1., |s| (s[0] - r).abs());
    let mut law = Vec::new();
    for k in 0..8 {
        law.push([f64::from(k), lg(e)]);
        e = (shrink * e * e).max(1e-17);
    }
    Plot {
        x: Axis::new("step", 0., 7.),
        y: Axis::around(
            "miss, powers of ten",
            measured.iter().chain(&law).map(|p| p[1]),
        ),
        series: vec![
            Series::measured("miss", Trace::Dots, measured, ink::GOLD),
            Series::theory("each miss squared", Trace::Line, law),
        ],
    }
}

fn newton_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame(run);
    let st = steps(run);
    let k = shown_now(run);
    let x = st
        .get(k)
        .or(st.last())
        .map_or(run.slider(FIRST_GUESS).value(), |s| s[0]);
    let hi = fr.x.1 * 0.92;
    algebra::places(
        run,
        &[
            G_X.at(fr.at([x, g_at(run, x)])),
            ROOT.at(fr.at([finite(run.get("root")), 0.])),
            X_M.at(fr.at([hi, g_at(run, hi)])),
            X.at(fr.at([x, 0.])),
        ],
    )
}

pub static NEWTON_METHOD_SPEC: Spec = Spec {
    after: Some(newton_after),
    ..Spec::new(
        newton_method_form,
        newton_rows,
        newton_draw,
        newton_plot,
        newton_places,
    )
};

pub const NEWTON_METHOD: Lens = Lens {
    params: NEWTON_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the first guess again"),
    ..crate::math::spine::lens_of("newton-method", |_| {
        formed(&NEWTON_METHOD_SPEC, NEWTON_PARAMS)
    })
};

/// Newton's method, as a part of another lens's form: a root of `g` in `x` (an axis of that
/// form) by Newton's steps from `start`, marked there as this lens.
pub fn newton_root<'b, T, D, X>(
    b: &'b crate::algebra::Build<T>,
    g: crate::algebra::N<'b, D>,
    x: crate::algebra::N<'b, X>,
    start: crate::algebra::N<'b, X>,
) -> crate::algebra::N<'b, X>
where
    T: crate::units::Unit,
    D: crate::units::Dimension,
    X: crate::units::Dimension,
{
    b.part("newton-method", "the root, by Newton's steps", 0., || {
        newton_steps(b, g, x, start)
    })
}

/// [`newton_root`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    let x = b.axis::<crate::units::Pure>(0);
    newton_root(&b, x * x - b.number(2.), x, b.number(1.));
    b.finish()
}
