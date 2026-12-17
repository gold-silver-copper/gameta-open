//! Small steps: a quantity moved on by its rate of change times a short step, the derivative
//! read backwards; every changing thing in this world is moved on that way. Here the steps
//! are taken one by one as a form; elsewhere `Stepper` takes them for every lens that holds a
//! quantity changing in time.

use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::law::Law;
use crate::math::calculus::{approach, limit_of};
use crate::math::functions::along;
use crate::math::number::{formed, to_the_real, whole};
use crate::math::{counted, finite, pure};
use crate::units::count::Steps;
use crate::units::{Dimension, Per, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
pub use crate::{Method, Rates, Stepper};

const STEP: Slider<Pure> = Slider::new(0, Range::new("step", 0.02, 0.8, 0.4).log().sym("h"));
const RATE: Slider<Pure> = Slider::new(1, Range::new("rate", 0.2, 2., 1.).sym("k"));

pub const STEP_PARAMS: &[Param] = &[STEP.param, RATE.param];

const Y: Letter<Pure> = Letter::new("y");
const RATE_NOW: Letter<Pure> = Letter::new("dy/dt");
const NEXT: Letter<Pure> = Letter::new("y(n+1)");
const LIMIT: Letter<Pure> = Letter::new("as h → 0");

/// How far in its own time the quantity is followed.
pub const STEP_END: f64 = 5.;
/// Seconds the steps take to reach the end, however small they are.
const SHOWN: f64 = 5.;

/// The rise over a small step `h` (an axis of the form), (`ahead` − `here`)/h, as the step
/// shrinks to nothing, by the limit's own law: the slope.
fn rise_over_step<'b, T: Unit, D: Dimension + Per<X>, X: Dimension>(
    b: &'b Build<T>,
    ahead: N<'b, D>,
    here: N<'b, D>,
    h: N<'b, X>,
    reach: N<'b, X>,
) -> N<'b, <D as Per<X>>::Out> {
    let rise = (ahead - here) / h;
    b.hush(rise);
    approach(b, rise, h, b.zero(), reach)
}

/// The derivative's own law, as a part of another lens's form: the rise of a quantity over a
/// small step `h` (an axis of that form), `ahead` (its value a step h on) less `here`, over h,
/// as the step shrinks from `reach`; marked there as this lens.
pub fn slope_of<'b, T: Unit, D: Dimension + Per<X>, X: Dimension>(
    b: &'b Build<T>,
    ahead: N<'b, D>,
    here: N<'b, D>,
    h: N<'b, X>,
    reach: N<'b, X>,
) -> N<'b, <D as Per<X>>::Out> {
    b.part("small-step", "the rise over a small step", 0., || {
        rise_over_step(b, ahead, here, h, reach)
    })
}

static LAW: Law = Law::new("small-step");

/// The derivative's own law, as a law called: the slope of `f` at `x`, its rise over a step
/// h, as h shrinks from `reach` (by the limit's own law).
pub fn slope_at(f: impl Fn(f64) -> f64, x: f64, reach: f64) -> f64 {
    let here = f(x);
    LAW.gives(limit_of(|h| (f(x + h) - here) / h, 0., reach, 30))
}

/// [`slope_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let h = b.axis::<Pure>(1);
    let x = b.number(2.);
    slope_of(&b, b.square(x + h), b.square(x), h, b.number(0.1));
    b.finish()
}

/// Small steps as a form: y′ = −k·y from y = 1, each step yₙ₊₁ = yₙ + h·(−k·yₙ): along the line
/// through the point with the slope there, for a run h.
pub fn small_step_form() -> Form {
    let b = Build::<Pure>::new();
    let h = b.slider(STEP, Letter::new("h"));
    let k = b.slider(RATE, Letter::new("k"));
    let n = b.constant::<Pure>(0., "n");
    let y = b.prev(Letter::<Pure>::new("y(n)"));
    let rate = b.named(-(k * y), RATE_NOW);
    // The next point: along the line through this one with the slope there, a run h.
    let next = b.named(along(&b, y, rate, h), NEXT);
    let one = b.number(1.);
    let after = b.named(b.iterate(n, next, one), Y);
    // Steps of h all the way to a time t multiply by (1 − k·h)^(t/h); as h shrinks, its
    // limit, the curve the steps come to.
    let hx = b.name::<Pure>(b.axis::<Pure>(0), "h");
    let tx = b.axis::<Pure>(1);
    let ratio = one - k * hx;
    let all = b.name::<Pure>(to_the_real(&b, ratio, tx / hx), "(1 − k·h)^(t/h)");
    b.hush(all);
    b.named(approach(&b, all, hx, b.number(0.), b.number(0.1)), LIMIT);
    b.root(after);
    b.finish()
}

/// The steps needed to reach the end.
fn steps_to_end(run: &Run) -> f64 {
    (STEP_END / run.slider(STEP).value().max(1e-3)).ceil()
}

/// Steps taken so far: all of them in [`SHOWN`] seconds, then still.
fn step_after(run: &mut Run) {
    run.here = [0., STEP_END, 0.];
    let most = steps_to_end(run);
    let n = (run.t() / SHOWN * most).floor().clamp(0., most);
    if (run.get("n") - n).abs() > 0.5 {
        run.set_const("n", n);
    }
}

/// Every step's (t, y) up to the one taken, computed from the form's own step.
fn path(run: &Run) -> Vec<[f64; 2]> {
    let h = run.slider(STEP).value();
    let n = run.get("n").max(0.) as usize;
    let mut r = run.clone();
    (0..=n)
        .map(|j| {
            r.set_const("n", j as f64);
            [j as f64 * h, r.get("y")]
        })
        .collect()
}

/// Worked out apart: each step multiplies by 1 − k·h, so yₙ = (1 − k·h)ⁿ.
pub(crate) fn step_law(h: f64, k: f64, n: f64) -> f64 {
    (1. - k * h).powf(n)
}

/// The curve the steps come to as they shrink, at time `t`, from the form.
fn steps_come_to(run: &Run, t: f64) -> f64 {
    run.value_of(LIMIT, [0., t, 0.])
}

fn step_rows(run: &Run) -> Vec<Observable> {
    let (h, k) = (run.slider(STEP).value(), run.slider(RATE).value());
    let n = run.get("n");
    let t = n * h;
    let y = run.get("y");
    vec![
        Row::new("y after n steps", pure(y))
            .against(pure(step_law(h, k, n)))
            .row(),
        Row::new("steps taken", counted::<Steps>(whole(n, usize::MAX) as f64)).row(),
        Row::new("miss from e^(−kt)", pure(y - (-k * t).exp())).row(),
        Row::new(
            "y at t = 5 as h → 0",
            pure(finite(steps_come_to(run, STEP_END))),
        )
        .against(pure((-k * STEP_END).exp()))
        .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// Time across, the quantity up.
const GRAPH: Frame = Frame::in_box([0.25, 0.13], [1.35, 0.88], (0., STEP_END), (0., 1.05));

fn step_draw(run: &Run, stage: &mut Stage) {
    let k = run.slider(RATE).value();
    GRAPH.axes_plain(stage);
    for j in 0..=5 {
        let t = f64::from(j);
        let p = GRAPH.at([t, 0.]);
        stage.tag(
            [p[0], p[1] + 0.05],
            crate::short(t),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    // The curve the steps come to as they shrink, faint.
    let curve = crate::curve(0., STEP_END, 100, |t| (-k * t).exp());
    GRAPH.curve(stage, &curve, 0.002, ink::INK, 0.5);
    let pts = path(run);
    let line: Vec<[f32; 2]> = pts.iter().map(|p| GRAPH.at(*p)).collect();
    stage.path(&line, 0.003, ink::VIOLET, 0.95, 0.3);
    for p in &line {
        stage.disc(*p, 0.006, ink::VIOLET, 0.9, 0.2);
    }
    // The newest step: the line through the point with the slope there, for a run h.
    if let Some(&[t, y]) = pts.last() {
        let h = run.slider(STEP).value();
        let s = -k * y;
        stage.line(
            GRAPH.at([t, y]),
            GRAPH.at([t + h, y + s * h]),
            0.004,
            ink::GOLD,
            0.95,
            0.5,
        );
        stage.disc(GRAPH.at([t, y]), 0.011, ink::GOLD, 1., 0.8);
    }
    stage.tag(
        [0.25, 0.08],
        format!("steps of h = {}", crate::short(run.slider(STEP).value())),
        ink::INK,
        Anchor::Start,
    );
}

fn step_plot(run: &Run) -> Plot {
    let k = run.slider(RATE).value();
    let pts = path(run);
    Plot {
        x: Axis::new("time", 0., STEP_END),
        y: Axis::new("quantity", 0., 1.05),
        series: vec![
            Series::measured("steps", Trace::Dots, pts, ink::VIOLET),
            Series::law("e^(−kt)", 0., STEP_END, 100, |t| (-k * t).exp()),
        ],
    }
}

fn step_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pts = path(run);
    let h = run.slider(STEP).value();
    let (t, y) = pts.last().map_or((0., 1.), |p| (p[0], p[1]));
    let s = -run.slider(RATE).value() * y;
    algebra::places(
        run,
        &[
            Y.at(GRAPH.at([t, y])),
            RATE_NOW.at(GRAPH.at([t + h / 2., y + s * h / 2.])),
            NEXT.at(GRAPH.at([t + h, y + s * h + 0.04])),
            LIMIT.at(GRAPH.at([STEP_END, (-run.slider(RATE).value() * STEP_END).exp()])),
        ],
    )
}

pub static SMALL_STEP_SPEC: Spec = Spec {
    after: Some(step_after),
    ..Spec::new(
        small_step_form,
        step_rows,
        step_draw,
        step_plot,
        step_places,
    )
};

pub const SMALL_STEP: Lens = Lens {
    formula: Some("derivative"),
    params: STEP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("small-step", |_| formed(&SMALL_STEP_SPEC, STEP_PARAMS))
};
