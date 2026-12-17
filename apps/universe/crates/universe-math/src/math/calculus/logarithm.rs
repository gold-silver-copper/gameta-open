use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::calculus::growing;
use crate::math::functions::{ln, ln_of};
use crate::math::pure;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, curve,
    ink,
};

const BASE: Slider<Pure> = Slider::new(0, Range::new("base", 1.5, 10., 2.).sym("b"));
/// Where the value reached stands among the sliders.
const VALUE_REACHED_AT: usize = 1;
const VALUE_REACHED: Slider<Pure> = Slider::new(
    VALUE_REACHED_AT,
    Range::new("the value reached", 1.5, 100., 8.)
        .log()
        .sym("x"),
);

const LOG_PARAMS: &[Param] = &[BASE.param, VALUE_REACHED.param];

const Y: Letter<Pure> = Letter::new("y");
const LN_B: Letter<Pure> = Letter::new("ln b");

/// The logarithm as a form: y = ∫ ln b · y dt from 1 (growth's own law, stepped), multiplied
/// by b every unit of time; the time it takes to reach x is log_b x.
pub fn log_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(BASE, Letter::new("b"));
    let x = f.slider(VALUE_REACHED, Letter::new("x"));
    // Both logarithms by the logarithm function's own law, one part.
    let k = f.named(ln_of(&f, b), LN_B);
    let one = f.constant::<Pure>(1., "y₀");
    // Growing at ln b in proportion to what is there: growth's own law, stepped.
    let y = f.named(growing(&f, k, one), Y);
    let lx = ln_of(&f, x);
    f.join(lx, k);
    // The power b is raised to for x.
    f.name::<Pure>(lx / k, "log_b x");
    f.root(y);
    f.finish()
}

/// log_b v, from the sliders, by the logarithm function's own law.
fn log_law(run: &Run, v: f64) -> f64 {
    ln(v) / ln(run.slider(BASE).value().max(1.0001))
}

/// log_b v worked out apart.
fn log_apart(run: &Run, v: f64) -> f64 {
    v.ln() / run.slider(BASE).value().max(1.0001).ln()
}

/// How long it runs before starting again: past x times x and past 100.
fn log_span(run: &Run) -> f64 {
    let x = run.slider(VALUE_REACHED).value();
    log_law(run, x * x).max(log_law(run, 100.)) * 1.05
}

fn log_pace(run: &Run) -> f64 {
    log_span(run) / 6.
}

/// The values whose times are read off: x, its square, and the base's whole powers.
fn log_marks(run: &Run) -> Vec<f64> {
    let (b, x) = (
        run.slider(BASE).value().max(1.0001),
        run.slider(VALUE_REACHED).value(),
    );
    let mut m = vec![x, x * x];
    let mut p = b;
    while p < x * x * 1.01 && m.len() < 40 {
        m.push(p);
        p *= b;
    }
    m
}

/// The time `v` was first reached, as kept in the run's log.
fn log_time_to(run: &Run, v: f64) -> Option<f64> {
    run.log
        .iter()
        .find(|c| (c[0] - v).abs() < 1e-9 * v.abs().max(1.))
        .map(|c| c[1])
}

/// Steps fine enough to read every crossing off; each crossing kept as it happens; from the
/// start again when the time is up.
fn log_after(run: &mut Run) {
    let span = log_span(run);
    run.steps.h = crate::Step::new(span / 500.).unwrap_or(run.steps.h);
    if run.t() >= span {
        run.restart();
    }
    if run.t() <= 0. {
        run.log.clear();
    }
    let pts = run.steps.trace();
    for v in log_marks(run) {
        if log_time_to(run, v).is_some() {
            continue;
        }
        let hit = pts.windows(2).find_map(|w| match w {
            [a, b] if a[1] < v && b[1] >= v => {
                Some(a[0] + (v - a[1]) / (b[1] - a[1]).max(1e-300) * (b[0] - a[0]))
            }
            _ => None,
        });
        if let Some(t) = hit {
            run.log.push([v, t]);
        }
    }
}

fn log_rows(run: &Run) -> Vec<Observable> {
    let (b, x) = (run.slider(BASE).value(), run.slider(VALUE_REACHED).value());
    // Multiplied by b every unit of time: b to the time.
    let mut out = vec![
        Row::new("grown to", run.q(Y))
            .against(pure(b.powf(run.t())))
            .row(),
    ];
    // The times the growth takes, against the power b is raised to for x (ln x / ln b,
    // worked out apart) and twice it for x times x.
    let log_b = pure(log_apart(run, x));
    out.push(
        Row::new("log_b x, ln x over ln b", pure(run.get("log_b x")))
            .against(log_b)
            .row(),
    );
    if let Some(t) = log_time_to(run, x) {
        out.push(Row::new("time to reach x", pure(t)).against(log_b).row());
    }
    if let Some(t) = log_time_to(run, x * x) {
        out.push(
            Row::new("time to reach x times x", pure(t))
                .against(log_b * 2.)
                .row(),
        );
    }
    out.push(Row::new("time now", pure(run.t())).row());
    out
}

/// The picture's place of (t, v): time across, v on a ladder of ratios.
fn log_at(run: &Run, t: f64, v: f64) -> [f32; 2] {
    let span = log_span(run);
    [
        0.2 + 1.2 * (t / span) as f32,
        0.88 - 0.74 * (log_law(run, v.max(1.)) / span) as f32,
    ]
}

fn log_draw(run: &Run, stage: &mut Stage) {
    // The growth on a ladder of ratios (each rung b times the one below): equal times
    // climb equal rungs. A rule at x, dropped to the time it was reached.
    let (b, x) = (
        run.slider(BASE).value().max(1.0001),
        run.slider(VALUE_REACHED).value(),
    );
    let span = log_span(run);
    let at = |t: f64, v: f64| log_at(run, t, v);
    let mut p = 1.;
    let mut rung = 0;
    while log_law(run, p) <= span && rung < 40 {
        let y = at(0., p)[1];
        stage.line([0.2, y], [1.4, y], 0.0012, ink::WALL, 0.9, 0.);
        if rung < 8 || rung % 4 == 0 {
            stage.tag([0.18, y + 0.01], crate::short(p), ink::DIM, Anchor::End);
        }
        p *= b;
        rung += 1;
    }
    let pts: Vec<[f32; 2]> = run
        .steps
        .trace()
        .iter()
        .step_by(6)
        .map(|q| at(q[0], q[1]))
        .chain([at(run.t(), run.get("y"))])
        .collect();
    stage.path(&pts, 0.003, ink::VIOLET, 1., 0.5);
    for (v, c) in [(x, ink::GOLD), (x * x, ink::WARM)] {
        let y = at(0., v)[1];
        stage.line([0.2, y], [1.4, y], 0.002, c, 0.7, 0.2);
        if let Some(t) = log_time_to(run, v) {
            let q = at(t, v);
            stage.line(q, [q[0], 0.88], 0.002, c, 0.9, 0.3);
            stage.disc(q, 0.01, c, 1., 0.9);
            stage.tag([q[0], 0.95], crate::short(t), c, Anchor::Middle);
        }
    }
    stage.line([0.2, 0.88], [1.4, 0.88], 0.002, ink::WALL, 1., 0.);
    stage.tag(
        [0.2, 0.07],
        format!(
            "times {b} every unit of time; gold x, orange x times x",
            b = crate::short(b)
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn log_plot(run: &Run) -> Plot {
    let x = run.slider(VALUE_REACHED).value();
    let law = curve(1., x * x, 120, |v| log_law(run, v));
    Plot {
        x: Axis::new("value reached", 1., x * x),
        y: Axis::fit("time taken", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured(
                "read off the growth",
                Trace::Dots,
                run.log.clone(),
                ink::GOLD,
            ),
            Series::theory("the logarithm", Trace::Line, law),
        ],
    }
}

/// The quantity at its newest point, its rate just ahead, ln b on the first rung.
fn log_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = log_at(run, run.t(), run.get("y"));
    let b = log_at(run, 0., run.slider(BASE).value());
    algebra::places(run, &[Y.at(p), LN_B.at([0.2, b[1]])])
}

pub static LOG_SPEC: Spec = Spec {
    pace: log_pace,
    after: Some(log_after),
    ..Spec::new(log_form, log_rows, log_draw, log_plot, log_places)
};

/// The formed logarithm, as a lens that holds it keeps it.
pub fn logarithm() -> Algebra {
    Algebra::new(&LOG_SPEC, LOG_PARAMS)
}

/// log_b v, b the held logarithm's base: its own form's log_b x at x = v, with whatever is
/// taken away inside it.
pub fn log_of(log: &Algebra, v: f64) -> f64 {
    let run = &log.run;
    let mut params = run.params.clone();
    if let Some(x) = params.get_mut(VALUE_REACHED_AT) {
        *x = v;
    }
    let state = vec![0.; run.form.nodes.len() * run.form.pieces()];
    let at = algebra::At {
        params: &params,
        ..run.at_here(&state, [0.; 3])
    };
    let values = run.form.eval(&at);
    run.form
        .named("log_b x")
        .and_then(|i| values.get(i).copied())
        .unwrap_or_else(|| log_law(run, v))
}

pub const LOGARITHM: Lens = Lens {
    formula: Some("logarithm"),
    params: LOG_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("logarithm", |_| {
        Box::new(Algebra::new(&LOG_SPEC, LOG_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("logarithm");

/// The logarithm's own law, as a law called: the time ln(to/from)/k growth at rate `k`
/// takes from `from` to `to`.
pub fn time_to_grow(k: f64, from: f64, to: f64) -> f64 {
    LAW.gives(crate::math::functions::ln(to / from) / k)
}

/// The logarithm's own law, as a law called: log_base x, the time growth that multiplies by
/// `base` each unit of time takes to reach `x` from 1, ln x / ln base.
pub fn log_base(base: f64, x: f64) -> f64 {
    LAW.gives(crate::math::functions::ln(x) / crate::math::functions::ln(base))
}

/// The logarithm's own law, as a law called: ln x as the area ∫₁ˣ dt/t under 1/t (x above
/// 0), added up by the integral's own law.
pub fn ln_by_area(x: f64) -> f64 {
    LAW.gives(crate::math::calculus::area_of(|t| 1. / t, 1., x, 2000))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_formed_times_are_the_logarithm_and_without_growth_they_are_not() {
        let mut l = Algebra::new(&LOG_SPEC, LOG_PARAMS);
        l.set(&[3., 5.]);
        for _ in 0..330 {
            l.step(crate::dt!(1. / 60.));
        }
        let a = log_time_to(&l.run, 5.).unwrap_or(f64::NAN);
        let b = log_time_to(&l.run, 25.).unwrap_or(f64::NAN);
        assert!((a / (5f64.ln() / 3f64.ln()) - 1.).abs() < 0.01, "{a}");
        assert!((b / (2. * a) - 1.).abs() < 0.01, "{b}");
        l.switch(1, false);
        for _ in 0..330 {
            l.step(crate::dt!(1. / 60.));
        }
        // Without growth nothing is there to grow: 5 is never reached.
        l.run.restart();
        for _ in 0..330 {
            l.step(crate::dt!(1. / 60.));
        }
        assert!(log_time_to(&l.run, 5.).is_none());
    }
}
