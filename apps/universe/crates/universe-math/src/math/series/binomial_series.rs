use super::{by_n, limit_of_terms, march, taylor_sum};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{coefficient, summed};
use crate::math::number::{at_x, formed, to_the_real, whole};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};

const POWER: Slider<Pure> = Slider::new(0, Range::new("power", -2., 3., 0.5).sym("α"));
const X: Slider<Pure> = Slider::new(1, Range::new("x₀", -0.95, 1.3, 0.6).sym("x₀"));

pub(crate) const BS_PARAMS: &[Param] = &[POWER.param, X.param];

const X0: Letter<Pure> = Letter::new("x₀");
const S_N_X: Letter<Pure> = Letter::new("S(n)(x)");
const C_ALPHA_J: Letter<Pure> = Letter::new("C(α, j)");
const X_J: Letter<Pure> = Letter::new("x^j");
const C_ALPHA_J_X_J: Letter<Pure> = Letter::new("C(α, j)·x^j");
const ALPHA: Letter<Pure> = Letter::new("α");

/// The highest power the sums reach.
const MOST: usize = 30;

/// The binomial series: (1 + x)^α = Σ C(α, j)·x^j for j = 0, 1, 2 …, where
/// C(α, j) = α(α − 1)…(α − j + 1)/j! for any α. For a whole α of 0 or more the choices run out
/// and it is the binomial theorem; otherwise (a negative or a broken α) it goes on, and settles
/// for |x| < 1.
pub fn bs_form() -> Form {
    let b = Build::<Pure>::new();
    let alpha = b.slider(POWER, ALPHA);
    b.slider(X, X0);
    let n = b.constant::<Pure>(0., "n");
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let one = b.number(1.);
    let j = b.index() - one;
    // C(α, j), the binomial theorem's own law; x^j the power's; the terms added by the sums'.
    let c = b.named(coefficient(&b, alpha, j), C_ALPHA_J);
    let xj = b.named(to_the_real(&b, x, j), X_J);
    let term = b.named(c * xj, C_ALPHA_J_X_J);
    let s = b.named(summed(&b, n + one, term), S_N_X);
    b.root(s);
    b.finish()
}

fn bs_after(run: &mut Run) {
    march(run, MOST);
    run.here = [run.slider(X).value(), 0., 0.];
}

/// The sums found apart: each coefficient the last times (α − j + 1)/j.
fn apart(alpha: f64, x: f64, n: usize) -> f64 {
    let (mut s, mut term) = (0., 1.);
    for j in 0..=n {
        if j > 0 {
            term *= (alpha - (j as f64 - 1.)) / j as f64 * x;
        }
        s += term;
    }
    s
}

fn bs_rows(run: &Run) -> Vec<Observable> {
    let (alpha, x0, n) = (
        run.slider(POWER).value(),
        run.slider(X).value(),
        run.get("n"),
    );
    let s = at_x(run, "S(n)(x)", x0);
    let mut rows = vec![
        Row::new("S(n)(x₀)", pure(s))
            .against(pure(apart(alpha, x0, n.round().max(0.) as usize)))
            .row(),
    ];
    // The same sums as the Taylor polynomial of (1 + x)^α about 0, its j-th slope there
    // α(α − 1)…(α − j + 1), by the Taylor law.
    let k = n.round().max(0.) as usize;
    let slopes: Vec<f64> = (0..=k)
        .scan(1., |d, j| {
            if j > 0 {
                *d *= alpha - (j as f64 - 1.);
            }
            Some(*d)
        })
        .collect();
    rows.push(
        Row::new(
            "S(n)(x₀), the Taylor polynomial",
            pure(taylor_sum(&slopes, x0)),
        )
        .against(pure(apart(alpha, x0, k)))
        .row(),
    );
    // The limit estimated from the last three sums by the sequence limit's own law (S(n) stops
    // short by its tail, and the estimate is exact only where the tail is geometric, as at
    // α = −1); judged once all the terms are in, where they settle.
    let sums: Vec<f64> = by_n(run, "S(n)(x)").iter().map(|p| p[1]).collect();
    let estimate = Row::new(
        "limit estimated from the last three sums",
        pure(limit_of_terms(&sums)),
    );
    rows.push(if x0.abs() < 0.8 && n >= MOST as f64 {
        estimate.against(pure((1. + x0).powf(alpha))).row()
    } else {
        estimate.row()
    });
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

const XS: (f64, f64) = (-1.5, 1.5);
const YS: (f64, f64) = (-1., 5.);
/// The graph: XS by YS in its box of the stage.
const GRAPH: Frame = Frame::in_box([0.25, 0.08], [1.35, 0.92], XS, YS);

fn bs_draw(run: &Run, stage: &mut Stage) {
    let alpha = run.slider(POWER).value();
    let x0 = run.slider(X).value();
    super::settling_draw(run, stage, &GRAPH, x0, |x| (1. + x).powf(alpha));
}

fn bs_plot(run: &Run) -> Plot {
    let (alpha, x0) = (run.slider(POWER).value(), run.slider(X).value());
    let law: Vec<[f64; 2]> = (0..=MOST)
        .map(|n| [n as f64, apart(alpha, x0, n)])
        .collect();
    let mut series = vec![
        Series::theory("Σ C(α, j)·x₀^j", Trace::Line, law.clone()),
        Series::measured("S(n)(x₀)", Trace::Dots, by_n(run, "S(n)(x)"), ink::GOLD),
    ];
    if x0 > -1. {
        series.push(Series::theory(
            "(1 + x₀)^α",
            Trace::Level,
            vec![[0., (1. + x0).powf(alpha)]],
        ));
    }
    Plot {
        x: Axis::new("highest power n", 0., MOST as f64),
        y: Axis::around("S(n)(x₀)", law.iter().map(|p| p[1].clamp(-20., 20.))),
        series,
    }
}

fn bs_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x0 = run.slider(X).value();
    let s = at_x(run, "S(n)(x)", x0);
    let s = crate::math::finite(s).clamp(YS.0, YS.1);
    algebra::places(
        run,
        &[
            X0.at(GRAPH.at([x0, 0.])),
            S_N_X.at(GRAPH.at([x0, s])),
            C_ALPHA_J.at(GRAPH.at([-0.8, 3.5])),
            X_J.at(GRAPH.at([-0.8, 2.])),
            C_ALPHA_J_X_J.at(GRAPH.at([x0 * 0.5, s * 0.5])),
            ALPHA.at(GRAPH.at([0.8, 4.])),
        ],
    )
}

pub static BINOMIAL_SERIES_SPEC: Spec = Spec {
    after: Some(bs_after),
    ..Spec::new(bs_form, bs_rows, bs_draw, bs_plot, bs_places)
};

pub const BINOMIAL_SERIES: Lens = Lens {
    params: BS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Add powers again"),
    ..crate::math::spine::lens_of("binomial-series", |_| {
        formed(&BINOMIAL_SERIES_SPEC, BS_PARAMS)
    })
};
