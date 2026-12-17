use super::{by_n, march, taylor, taylor_of_sin, taylor_sum};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::factorial_of;
use crate::math::calculus::promised_c;
use crate::math::number::{at_x, formed, size_of, to_the_real, whole};
use crate::math::trigonometry::sine;
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const ABOUT: Slider<Pure> = Slider::new(0, Range::new("about", -3., 3., 0.).sym("a"));
const X: Slider<Pure> = Slider::new(1, Range::new("x₀", -6., 6., 2.5).sym("x₀"));

pub(crate) const REM_PARAMS: &[Param] = &[ABOUT.param, X.param];

const A: Letter<Pure> = Letter::new("a");
const X0: Letter<Pure> = Letter::new("x₀");
const T_N_X: Letter<Pure> = Letter::new("T(n)(x)");
const SIN_X: Letter<Pure> = Letter::new("sin x");
const R_N_X: Letter<Pure> = Letter::new("R(n)(x)");
const M_X_MINUS_A_N_PLUS_1_OVER_N_PLUS_1_FACT: Letter<Pure> =
    Letter::new("M·|x − a|^(n+1)/(n + 1)!");
const N_PLUS_1_FACT: Letter<Pure> = Letter::new("(n + 1)!");

/// The highest power the polynomial reaches.
const MOST: usize = 16;

/// How far the Taylor polynomial of sin x about a misses: R(n)(x) = sin x − T(n)(x). The miss
/// is the next derivative at some c between a and x times (x − a)^(n+1)/(n + 1)! (signed); every
/// derivative of the sine is at most M = 1 in size, so the miss is at most
/// M·|x − a|^(n+1)/(n + 1)!: sin x stays inside the band T(n)(x) ± that bound.
pub fn remainder_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(ABOUT, A);
    b.slider(X, X0);
    let n = b.constant::<Pure>(0., "n");
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let t = b.named(taylor_of_sin(&b, a, x, n), T_N_X);
    let s = b.named(sine(&b, x), SIN_X);
    let r = b.named(s - t, R_N_X);
    // M·|x − a|^(n+1)/(n + 1)!: the size by order's own law, the power by the power's, the
    // factorial by choosing's (its law called as n steps on).
    let size = b.name::<Pure>(size_of(&b, x - a), "|x − a|");
    let up = n + b.number(1.);
    let top = to_the_real(&b, size, up);
    let fact = b.constant_as(1., N_PLUS_1_FACT);
    // The most any derivative of the sine reaches, for every c: a bound, not a derivative.
    let most = b.constant::<Pure>(1., "M");
    b.term(most, "the most a derivative of sin reaches");
    b.named(most * top / fact, M_X_MINUS_A_N_PLUS_1_OVER_N_PLUS_1_FACT);
    b.root(r);
    b.finish()
}

fn rem_after(run: &mut Run) {
    march(run, MOST);
    let up = run.get("n").round().max(0.) as u64 + 1;
    let fact = factorial_of(up);
    if run.get("(n + 1)!") != fact {
        run.set_const("(n + 1)!", fact);
    }
    run.here = [run.slider(X).value(), 0., 0.];
}

/// The bound found apart: |x − a|^(n+1)/(n + 1)!, the factorial multiplied out.
fn bound_apart(a: f64, x: f64, n: usize) -> f64 {
    (1..=n + 1).fold(1., |b, k| b * (x - a).abs() / k as f64)
}

fn rem_rows(run: &Run) -> Vec<Observable> {
    let (a, x0, n) = (
        run.slider(ABOUT).value(),
        run.slider(X).value(),
        run.get("n"),
    );
    let k = n.round().max(0.) as usize;
    let r = at_x(run, "R(n)(x)", x0);
    let b = at_x(run, "M·|x − a|^(n+1)/(n + 1)!", x0);
    let mut rows = vec![
        Row::new("R(n)(x₀)", pure(r))
            .against(pure(x0.sin() - taylor::apart(a, x0, k)))
            .row(),
        Row::new("the bound at x₀", pure(b))
            .against(pure(bound_apart(a, x0, k)))
            .row(),
    ];
    // The mean value theorem's own code on R itself, R(a) = 0: a c between a and x₀ where R's
    // slope, cos c less the slope of Tₙ (the Taylor polynomial of the cosine, one power
    // short, by the Taylor law), is R(x₀)/(x₀ − a), worked out apart.
    let cos_derivs = |m: usize| -> Vec<f64> {
        (0..m)
            .map(|j| (a + (j + 1) as f64 * std::f64::consts::FRAC_PI_2).sin())
            .collect()
    };
    let r_at = |t: f64| at_x(run, "R(n)(x)", t);
    let r_slope = |t: f64| t.cos() - taylor_sum(&cos_derivs(k), t - a);
    if (x0 - a).abs() > 1e-9 {
        let (lo, hi) = (a.min(x0), a.max(x0));
        rows.extend(match promised_c(r_at, r_slope, lo, hi, 16) {
            Some(c) => vec![
                Row::new("c, the mean value theorem's", pure(c)).row(),
                Row::new("R's slope at c", pure(r_slope(c)))
                    .against(pure((x0.sin() - taylor::apart(a, x0, k)) / (x0 - a)))
                    .checks("mean-value")
                    .row(),
            ],
            None => vec![
                Row::new("c, the mean value theorem's", pure(0.))
                    .row()
                    .found_none(),
                Row::new("R's slope at c", pure(0.))
                    .against(pure((x0.sin() - taylor::apart(a, x0, k)) / (x0 - a)))
                    .checks("mean-value")
                    .row()
                    .found_none(),
            ],
        });
    }
    // With the next derivative's size taken away there is no bound to measure against.
    if b > 0. {
        rows.push(Row::new("|R| ÷ bound", pure(r.abs() / b)).row());
    }
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

const XS: (f64, f64) = (-7., 7.);
const YS: (f64, f64) = (-2.5, 2.5);
/// The graph: XS by YS in its box of the stage.
const GRAPH: Frame = Frame::in_box([0.2, 0.15], [1.4, 0.85], XS, YS);

fn rem_draw(run: &Run, stage: &mut Stage) {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    stage.line(
        GRAPH.at([XS.0, 0.]),
        GRAPH.at([XS.1, 0.]),
        0.0015,
        ink::MUTED,
        0.9,
        0.,
    );
    // The band T ± bound, as upright strokes where it is inside the picture.
    let n = 140;
    for i in 0..=n {
        let x = XS.0 + (XS.1 - XS.0) * f64::from(i) / f64::from(n);
        let (t, b) = (
            at_x(run, "T(n)(x)", x),
            at_x(run, "M·|x − a|^(n+1)/(n + 1)!", x),
        );
        if !(t.is_finite() && b.is_finite()) {
            continue;
        }
        let (lo, hi) = ((t - b).max(YS.0), (t + b).min(YS.1));
        if lo < hi {
            stage.line(
                GRAPH.at([x, lo]),
                GRAPH.at([x, hi]),
                0.004,
                ink::GREEN,
                0.18,
                0.,
            );
        }
    }
    for (name, colour, width) in [("sin x", ink::INK, 0.0025), ("T(n)(x)", ink::GOLD, 0.0035)] {
        let curve = crate::curve(XS.0, XS.1, 280, |x| at_x(run, name, x));
        GRAPH.curve(stage, &curve, width, colour, 0.9);
    }
    let pa = GRAPH.at([a, a.sin()]);
    stage.disc(pa, 0.011, ink::GREEN, 1., 0.7);
    stage.tag([pa[0], pa[1] - 0.03], "a", ink::GREEN, Anchor::Middle);
    // The miss at x₀: from the polynomial to sin x₀.
    let t = at_x(run, "T(n)(x)", x0);
    if t.is_finite() {
        let p = GRAPH.at([x0, t.clamp(YS.0, YS.1)]);
        let q = GRAPH.at([x0, x0.sin()]);
        stage.line(p, q, 0.004, ink::HOT, 1., 0.5);
        stage.disc(q, 0.009, ink::INK, 1., 0.5);
    }
}

fn rem_plot(run: &Run) -> Plot {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    let bound: Vec<[f64; 2]> = (0..=MOST)
        .map(|n| [n as f64, bound_apart(a, x0, n)])
        .collect();
    let miss: Vec<[f64; 2]> = by_n(run, "R(n)(x)")
        .iter()
        .map(|p| [p[0], p[1].abs()])
        .collect();
    Plot {
        x: Axis::new("highest power n", 0., MOST as f64),
        y: Axis::fit("|R(n)(x₀)|", bound.iter().map(|p| p[1].min(3.))),
        series: vec![
            Series::theory("|x₀ − a|^(n+1)/(n + 1)!", Trace::Line, bound),
            Series::measured("|R(n)(x₀)|", Trace::Dots, miss, ink::HOT),
        ],
    }
}

fn rem_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    let t = at_x(run, "T(n)(x)", x0);
    let t = crate::math::finite(t).clamp(YS.0, YS.1);
    algebra::places(
        run,
        &[
            A.at(GRAPH.at([a, a.sin()])),
            X0.at(GRAPH.at([x0, 0.])),
            T_N_X.at(GRAPH.at([x0, t])),
            SIN_X.at(GRAPH.at([x0, x0.sin()])),
            R_N_X.at(GRAPH.at([x0, (t + x0.sin()) / 2.])),
            M_X_MINUS_A_N_PLUS_1_OVER_N_PLUS_1_FACT.at(GRAPH.at([x0, (t + 1.).min(YS.1)])),
            N_PLUS_1_FACT.at(GRAPH.at([a + 1., -1.8])),
        ],
    )
}

pub static REMAINDER_SPEC: Spec = Spec {
    after: Some(rem_after),
    ..Spec::new(remainder_form, rem_rows, rem_draw, rem_plot, rem_places)
};

pub const REMAINDER: Lens = Lens {
    params: REM_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Add powers again"),
    ..crate::math::spine::lens_of("remainder", |_| formed(&REMAINDER_SPEC, REM_PARAMS))
};
