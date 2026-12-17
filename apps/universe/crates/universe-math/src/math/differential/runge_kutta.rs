use super::forced::{
    DY_DT, FIELD, Window, Y, exact, field_on_path, forced_form, miss_row, stepped, steps,
};
use crate::algebra::{self, Form, Run, Spec};
use crate::math::differential::euler_step;
use crate::math::number::formed;
use crate::math::series::taylor_sum;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const PULL_BACK: Slider<Pure> = Slider::new(0, Range::new("pull back", 0.2, 2., 0.6).sym("k"));
const START: Slider<Pure> = Slider::new(1, Range::new("start", -1., 4., 0.3).sym("y₀"));
const STEP: Slider<Pure> = Slider::new(2, Range::new("step", 0.05, 1.2, 0.6).log().sym("h"));

pub(crate) const RK_PARAMS: &[Param] = &[PULL_BACK.param, START.param, STEP.param];

/// Runge–Kutta as a form: the slope field's dy/dt = k·(2 + sin(t + 1) − y), each step of h
/// taken by four slopes (at its start, twice at its middle, at its end) averaged.
pub fn runge_kutta_form() -> Form {
    forced_form(false)
}

fn rk_after(run: &mut Run) {
    let h = run.get_param(2);
    steps(run, Method::Rk4, h);
}

/// One step of Runge–Kutta from the closed form's y now: four slopes of the form's own slope
/// field, each found where Euler's own law takes y by a half step, a half step and a whole
/// step along the slope before it, averaged with weights 1, 2, 2, 1.
fn next_step(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let h = run.steps.h.s();
    let y = exact(k, y0, t);
    let slope = |t: f64, y: f64| run.value_of(FIELD, [t, y, 0.]);
    let k1 = slope(t, y);
    let k2 = slope(t + h / 2., euler_step(y, k1, h / 2.));
    let k3 = slope(t + h / 2., euler_step(y, k2, h / 2.));
    let k4 = slope(t + h, euler_step(y, k3, h));
    y + h * (k1 + 2. * k2 + 2. * k3 + k4) / 6.
}

/// The next step by Taylor's sum to h³ (its own law) of the closed form's y now: its slopes from
/// the equation, y′ = k·(2 + sin(t + 1) − y), y″ = k·(cos(t + 1) − y′), y‴ = k·(−sin(t + 1) − y″).
fn by_taylor(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let h = run.steps.h.s();
    let y = exact(k, y0, t);
    let y1 = k * (2. + (t + 1.).sin() - y);
    let y2 = k * ((t + 1.).cos() - y1);
    let y3 = k * (-(t + 1.).sin() - y2);
    taylor_sum(&[y, y1, y2, y3], h)
}

fn rk_rows(run: &Run) -> Vec<Observable> {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let y = val(run, "y");
    let law = exact(k, y0, t);
    vec![
        Row::new("the next step, by Taylor's sum", pure(by_taylor(run)))
            .against(pure(exact(
                run.get_param(0),
                run.get_param(1),
                run.steps.t + run.steps.h.s(),
            )))
            .row(),
        Row::new("y by Runge–Kutta", pure(y))
            .against(pure(law))
            .row(),
        Row::new("the next step, by Euler's half steps", pure(next_step(run)))
            .against(pure(exact(k, y0, t + run.steps.h.s())))
            .row(),
        miss_row("Runge–Kutta's miss", run, y, law, Method::Rk4),
        field_on_path(run),
    ]
}

fn rk_draw(run: &Run, stage: &mut Stage) {
    let w = Window::now(run);
    w.field(run, stage);
    w.law(run, stage);
    let pts = stepped(run, &w);
    stage.path(&pts, 0.0035, ink::GOLD, 0.95, 0.4);
    for p in &pts {
        stage.disc(*p, 0.008, ink::GOLD, 1., 0.6);
    }
    let (t, y) = (run.steps.t, val(run, "y"));
    stage.tag(
        [w.to(t, y)[0], w.to(t, y)[1] - 0.05],
        format!("h = {}", crate::short(run.steps.h.s())),
        ink::GOLD,
        Anchor::Middle,
    );
}

fn rk_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("y", -1.2, 4.4);
    p
}

fn rk_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = Window::now(run);
    let (t, y, s) = (run.steps.t, val(run, "y"), val(run, "dy/dt"));
    let h = run.steps.h.s();
    algebra::places(run, &[Y.at(w.to(t, y)), DY_DT.at(w.to(t + h, y + h * s))])
}

pub static RUNGE_KUTTA_SPEC: Spec = Spec {
    h: crate::step!(0.05),
    after: Some(rk_after),
    ..Spec::new(runge_kutta_form, rk_rows, rk_draw, rk_plot, rk_places)
};

pub const RUNGE_KUTTA: Lens = Lens {
    params: RK_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Step again"),
    ..crate::math::spine::lens_of("runge-kutta", |_| formed(&RUNGE_KUTTA_SPEC, RK_PARAMS))
};
