use super::{STEPS, march, radius_by_ratios};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::summed;
use crate::math::functions::polynomial_at;
use crate::math::number::{at_x, formed, to_the_real, whole};
use crate::math::{counted, pure};
use crate::units::count::Steps;
use crate::units::{Pure, Q};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const X: Slider<Pure> = Slider::new(0, Range::new("x₀", -1.4, 1.4, 0.6).sym("x₀"));

pub(crate) const PS_PARAMS: &[Param] = &[X.param];

const X0: Letter<Pure> = Letter::new("x₀");
const S_N_X: Letter<Pure> = Letter::new("S(n)(x)");
const MINUS_1_K_PLUS_1_X_K_OVER_K: Letter<Pure> = Letter::new("(−1)^(k+1)·x^k/k");
const N_PLUS_1_OVER_N: Letter<Pure> = Letter::new("(n + 1)/n");
const X_K: Letter<Pure> = Letter::new("x^k");
const MINUS_1_K_PLUS_1: Letter<Pure> = Letter::new("(−1)^(k+1)");

/// The series' radius of convergence: the limit of (n + 1)/n.
const RADIUS: Q<Pure> = Q::new(1.);

/// A power series, the polynomial S(n)(x) = x − x²/2 + x³/3 − … ± xⁿ/n with one more term each
/// step: inside |x| < 1 its sums settle (to ln(1 + x)); outside they grow without end (swinging
/// for x > 1, all one way for x < −1). Each coefficient over the next, (n + 1)/n, comes to 1:
/// the radius is that limit, 1, at every step; (n + 1)/n is only how near the steps have come.
pub fn ps_form() -> Form {
    let b = Build::<Pure>::new();
    b.slider(X, X0);
    let n = b.constant::<Pure>(1., "n");
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let k = b.index();
    let one = b.number(1.);
    // The signs taking turns and x^k, by the power's own law; the terms added by the sums'.
    let sign = b.named(to_the_real(&b, b.number(-1.), k + one), MINUS_1_K_PLUS_1);
    let xk = b.named(to_the_real(&b, x, k), X_K);
    let term = b.named(sign * xk / k, MINUS_1_K_PLUS_1_X_K_OVER_K);
    let s = b.named(summed(&b, n, term), S_N_X);
    b.named((n + one) / n, N_PLUS_1_OVER_N);
    b.root(s);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("power-series");

/// A power series' own law, as a law called: its partial sum Σ cₖ·hᵏ (the coefficients
/// `coeffs` from the 0th), each power the last times h.
pub fn power_sum(coeffs: &[f64], h: f64) -> f64 {
    let powers = std::iter::successors(Some(1.), |p| Some(p * h));
    LAW.gives(coeffs.iter().zip(powers).map(|(c, p)| c * p).sum())
}

fn ps_after(run: &mut Run) {
    march(run, STEPS);
    // The cards read the form at x₀.
    run.here = [run.slider(X).value(), 0., 0.];
    if run.get("n") < 1. {
        run.set_const("n", 1.);
    }
}

fn ps_rows(run: &Run) -> Vec<Observable> {
    let (x0, n) = (run.slider(X).value(), run.get("n"));
    let added: f64 = (1..=(n.round().max(0.) as i32))
        .map(|k| (-1f64).powi(k + 1) * x0.powi(k) / f64::from(k))
        .sum();
    let s = at_x(run, "S(n)(x)", x0);
    let mut rows = vec![Row::new("S(n)(x₀)", pure(s)).against(pure(added)).row()];
    if x0.abs() < 0.95 && n >= STEPS as f64 {
        rows.push(
            Row::new("what the sums settle to", pure(s))
                .against(pure((1. + x0).ln()))
                .row(),
        );
    }
    // Judged once all the terms are in (the law shown, waiting, before).
    let toward = Row::new("(n + 1)/n, toward the radius", run.q(N_PLUS_1_OVER_N))
        .against(RADIUS)
        .row();
    rows.push(if n >= STEPS as f64 {
        toward
    } else {
        toward.waiting()
    });
    // The same sum as the polynomial it is, x − x²/2 + … ± xⁿ/n, by the polynomial function's
    // own law; and the radius by the ratio test, convergence's own law, on its coefficients.
    let coeffs: Vec<f64> = (0..=(n.round().max(0.) as i32))
        .map(|k| match k {
            0 => 0.,
            k => (-1f64).powi(k + 1) / f64::from(k),
        })
        .collect();
    rows.push(
        Row::new("S(n)(x₀), the polynomial", pure(polynomial_at(&coeffs, x0)))
            .against(pure(added))
            .row(),
    );
    // Judged once all the terms are in.
    let radius = Row::new(
        "the ratio test, toward the radius",
        pure(radius_by_ratios(coeffs.get(1..).unwrap_or_default())),
    );
    rows.push(if n >= STEPS as f64 {
        radius.against(RADIUS).row()
    } else {
        radius.row()
    });
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

const XS: (f64, f64) = (-1.5, 1.5);
const YS: (f64, f64) = (-3., 1.5);
/// The graph: XS by YS in its box of the stage.
const GRAPH: Frame = Frame::in_box([0.25, 0.08], [1.35, 0.92], XS, YS);

fn ps_draw(run: &Run, stage: &mut Stage) {
    let x0 = run.slider(X).value();
    super::settling_draw(run, stage, &GRAPH, x0, |x| (1. + x).ln());
    stage.tag(
        [GRAPH.min[0], GRAPH.min[1] - 0.03],
        format!("n = {}", crate::short(run.get("n"))),
        ink::INK,
        Anchor::Start,
    );
}

fn ps_plot(run: &Run) -> Plot {
    let x0 = run.slider(X).value();
    let most = STEPS as f64;
    let law: Vec<[f64; 2]> = (1..=STEPS as i32)
        .scan(0., |s, k| {
            *s += (-1f64).powi(k + 1) * x0.powi(k) / f64::from(k);
            Some([f64::from(k), *s])
        })
        .collect();
    let mut series = vec![
        Series::theory("Σ (−1)^(k+1)·x₀^k/k", Trace::Line, law.clone()),
        Series::measured(
            "S(n)(x₀)",
            Trace::Dots,
            vec![[run.get("n"), at_x(run, "S(n)(x)", x0)]],
            ink::GOLD,
        ),
    ];
    if x0.abs() < 1. {
        series.push(Series::theory(
            "ln(1 + x₀)",
            Trace::Level,
            vec![[0., (1. + x0).ln()]],
        ));
    }
    Plot {
        x: Axis::new("terms n", 0., most),
        y: Axis::around("S(n)(x₀)", law.iter().map(|p| p[1].clamp(-20., 20.))),
        series,
    }
}

fn ps_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x0 = run.slider(X).value();
    let s = at_x(run, "S(n)(x)", x0);
    let s = crate::math::finite(s).clamp(YS.0, YS.1);
    algebra::places(
        run,
        &[
            X0.at(GRAPH.at([x0, 0.])),
            S_N_X.at(GRAPH.at([x0, s])),
            MINUS_1_K_PLUS_1_X_K_OVER_K.at(GRAPH.at([x0 * 0.5, s * 0.5])),
            N_PLUS_1_OVER_N.at(GRAPH.at([1., YS.1 * 0.8])),
            X_K.at(GRAPH.at([-1.2, -1.5])),
            MINUS_1_K_PLUS_1.at(GRAPH.at([-1.2, 1.])),
        ],
    )
}

pub static POWER_SERIES_SPEC: Spec = Spec {
    after: Some(ps_after),
    ..Spec::new(ps_form, ps_rows, ps_draw, ps_plot, ps_places)
};

pub const POWER_SERIES: Lens = Lens {
    params: PS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Add again"),
    ..crate::math::spine::lens_of("power-series", |_| formed(&POWER_SERIES_SPEC, PS_PARAMS))
};
