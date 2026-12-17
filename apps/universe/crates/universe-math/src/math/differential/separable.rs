use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::calculus::{of_cos, time_to_grow};
use crate::math::differential::path_through;
use crate::math::functions::exp;
use crate::math::number::formed;
use crate::math::trigonometry::{cosine, sin};
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const STRENGTH: Slider<Pure> = Slider::new(0, Range::new("strength", 0.2, 1.5, 0.8).sym("k"));
const START: Slider<Pure> = Slider::new(1, Range::new("start", 0.2, 2., 0.6).sym("y₀"));

pub(crate) const SEP_PARAMS: &[Param] = &[STRENGTH.param, START.param];

const Y: Letter<Pure> = Letter::new("y");
const DY_OVER_DT: Letter<Pure> = Letter::new("dy/dt");
const H_Y: Letter<Pure> = Letter::new("h(y)");
const G_T: Letter<Pure> = Letter::new("g(t)");
const INTDY_OVER_Y: Letter<Pure> = Letter::new("∫dy/y");
const INTG_DT: Letter<Pure> = Letter::new("∫g dt");

/// A separable equation as a form: dy/dt = g(t)·h(y) with g(t) = k·cos t (the cosine's own law)
/// and h(y) = y; and
/// both sides of dy/h(y) = g(t)·dt added up as time goes: ∫dy/y, the rate over y gathered,
/// and ∫g dt.
pub fn separable_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.param::<Pure>(0, "k");
    let y0 = b.param::<Pure>(1, "y₀");
    let t = b.t();
    let y = b.named(b.integral::<Pure>(Some(y0)), Y);
    let g = b.named(k * cosine(&b, t), G_T);
    let h = b.named(b.scaled(y, &[]), H_Y);
    b.mark(h, "the y the rate grows with", 1., None);
    let rate = b.named(g * h, DY_OVER_DT);
    b.feed(y, rate);
    let left = b.named(b.integral::<Pure>(None), INTDY_OVER_Y);
    b.mark(left, "∫dy/y, a logarithm", 0., None);
    b.feed(left, rate / y);
    let right = b.named(b.integral::<Pure>(None), INTG_DT);
    b.feed(right, g);
    b.root(y);
    b.finish()
}

fn sep_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.05);
    run.steps.what = ("y", crate::units::Measure::PURE);
    let (k, y0) = (run.get_param(0), run.get_param(1));
    let law = y0 * exp(k * sin(run.steps.t));
    run.steps.exact(law);
}

/// y now as the path through the field dy/dt = k·cos t·y from y₀, by the slope field's own law.
fn kept(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    path_through(|s, y| k * s.cos() * y, y0, 0., t, 1e-3)
}

/// ∫g dt as k·sin t, by the antiderivative of the cosine (its own law), from 0.
fn by_antiderivative(run: &Run) -> f64 {
    let (k, t) = (run.get_param(0), run.t());
    k * (of_cos(1., t) - of_cos(1., 0.))
}

/// ∫dy/y as ln(y/y₀), the time growth at rate 1 takes from y₀ to y (the logarithm's own law);
/// none once y has crossed zero (with the y the rate grows with taken away it can), where
/// y/y₀ has no logarithm.
fn by_logarithm(run: &Run) -> Option<f64> {
    let (y0, y) = (run.get_param(1), val(run, "y"));
    (y / y0 > 0.).then(|| time_to_grow(1., y0, y))
}

fn sep_rows(run: &Run) -> Vec<Observable> {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    [
        Row::new("∫g dt by its antiderivative", pure(by_antiderivative(run)))
            .against(pure(val(run, "∫g dt")))
            .row(),
    ]
    .into_iter()
    .chain(by_logarithm(run).map(|l| {
        Row::new("∫dy/y by the logarithm", pure(l))
            .against(pure(val(run, "∫dy/y")))
            .row()
    }))
    .chain([
        Row::new("y", run.q(Y))
            .against(pure(y0 * (k * t.sin()).exp()))
            .row(),
        Row::new("∫dy/y", run.q(INTDY_OVER_Y))
            .against(pure(k * t.sin()))
            .row(),
        Row::new("y by keeping to the field's slopes", pure(kept(run)))
            .against(pure(y0 * (k * t.sin()).exp()))
            .row(),
        Row::new("∫g dt", run.q(INTG_DT)).row(),
    ])
    .collect()
}

/// The window of time shown, and where a point of each panel falls.
fn window(run: &Run) -> f64 {
    (run.t() - 10.).max(0.)
}

fn top(t0: f64, t: f64, y: f64) -> [f32; 2] {
    [
        (0.12 + 1.36 * (t - t0) / 12.) as f32,
        (0.48 - 0.38 * y / 9.) as f32,
    ]
}

fn bottom(t0: f64, t: f64, v: f64) -> [f32; 2] {
    [
        (0.12 + 1.36 * (t - t0) / 12.) as f32,
        (0.75 - 0.2 * v / 1.6) as f32,
    ]
}

fn sep_draw(run: &Run, stage: &mut Stage) {
    let t0 = window(run);
    for (a, b) in [
        (top(t0, t0, 0.), top(t0, t0 + 12., 0.)),
        (bottom(t0, t0, 0.), bottom(t0, t0 + 12., 0.)),
    ] {
        stage.line(a, b, 0.0015, ink::DIM, 1., 0.);
    }
    let y: Vec<[f32; 2]> = run
        .history_of(Y)
        .iter()
        .map(|p| top(t0, p[0], p[1]))
        .collect();
    stage.path(&y, 0.0035, ink::GOLD, 0.95, 0.4);
    let l: Vec<[f32; 2]> = run
        .history_of(INTDY_OVER_Y)
        .iter()
        .map(|p| bottom(t0, p[0], p[1]))
        .collect();
    let r: Vec<[f32; 2]> = run
        .history_of(INTG_DT)
        .iter()
        .map(|p| bottom(t0, p[0], p[1]))
        .collect();
    stage.path(&l, 0.005, ink::VIOLET, 0.6, 0.3);
    stage.path(&r, 0.0018, ink::COOL, 0.95, 0.2);
    let t = run.t();
    stage.disc(top(t0, t, val(run, "y")), 0.012, ink::GOLD, 1., 0.8);
    stage.tag([0.12, top(t0, t0, 8.5)[1]], "y", ink::GOLD, Anchor::Start);
    stage.tag(
        [0.12, bottom(t0, t0, 1.5)[1]],
        format!(
            "∫dy/y = {}   ∫g dt = {}",
            crate::short(val(run, "∫dy/y")),
            crate::short(val(run, "∫g dt"))
        ),
        ink::VIOLET,
        Anchor::Start,
    );
}

fn sep_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::fit(
        "y",
        p.series.iter().flat_map(|s| s.points.iter().map(|q| q[1])),
    );
    p.series.push(Series::theory(
        "start",
        Trace::Level,
        vec![[0., run.get_param(1)]],
    ));
    p
}

fn sep_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let t0 = window(run);
    let t = run.t();
    let y = val(run, "y");
    algebra::places(
        run,
        &[
            Y.at(top(t0, t, y)),
            DY_OVER_DT.at(top(t0, t - 0.5, y)),
            H_Y.at(top(t0, t, y * 0.5)),
            G_T.at(bottom(t0, t, 1.4)),
            INTDY_OVER_Y.at(bottom(t0, t, val(run, "∫dy/y"))),
            INTG_DT.at(bottom(t0, t - 0.4, val(run, "∫g dt"))),
        ],
    )
}

pub static SEPARABLE_SPEC: Spec = Spec {
    h: crate::step!(0.05),
    after: Some(sep_after),
    ..Spec::new(separable_form, sep_rows, sep_draw, sep_plot, sep_places)
};

pub const SEPARABLE: Lens = Lens {
    formula: Some("separable-equation"),
    params: SEP_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("separable", |_| formed(&SEPARABLE_SPEC, SEP_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("separable");

/// Separating's own law, as a law called: y at `t` of dy/dt = f(t)·g(y) from y₀ at t₀, by
/// ∫ dy/g(y) = ∫ f dt (each by the integral's own law) over each of 200 short spans of time in
/// turn, the y at each span's end found by stepping along G′ = 1/g until the two areas agree.
pub fn separated(f: impl Fn(f64) -> f64, g: impl Fn(f64) -> f64, y0: f64, t0: f64, t: f64) -> f64 {
    use crate::math::calculus::area_of as area;
    let spans = 200;
    let dt = (t - t0) / spans as f64;
    let mut y = y0;
    for i in 0..spans {
        let start = t0 + i as f64 * dt;
        let want = area(&f, start, start + dt, 8);
        let mut z = y + g(y) * want;
        for _ in 0..8 {
            let got = area(|u| 1. / g(u), y, z, 8);
            let next = z - (got - want) * g(z);
            if !next.is_finite() {
                break;
            }
            z = next;
        }
        y = z;
    }
    LAW.gives(y)
}
