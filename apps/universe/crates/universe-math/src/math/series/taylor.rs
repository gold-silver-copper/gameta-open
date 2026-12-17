use super::{by_n, march, power_sum};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{factorial, summed};
use crate::math::calculus::{grow, nth_slope_of_sin, power_slope};
use crate::math::number::{at_x, formed, to_the_real, whole};
use crate::math::{counted, finite, pure};
use crate::units::count::Steps;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::FRAC_PI_2;

const ABOUT: Slider<Pure> = Slider::new(0, Range::new("about", -3., 3., 0.).sym("a"));
const X: Slider<Pure> = Slider::new(1, Range::new("x₀", -6., 6., 2.5).sym("x₀"));

pub(crate) const TAYLOR_PARAMS: &[Param] = &[ABOUT.param, X.param];

const A: Letter<Pure> = Letter::new("a");
const X0: Letter<Pure> = Letter::new("x₀");
const T_N_X: Letter<Pure> = Letter::new("T(n)(x)");
const X_MINUS_A: Letter<Pure> = Letter::new("x − a");
const F_J_A: Letter<Pure> = Letter::new("f^(j)(a)");
const J_FACT: Letter<Pure> = Letter::new("j!");

/// The highest power the polynomial reaches.
const MOST: usize = 24;

/// The Taylor polynomial of sin x about a: Tₙ(x) = Σ f^(j)(a)·(x − a)^j/j! for j = 0 … n, each
/// derivative of the sine the sine a quarter turn on, f⁽ʲ⁾(a) = sin(a + j·π/2) (the trig
/// derivatives' own law), (x − a)^j the power's, j! choosing's, the terms added by the sums'.
/// One more power each step; and its slope term by term by the power rule.
pub fn taylor_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(ABOUT, A);
    b.slider(X, X0);
    let n = b.constant::<Pure>(0., "n");
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let [coef, h, fact, term, t] = sin_polynomial(&b, a, x, n);
    b.named(coef, F_J_A);
    b.named(h, X_MINUS_A);
    b.named(fact, J_FACT);
    b.name::<Pure>(term, "f^(j)(a)·(x − a)^j/j!");
    let t = b.named(t, T_N_X);
    // Its slope, each term's by the power rule: f^(j)(a)·j·(x − a)^(j−1)/j!.
    let j = b.index() - b.number(1.);
    let dterm = coef * power_slope(&b, h, j) / fact;
    let dt = summed(&b, n + b.number(1.), dterm);
    b.join(dt, t);
    b.name::<Pure>(dt, "T(n)′(x)");
    b.root(t);
    b.finish()
}

/// The Taylor polynomial of sin about `a` to the power `n`, at `x`: [f^(j)(a), x − a, j!, the
/// j-th term, Tₙ(x)], each derivative the trig derivatives' own law, (x − a)^j the power's, j!
/// choosing's, the terms added by the sums'.
fn sin_polynomial<'b, T: Unit>(
    b: &'b Build<T>,
    a: N<'b, One>,
    x: N<'b, One>,
    n: N<'b, One>,
) -> [N<'b, One>; 5] {
    let one = b.number(1.);
    let j = b.index() - one;
    let coef = nth_slope_of_sin(b, a, j);
    let h = x - a;
    let hj = to_the_real(b, h, j);
    let fact = factorial(b, j);
    let term = coef * hj / fact;
    [coef, h, fact, term, summed(b, n + one, term)]
}

/// The Taylor polynomial's own law, as a part of another lens's form: Tₙ(x) of sin about `a`
/// to the power `n`, marked there as this lens.
pub fn taylor_of_sin<'b, T: Unit>(
    b: &'b Build<T>,
    a: N<'b, One>,
    x: N<'b, One>,
    n: N<'b, One>,
) -> N<'b, One> {
    b.part("taylor", "the Taylor polynomial", 0., || {
        let [.., t] = sin_polynomial(b, a, x, n);
        t
    })
}

/// [`taylor_of_sin`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    taylor_of_sin(&b, b.number(0.), b.number(1.), b.number(3.));
    b.finish()
}

fn taylor_after(run: &mut Run) {
    march(run, MOST);
    run.here = [run.slider(X).value(), 0., 0.];
}

/// The same polynomial found apart: sin(a + h) = sin a·cos h + cos a·sin h, with the
/// series of cos h and sin h each cut at the power n.
pub(crate) fn apart(a: f64, x: f64, n: usize) -> f64 {
    let h = x - a;
    let (mut c, mut s, mut term) = (0., 0., 1.);
    for j in 0..=n {
        if j > 0 {
            term *= h / j as f64;
        }
        match j % 4 {
            0 => c += term,
            1 => s += term,
            2 => c -= term,
            _ => s -= term,
        }
    }
    a.sin() * c + a.cos() * s
}

fn taylor_rows(run: &Run) -> Vec<Observable> {
    let (a, x0, n) = (
        run.slider(ABOUT).value(),
        run.slider(X).value(),
        run.get("n"),
    );
    let t = at_x(run, "T(n)(x)", x0);
    let k = n.round().max(0.) as usize;
    vec![
        Row::new("T(n)(x₀)", pure(t))
            .against(pure(apart(a, x0, n.round().max(0.) as usize)))
            .row(),
        Row::new("sin x₀ − T(n)(x₀)", pure(x0.sin() - t)).row(),
        // eˣ⁰ by its Taylor polynomial about a: every slope of eˣ at a is eᵃ (growth's own law,
        // y′ = y grown for a time a from 1), against the polynomial worked out apart.
        Row::new(
            "eˣ⁰ by its Taylor polynomial",
            pure(taylor_sum(&vec![grow(1., 1., a); k + 1], x0 - a)),
        )
        .against(pure({
            let h = x0 - a;
            (0..=k)
                .scan(1., |term, j| {
                    if j > 0 {
                        *term *= h / j as f64;
                    }
                    Some(*term)
                })
                .sum::<f64>()
                * a.exp()
        }))
        .row(),
        // The slope of Tₙ is the Taylor polynomial of the cosine, one power short.
        Row::new(
            "T(n)′(x₀), by the power rule",
            pure(finite(at_x(run, "T(n)′(x)", x0))),
        )
        .against(pure(match k {
            0 => 0.,
            k => apart(a + FRAC_PI_2, x0 + FRAC_PI_2, k - 1),
        }))
        .row(),
        // The same polynomial as a power series in x − a, the power series' own law.
        Row::new(
            "T(n)(x₀), as a power series in x − a",
            pure(power_sum(
                &(0..=k)
                    .scan(1., |fact, j| {
                        if j > 0 {
                            *fact *= j as f64;
                        }
                        Some((a + j as f64 * FRAC_PI_2).sin() / *fact)
                    })
                    .collect::<Vec<_>>(),
                x0 - a,
            )),
        )
        .against(pure(apart(a, x0, k)))
        .row(),
        Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row(),
    ]
}

const XS: (f64, f64) = (-7., 7.);
const YS: (f64, f64) = (-2.5, 2.5);
/// The graph: XS by YS in its box of the stage.
const GRAPH: Frame = Frame::in_box([0.2, 0.15], [1.4, 0.85], XS, YS);

fn taylor_draw(run: &Run, stage: &mut Stage) {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    crate::math::number::crossed(stage, &GRAPH, 0.0015, ink::MUTED, 0.9);
    for x in [-6, -3, 3, 6] {
        let p = GRAPH.at([f64::from(x), 0.]);
        stage.tag(
            [p[0], p[1] + 0.035],
            x.to_string(),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    // sin x, faint; the polynomial over it.
    GRAPH.curve(
        stage,
        &crate::curve(XS.0, XS.1, 280, f64::sin),
        0.002,
        ink::INK,
        0.4,
    );
    let poly = crate::curve(XS.0, XS.1, 280, |x| at_x(run, "T(n)(x)", x));
    GRAPH.curve(stage, &poly, 0.0035, ink::GOLD, 0.95);
    // The point it is built about, and x₀.
    let pa = GRAPH.at([a, a.sin()]);
    stage.disc(pa, 0.011, ink::GREEN, 1., 0.7);
    stage.tag([pa[0], pa[1] - 0.03], "a", ink::GREEN, Anchor::Middle);
    let t = at_x(run, "T(n)(x)", x0);
    if t.is_finite() {
        let p = GRAPH.at([x0, t.clamp(YS.0, YS.1)]);
        stage.line(GRAPH.at([x0, 0.]), p, 0.0015, ink::INK, 0.5, 0.);
        stage.disc(p, 0.011, ink::GOLD, 1., 0.7);
    }
    stage.tag(
        [GRAPH.min[0], GRAPH.min[1] - 0.04],
        format!("powers up to {}", crate::short(run.get("n"))),
        ink::INK,
        Anchor::Start,
    );
}

fn taylor_plot(run: &Run) -> Plot {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    let law: Vec<[f64; 2]> = (0..=MOST).map(|n| [n as f64, apart(a, x0, n)]).collect();
    Plot {
        x: Axis::new("highest power n", 0., MOST as f64),
        y: Axis::around("T(n)(x₀)", law.iter().map(|p| p[1].clamp(-10., 10.))),
        series: vec![
            Series::theory("T(n)(x₀), apart", Trace::Line, law),
            Series::measured("T(n)(x₀)", Trace::Dots, by_n(run, "T(n)(x)"), ink::GOLD),
            Series::theory("sin x₀", Trace::Level, vec![[0., x0.sin()]]),
        ],
    }
}

fn taylor_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, x0) = (run.slider(ABOUT).value(), run.slider(X).value());
    let t = at_x(run, "T(n)(x)", x0);
    let t = crate::math::finite(t).clamp(YS.0, YS.1);
    algebra::places(
        run,
        &[
            A.at(GRAPH.at([a, a.sin()])),
            X0.at(GRAPH.at([x0, 0.])),
            T_N_X.at(GRAPH.at([x0, t])),
            X_MINUS_A.at(GRAPH.at([(a + x0) / 2., 0.])),
            F_J_A.at(GRAPH.at([a, a.sin() + 0.6])),
            J_FACT.at(GRAPH.at([a + 1., -1.5])),
        ],
    )
}

pub static TAYLOR_SPEC: Spec = Spec {
    after: Some(taylor_after),
    ..Spec::new(
        taylor_form,
        taylor_rows,
        taylor_draw,
        taylor_plot,
        taylor_places,
    )
};

pub const TAYLOR: Lens = Lens {
    params: TAYLOR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Add powers again"),
    ..crate::math::spine::lens_of("taylor", |_| formed(&TAYLOR_SPEC, TAYLOR_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("taylor");

/// Σₖ dₖ·hᵏ/k! over the derivatives `derivatives` (from the 0th), each term the last times
/// h/k.
fn terms_added(derivatives: &[f64], h: f64) -> f64 {
    let steps = (1..).scan(1., |step, k: u32| {
        *step = *step * h / f64::from(k);
        Some(*step)
    });
    let steps = std::iter::once(1.).chain(steps);
    derivatives.iter().zip(steps).map(|(d, s)| d * s).sum()
}

/// The Taylor polynomial's own law, as a law called: Σₖ f⁽ᵏ⁾(a)·hᵏ/k!, `derivatives` the
/// function's derivatives at a from the 0th, `h` the step x − a from a.
pub fn taylor_sum(derivatives: &[f64], h: f64) -> f64 {
    LAW.gives(terms_added(derivatives, h))
}

/// The Taylor polynomial's own law, as a law called: eˣ by its first `terms` terms about 0
/// (every derivative of eˣ is 1 there).
pub fn exp_series(x: f64, terms: usize) -> f64 {
    LAW.gives(terms_added(&vec![1.; terms], x))
}
