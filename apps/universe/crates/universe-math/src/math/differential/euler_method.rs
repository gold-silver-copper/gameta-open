use super::forced::{
    DY_DT, FIELD, Window, Y, exact, field_on_path, forced_form, miss_row, stepped, steps,
};
use crate::algebra::{self, Form, Run, Spec};
use crate::math::calculus::tangent_line;
use crate::math::number::formed;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Count, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage,
    Trace, ink,
};

const PULL_BACK: Slider<Pure> = Slider::new(0, Range::new("pull back", 0.2, 2., 0.6).sym("k"));
const START: Slider<Pure> = Slider::new(1, Range::new("start", -1., 4., 0.3).sym("y₀"));
const STEP: Slider<Pure> = Slider::new(2, Range::new("step", 0.02, 0.8, 0.05).log().sym("h"));

pub(crate) const EULER_PARAMS: &[Param] = &[PULL_BACK.param, START.param, STEP.param];

/// Euler's method as a form: the slope field's dy/dt = k·(2 + sin(t + 1) − y) (its own law), each
/// step of h taken along the slope where the step starts.
pub fn euler_form() -> Form {
    forced_form(false)
}

fn euler_after(run: &mut Run) {
    let h = run.get_param(2);
    steps(run, Method::Euler, h);
}

/// Where the next step lands from the closed form's y now, along the field's slope there (the
/// form's own slope field), by Euler's own law.
fn next_step(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let y = exact(k, y0, t);
    let slope = run.value_of(FIELD, [t, y, 0.]);
    euler_step(y, slope, run.steps.h.s())
}

/// Where the next step lands from the closed form's y now along its tangent line, the slope the
/// form's own slope field (the linearization's own law).
fn along_tangent(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let y = exact(k, y0, t);
    let slope = run.value_of(FIELD, [t, y, 0.]);
    tangent_line(y, slope, t, t + run.steps.h.s())
}

fn euler_rows(run: &Run) -> Vec<Observable> {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let y = val(run, "y");
    let law = exact(k, y0, t);
    vec![
        Row::new(
            "the next step, along the tangent line",
            pure(along_tangent(run)),
        )
        .against(pure(exact(
            run.get_param(0),
            run.get_param(1),
            run.steps.t + run.steps.h.s(),
        )))
        .row(),
        Row::new("y by Euler's steps", pure(y))
            .against(pure(law))
            .row(),
        Row::new("the next step, by Euler's law", pure(next_step(run)))
            .against(pure(exact(k, y0, t + run.steps.h.s())))
            .row(),
        miss_row("miss", run, y, law, Method::Euler),
        field_on_path(run),
        Count::new(
            "steps taken",
            (t / run.steps.h.s()).round().max(0.) as u64,
            "steps",
        )
        .row(),
    ]
}

/// The field, the closed form, and the steps: each a straight piece along the slope where it
/// starts.
fn euler_draw(run: &Run, stage: &mut Stage) {
    let w = Window::now(run);
    w.field(run, stage);
    w.law(run, stage);
    let pts = stepped(run, &w);
    stage.path(&pts, 0.003, ink::VIOLET, 0.95, 0.4);
    if pts.len() < 160 {
        for p in &pts {
            stage.disc(*p, 0.0065, ink::VIOLET, 1., 0.6);
        }
    }
    let (t, y, s) = (run.steps.t, val(run, "y"), val(run, "dy/dt"));
    let h = run.steps.h.s();
    stage.line(
        w.to(t, y),
        w.to(t + h, y + h * s),
        0.003,
        ink::GOLD,
        0.95,
        0.4,
    );
    stage.tag(
        [w.to(t, y)[0], w.to(t, y)[1] - 0.05],
        format!("h = {}", crate::short(h)),
        ink::GOLD,
        Anchor::Middle,
    );
}

fn euler_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("y", -1.2, 4.4);
    p.series
        .push(Series::theory("level", Trace::Level, vec![[0., 2.]]));
    p
}

fn euler_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = Window::now(run);
    let (t, y, s) = (run.steps.t, val(run, "y"), val(run, "dy/dt"));
    let h = run.steps.h.s();
    algebra::places(run, &[Y.at(w.to(t, y)), DY_DT.at(w.to(t + h, y + h * s))])
}

pub static EULER_METHOD_SPEC: Spec = Spec {
    h: crate::step!(0.05),
    after: Some(euler_after),
    ..Spec::new(euler_form, euler_rows, euler_draw, euler_plot, euler_places)
};

pub const EULER_METHOD: Lens = Lens {
    formula: Some("eulers-method"),
    params: EULER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Step again"),
    ..crate::math::spine::lens_of("euler-method", |_| formed(&EULER_METHOD_SPEC, EULER_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("euler-method");

/// Euler's method's own law, as a law called: one step of `h` from `y` along the slope
/// `slope` where the step starts, y + h·slope.
pub fn euler_step(y: f64, slope: f64, h: f64) -> f64 {
    LAW.gives(y + h * slope)
}
