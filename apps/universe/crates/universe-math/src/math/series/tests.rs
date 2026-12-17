//! The branch's laws, each against its closed form computed apart, and each part taken away
//! breaking it (that every slider visibly changes what is seen is `universe::sliders`'s test).
use super::*;
use crate::Model;

/// A lens at `values`, run `seconds` of the viewer's time, with the switches in `off` taken
/// away.
fn ran(lens: &Lens, values: &[f64], off: &[usize], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for &i in off {
        m.switch(i, false);
    }
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

fn get(m: &dyn Model, name: &str) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.get(name))
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1.)
}

#[test]
fn a_sequence_keeping_a_share_of_its_distance_settles_and_stays_within_any_tolerance() {
    for &r in &[-0.9, -0.5, 0.3, 0.75, 0.9] {
        for &c in &[0.5, 2., 3.] {
            for &eps in &[0.01, 0.1, 0.5] {
                let m = ran(&SEQUENCE_LIMIT, &[r, c, eps], &[], 11.);
                assert_eq!(get(m.as_ref(), "n"), 40.);
                let x = get(m.as_ref(), "xₙ");
                assert!(close(x, 1. + c * f64::powi(r, 40), 1e-9), "{r} {c} {eps}");
                // The first step inside for good, counted apart over the closed form.
                let inside = |n: i32| c * f64::powi(r.abs(), n) < eps;
                let mut want = 41;
                for n in (0..=40).rev() {
                    if inside(n) {
                        want = n;
                    } else {
                        break;
                    }
                }
                let rows = m.observables();
                let row = rows
                    .iter()
                    .find(|o| o.name() == "first n inside ε for good");
                if want > 40 {
                    assert!(
                        row.is_some_and(|o| o.predicted().is_none()),
                        "{r} {c} {eps}"
                    );
                    continue;
                }
                let got = row.map_or(f64::NAN, |o| o.value());
                assert_eq!(got, f64::from(want), "{r} {c} {eps}");
                assert_eq!(row.and_then(|o| o.predicted()), Some(f64::from(want)));
            }
        }
    }
    // Without the geometric sequence's steps (taken away, nothing is left of c), x is L.
    let m = ran(&SEQUENCE_LIMIT, &[0.75, 2., 0.1], &[0], 11.);
    assert_eq!(get(m.as_ref(), "xₙ"), 1.);
    // Without the distance from L (order's, taken away to 0), every step is inside.
    let m = ran(&SEQUENCE_LIMIT, &[0.75, 2., 0.1], &[1], 11.);
    let rows = m.observables();
    let row = rows
        .iter()
        .find(|o| o.name() == "first n inside ε for good");
    assert_eq!(row.map(|o| o.value()), Some(0.));
}

#[test]
fn the_sums_of_a_geometric_series_reach_their_closed_form_and_settle_at_a_over_one_minus_r() {
    for &r in &[-0.9, -0.5, 0., 0.5, 0.9] {
        for &a in &[0.5, 1., 3.] {
            let mut m = GEOMETRIC_SERIES.start(1);
            m.set(&[r, a]);
            let mut added = 0.;
            let mut seen = 0.;
            for _ in 0..(11 * 60) {
                m.step(crate::dt!(1. / 60.));
                let n = get(m.as_ref(), "n");
                // The first n terms added one by one, apart.
                while seen < n {
                    added += a * f64::powf(r, seen);
                    seen += 1.;
                }
                assert!(close(get(m.as_ref(), "S(n)"), added, 1e-9), "{r} {a} {n}");
            }
            assert_eq!(seen, 40.);
            let lim = a / (1. - r);
            assert!(
                (get(m.as_ref(), "S(n)") - lim).abs() <= 0.02 * lim.abs().max(1.),
                "{r} {a}"
            );
        }
    }
    // Without each term r times the last, the sums grow by a each step.
    let m = ran(&GEOMETRIC_SERIES, &[0.5, 1.], &[0], 11.);
    assert_eq!(get(m.as_ref(), "S(n)"), 40.);
    // Without the terms added, nothing is summed.
    let m = ran(&GEOMETRIC_SERIES, &[0.5, 1.], &[1], 11.);
    assert_eq!(get(m.as_ref(), "S(n)"), 0.);
}

#[test]
fn the_terms_one_over_k_to_the_p_with_what_is_left_add_to_the_known_sums() {
    // ζ(2) = π²/6, ζ(3) (Apéry's constant): p as far as the slider goes.
    let pi = std::f64::consts::PI;
    for (p, all) in [(2., pi * pi / 6.), (3., 1.202_056_903_159_594_2)] {
        let m = ran(&CONVERGENCE, &[p], &[], 11.);
        assert_eq!(get(m.as_ref(), "n"), 40.);
        let added: f64 = (1..=40).map(|k| f64::from(k).powf(-p)).sum();
        assert!(close(get(m.as_ref(), "S(n)"), added, 1e-12));
        let read = |m: &dyn crate::Model| {
            row(m, "S(n) + the area past n + ½").map_or(f64::NAN, |o| o.value())
        };
        let whole = read(m.as_ref());
        assert!((whole - all).abs() < 2e-4 * all, "{p}: {whole} {all}");
        // With the improper integral's law wrong, the sum and what is left miss by more.
        let wrong = crate::law::wrong("improper", || read(m.as_ref()));
        assert!((wrong - all).abs() > 5. * (whole - all).abs());
    }
    // At p = 1 the sums keep growing: past ln 40 after 40 terms.
    let m = ran(&CONVERGENCE, &[1.], &[], 11.);
    assert!(get(m.as_ref(), "S(n)") > 40f64.ln());
}

#[test]
fn a_power_series_settles_inside_its_radius_and_not_outside() {
    for &x in &[-0.9, -0.3, 0.2, 0.6, 0.9] {
        let m = ran(&POWER_SERIES, &[x], &[], 11.);
        let s = get(m.as_ref(), "S(n)(x)");
        assert!((s - (1f64 + x).ln()).abs() < 0.01, "{x}: {s}");
    }
    let near = ran(&POWER_SERIES, &[1.4], &[], 11.);
    assert!(get(near.as_ref(), "S(n)(x)").abs() > 100.);
    // The ratio test's radius comes to 1.
    assert!(close(get(near.as_ref(), "(n + 1)/n"), 41. / 40., 1e-12));
    // Without the signs taking turns the series is that of −ln(1 − x).
    let m = ran(&POWER_SERIES, &[0.5], &[0], 11.);
    assert!((get(m.as_ref(), "S(n)(x)") + 0.5f64.ln()).abs() < 1e-9);
}

#[test]
fn the_taylor_polynomial_is_the_one_the_symbolic_derivatives_give() {
    use crate::sym::{self, Tree};
    let rules = sym::compile(crate::math::rules::all()).unwrap_or_default();
    let mut b = sym::Book::new();
    let x = Tree::parse(&mut b, "x").unwrap();
    let sym::S::Var(xv) = x.op else {
        panic!("x is a symbol")
    };
    let sin = Tree::parse(&mut b, "(sin x)").unwrap();
    for order in [1usize, 3, 5, 8] {
        let poly = sym::taylor(&sin, xv, &Tree::int(0), order, &rules).unwrap();
        let mut m = TAYLOR.start(1);
        m.set(&[0., 1.]);
        while get(m.as_ref(), "n") < order as f64 {
            m.step(crate::dt!(1. / 60.));
        }
        let a = m.algebra().unwrap();
        let ti = a.run.form.named("T(n)(x)").unwrap();
        for &x0 in &[-2., -0.5, 0.7, 3.] {
            let mine = a.run.value_at(ti, [x0, 0., 0.]);
            assert!(close(mine, poly.eval(&[x0]), 1e-9), "{order} {x0}");
        }
    }
    // About any point, against sin(a + h) = sin a cos h + cos a sin h with the series cut.
    let m = ran(&TAYLOR, &[1.3, -2.], &[], 7.);
    assert!(close(
        get(m.as_ref(), "T(n)(x)"),
        taylor::apart(1.3, -2., 24),
        1e-9
    ));
    assert!((get(m.as_ref(), "T(n)(x)") - (-2f64).sin()).abs() < 1e-6);
    // Without the quarter turns every derivative is sin a.
    let m = ran(&TAYLOR, &[0., 1.], &[0], 7.);
    assert!(close(get(m.as_ref(), "T(n)(x)"), 0., 1e-12));
}

#[test]
fn the_sine_stays_inside_the_taylor_polynomial_plus_or_minus_the_bound() {
    for &(a, x0) in &[(0., 2.5), (1., -3.), (-2., 4.), (0.5, 0.6)] {
        let mut m = REMAINDER.start(1);
        m.set(&[a, x0]);
        for _ in 0..(5 * 60) {
            m.step(crate::dt!(1. / 60.));
            let al = m.algebra().unwrap();
            let (ri, bi) = (
                al.run.form.named("R(n)(x)").unwrap(),
                al.run.form.named("M·|x − a|^(n+1)/(n + 1)!").unwrap(),
            );
            for i in 0..=40 {
                let x = -7. + 14. * f64::from(i) / 40.;
                let (r, b) = (
                    al.run.value_at(ri, [x, 0., 0.]),
                    al.run.value_at(bi, [x, 0., 0.]),
                );
                assert!(r.abs() <= b * (1. + 1e-9) + 1e-12, "{a} {x0} {x}: {r} {b}");
            }
        }
        assert_eq!(get(m.as_ref(), "n"), 16.);
    }
    // Without the Taylor polynomial, the miss is the whole sine and breaks the bound.
    let m = ran(&REMAINDER, &[0., 2.5], &[0], 5.);
    assert!(close(get(m.as_ref(), "R(n)(x)"), 2.5f64.sin(), 1e-12));
    // Without the next derivative's size at c, the bound is nothing and the miss is outside it
    // while the polynomial still has few powers.
    let m = ran(&REMAINDER, &[0., 2.5], &[4], 0.5);
    let al = m.algebra().unwrap();
    let at = |name: &str| {
        let i = al.run.form.named(name).unwrap();
        al.run.value_at(i, [2.5, 0., 0.])
    };
    let n = get(m.as_ref(), "n");
    assert!(at("R(n)(x)").abs() > 1e-3, "{n}");
    assert_eq!(at("M·|x − a|^(n+1)/(n + 1)!"), 0.);
}

#[test]
fn the_binomial_series_is_the_binomial_theorem_for_whole_powers_and_settles_inside_one() {
    // A whole power: the choices run out, and the sum is (1 + x)ⁿ exactly at any x.
    for &(alpha, x0) in &[(2., 1.3), (3., -0.95), (1., 0.6)] {
        let m = ran(&BINOMIAL_SERIES, &[alpha, x0], &[], 9.);
        assert!(
            close(get(m.as_ref(), "S(n)(x)"), (1f64 + x0).powf(alpha), 1e-9),
            "{alpha}"
        );
    }
    for &(alpha, x0) in &[(0.5, 0.6), (-2., -0.5), (-1., 0.3), (2.5, 0.7)] {
        let m = ran(&BINOMIAL_SERIES, &[alpha, x0], &[], 9.);
        let s = get(m.as_ref(), "S(n)(x)");
        assert!(
            (s - (1f64 + x0).powf(alpha)).abs() < 1e-3 * s.abs().max(1.),
            "{alpha} {x0}: {s}"
        );
    }
    // Without choosing, the coefficients are all 1: 1/(1 − x).
    let m = ran(&BINOMIAL_SERIES, &[0.5, 0.6], &[0], 9.);
    assert!((get(m.as_ref(), "S(n)(x)") - 1. / 0.4).abs() < 1e-4);
}

#[test]
fn the_exponential_series_at_i_theta_winds_in_to_cos_theta_plus_i_sin_theta() {
    for &th in &[0.2, 1., 2., std::f64::consts::PI, 6.] {
        let m = ran(&EULER_FORMULA, &[th], &[], 9.);
        assert!(close(get(m.as_ref(), "re z(n)"), th.cos(), 1e-9), "{th}");
        assert!(close(get(m.as_ref(), "im z(n)"), th.sin(), 1e-9), "{th}");
        assert!(close(get(m.as_ref(), "|z(n)|"), 1., 1e-9), "{th}");
    }
    // Without the powers of iθ by de Moivre (taken away, nothing), the sums are nothing.
    let m = ran(&EULER_FORMULA, &[2.], &[0], 9.);
    assert_eq!(get(m.as_ref(), "re z(n)"), 0.);
    assert_eq!(get(m.as_ref(), "im z(n)"), 0.);
}

/// The binomial series' row read from its last three sums.
const ESTIMATED: &str = "limit estimated from the last three sums";

/// The rows of a model now, by name.
fn row(m: &dyn Model, name: &str) -> Option<crate::Observable> {
    m.observables().into_iter().find(|o| o.name() == name)
}

/// The radius of convergence of x − x²/2 + x³/3 − … is 1, the limit of (n + 1)/n, at every
/// step. At n = 1 the ratio is (1 + 1)/1 = 2: an estimate on its way, named as on its way and
/// scored against the radius 1; a row named as the radius itself reads 1.
#[test]
fn the_radius_of_the_log_series_is_one_at_every_step() {
    let m = ran(&POWER_SERIES, &[0.6], &[], 0.);
    assert_eq!(get(m.as_ref(), "n"), 1.);
    let rows = m.observables();
    let est = rows
        .iter()
        .find(|o| o.name() == "(n + 1)/n, toward the radius")
        .unwrap_or_else(|| panic!("no estimate row: {rows:?}"));
    assert_eq!((est.value(), est.predicted()), (2., Some(1.)));
    for o in rows.iter().filter(|o| o.name().contains("radius")) {
        assert!(
            o.name().contains("toward") || o.value() == 1.,
            "{} reads {} as the radius",
            o.name(),
            o.value()
        );
    }
}

/// What a series' sums settle to is their limit, not the last sum: at a = 1, r = 0.9 the
/// fortieth sum is 10(1 − 0.9⁴⁰) ≈ 9.85219, the limit a/(1 − r) = 10, the tail 0.14781 between.
/// For α = −1, x₀ = 0.5 the binomial series' thirtieth sum is (1 + 0.5³¹)/1.5, its limit 2/3.
#[test]
fn what_the_sums_settle_to_is_the_limit_not_the_last_sum() {
    let m = ran(&GEOMETRIC_SERIES, &[0.9, 1.], &[], 11.);
    assert_eq!(get(m.as_ref(), "n"), 40.);
    let s40 = 10. * (1. - 0.9f64.powi(40));
    assert!((get(m.as_ref(), "S(n)") - s40).abs() < 1e-9);
    let settle = row(m.as_ref(), "what the sums settle to").map_or(f64::NAN, |o| o.value());
    assert!((settle - 10.).abs() < 1e-9, "{settle}");
    let m = ran(&BINOMIAL_SERIES, &[-1., 0.5], &[], 9.);
    let settle = row(m.as_ref(), ESTIMATED).map_or(f64::NAN, |o| o.value());
    assert!((settle - 2. / 3.).abs() < 1e-12, "{settle}");
}

/// The row the binomial series reads from its last three sums is an estimate of the limit,
/// and named so: at α = −2, x₀ = −0.75 the terms are (j + 1)(3/4)^j, the tail is not
/// geometric, and the estimate is about 16.0003 against the limit 1/(1 − 3/4)² = 16.
#[test]
fn the_binomial_series_names_its_estimate_of_the_limit_as_an_estimate() {
    let m = ran(&BINOMIAL_SERIES, &[-2., -0.75], &[], 9.);
    assert_eq!(get(m.as_ref(), "n"), 30.);
    let rows = m.observables();
    let est = rows
        .iter()
        .find(|o| o.predicted().is_some_and(|p| (p - 16.).abs() < 1e-9) && o.value() != 16.)
        .unwrap_or_else(|| panic!("no row read against the limit 16: {rows:?}"));
    assert!(
        (est.value() - 16.).abs() > 1e-5 && (est.value() - 16.).abs() < 1e-3,
        "{}",
        est.value()
    );
    assert_eq!(est.name(), ESTIMATED);
}

/// What is left past n of Σ 1/k^p lies between the area under 1/x^p past n + 1 and past n (the
/// integral test). At p = 2, n = 1: 1 + 1/2 = 1.5 ≤ π²/6 ≈ 1.64493 ≤ 1 + 1 = 2; the area past
/// n + ½ gives 1 + 1/1.5 ≈ 1.66667, an estimate, not the sum.
#[test]
fn the_sum_lies_between_the_integral_tests_bounds() {
    let zeta2 = std::f64::consts::PI.powi(2) / 6.;
    let m = ran(&CONVERGENCE, &[2.], &[], 0.);
    assert_eq!(get(m.as_ref(), "n"), 1.);
    let read = |name: &str| row(m.as_ref(), name).map_or(f64::NAN, |o| o.value());
    let (below, above) = (
        read("below the sum: S(n) + the area past n + 1"),
        read("above the sum: S(n) + the area past n"),
    );
    assert!(
        (below - 1.5).abs() < 1e-12 && (above - 2.).abs() < 1e-12,
        "{below} {above}"
    );
    assert!(below <= zeta2 && zeta2 <= above);
    // The area past n + ½ by the improper integral's law, added up to a millionth.
    assert!((read("S(n) + the area past n + ½") - 5. / 3.).abs() < 1e-6);
}

/// The remainder's bound M is the most any derivative of sin reaches, 1: a bound for every c,
/// not the next derivative at the c the mean value theorem finds. At a = 0, x₀ = −1, n = 0 the
/// remainder is sin(−1) − 0 ≈ −0.84147, the bound |−1|¹/1! = 1; the derivative at a c between,
/// cos c > 0, times |x − a| would be positive. No part of the lens is marked on that constant.
#[test]
fn the_remainders_bound_is_a_bound_not_a_derivative_at_c() {
    let m = ran(&REMAINDER, &[0., -1.], &[], 0.);
    assert_eq!(get(m.as_ref(), "n"), 0.);
    let r = row(m.as_ref(), "R(n)(x₀)").map_or(f64::NAN, |o| o.value());
    assert!((r - (-1f64).sin()).abs() < 1e-12, "{r}");
    let b = row(m.as_ref(), "the bound at x₀").map_or(f64::NAN, |o| o.value());
    assert!((b - 1.).abs() < 1e-12 && r.abs() <= b);
    let form = crate::math::series::remainder_form();
    let m_node = form.named("M").and_then(|i| form.nodes.get(i));
    assert!(m_node.is_some_and(|n| n.part.and_then(|p| p.lens).is_none()));
}
