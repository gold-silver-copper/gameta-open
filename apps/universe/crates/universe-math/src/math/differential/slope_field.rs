use super::forced::{
    DY_DT, LEVEL, PHASE, PULL, SWING, Window, Y, exact, exact_slope, field_on_path, forced_form,
    steps,
};
use crate::math::{pure, val};

use crate::algebra::{self, Build, Form, N, Run, Spec};
use crate::math::functions::rise_over_run;
use crate::math::number::formed;
use crate::math::trigonometry::sine;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const PULL_BACK: Slider<Pure> = Slider::new(0, Range::new("pull back", 0.2, 2., 0.6).sym("k"));
const START: Slider<Pure> = Slider::new(1, Range::new("start", -1., 4., 0.3).sym("y₀"));

pub(crate) const FIELD_PARAMS: &[Param] = &[PULL_BACK.param, START.param];

/// The slope field's own law: f(t, y) = k·(2 + sin(t + 1) − y), the sine by its own law. The
/// swing, the pull back and the slope. The slope field's lens and its entry both compute
/// through it.
pub(crate) fn slope<'b>(
    b: &'b Build<Pure>,
    k: N<'b, One>,
    t: N<'b, One>,
    y: N<'b, One>,
) -> [N<'b, One>; 3] {
    let level = b.constant::<Pure>(LEVEL, "level");
    let phase = b.constant::<Pure>(PHASE, "1");
    let swing = sine(b, t + phase);
    let pull = -y;
    let rate = k * b.sum(&[level, swing, pull]);
    [swing, pull, rate]
}

/// The slope field's own law, as a part of another lens's form: the slope dy/dt = k·(2 +
/// sin(t + 1) − y) at the time `t` and the value `y`, marked there as this lens.
pub fn slope_part<'b>(
    b: &'b Build<Pure>,
    k: N<'b, One>,
    t: N<'b, One>,
    y: N<'b, One>,
) -> N<'b, One> {
    b.part("slope-field", "the slope where it is", 0., || {
        let [.., rate] = slope(b, k, t, y);
        rate
    })
}

/// [`slope_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    slope_part(&b, b.number(0.6), b.number(1.), b.number(0.5));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("slope-field");

/// The slope field's own law, as a law called: the path through the field dy/dt = f(t, y)
/// from y₀ at t₀, keeping to the slope where it is, in small steps of `h`, as far as `t`.
pub fn path_through(f: impl Fn(f64, f64) -> f64, y0: f64, t0: f64, t: f64, h: f64) -> f64 {
    let n = ((t - t0) / h.max(1e-9)).ceil().max(0.) as usize;
    let dt = if n == 0 { 0. } else { (t - t0) / n as f64 };
    let mut y = y0;
    for i in 0..n {
        y += dt * f(t0 + i as f64 * dt, y);
    }
    LAW.gives(y)
}

/// The slope field as a form: dy/dt = k·(2 + sin(t + 1) − y) (the sine's own law), a slope at
/// every point of the plane of t and y, and the path through it from y₀ that keeps to the slope where it is.
pub fn slope_field_form() -> Form {
    forced_form(true)
}

/// Small steps, four slopes each: the path as the field gives it.
fn field_after(run: &mut Run) {
    steps(run, Method::Rk4, 0.05);
}

/// The path's rise over a small run now, by the closed form (the graph's own law).
fn rise(run: &Run) -> f64 {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    rise_over_run(|s| exact(k, y0, s), t, 1e-6)
}

fn field_rows(run: &Run) -> Vec<Observable> {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    vec![
        Row::new("the path's rise over run", pure(rise(run)))
            .against(pure(val(run, "dy/dt")))
            .row(),
        Row::new("y", run.q(Y)).against(pure(exact(k, y0, t))).row(),
        Row::new("slope of the path", run.q(DY_DT))
            .against(pure(exact_slope(k, y0, t)))
            .row(),
        field_on_path(run),
    ]
}

fn field_draw(run: &Run, stage: &mut Stage) {
    let w = Window::now(run);
    w.field(run, stage);
    w.law(run, stage);
    let path: Vec<[f32; 2]> = run.history_of(Y).iter().map(|p| w.to(p[0], p[1])).collect();
    stage.path(&path, 0.0035, ink::GOLD, 0.95, 0.4);
    let (t, y, s) = (run.steps.t, val(run, "y"), val(run, "dy/dt"));
    stage.disc(w.to(t, y), 0.013, ink::GOLD, 1., 0.8);
    // The slope where the path is now, the stroke it follows.
    stage.line(
        w.to(t - 0.6, y - 0.6 * s),
        w.to(t + 0.6, y + 0.6 * s),
        0.003,
        ink::INK,
        0.9,
        0.3,
    );
    stage.tag(
        [w.to(t, y)[0], w.to(t, y)[1] - 0.05],
        format!("slope {}", crate::short(s)),
        ink::INK,
        Anchor::Middle,
    );
}

fn field_plot(run: &Run) -> Plot {
    let measured = run.history_of(Y);
    let (k, y0) = (run.get_param(0), run.get_param(1));
    let law: Vec<[f64; 2]> = measured
        .iter()
        .map(|p| [p[0], exact(k, y0, p[0])])
        .collect();
    let t1 = measured.last().map_or(1., |p| p[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("y", -1.2, 4.4),
        series: vec![
            Series::measured("y along the field", Trace::Line, measured, ink::GOLD),
            Series::theory("closed form", Trace::Line, law),
        ],
    }
}

fn field_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = Window::now(run);
    let (t, y, s) = (run.steps.t, val(run, "y"), val(run, "dy/dt"));
    algebra::places(
        run,
        &[
            Y.at(w.to(t, y)),
            DY_DT.at(w.to(t + 0.6, y + 0.6 * s)),
            SWING.at(w.to(t, 4.2)),
            PULL.at(w.to(t, -1.)),
        ],
    )
}

pub static SLOPE_FIELD_SPEC: Spec = Spec {
    h: crate::step!(0.05),
    after: Some(field_after),
    ..Spec::new(
        slope_field_form,
        field_rows,
        field_draw,
        field_plot,
        field_places,
    )
};

pub const SLOPE_FIELD: Lens = Lens {
    formula: Some("direction-field"),
    params: FIELD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("slope-field", |_| formed(&SLOPE_FIELD_SPEC, FIELD_PARAMS))
};
