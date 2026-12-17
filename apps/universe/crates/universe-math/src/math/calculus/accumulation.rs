use super::*;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::pure;
use crate::math::trigonometry::{sin, sine};
use crate::units::{Pure, Times};
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};

const STEP: Slider<Pure> = Slider::new(0, Range::new("step", 0.05, 1., 0.5).log().sym("h"));
const WOBBLE_RATE: Slider<Pure> =
    Slider::new(1, Range::new("wobble of the rate", 0., 0.9, 0.7).sym("w"));

pub const ACC_PARAMS: &[Param] = &[STEP.param, WOBBLE_RATE.param];

const R: Letter<Pure> = Letter::new("r");
const W_SIN_T: Letter<Pure> = Letter::new("w·sin(t)");
const A: Letter<Pure> = Letter::new("A");
pub const ACC_END: f64 = 12.;

/// The integral's own law, as a part of another lens's form: the area under `f` along its
/// axis `x` from `lo` to `hi` (below the axis counted less), added up in small pieces,
/// marked there as this lens.
pub fn area_under<'b, T: crate::units::Unit, D: Times<X>, X>(
    b: &'b Build<T>,
    f: N<'b, D>,
    x: N<'b, X>,
    lo: N<'b, X>,
    hi: N<'b, X>,
) -> N<'b, <D as Times<X>>::Out> {
    b.part("accumulation", "the area added up", 0., || {
        b.definite(f, x, lo, hi)
    })
}

/// [`area_under`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    area_under(&b, x, x, b.number(0.), b.number(1.));
    b.finish()
}

/// The area under a rate as a form: A = ∫ r dt, r = 1 + w·sin t, added a step at a time.
pub fn accumulation_form() -> Form {
    let b = Build::<Pure>::new();
    let w = b.slider(WOBBLE_RATE, Letter::new("w"));
    let ws = b.named(w * sine(&b, b.t()), W_SIN_T);
    b.term(ws, "the wobble");
    let r = b.named(b.number(1.) + ws, R);
    let area = b.named(b.integral::<Pure>(None), A);
    b.mark(area, "added a step at a time", 0., Some("small-step"));
    b.feed(area, r);
    b.root(area);
    b.finish()
}

/// Each step as the slider sets it, a plain step (its rate at its start); from the start
/// again when the time is up.
fn acc_after(run: &mut Run) {
    run.steps.method = Method::Euler;
    run.steps.h = crate::Step::new(run.slider(STEP).value().max(1e-3)).unwrap_or(run.steps.h);
    if run.t() > ACC_END {
        run.restart();
    }
}

fn acc_pace(_: &Run) -> f64 {
    1.5
}

/// The antiderivative's rise from the start.
fn acc_exact(run: &Run, t: f64) -> f64 {
    t + run.slider(WOBBLE_RATE).value() * (1. - t.cos())
}

/// The strips' area from 0 to `t` at a step `h` (its size: the same from either side), each
/// strip as tall as the rate at its start, the last cut at t: a sum that shrinks smoothly
/// with h to the area.
fn strips(run: &Run, t: f64, h: f64) -> f64 {
    let w = run.slider(WOBBLE_RATE).value();
    let h = h.abs().max(1e-9);
    std::iter::successors(Some(0.), |at| Some(at + h))
        .take_while(|&at| at < t)
        .map(|at| (1. + w * sin(at)) * h.min(t - at))
        .sum()
}

/// The halvings the strips' limit is read over: the step down from the slider's to 2⁻⁷ of
/// it, the strips' miss then under a hundredth of the first (the row's law is held to the gate's
/// 5%).
const HALVINGS: usize = 7;

/// The strips' area to the steps' time `t`, each as tall as the rate at its start, worked apart
/// from every law: what the steps add.
fn strips_apart(run: &Run, t: f64, h: f64) -> f64 {
    let w = run.slider(WOBBLE_RATE).value();
    let n = (t / h).round().max(0.) as usize;
    (0..n).map(|k| (1. + w * (k as f64 * h).sin()) * h).sum()
}

fn acc_rows(run: &Run) -> Vec<Observable> {
    let t = run.t();
    let h = run.slider(STEP).value();
    vec![
        // The steps' area against the strips they add (the area itself is the strips' limit,
        // below).
        Row::new("area so far", run.q(A))
            .against(pure(strips_apart(run, run.steps.t, run.steps.h.s())))
            .row(),
        // The strips as the step shrinks, by the limit's own law.
        Row::new(
            "the strips' limit",
            pure(limit_of(|s| strips(run, t, s), 0., h, HALVINGS)),
        )
        .against(pure(acc_exact(run, t)))
        .row(),
        // The wobble in the rate now, by the sine's own law, against w·sin t worked apart.
        Row::new("the wobble now", run.q(W_SIN_T))
            .against(pure(run.slider(WOBBLE_RATE).value() * run.steps.t.sin()))
            .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// The strips under the rate: time across, the rate up (0.32 of the stage a unit).
const GRAPH: Frame = Frame::in_box([0.1, 0.21], [1.5, 0.85], (0., ACC_END), (0., 2.));

fn acc_draw(run: &Run, stage: &mut Stage) {
    let w = run.slider(WOBBLE_RATE).value();
    let rate = |t: f64| 1. + w * t.sin();
    let h = run.steps.h.s();
    // Each step a strip as tall as the rate at its start.
    let strips: Vec<[f64; 2]> = (0..)
        .map(|k| f64::from(k) * h)
        .take_while(|t| t + h <= run.t() + 1e-9)
        .map(|t| [t + h / 2., rate(t)])
        .collect();
    GRAPH.bars(stage, &strips, h, ink::VIOLET, 0.45);
    GRAPH.curve(
        stage,
        &crate::curve(0., ACC_END, 200, rate),
        0.003,
        ink::INK,
        0.9,
    );
    let floor = (GRAPH.at([0., 0.]), GRAPH.at([ACC_END, 0.]));
    stage.line(floor.0, floor.1, 0.002, ink::DIM, 1., 0.);
    stage.tag(
        [0.1, 0.07],
        format!("{} strips", (run.t() / h).round()),
        ink::MUTED,
        Anchor::Start,
    );
}

fn acc_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("time", 0., ACC_END),
        y: Axis::new("area", 0., ACC_END + 2.),
        series: vec![
            Series::measured(
                "strips",
                Trace::Line,
                run.history(run.form.root),
                ink::VIOLET,
            ),
            Series::law("antiderivative", 0., ACC_END, 100, |t| acc_exact(run, t)),
        ],
    }
}

/// The rate on its curve now, the area in the strips so far.
fn acc_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let t = run.t();
    let at = |v: f64| GRAPH.at([t, v]);
    let x = at(0.)[0];
    algebra::places(
        run,
        &[
            R.at(at(run.get("r"))),
            W_SIN_T.at([x, at(1.)[1] - 0.06]),
            A.at([0.1 + x * 0.5 - 0.05, at(0.3)[1]]),
        ],
    )
}

pub static ACCUMULATION_SPEC: Spec = Spec {
    h: crate::step!(0.5),
    pace: acc_pace,
    after: Some(acc_after),
    ..Spec::new(accumulation_form, acc_rows, acc_draw, acc_plot, acc_places)
};

pub const ACCUMULATION: crate::Lens = crate::Lens {
    formula: Some("riemann-sum"),
    params: ACC_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("accumulation", |_| {
        Box::new(Algebra::new(&ACCUMULATION_SPEC, ACC_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("accumulation");

/// The integral's own law, as a law called: the area under `f` from `a` to `b`, `steps`
/// pieces added up, each its width times f at its middle.
pub fn area_of(f: impl Fn(f64) -> f64, a: f64, b: f64, steps: usize) -> f64 {
    let n = steps.max(1);
    let w = (b - a) / n as f64;
    LAW.gives((0..n).map(|i| f(a + (i as f64 + 0.5) * w) * w).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_formed_strips_add_up_to_the_antiderivative_as_the_steps_shrink() {
        let miss = |h: f64| {
            let mut a = Algebra::new(&ACCUMULATION_SPEC, ACC_PARAMS);
            a.set(&[h, 0.7]);
            acc_after(&mut a.run);
            a.run.step(crate::dt!(6.));
            (a.run.get("A") - acc_exact(&a.run, a.run.t())).abs()
        };
        assert!(miss(0.01) < 0.01);
        assert!(miss(0.5) > 5. * miss(0.01));
        // Without the wobble the rate is 1 and the strips add up to the time itself.
        let mut a = Algebra::new(&ACCUMULATION_SPEC, ACC_PARAMS);
        a.set(&[0.25, 0.7]);
        a.switch(0, false);
        acc_after(&mut a.run);
        a.run.step(crate::dt!(3.));
        let (area, t) = (a.run.get("A"), a.run.t());
        assert!(
            (area - t).abs() < 1e-9 && (area - acc_exact(&a.run, t)).abs() > 0.1,
            "{area} {t}"
        );
    }
}
