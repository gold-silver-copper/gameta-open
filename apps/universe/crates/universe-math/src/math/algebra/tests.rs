//! The branch's laws, each against its closed form computed apart, and what breaks when a
//! part is taken away.
use super::*;
use crate::Model;

/// A lens at `values`, run `seconds` of the viewer's time.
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

/// The row named `name`'s value.
fn row(m: &dyn Model, name: &str) -> f64 {
    m.observables()
        .iter()
        .find(|o| o.name() == name)
        .map_or(f64::NAN, |o| o.value())
}

/// The same lens with its first part taken away, run as long.
fn without(lens: &Lens, part: usize, seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.switch(part, false);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

#[test]
fn an_expression_is_the_same_spread_over_its_sum_for_every_value() {
    for &a in &[0.5, 1., 2.5, 4.] {
        for &x in &[0., 1.5, 3., 6.] {
            for &b in &[-3., -1., 0., 2.5, 4.] {
                let m = ran(&EXPRESSIONS, &[a, x, b], 0.1);
                let (l, r) = (get(m.as_ref(), "a·(b + c)"), get(m.as_ref(), "a·b + a·c"));
                assert!((l - a * (x + b)).abs() < 1e-12 && (r - l).abs() < 1e-12);
            }
        }
    }
    // Without the second piece a·x + a·b is a·x: 6, not 10.
    let m = without(&EXPRESSIONS, 2, 0.1);
    assert_eq!(get(m.as_ref(), "a·b + a·c"), 6.);
    // Without multiplication's product a·(b + c) is 0, not 10.
    let m = without(&EXPRESSIONS, 1, 0.1);
    assert_eq!(get(m.as_ref(), "a·(b + c)"), 0.);
}

#[test]
fn an_arithmetic_sequence_and_its_sum_reach_gauss() {
    for &d in &[0., 0.5, 1., 3.] {
        for &a in &[1., 4., 8.] {
            for n in 2..=15 {
                let n = f64::from(n);
                let m = ran(&ARITHMETIC_SEQUENCE, &[d, a, n], 9.);
                assert_eq!(get(m.as_ref(), "n"), n);
                assert!((get(m.as_ref(), "x") - (a + n * d)).abs() < 1e-9);
                // The sum of the first n + 1 terms by adding them one by one, apart.
                let sum: f64 = (0..=n as usize).map(|k| a + k as f64 * d).sum();
                assert!((row(m.as_ref(), "their sum") - sum).abs() < 1e-9);
            }
        }
    }
    // Without the step, each step lands on 0.
    let m = without(&ARITHMETIC_SEQUENCE, 0, 6.);
    assert_eq!(get(m.as_ref(), "x"), 0.);
    // Without d·(k − 1) multiplied out every term is the first: ten terms of 1 sum to 10.
    let m = without(&ARITHMETIC_SEQUENCE, 1, 6.);
    assert_eq!(row(m.as_ref(), "their sum"), 10.);
}

#[test]
fn an_inequality_holds_on_one_side_of_its_edge_turned_round_by_a_negative_slope() {
    for &a in &[-3., -1., -0.5, 0.5, 2., 3.] {
        for &b in &[-5., 0., 3.] {
            for &c in &[-10., 0., 9.] {
                let m = ran(&INEQUALITIES, &[a, b, c], 0.1);
                let Some(run) = m.algebra().map(|x| &x.run) else {
                    continue;
                };
                let edge = get(m.as_ref(), "edge");
                assert!((a * edge + b - c).abs() < 1e-9);
                let holds = |x: f64| {
                    run.form
                        .named("a·x + b ≤ c")
                        .map_or(f64::NAN, |i| run.value_at(i, [x, 0., 0.]))
                };
                for x in [-10., -3.3, 0., 2.2, 10.] {
                    assert_eq!(
                        holds(x),
                        f64::from(u8::from(a * x + b <= c)),
                        "{a} {b} {c} {x}"
                    );
                }
            }
        }
    }
    // Without the equation's answer the edge is 0, not (9 − 3)/2 = 3.
    let m = without(&INEQUALITIES, 1, 0.1);
    assert_eq!(get(m.as_ref(), "edge"), 0.);
}

#[test]
fn two_lines_meet_where_both_equations_hold() {
    for &m1 in &[-3., -1., 0.5, 2.] {
        for &m2 in &[-2., 0., 1.] {
            for &k1 in &[-5., 0., 3.] {
                for &k2 in &[-4., 1., 5.] {
                    let m = ran(&LINEAR_SYSTEM, &[m1, k1, m2, k2], 0.1);
                    let (x, y) = (
                        get(m.as_ref(), "x where they meet"),
                        get(m.as_ref(), "y where they meet"),
                    );
                    if m1 == m2 {
                        continue;
                    }
                    assert!((m1 * x + k1 - y).abs() < 1e-9);
                    assert!((m2 * x + k2 - y).abs() < 1e-9);
                }
            }
        }
    }
    // Without solving the equations left the point is (0, 0), on neither line.
    let m = without(&LINEAR_SYSTEM, 0, 0.1);
    assert_eq!(get(m.as_ref(), "y where they meet"), 0.);
}

#[test]
fn polynomials_factors_and_rational_expressions_reach_their_closed_forms() {
    for c in [[1., -2., 0.5, 0.5], [-3., 0., 2., -1.], [0., 3., -2., 1.]] {
        for x in [-3., -1.2, 0., 0.7, 3.] {
            let v: Vec<f64> = c.iter().copied().chain([x]).collect();
            let m = ran(&POLYNOMIALS, &v, 0.1);
            let law = c[0] + c[1] * x + c[2] * x * x + c[3] * x * x * x;
            assert!((get(m.as_ref(), "p(x)") - law).abs() < 1e-9, "{c:?} {x}");
        }
    }
    for r1 in [-4., -1., 0., 2.5] {
        for r2 in [-3., 1., 4.] {
            for x in [-5., -1., 0., 2., 5.] {
                let m = ran(&FACTORING, &[r1, r2, x], 0.1);
                let (p, e) = (
                    get(m.as_ref(), "(x − r₁)·(x − r₂)"),
                    get(m.as_ref(), "x² − (r₁ + r₂)·x + r₁·r₂"),
                );
                assert!((p - e).abs() < 1e-9 && (p - (x - r1) * (x - r2)).abs() < 1e-9);
            }
            // Zero at each zero: the product is zero just where a factor is.
            for r in [r1, r2] {
                let m = ran(&FACTORING, &[r1, r2, r], 0.1);
                assert_eq!(get(m.as_ref(), "(x − r₁)·(x − r₂)"), 0.);
            }
        }
    }
    for (r, s, t) in [(1., -2., 3.), (-3., 0., 2.), (2., 4., -1.)] {
        for x in [-4.5, -1.5, 0.5, 4.] {
            let m = ran(&RATIONAL_EXPRESSIONS, &[r, s, t, x], 0.1);
            let v = get(m.as_ref(), "top/bottom");
            assert!((v - (x - s) / (x - t)).abs() < 1e-9, "{r} {s} {t} {x}");
        }
    }
    // Without the powers of x, p = a₀ + x·(a₁ + a₂ + a₃) = 1 + 1.5·(−2 + 0.5 + 0.5) = −0.5.
    let m = without(&POLYNOMIALS, 0, 0.1);
    assert_eq!(get(m.as_ref(), "p(x)"), -0.5);
    // Without the constant r₁·r₂ the multiplied-out form misses it: 4 − 4 = 0, not −3.
    let m = without(&FACTORING, 1, 0.1);
    assert_eq!(get(m.as_ref(), "x² − (r₁ + r₂)·x + r₁·r₂"), 0.);
    // Without multiplication's product there is no product: 0, not (2 + 1)·(2 − 3) = −3.
    let m = without(&FACTORING, 0, 0.1);
    assert_eq!(get(m.as_ref(), "(x − r₁)·(x − r₂)"), 0.);
}

#[test]
fn sums_of_powers_reach_their_closed_forms_and_fractional_powers_their_roots() {
    for p in 1..=3 {
        for n in 2..=10 {
            let m = ran(&SUMS, &[f64::from(p), f64::from(n)], 22.);
            let by_hand: f64 = (1..=n).map(|k| f64::from(k).powi(p)).sum();
            assert_eq!(get(m.as_ref(), "S(n)"), by_hand, "p {p} n {n}");
        }
    }
    for a in [0.5, 2., 3.7] {
        for p in -6..=6 {
            for q in 1..=4 {
                let (p, q) = (f64::from(p), f64::from(q));
                let m = ran(&EXPONENT_LAWS, &[a, p, q], 0.1);
                let v = get(m.as_ref(), "(a^(1/n))^m");
                // The q-th power of the value is a to the p, apart from any root.
                assert!((v.powf(q) / a.powf(p) - 1.).abs() < 1e-9, "{a} {p} {q}");
                assert!((get(m.as_ref(), "a^(m/n)") / v - 1.).abs() < 1e-9);
            }
        }
    }
    // Without the terms' powers the sum adds nothing.
    let m = without(&SUMS, 0, 8.);
    assert_eq!(get(m.as_ref(), "S(n)"), 0.);
    // Without the root every rung is 0.
    let m = without(&EXPONENT_LAWS, 1, 0.1);
    assert_eq!(get(m.as_ref(), "(a^(1/n))^m"), 0.);
}

#[test]
fn choosing_and_the_binomial_theorem_reach_their_closed_forms() {
    for n in 1..=10u32 {
        for k in 0..=n {
            let m = ran(&CHOOSING, &[f64::from(n), f64::from(k)], 0.1);
            // n!/(k!(n − k)!) by whole numbers apart from the form.
            let fact = |x: u32| (1..=x).map(f64::from).product::<f64>();
            let law = fact(n) / (fact(k) * fact(n - k));
            assert!(
                (get(m.as_ref(), "choices") / law - 1.).abs() < 1e-12,
                "{n} {k}"
            );
            assert_eq!(get(m.as_ref(), "n choose k"), law);
        }
    }
    for &(a, b) in &[(2., 1.), (0.5, 3.), (1.5, 1.5)] {
        for n in 1..=8 {
            let m = ran(&BINOMIAL_THEOREM, &[a, b, f64::from(n)], 0.1);
            let v = get(m.as_ref(), "the terms added");
            assert!((v / (a + b).powi(n) - 1.).abs() < 1e-12, "{a} {b} {n}");
        }
    }
    // Without the k! orders every choice is counted k! times: 30 ordered ways, not 15.
    let m = without(&CHOOSING, 1, 0.1);
    assert_eq!(get(m.as_ref(), "choices"), 30.);
    // Without the ways to choose, (2 + 1)⁴ = 81 reads 16 + 8 + 4 + 2 + 1 = 31, and the
    // terms past the fourth, 2⁻¹ + … + 2⁻⁴, no longer chosen away: 31.9375.
    let m = without(&BINOMIAL_THEOREM, 0, 0.1);
    assert_eq!(get(m.as_ref(), "the terms added"), 31.9375);
}

/// Choosing more than there are: of n = 1 thing, k = 2 cannot be chosen. By hand C(1, 2) =
/// 1·0/(1·2) = 0 choices, and 1·0 = 0 ordered ways; the lens must not answer the question
/// for k = 1 (one way) instead.
#[test]
fn choosing_more_than_there_are_has_no_ways() {
    let m = ran(&CHOOSING, &[1., 2.], 0.1);
    for name in ["choices", "n choose k", "ordered ways"] {
        assert_eq!(get(m.as_ref(), name), 0., "{name}");
    }
    let rows = m.observables();
    for name in ["choices", "n choose k", "ordered ways"] {
        let row = rows.iter().find(|o| o.name() == name);
        assert_eq!(
            row.map(|o| (o.value(), o.predicted())),
            Some((0., Some(0.))),
            "{name}"
        );
    }
}

/// Each law the branch offers as a law called gives its closed form, and asked wrong by the
/// gate it is wrong by the gate's factor, through its own key only.
#[test]
fn each_law_called_gives_its_closed_form_and_answers_wrong_when_asked() {
    type Called = (&'static str, fn() -> f64, f64);
    let laws: [Called; 12] = [
        ("expressions", || multiplied_out(2., 3., 4.), 14.),
        ("inequalities", || at_most_of(2., 3.), 1.),
        (
            "linear-system",
            || solve_pair([[1., -1.], [-0.5, -1.]], [-1., -4.]).map_or(0., |[x, _]| x),
            2.,
        ),
        ("polynomials", || polynomial_value(&[1., -2., 0.5], 2.), -1.),
        ("quadratic", || discriminant_of(1., 1., -2.), 9.),
        (
            "quadratic",
            || real_roots_of(1., 1., -2.).map_or(0., |[x, _]| x),
            1.,
        ),
        ("quadratic", || quadratic_roots(1., 0., 4.)[0][1], 2.),
        ("exponent-laws", || rational_power_of(8., 2., 3), 4.),
        ("choosing", || factorial_of(5), 120.),
        ("choosing", || ways_of(0.5, 2), -0.125),
        ("binomial-theorem", || coefficient_of(0.5, 2), -0.125),
        ("geometric", || term_of(2., 1.5, 3), 6.75),
    ];
    for (key, f, closed) in laws {
        let right = f();
        assert!((right - closed).abs() < 1e-9, "{key}: {right}");
        let wrong = crate::law::wrong(key, f);
        assert!(
            (wrong - right * crate::law::WRONG_BY).abs() < 1e-9,
            "{key}: asked wrong gives {wrong}"
        );
    }
    assert_eq!(kth_term_of(1., 2., 3), 5.);
    assert_eq!(solve_pair([[1., 1.], [2., 2.]], [1., 2.]), None);
    assert_eq!(real_roots_of(1., 0., 4.), None);
}

/// The quadratic's two roots as a part of another form come smaller first whatever a's sign
/// (−x² + 1 = 0: −1, then 1).
#[test]
fn the_quadratics_roots_in_a_form_come_smaller_first_for_either_sign_of_a() {
    for (a, lo, hi) in [(1., -1., 1.), (-1., -1., 1.), (-0.5, -1., 1.)] {
        let f = crate::algebra::Build::<crate::units::Pure>::new();
        let [x1, x2] = real_roots(&f, f.number(a), f.number(0.), f.number(-a));
        let (i, j) = (x1.id, x2.id);
        let run = crate::algebra::Run::new(f.finish(), &[], crate::step!(0.01));
        let v = run.values();
        let (got_lo, got_hi) = (v.get(i).copied(), v.get(j).copied());
        assert!(
            got_lo.is_some_and(|x| (x - lo).abs() < 1e-9)
                && got_hi.is_some_and(|x| (x - hi).abs() < 1e-9),
            "a = {a}: {got_lo:?}, {got_hi:?}"
        );
    }
}

/// The quadratic's roots as a law called find their centre by the linear equation's own law:
/// asked wrong, the centre −b/(2a) moves.
#[test]
fn the_quadratics_centre_is_the_linear_equations_answer() {
    let centre = || real_roots_of(1., 1., -2.).map_or(0., |[x, y]| (x + y) / 2.);
    assert!((centre() + 0.5).abs() < 1e-12);
    assert!((crate::law::wrong("linear-equation", centre) + 0.5).abs() > 0.1);
}

#[test]
fn a_frame_of_polynomials_costs_less_than_two_thousand_workings_of_its_form() {
    let m = POLYNOMIALS.start(1);
    let Some(a) = m.algebra() else {
        panic!("polynomials runs a form")
    };
    let at = a.run.at_here(&[], [0.; 3]);
    // The nodes each works out, counted (never timed, so nothing beside it decides it).
    let worked = |f: &dyn Fn()| {
        let before = crate::algebra::nodes_worked();
        f();
        crate::algebra::nodes_worked() - before
    };
    let two_thousand = worked(&|| {
        for _ in 0..2000 {
            std::hint::black_box(a.run.form.eval(&at));
        }
    });
    let frame = worked(&|| {
        m.draw(&mut crate::Stage::default());
        (POLYNOMIALS_SPEC.places)(&a.run);
    });
    // The curve is drawn from about 200 points, each worked out once.
    assert!(
        frame < two_thousand,
        "a frame worked {frame} nodes, two thousand workings {two_thousand}"
    );
}
