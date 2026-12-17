use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::{area_under, of_cos};
use crate::math::number::{formed, squared, value_of, values_at};
use crate::math::pure;
use crate::math::trigonometry::cosine;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const UPPER_END: Slider<Pure> = Slider::new(0, Range::new("upper end", 0.5, 2., 1.5).sym("b"));
const ADDED_INSIDE: Slider<Pure> =
    Slider::new(1, Range::new("added inside", 0., 1.5, 0.5).sym("c"));

pub(crate) const SUB_PARAMS: &[Param] = &[UPPER_END.param, ADDED_INSIDE.param];

const INTEGRAND_IN_X: Letter<Pure> = Letter::new("integrand in x");
const AREA_IN_X: Letter<Pure> = Letter::new("area in x");
const COS_U: Letter<Pure> = Letter::new("cos u");
const AREA_IN_U: Letter<Pure> = Letter::new("area in u");
const G_PRIME_X_2X: Letter<Pure> = Letter::new("g′(x) = 2x");
const U_X2_PLUS_C: Letter<Pure> = Letter::new("u = x² + c");
const G_B: Letter<Pure> = Letter::new("g(b)");

/// How long the strip takes from 0 to b, s.
const SWEEP: f64 = 6.;
/// The strip's width in x.
const STRIP: f64 = 0.08;

/// Substitution as a form: ∫₀ᵇ cos(x² + c)·2x dx, with u = g(x) = x² + c, becomes
/// ∫ cos u du from g(0) to g(b): each strip dx in x is a strip du = g′(x)·dx in u, of the same
/// area.
pub fn substitution_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(UPPER_END, Letter::new("b"));
    let c = f.slider(ADDED_INSIDE, Letter::new("c"));
    f.name::<Pure>(f.axis::<Pure>(0), "x");
    let t = f.axis::<Pure>(1);
    // x² and b² the power's, the cosines the cosine's, the areas the integral's (each one
    // part).
    let t2 = squared(&f, t);
    let g = f.named(t2 + c, U_X2_PLUS_C);
    let fg = f.name::<Pure>(cosine(&f, g), "cos(x² + c)");
    let dg = f.named(f.number(2.) * t, G_PRIME_X_2X);
    f.factor(dg, "the stretch g′(x)");
    let body = f.named(fg * dg, INTEGRAND_IN_X);
    let in_x = f.named(area_under(&f, body, t, f.number(0.), b), AREA_IN_X);
    // The same area over u, between g(0) and g(b).
    let u = f.axis::<Pure>(2);
    let fu = f.named(cosine(&f, u), COS_U);
    f.join(fu, fg);
    let b2 = squared(&f, b);
    f.join(b2, t2);
    let gb = f.named(b2 + c, G_B);
    let in_u = f.named(area_under(&f, fu, u, c, gb), AREA_IN_U);
    f.join(in_u, in_x);
    f.root(in_x);
    f.finish()
}

fn sweep_x(run: &Run) -> f64 {
    (run.slider(UPPER_END).value() - STRIP) * (run.t() / SWEEP).clamp(0., 1.)
}

fn sub_after(run: &mut Run) {
    run.here = [sweep_x(run), sweep_x(run), 0.];
}

/// Worked out apart: sin(b² + c) − sin c.
pub(crate) fn sub_law(b: f64, c: f64) -> f64 {
    (b * b + c).sin() - c.sin()
}

/// The strip from x to x + dx: its area in x, and in u from g(x) to g(x + dx).
/// u = g(x), from the form.
fn g_at(run: &Run, x: f64) -> f64 {
    run.value_of(U_X2_PLUS_C, [0., x, 0.])
}

fn strips(run: &Run, x: f64) -> (f64, f64) {
    let n = 16;
    let (mut ax, mut au) = (0., 0.);
    let (u0, u1) = (g_at(run, x), g_at(run, x + STRIP));
    for k in 0..n {
        let s = (f64::from(k) + 0.5) / f64::from(n);
        ax += run.value_of(INTEGRAND_IN_X, [0., x + STRIP * s, 0.]) * STRIP / f64::from(n);
        au += run.value_of(COS_U, [0., 0., u0 + (u1 - u0) * s]) * (u1 - u0) / f64::from(n);
    }
    (ax, au)
}

fn sub_rows(run: &Run) -> Vec<Observable> {
    let (b, c) = (
        run.slider(UPPER_END).value(),
        run.slider(ADDED_INSIDE).value(),
    );
    let law = sub_law(b, c);
    let (sx, su) = strips(run, sweep_x(run));
    vec![
        Row::new("area in x", run.q(AREA_IN_X))
            .against(pure(law))
            .row(),
        Row::new("area in u", run.q(AREA_IN_U))
            .against(pure(law))
            .row(),
        // The area in u by the antiderivatives' own law: sin is the antiderivative of cos.
        Row::new(
            "sin g(b) − sin g(0), the antiderivative",
            pure(of_cos(1., b * b + c) - of_cos(1., c)),
        )
        .against(pure(law))
        .row(),
        Row::new("the strip in x", pure(sx)).row(),
        Row::new("its image in u", pure(su)).row(),
    ]
}

fn frames(run: &Run) -> (Frame, Frame) {
    let (b, c) = (
        run.slider(UPPER_END).value(),
        run.slider(ADDED_INSIDE).value(),
    );
    let fx = sample(0., b, 60, |x| run.value_of(INTEGRAND_IN_X, [0., x, 0.]));
    let ys = room(fx.iter().map(|p| p[1]).chain([0.]));
    let left = Frame::in_box([0.1, 0.15], [0.75, 0.85], (-0.05 * b, 1.05 * b), ys);
    let ub = g_at(run, b);
    let pad = 0.05 * (ub - c);
    let right = Frame::in_box([0.9, 0.15], [1.5, 0.85], (c - pad, ub + pad), (-1.15, 1.15));
    (left, right)
}

fn shade(stage: &mut Stage, fr: &Frame, lo: f64, hi: f64, f: &dyn Fn(f64) -> f64, alpha: f32) {
    let n = 48;
    for k in 0..n {
        let v = lo + (hi - lo) * (f64::from(k) + 0.5) / f64::from(n);
        let y = f(v);
        let c = if y >= 0. { ink::GREEN } else { ink::HOT };
        stage.line(fr.at([v, 0.]), fr.at([v, y]), 0.0025, c, alpha, 0.);
    }
}

fn sub_draw(run: &Run, stage: &mut Stage) {
    let b = run.slider(UPPER_END).value();
    let (left, right) = frames(run);
    let fx = |x: f64| run.value_of(INTEGRAND_IN_X, [0., x, 0.]);
    let fu = |u: f64| run.value_of(COS_U, [0., 0., u]);
    shade(stage, &left, 0., b, &fx, 0.25);
    shade(stage, &right, g_at(run, 0.), g_at(run, b), &fu, 0.25);
    // The strip now, and where it goes.
    let x = sweep_x(run);
    let (u0, u1) = (g_at(run, x), g_at(run, x + STRIP));
    shade(stage, &left, x, x + STRIP, &fx, 0.9);
    shade(stage, &right, u0, u1, &fu, 0.9);
    left.axes(stage);
    right.axes(stage);
    let pts = sample(0., b, 160, fx);
    left.curve(stage, &pts, 0.003, ink::VIOLET, 0.95);
    let pts = sample(right.x.0, right.x.1, 160, fu);
    right.curve(stage, &pts, 0.003, ink::COOL, 0.95);
    let (sx, su) = strips(run, x);
    let p = left.at([x + STRIP / 2., left.y.1]);
    stage.tag(
        [p[0], p[1] - 0.02],
        crate::short(sx),
        ink::GOLD,
        Anchor::Middle,
    );
    let q = right.at([(u0 + u1) / 2., right.y.1]);
    stage.tag(
        [q[0], q[1] - 0.02],
        crate::short(su),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.line(
        [p[0], p[1] + 0.01],
        [q[0], q[1] + 0.01],
        0.0015,
        ink::GOLD,
        0.6,
        0.,
    );
    let o = left.at([left.x.0, left.y.1]);
    stage.tag(
        [o[0], o[1] + 0.02],
        "cos(x² + c)·2x over x",
        ink::VIOLET,
        Anchor::Start,
    );
    let o = right.at([right.x.0, right.y.1]);
    stage.tag(
        [o[0], o[1] + 0.02],
        "cos u over u",
        ink::COOL,
        Anchor::Start,
    );
}

/// The area to each end, in x and in u, against sin(b² + c) − sin c.
fn sub_plot(run: &Run) -> Plot {
    let (b, c) = (
        run.slider(UPPER_END).value(),
        run.slider(ADDED_INSIDE).value(),
    );
    // The form's areas at each upper end e.
    let area = |name: &str| {
        sample(0.05, b, 16, |e| {
            value_of(run, &values_at(run, &[e, c]), name)
        })
    };
    let (in_x, in_u) = (area("area in x"), area("area in u"));
    let law = sample(0.05, b, 80, |e| sub_law(e, c));
    Plot {
        x: Axis::new("upper end", 0., b),
        y: Axis::around("area", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("in x", Trace::Dots, in_x, ink::VIOLET),
            Series::measured("in u", Trace::Dots, in_u, ink::COOL),
            Series::theory("sin(b² + c) − sin c", Trace::Line, law),
        ],
    }
}

fn sub_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.slider(UPPER_END).value();
    let (left, right) = frames(run);
    let x = sweep_x(run) + STRIP / 2.;
    let fx = |x: f64| run.value_of(INTEGRAND_IN_X, [0., x, 0.]);
    let u = g_at(run, x);
    let (g0, gb) = (g_at(run, 0.), g_at(run, b));
    algebra::places(
        run,
        &[
            INTEGRAND_IN_X.at(left.at([x, fx(x)])),
            AREA_IN_X.at(left.at([b * 0.3, fx(b * 0.3) / 2.])),
            COS_U.at(right.at([u, run.value_of(COS_U, [0., 0., u])])),
            AREA_IN_U.at(right.at([(g0 + gb) / 2., 0.])),
            G_PRIME_X_2X.at(left.at([x, 0.])),
            U_X2_PLUS_C.at(right.at([u, 0.])),
            G_B.at(right.at([gb, 0.])),
        ],
    )
}

pub static SUBSTITUTION_SPEC: Spec = Spec {
    after: Some(sub_after),
    ..Spec::new(substitution_form, sub_rows, sub_draw, sub_plot, sub_places)
};

pub const SUBSTITUTION: Lens = Lens {
    formula: Some("substitution"),
    params: SUB_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Sweep again"),
    ..crate::math::spine::lens_of("substitution", |_| formed(&SUBSTITUTION_SPEC, SUB_PARAMS))
};
