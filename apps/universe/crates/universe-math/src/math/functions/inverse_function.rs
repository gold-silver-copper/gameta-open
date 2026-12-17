use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::law::Answer;
use crate::math::algebra::solve;
use crate::math::functions::one_output;
use crate::math::number::{caption, formed, given, held_on, value_of, values_with};
use crate::units::{Dimension, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the first function's two numbers, the second's, and the input.
const A_: Slider<Pure> = Slider::new(0, Range::new("first times", 0.5, 2.5, 2.).sym("a"));
const B_: Slider<Pure> = Slider::new(1, Range::new("first added", -3., 3., 1.).sym("b"));
const C_: Slider<Pure> = Slider::new(2, Range::new("second times", -2., 2., -0.5).sym("c"));
const D_: Slider<Pure> = Slider::new(3, Range::new("second added", -3., 3., 2.).sym("d"));
const X_: Slider<Pure> = Slider::new(4, Range::new("input", -3., 3., 1.).sym("x"));

pub(crate) const INV_PARAMS: &[Param] = &[A_.param, B_.param, C_.param, D_.param, X_.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const D: Letter<Pure> = Letter::new("d");
const X: Letter<Pure> = Letter::new("x");
const FX: Letter<Pure> = Letter::new("f(x)");
const GF: Letter<Pure> = Letter::new("g(f(x))");
const LESS: Letter<Pure> = Letter::new("f(x) − b");
const BACK: Letter<Pure> = Letter::new("f⁻¹(f(x))");
const U: Letter<Pure> = Letter::new("u");
const FU: Letter<Pure> = Letter::new("f(u)");
const HALVED: Letter<Pure> = Letter::new("f⁻¹(f(x)), by halving");

/// Composition and inverse as a form: f(x) = a·x + b, then g of that, g(f(x)) = c·f(x) + d;
/// and f undone, a·x + b = f(x) solved for x (the linear equation's own law), which brings
/// f(x) back to x; and the same found by halving: the u in −10..10 where f(u) is f(x).
pub fn inverse_function_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(A_, A);
    let b = f.slider(B_, B);
    let c = f.slider(C_, C);
    let d = f.slider(D_, D);
    let x = f.slider(X_, X);
    let fx = f.named(a * x + b, FX);
    f.named(c * fx + d, GF);
    f.named(fx - b, LESS);
    let back = f.named(solve(&f, a, b, fx), BACK);
    let u = f.named(f.axis::<Pure>(0), U);
    let fu = f.named(a * u + b, FU);
    f.named(
        halving(&f, fu, u, fx, f.number(-SPAN), f.number(SPAN)),
        HALVED,
    );
    f.root(back);
    f.finish()
}

/// How far either side of 0 the inverse is looked for, and how many halvings: the bracket
/// 20 wide closes to 20/2³⁰, about 2·10⁻⁸.
const SPAN: f64 = 10.;
const HALVINGS: usize = 30;

/// The input `x` (an axis) in `lo`..`hi` where `fx` (made of x) is `y`, by halving the
/// bracket [`HALVINGS`] times.
fn halving<'b, T: Unit, D: Dimension, X: Dimension>(
    f: &'b Build<T>,
    fx: N<'b, D>,
    x: N<'b, X>,
    y: N<'b, D>,
    lo: N<'b, X>,
    hi: N<'b, X>,
) -> N<'b, X> {
    f.bisect(fx - y, x, lo, hi, Some(f.number(HALVINGS as f64)))
}

/// The inverse function's own law, as a part of another lens's form: the input `x` (made
/// by [`Build::axis`]) in `lo`..`hi` where `fx` (made of x) is `y`, by halving the bracket
/// 30 times (f one-to-one there, f − y changing sign across it), marked there as this lens.
pub fn inverse_at<'b, T: Unit, D: Dimension, X: Dimension>(
    f: &'b Build<T>,
    fx: N<'b, D>,
    x: N<'b, X>,
    y: N<'b, D>,
    lo: N<'b, X>,
    hi: N<'b, X>,
) -> N<'b, X> {
    f.part("inverse-function", "the input undone", 0., || {
        halving(f, fx, x, y, lo, hi)
    })
}

/// [`inverse_at`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let u = f.axis::<Pure>(0);
    let fu = f.number(2.) * u + f.number(1.);
    inverse_at(&f, fu, u, f.number(3.), f.number(-10.), f.number(10.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("inverse-function");

/// The inverse function's own law, as a law called: the input in `lo`..`hi` where `f` is
/// `y`, by halving the bracket 30 times (f one-to-one there, f − y changing sign across it).
pub fn inverse_by_halving(f: impl Fn(f64) -> f64, y: f64, lo: f64, hi: f64) -> f64 {
    let below = |x: f64| f(x) - y < 0.;
    let (l, h) = halved(|m| below(m) == below(lo), lo, hi, HALVINGS);
    LAW.gives((l + h) / 2.)
}

/// The bracket `lo`..`hi` halved `n` times about where `holds` stops holding (it holds at
/// `lo`, not at `hi`).
pub(crate) fn halved(holds: impl Fn(f64) -> bool, lo: f64, hi: f64, n: usize) -> (f64, f64) {
    (0..n).fold((lo, hi), |(lo, hi), _| {
        let mid = (lo + hi) / 2.;
        if holds(mid) { (mid, hi) } else { (lo, mid) }
    })
}

/// The inverse function's own law, as a law called: `f` after `g` at `x`, f(g(x)).
pub fn composed<X, B, A: Answer>(f: impl Fn(B) -> A, g: impl Fn(X) -> B, x: X) -> A {
    LAW.gives(f(g(x)))
}

/// f undone after f against the input it started from; g after f against the one line it
/// makes, slope c·a and height c·b + d; and f(x) itself.
fn inv_rows(run: &Run) -> Vec<Observable> {
    let (a, b, c, d, x) = (
        run.slider(A_),
        run.slider(B_),
        run.slider(C_),
        run.slider(D_),
        run.slider(X_),
    );
    // f, read from the form at any input; its one output at x (the function's theorem).
    let f = |u: f64| at_x(run, u, "f(x)");
    let xs: Vec<f64> = (-3..=3).map(f64::from).chain([x.value()]).collect();
    let ys: Vec<f64> = xs.iter().map(|u| f(*u)).collect();
    let one = match one_output(&xs, &ys, x.value()) {
        Some(v) => Row::new("the one output at x", given::<Pure>(v))
            .against((a * x).to() + b)
            .checks("function")
            .row(),
        None => Row::new("no one output at x", given::<Pure>(0.)).row(),
    };
    // f undone by halving, after f: its own laws, composed.
    let undone = composed(|y| inverse_by_halving(f, y, -SPAN, SPAN), f, x.value());
    vec![
        Row::new("f⁻¹(f(x))", run.q(BACK)).against(x).row(),
        Row::new("f⁻¹ after f, by halving", given::<Pure>(undone))
            .against(x)
            .row(),
        one,
        // g after f is one line: slope c·a, height c·b + d.
        Row::new("g(f(x))", run.q(GF))
            .against((c * a * x + c * b).to() + d)
            .row(),
        Row::new("f(x)", run.q(FX)).row(),
    ]
}

/// The form's value of `name` with the input set to `x`.
fn at_x(run: &Run, x: f64, name: &str) -> f64 {
    value_of(run, &values_with(run, 4, x), name)
}

/// The three number lines on the left: x, f(x) and g(f(x)), each from −10 to 10.
const LINES: [f32; 3] = [0.14, 0.4, 0.66];
const TOP: f32 = 0.2;
const BOTTOM: f32 = 0.82;

fn ly(v: f64) -> f32 {
    BOTTOM - (BOTTOM - TOP) * ((v.clamp(-10., 10.) + 10.) / 20.) as f32
}

/// The graph on the right: f and its inverse, mirrored in y = x.
const BOX: Frame = Frame::in_box([0.86, 0.2], [1.48, 0.82], (-R, R), (-R, R));
const R: f64 = 6.;

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

fn inv_draw(run: &Run, stage: &mut Stage) {
    for (x, label) in LINES.into_iter().zip(["x", "f(x)", "g(f(x))"]) {
        stage.line([x, TOP], [x, BOTTOM], 0.0025, ink::MUTED, 0.9, 0.);
        caption(
            stage,
            [x, TOP - 0.04],
            label.to_owned(),
            ink::MUTED,
            Anchor::Middle,
        );
        stage.line(
            [x - 0.012, ly(0.)],
            [x + 0.012, ly(0.)],
            0.002,
            ink::MUTED,
            0.9,
            0.,
        );
    }
    let x = run.get_param(4);
    let (fx, gf, back) = (run.get("f(x)"), run.get("g(f(x))"), run.get("f⁻¹(f(x))"));
    let [l0, l1, l2] = LINES;
    stage.arrow(
        [l0 + 0.015, ly(x)],
        [l1 - 0.015, ly(fx)],
        0.003,
        ink::VIOLET,
        0.95,
        0.3,
    );
    stage.arrow(
        [l1 + 0.015, ly(fx)],
        [l2 - 0.015, ly(gf)],
        0.003,
        ink::GREEN,
        0.95,
        0.3,
    );
    // Back the other way: f undone takes f(x) to where x started.
    let bend = [(l0 + l1) / 2., (ly(fx) + ly(back)) / 2. + 0.06];
    stage.path(
        &[
            [l1 - 0.015, ly(fx) + 0.01],
            bend,
            [l0 + 0.015, ly(back) + 0.01],
        ],
        0.0022,
        ink::GOLD,
        0.9,
        0.2,
    );
    for (lx, v, color) in [
        (l0, x, ink::INK),
        (l1, fx, ink::VIOLET),
        (l2, gf, ink::GREEN),
    ] {
        stage.disc([lx, ly(v)], 0.012, color, 1., 0.7);
        stage.tag(
            [lx + 0.02, ly(v) - 0.02],
            crate::short(v),
            ink::INK,
            Anchor::Start,
        );
    }
    stage.disc([l0, ly(back)], 0.018, ink::GOLD, 0.6, 0.);
    // The graph: f, its inverse from the form, and the mirror y = x between them.
    stage.rect(BOX.min, BOX.max, 0.003, ink::WALL, 0.25, 0.);
    stage.line(g([-R, -R]), g([R, R]), 0.0015, ink::DIM, 0.9, 0.);
    // f, and f⁻¹ as the points (f(u), u): every point of f swapped across the mirror; each cut
    // where it leaves the box.
    let inside = |p: [f64; 2]| {
        if (-R..=R).contains(&p[0]) {
            p
        } else {
            [p[0], f64::NAN]
        }
    };
    let us: Vec<f64> = (0..=96)
        .map(|i| -2. * R + 4. * R * f64::from(i) / 96.)
        .collect();
    let fpts: Vec<[f64; 2]> = us
        .iter()
        .map(|&u| inside([u, at_x(run, u, "f(x)")]))
        .collect();
    let ipts: Vec<[f64; 2]> = us
        .iter()
        .map(|&u| inside([at_x(run, u, "f(x)"), at_x(run, u, "f⁻¹(f(x))")]))
        .collect();
    for (pts, color) in [(fpts, ink::VIOLET), (ipts, ink::GOLD)] {
        BOX.curve(stage, &pts, 0.003, color, 0.95);
    }
    let (p, q) = (g([x, fx]), g([fx, back]));
    stage.line(p, q, 0.0015, ink::INK, 0.5, 0.);
    stage.disc(p, 0.011, ink::VIOLET, 1., 0.6);
    stage.disc(q, 0.011, ink::GOLD, 1., 0.6);
}

fn inv_plot(run: &Run) -> Plot {
    let back = crate::curve(-3., 3., 24, |u| at_x(run, u, "f⁻¹(f(x))"));
    Plot {
        x: Axis::new("x", -3., 3.),
        y: Axis::new("f⁻¹(f(x))", -3.5, 3.5),
        series: vec![
            Series::measured("f undone after f", Trace::Dots, back, ink::GOLD),
            Series::theory("x itself", Trace::Line, vec![[-3., -3.], [3., 3.]]),
        ],
    }
}

fn inv_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = run.get_param(4);
    let (fx, gf, back) = (run.get("f(x)"), run.get("g(f(x))"), run.get("f⁻¹(f(x))"));
    let [l0, l1, l2] = LINES;
    algebra::places(
        run,
        &[
            X.at([l0, ly(x)]),
            FX.at([l1, ly(fx)]),
            GF.at([l2, ly(gf)]),
            BACK.at(g([fx, back])),
            LESS.at([(l0 + l1) / 2., (ly(fx) + ly(back)) / 2. + 0.06]),
        ],
    )
}

pub static INVERSE_FUNCTION_SPEC: Spec = Spec::new(
    inverse_function_form,
    inv_rows,
    inv_draw,
    inv_plot,
    inv_places,
);

pub const INVERSE_FUNCTION: Lens = Lens {
    formula: Some("inverse-function"),
    params: INV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("inverse-function", |_| {
        formed(&INVERSE_FUNCTION_SPEC, INV_PARAMS)
    })
};
