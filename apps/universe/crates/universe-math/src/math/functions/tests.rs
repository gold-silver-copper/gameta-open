//! The branch's laws, each against its closed form computed apart, and what breaks when a
//! part is taken away.
use super::*;
use crate::Model;

fn ran(lens: &Lens, values: &[f64], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

fn get(m: &dyn Model, name: &str) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.get(name))
}

fn without(lens: &Lens, part: usize, seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.switch(part, false);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

#[test]
fn a_function_its_graph_its_inverse_and_a_line_reach_their_closed_forms() {
    for (a, b, c) in [(0.5, 1., -2.), (-2., -3., 3.), (1.5, 0., 0.)] {
        for x in [-3., -0.5, 0., 2., 3.] {
            let m = ran(&FUNCTION, &[a, b, c, x], 0.1);
            assert!((get(m.as_ref(), "f(x)") - (a * (x - b) * (x - b) + c)).abs() < 1e-12);
        }
        // The graph's input moves from −4 to 4; at the end rise over run is a·(2(x − b) + Δx).
        for dx in [0.5, 1.5, 3.] {
            let m = ran(&GRAPH, &[a, b, c, dx], 7.);
            assert_eq!(get(m.as_ref(), "x"), 4.);
            let slope = get(m.as_ref(), "rise/run");
            assert!(
                (slope - a * (2. * (4. - b) + dx)).abs() < 1e-9,
                "{a} {b} {dx}"
            );
        }
    }
    for (a, b, c, d) in [(2., 1., -0.5, 2.), (0.5, -3., 2., -1.)] {
        for x in [-3., 0., 1.7] {
            let m = ran(&INVERSE_FUNCTION, &[a, b, c, d, x], 0.1);
            assert!((get(m.as_ref(), "f⁻¹(f(x))") - x).abs() < 1e-12);
            assert!((get(m.as_ref(), "g(f(x))") - (c * (a * x + b) + d)).abs() < 1e-12);
        }
    }
    // One slope everywhere: every first x and every run give the same rise over run.
    for m_ in [-3., -0.5, 0.5, 2.] {
        for x1 in [-4., 0., 2.] {
            for dx in [0.5, 2., 4.] {
                let m = ran(&LINE, &[m_, 2., x1, dx], 0.1);
                assert!((get(m.as_ref(), "rise/run") - m_).abs() < 1e-12);
                let zero = get(m.as_ref(), "where it crosses zero");
                assert!((m_ * zero + 2.).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn taking_their_parts_away_breaks_them() {
    // Without the expression f is only c.
    assert_eq!(get(without(&FUNCTION, 0, 0.1).as_ref(), "f(x)"), -2.);
    // Without undoing f, f⁻¹(f(x)) reads 0, not x = 1.
    assert_eq!(
        get(without(&INVERSE_FUNCTION, 0, 0.1).as_ref(), "f⁻¹(f(x))"),
        0.
    );
    // Without solving m·x + k = 0 the line crosses zero at 0, not −2/0.5 = −4.
    let m = without(&LINE, 0, 0.1);
    assert_eq!(get(m.as_ref(), "where it crosses zero"), 0.);
}

#[test]
fn polynomial_exponential_rational_and_log_functions_reach_their_closed_forms() {
    let value = |m: &dyn Model, name: &str, x: f64| {
        m.algebra()
            .and_then(|a| {
                a.run
                    .form
                    .named(name)
                    .map(|i| a.run.value_at(i, [x, 0., 0.]))
            })
            .unwrap_or(f64::NAN)
    };
    for (a, r) in [
        (0.5, [-2., 0.5, 2.5]),
        (-2., [-3., -3., 1.]),
        (1., [0., 1., 2.]),
    ] {
        let m = ran(&POLYNOMIAL_FUNCTION, &[a, r[0], r[1], r[2]], 0.1);
        for x in [-4., -1.3, 0., 2.2, 4.] {
            let law = a * (x - r[0]) * (x - r[1]) * (x - r[2]);
            assert!((value(m.as_ref(), "p(x)", x) - law).abs() < 1e-9);
        }
    }
    for shape in 1..=3 {
        let m = ran(&TRANSFORMATIONS, &[f64::from(shape), 1.5, 2., 1., -2.], 0.1);
        for x in [-3., 0., 1.25, 4.] {
            let u: f64 = 2. * (x - 1.);
            let f = match shape {
                1 => u * u,
                2 => u.abs(),
                _ => u * u * u,
            };
            assert!((value(m.as_ref(), "y", x) - (1.5 * f - 2.)).abs() < 1e-9);
        }
    }
    for (c, b) in [(1., 2.), (0.5, 3.), (3., 0.5)] {
        for x0 in [-2., 0., 1.] {
            for d in [0.5, 1., 1.5] {
                let m = ran(&EXPONENTIAL_FUNCTION, &[c, b, x0, d], 0.1);
                // Equal steps, equal factors: the ratio is b to the step wherever it starts.
                let ratio = get(m.as_ref(), "y(x + Δ)/y(x)");
                assert!((ratio / b.powf(d) - 1.).abs() < 1e-12);
            }
        }
    }
    for (a, b, t) in [(1., 2., 1.), (-2., 3., -1.), (0.5, -3., 2.)] {
        let m = ran(&RATIONAL_FUNCTION, &[a, b, t], 0.1);
        for x in [-7., 0.3, 5.] {
            let law: f64 = (a * x + b) / (x - t);
            assert!((value(m.as_ref(), "y", x) - law).abs() < 1e-9 * law.abs().max(1.));
            assert!(
                (value(m.as_ref(), "a₁ + (a₀ + a₁·t)/(x − t)", x) - law).abs()
                    < 1e-9 * law.abs().max(1.)
            );
        }
    }
    for b in [1.5, 2., 4.] {
        for (x1, x2) in [(2., 4.), (0.5, 6.), (3., 3.)] {
            let m = ran(&LOG_FUNCTION, &[b, x1, x2], 0.1);
            let l1: f64 = get(m.as_ref(), "log_b x₁");
            // b to the logarithm gives the number back.
            assert!((b.powf(l1) - x1).abs() < 1e-12);
            let sum = get(m.as_ref(), "log_b x₁ + log_b x₂");
            assert!((get(m.as_ref(), "log_b(x₁·x₂)") - sum).abs() < 1e-12);
        }
    }
}

#[test]
fn taking_their_powers_and_remainders_away_breaks_them() {
    // Without b to the x₀, y(x₀) is C and the ratio is 2 + … no longer b^Δ = 2.
    let m = without(&EXPONENTIAL_FUNCTION, 0, 0.1);
    assert!((get(m.as_ref(), "y(x + Δ)/y(x)") - 2.).abs() > 0.1);
    // Without the power undone, b^(log_b x₁) is b⁰ = 1, not 2.
    let m = without(&LOG_FUNCTION, 0, 0.1);
    assert_eq!(get(m.as_ref(), "b^(log_b x₁)"), 1.);
}

/// The vertical lines the rational function's picture draws, each by its x on the stage.
fn asymptotes(m: &dyn Model) -> usize {
    let mut s = crate::Stage::default();
    m.draw(&mut s);
    s.sprites
        .iter()
        .filter(|p| p.color == crate::ink::HOT && (p.a[0] - p.b[0]).abs() < 1e-6)
        .count()
}

/// A hole is not a pole. At a₁ = 1, a₀ = −1, t = 1, y = (x − 1)/(x − 1): the remainder
/// a₀ + a₁·t = −1 + 1 = 0, so y = 1 on both sides of x = 1 and has no value only there; no
/// asymptote stands at t. At the start (a₁ = 1, a₀ = 2, t = 1) the remainder is 3: y runs past
/// any bound near t, and the asymptote is drawn.
#[test]
fn a_hole_is_drawn_as_a_hole_not_an_asymptote() {
    let hole = ran(&RATIONAL_FUNCTION, &[1., -1., 1.], 0.1);
    assert_eq!(get(hole.as_ref(), "a₀ + a₁·t"), 0.);
    assert_eq!(asymptotes(hole.as_ref()), 0, "an asymptote drawn at a hole");
    let pole = ran(&RATIONAL_FUNCTION, &[1., 2., 1.], 0.1);
    assert!(asymptotes(pole.as_ref()) > 0);
}

/// A pole however small its remainder: at a₁ = 1, a₀ = 0, t = 2⁻³¹ the remainder
/// a₀ + a₁·t = 2⁻³¹ is not zero, y = 1 + 2⁻³¹/(x − t) runs to opposite infinities either side of
/// t, and the asymptote is drawn; only a remainder of exactly zero is a hole.
#[test]
fn a_small_remainder_is_still_a_pole() {
    let t = 2f64.powi(-31);
    let pole = ran(&RATIONAL_FUNCTION, &[1., 0., t], 0.1);
    assert_eq!(get(pole.as_ref(), "a₀ + a₁·t"), t);
    assert!(asymptotes(pole.as_ref()) > 0, "a pole drawn as a hole");
}

/// Each law the branch offers as a law called gives its closed form, and asked wrong by the
/// gate it is wrong by the gate's factor, through its own key only; the function's theorem
/// finds the one output, and none when an input has two.
#[test]
fn each_law_called_gives_its_closed_form_and_answers_wrong_when_asked() {
    type Called = (&'static str, fn() -> f64, f64);
    let laws: [Called; 7] = [
        ("graph", || point_of(|x| x * x, 3.).1, 9.),
        ("graph", || rise_over_run(|x| x * x, 1., 2.), 4.),
        ("line", || along_line(1., 2., 3.), 7.),
        (
            "inverse-function",
            || inverse_by_halving(|x| 2. * x + 1., 7., -10., 10.),
            3.,
        ),
        (
            "inverse-function",
            || composed(|y: f64| y + 1., |x: f64| 2. * x, 3.),
            7.,
        ),
        (
            "polynomial-function",
            || polynomial_at(&[1., 0., 1.], 2.),
            5.,
        ),
        (
            "rational-function",
            || rational_at(&[2., 1.], &[-1., 1.], 3.),
            2.5,
        ),
    ];
    for (key, f, closed) in laws {
        let right = f();
        assert!((right - closed).abs() < 1e-6, "{key}: {right}");
        let wrong = crate::law::wrong(key, f);
        assert!(
            (wrong - right * crate::law::WRONG_BY).abs() < 1e-6,
            "{key}: asked wrong gives {wrong}"
        );
    }
    assert_eq!(one_output(&[1., 2., 1.], &[5., 6., 5.], 1.), Some(5.));
    assert_eq!(one_output(&[1., 2., 1.], &[5., 6., 7.], 2.), None);
    assert_eq!(one_output(&[1., 2.], &[5., 6.], 3.), None);
}

/// On a scale of tens every number sits at its logarithm of ten: a place moved is one step,
/// and multiplying by r is the same step log₁₀ r wherever the number is.
#[test]
fn a_scale_of_tens_puts_equal_ratios_equal_steps_apart() {
    for x in [1., 2.5, 37., 640., 999.] {
        for r in [1.5, 3., 10.] {
            let m = ran(&LOG_SCALE, &[x, r], 0.1);
            assert!((get(m.as_ref(), "log x") - x.log10()).abs() < 1e-12, "{x}");
            assert!((get(m.as_ref(), "log 10x") - get(m.as_ref(), "log x") - 1.).abs() < 1e-12);
            let step = get(m.as_ref(), "log r·x") - get(m.as_ref(), "log x");
            assert!((step - r.log10()).abs() < 1e-12, "{x} {r}");
        }
    }
    // Without the point moved, 10x is 1: its place 0, not log 37 + 1.
    let m = without(&LOG_SCALE, 0, 0.1);
    assert_eq!(get(m.as_ref(), "log 10x"), 0.);
}

#[test]
fn a_frame_of_the_polynomial_function_costs_less_than_four_thousand_points_of_its_form() {
    let m = POLYNOMIAL_FUNCTION.start(1);
    let Some(a) = m.algebra() else {
        panic!("the polynomial function runs a form")
    };
    // The nodes each works out, counted (never timed, so nothing beside it decides it).
    let worked = |f: &dyn Fn()| {
        let before = crate::algebra::nodes_worked();
        f();
        crate::algebra::nodes_worked() - before
    };
    let root = a.run.form.root;
    let four_thousand = worked(&|| {
        for k in 0..4000 {
            std::hint::black_box(a.run.value_at(root, [f64::from(k) / 1000. - 2., 0., 0.]));
        }
    });
    let frame = worked(&|| {
        m.draw(&mut crate::Stage::default());
        (POLYNOMIAL_FUNCTION_SPEC.places)(&a.run);
    });
    // The heights shown are found once a frame, and each curve's points (about 1,400 in all)
    // worked out once.
    assert!(
        frame < four_thousand,
        "a frame worked {frame} nodes, four thousand points {four_thousand}"
    );
}
