//! The branch's laws, each against its closed form computed apart (that every slider visibly
//! changes what is seen is `universe::sliders`'s test, over every lens).
use super::*;
use crate::Model;

/// A lens of the branch at `values`, run `seconds` of the viewer's time.
fn ran(lens: &Lens, values: &[f64], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

/// The row named `name`: (measured, law).
fn row(m: &dyn Model, name: &str) -> (f64, f64) {
    m.observables()
        .iter()
        .find(|o| o.name() == name)
        .map_or((f64::NAN, f64::NAN), |o| {
            (o.value(), o.predicted().unwrap_or(f64::NAN))
        })
}

#[test]
fn the_approach_settles_on_n_a_to_the_n_less_one_within_the_delta_the_function_has() {
    for &a in &[0.5, 1., 1.3, 2.] {
        for n in 2..=4 {
            for &eps in &[0.02, 0.1, 0.5] {
                let m = ran(&LIMIT, &[a, f64::from(n), eps], 1.);
                let (l, _) = row(m.as_ref(), "what f(x) comes to");
                let law = f64::from(n) * a.powi(n - 1);
                assert!((l - law).abs() < 1e-6 * law, "{a} {n}: {l} {law}");
                let (d, _) = row(m.as_ref(), "δ for this ε");
                // δ in closed form: h = ε for n = 2; for n = 3, h² + 3a·h = ε.
                let exact = match n {
                    2 => eps,
                    3 => (-3. * a + (9. * a * a + 4. * eps).sqrt()) / 2.,
                    _ => super::limit::delta_law(a, 4, eps),
                };
                assert!(
                    (d - exact).abs() < 1e-5 * exact,
                    "{a} {n} {eps}: {d} {exact}"
                );
            }
        }
    }
    // The δ of n = 4 by halving agrees with the cubic h³ + 4a·h² + 6a²·h = ε.
    let (a, eps) = (1.5, 0.3);
    let h = super::limit::delta_law(a, 4, eps);
    assert!((h.powi(3) + 4. * a * h * h + 6. * a * a * h - eps).abs() < 1e-12);
}

#[test]
fn without_x_to_the_n_there_is_no_limit_to_find() {
    let mut m = LIMIT.start(1);
    m.set(&[1.5, 3., 0.1]);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (l, law) = row(m.as_ref(), "what f(x) comes to");
    // (1 − aⁿ)/(x − a) grows past every bound as x comes to a.
    assert!(l.abs() > 1e6 * law, "{l}");
    assert_eq!(row(m.as_ref(), "δ for this ε").0, 0.);
}

#[test]
fn continuous_where_both_sides_come_to_f_c_and_only_then_is_there_a_delta_for_every_epsilon() {
    for &c in &[0.8, 1.2, 1.6] {
        for &j in &[-0.7, -0.1, 0., 0.05, 0.5] {
            for &eps in &[0.02, 0.15, 0.4, 0.8] {
                let m = ran(&CONTINUITY, &[c, j, eps], 1.);
                let (l, _) = row(m.as_ref(), "from the left");
                let (r, _) = row(m.as_ref(), "from the right");
                let (fc, _) = row(m.as_ref(), "f(a)");
                assert!(
                    (l - c * c).abs() < 1e-6 && (fc - c * c).abs() < 1e-12,
                    "{l} {fc}"
                );
                assert!((r - c * c - j).abs() < 1e-6, "{c} {j}: {r}");
                // δ apart: x² ≥ c² − ε on the left, x² + j ≤ c² + ε on the right, |j| < ε.
                let (d, _) = row(m.as_ref(), "δ for this ε");
                let exact = if j.abs() >= eps {
                    0.
                } else {
                    let left = c - (c * c - eps).max(0.).sqrt();
                    left.min((c * c + eps - j).sqrt() - c).min(0.6)
                };
                assert!((d - exact).abs() < 1e-6, "{c} {j} {eps}: {d} {exact}");
            }
        }
    }
}

#[test]
fn without_the_jump_the_right_misses_and_without_x_squared_the_left_does() {
    let mut m = CONTINUITY.start(1);
    m.switch(2, false);
    m.step(crate::dt!(0.1));
    let (r, law) = row(m.as_ref(), "from the right");
    assert!((r - 1.2f64.powi(2)).abs() < 1e-6 && (law - r - 0.5).abs() < 1e-6);
    let mut m = CONTINUITY.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (l, law) = row(m.as_ref(), "from the left");
    assert!((l - 1.).abs() < 1e-6 && (law - 1.44).abs() < 1e-9);
}

#[test]
fn the_rise_over_a_shrinking_step_comes_to_the_product_and_quotient_rules() {
    for &a in &[0.5, 1., 1.5] {
        for m in 1..=3 {
            for &c in &[0.2, 1., 2.] {
                let m = f64::from(m);
                let run = ran(&DERIVATIVE_RULES, &[a, m, c], 0.1);
                // Apart: u' = m·aᵐ⁻¹, v' = 1.
                let (u, du, v) = (a.powf(m), m * a.powf(m - 1.), a + c);
                let (p, _) = row(run.as_ref(), "slope of u·v");
                let (q, _) = row(run.as_ref(), "slope of u/v");
                assert!((p - (du * v + u)).abs() < 1e-6, "{a} {m} {c}: {p}");
                assert!(
                    (q - (du * v - u) / (v * v)).abs() < 1e-6,
                    "{a} {m} {c}: {q}"
                );
                // The same slope as the form's own small step's limit.
                let (s, _) = row(run.as_ref(), "slope of u·v as h → 0");
                assert!((s - (du * v + u)).abs() < 1e-5, "{a} {m} {c}: {s}");
            }
        }
    }
    // The corner du·dv over h goes to nothing as h halves: it is the part the rule leaves out.
    let early = ran(&DERIVATIVE_RULES, &[1., 2., 1.], 0.1);
    let late = ran(&DERIVATIVE_RULES, &[1., 2., 1.], 6.);
    let (e, l) = (
        row(early.as_ref(), "corner du·dv over h").0,
        row(late.as_ref(), "corner du·dv over h").0,
    );
    assert!(l < e / 30., "{e} {l}");
}

#[test]
fn without_either_factor_the_slope_of_the_product_misses_the_rule() {
    for part in 0..2 {
        let mut m = DERIVATIVE_RULES.start(1);
        m.switch(part, false);
        m.step(crate::dt!(0.1));
        let (p, law) = row(m.as_ref(), "slope of u·v");
        // Without u (taken away, 1) the slope is v' = 1; without v (taken away, 0) it is 0.
        assert!(
            (p - [1., 0.][part]).abs() < 1e-6 && (law - 5.).abs() < 1e-9,
            "{p}"
        );
    }
    // Without the small step's limit there is no slope read from the form's step.
    let mut m = DERIVATIVE_RULES.start(1);
    m.switch(2, false);
    m.step(crate::dt!(0.1));
    let (s, law) = row(m.as_ref(), "slope of u·v as h → 0");
    assert!(s.abs() < 1e-12 && (law - 5.).abs() < 1e-9, "{s}");
}

#[test]
fn the_tangent_has_the_slope_p_a_to_the_p_less_one_and_parts_from_the_curve_by_h_squared() {
    for &a in &[0.5, 1., 2.2, 3.] {
        for &p in &[0.5, 1., 1.7, 3.] {
            let m = ran(&LINEARIZATION, &[a, p, 1.], 6.);
            let (s, _) = row(m.as_ref(), "slope of the line");
            assert!((s - p * a.powf(p - 1.)).abs() < 1e-6, "{a} {p}: {s}");
            // At h = 1/256 the gap over h² is within a share h/a of p(p − 1)aᵖ⁻²/2.
            let (b, _) = row(m.as_ref(), "(f − L)/h²");
            let law = p * (p - 1.) * a.powf(p - 2.) / 2.;
            assert!(
                (b - law).abs() <= 0.01 * law.abs() + 1e-9,
                "{a} {p}: {b} {law}"
            );
        }
    }
}

#[test]
fn without_x_to_the_p_the_line_lies_flat() {
    let mut m = LINEARIZATION.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (s, law) = row(m.as_ref(), "slope of the line");
    assert!(s.abs() < 1e-9 && (law - 0.5).abs() < 1e-12, "{s}");
}

#[test]
fn compounding_in_ever_more_steps_comes_to_e_to_the_r() {
    for &r in &[0.2, 1., 2.] {
        for &eps in &[0.001, 0.01, 0.1] {
            let m = ran(&NUMBER_E, &[r, eps], 7.);
            let (l, _) = row(m.as_ref(), "what (1 + r/n)ⁿ comes to");
            assert!((l - r.exp()).abs() < 1e-6, "{r}: {l}");
            // The least n within ε, counted apart: the values climb, so the first one in.
            let first = (1..1_000_000)
                .find(|&n| r.exp() - (1. + r / f64::from(n)).powi(n) < eps)
                .map_or(0., f64::from);
            let (big_n, _) = row(m.as_ref(), "from which n it stays within ε");
            assert_eq!(big_n, first, "{r} {eps}");
        }
    }
}

#[test]
fn without_the_n_steps_nothing_grows() {
    let mut m = NUMBER_E.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (l, law) = row(m.as_ref(), "what (1 + r/n)ⁿ comes to");
    assert!((l - 1.).abs() < 1e-12 && (law - 1f64.exp()).abs() < 1e-12);
}

#[test]
fn a_step_stretched_by_g_then_by_f_is_stretched_by_their_product() {
    for &a in &[0.3, 0.8, 1.5] {
        for m in 2..=4 {
            for &c in &[0., 0.5, 1.] {
                let m = f64::from(m);
                let run = ran(&CHAIN_RULE, &[a, m, c], 0.1);
                // Apart: g′ = 2a, f′(u) = m·uᵐ⁻¹ at u = a² + c.
                let g = a * a + c;
                let (dg, df) = (2. * a, m * g.powf(m - 1.));
                let close = |name: &str, law: f64| {
                    let (v, _) = row(run.as_ref(), name);
                    assert!(
                        (v - law).abs() < 1e-6 * law.abs().max(1.),
                        "{name} {a} {m} {c}: {v}"
                    );
                };
                close("g′(a)", dg);
                close("f′(g(a))", df);
                close("slope of f(g(x))", df * dg);
                // The prediction is the power rule's, the form's f′(u).
                let (_, law) = row(run.as_ref(), "f′(g(a))");
                assert!((law - df).abs() < 1e-9 * df.abs().max(1.), "{law} {df}");
            }
        }
    }
}

#[test]
fn without_the_inside_or_the_outside_the_chain_breaks() {
    for part in 0..2 {
        let mut m = CHAIN_RULE.start(1);
        m.switch(part, false);
        m.step(crate::dt!(0.1));
        let (s, law) = row(m.as_ref(), "slope of f(g(x))");
        assert!(s.abs() < 1e-9 && law > 1., "{part}: {s} {law}");
    }
}

#[test]
fn the_curve_turns_where_its_slope_changes_sign_and_bends_up_at_its_minimum() {
    for &p in &[0.2, 0.7, 1., 2.] {
        for &q in &[-1., 0., 0.6] {
            let m = ran(&EXTREMA, &[p, q], 0.1);
            // Apart: f′ = 3x² − 3p is zero at ±√p, and f″ = 6x.
            let (top, _) = row(m.as_ref(), "x of the maximum");
            let (bottom, _) = row(m.as_ref(), "x of the minimum");
            let (bend, _) = row(m.as_ref(), "bend f″ at the minimum");
            assert!(
                (top + p.sqrt()).abs() < 1e-9 && (bottom - p.sqrt()).abs() < 1e-9,
                "{p}"
            );
            assert!((bend - 6. * p.sqrt()).abs() < 1e-5, "{p}: {bend}");
            let (rules, _) = row(m.as_ref(), "f″ at the minimum, by the rules");
            assert!((rules - 6. * p.sqrt()).abs() < 1e-8, "{p}: {rules}");
            // No jump: near the scan's x, f comes to x³ − 3px + q there (x = −2.2 at the start).
            let (near, _) = row(m.as_ref(), "f as it nears the scan");
            let x = -2.2 + 4.4 * 0.1 / 6.;
            let law = x * x * x - 3. * p * x + q;
            assert!(
                (near - law).abs() < 1e-5 * law.abs().max(1.),
                "{p} {q}: {near} {law}"
            );
        }
    }
}

#[test]
fn without_the_falling_term_or_the_cube_there_is_no_turn() {
    for part in 0..2 {
        let mut m = EXTREMA.start(1);
        m.switch(part, false);
        m.step(crate::dt!(0.1));
        let (top, law) = row(m.as_ref(), "x of the maximum");
        assert!(top == 0. && law == -1., "{part}: {top}");
    }
}

#[test]
fn trapezoids_miss_by_h_squared_and_simpson_by_h_to_the_fourth() {
    for &b in &[0.5f64, 1., 2., 3.] {
        let exact = b.atan();
        let at = |m: f64| {
            let r = ran(&NUMERICAL_INTEGRATION, &[b, m], 0.05);
            (
                row(r.as_ref(), "trapezoids").0,
                row(r.as_ref(), "Simpson's rule").0,
            )
        };
        let ((t1, s1), (t2, s2)) = (at(6.), at(12.));
        // Halving h quarters the trapezoids' error and cuts Simpson's sixteenfold at least
        // (at b = 1 its h⁴ term, h⁴/180·(f‴(b) − f‴(0)), is zero and it falls by 64).
        let tr = (t1 - exact) / (t2 - exact);
        let sr = (s1 - exact) / (s2 - exact);
        assert!((tr - 4.).abs() < 0.1, "{b}: {tr}");
        assert!(sr > 14.4, "{b}: {sr}");
        // The trapezoids' error against h²/12·(f′(b) − f′(0)) at n = 24.
        let lead = (b / 24.).powi(2) / 12. * (-2. * b / (1. + b * b).powi(2));
        assert!(((t2 - exact) - lead).abs() < 0.02 * lead.abs(), "{b}");
    }
}

/// Each rule is scored against its own sum worked apart, not against the area it misses, and
/// its error against the area's: at every setting, few pieces or many, every scored row agrees.
#[test]
fn every_rule_agrees_with_its_own_sum_at_every_setting() {
    let f = |x: f64| 1. / (1. + x * x);
    let mut red = Vec::new();
    for &b in &[0.5, 1., 2., 3.] {
        for &m in &[1., 2., 6., 12.] {
            let r = ran(&NUMERICAL_INTEGRATION, &[b, m], 0.05);
            let n = 2. * m;
            let h = b / n;
            let inner: f64 = (1..2 * m as usize).map(|k| f(k as f64 * h)).sum();
            let trap = h * ((f(0.) + f(b)) / 2. + inner);
            let odd: f64 = (1..=m as usize).map(|k| f((2 * k - 1) as f64 * h)).sum();
            let even: f64 = (1..m as usize).map(|k| f((2 * k) as f64 * h)).sum();
            let simpson = h / 3. * (f(0.) + 4. * odd + 2. * even + f(b));
            for (name, sum) in [("trapezoids", trap), ("Simpson's rule", simpson)] {
                let law = row(r.as_ref(), name).1;
                if (law - sum).abs() > 1e-12 {
                    red.push(format!("b {b} m {m}: {name}'s law {law}, its sum {sum}"));
                }
            }
            for o in r.observables() {
                let off = o.off().unwrap_or(0.);
                if off > 0.05 {
                    red.push(format!("b {b} m {m}: {} off by {off:.3}", o.name()));
                }
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

#[test]
fn without_the_inner_points_the_trapezoids_miss_the_area() {
    let mut m = NUMERICAL_INTEGRATION.start(1);
    m.switch(1, false);
    m.step(crate::dt!(0.05));
    let (t, law) = row(m.as_ref(), "trapezoids");
    // Only the two ends: h·(f(0) + f(1))/2 with h = 1/4, against the four trapezoids' sum.
    let sum = 0.25 * (0.5 + 1. / 1.0625 + 0.8 + 1. / 1.5625 + 0.25);
    assert!(
        (t - 0.25 * 0.75).abs() < 1e-12 && (law - sum).abs() < 1e-12,
        "{t} {law}"
    );
}

#[test]
fn the_slope_of_a_curve_no_function_gives_is_minus_f_x_over_f_y() {
    for &c in &[0.5, 1., 2.] {
        for &s in &[0.06, 0.2, 0.35, 0.5] {
            let m = ran(&IMPLICIT, &[c, s], 0.1);
            // The point, apart: t = tan(sπ/2), x = 3ct/(1 + t³), y = 3ct²/(1 + t³).
            let t: f64 = (s * std::f64::consts::FRAC_PI_2).tan();
            let (x, y) = (
                3. * c * t / (1. + t.powi(3)),
                3. * c * t * t / (1. + t.powi(3)),
            );
            let law = (c * y - x * x) / (y * y - c * x);
            let (along, _) = row(m.as_ref(), "slope along the curve");
            let (by_f, _) = row(m.as_ref(), "−F_x/F_y");
            let (on, _) = row(m.as_ref(), "F at the point");
            assert!(on.abs() < 1e-12, "{c} {s}: {on}");
            assert!(
                (along - law).abs() < 1e-6 * law.abs().max(1.),
                "{c} {s}: {along} {law}"
            );
            // F's slopes by the derivative's own law, a limit read to a millionth.
            assert!(
                (by_f - law).abs() < 1e-6 * law.abs().max(1.),
                "{c} {s}: {by_f} {law}"
            );
            // y³ along the curve: the chain rule's 3y²·y′ against 3y²·y′ worked apart.
            let (chain, seen) = row(m.as_ref(), "d(y³)/dx, by the chain rule");
            let apart = 3. * y * y * law;
            assert!(
                (chain - apart).abs() < 1e-6 * apart.abs().max(1.)
                    && (seen - apart).abs() < 1e-6 * apart.abs().max(1.),
                "{c} {s}: {chain} {seen} {apart}"
            );
        }
    }
    // Without the chain rule's part, y³ does not move along the curve, and the row misses.
    let mut m = IMPLICIT.start(1);
    m.switch(4, false);
    m.step(crate::dt!(0.1));
    let (chain, seen) = row(m.as_ref(), "d(y³)/dx, by the chain rule");
    assert!(chain.abs() < 1e-12 && seen.abs() > 0.1, "{chain} {seen}");
}

#[test]
fn without_the_crossed_term_the_curve_is_another_and_its_slope_misses() {
    let mut m = IMPLICIT.start(1);
    m.switch(1, false);
    m.step(crate::dt!(0.1));
    let (along, law) = row(m.as_ref(), "slope along the curve");
    // x³ + y³ = 0 is the line y = −x.
    assert!(
        (along + 1.).abs() < 1e-6 && (law - along).abs() > 0.1,
        "{along} {law}"
    );
}

#[test]
fn between_the_ends_the_slope_meets_the_chord_where_the_mean_value_theorem_says() {
    for &a in &[0.1, 0.5, 1.] {
        for &b in &[1.2, 1.7, 2.2] {
            for &p in &[0.2, 1., 1.5] {
                let m = ran(&MEAN_VALUE, &[a, b, p], 0.1);
                // Apart: the chord's slope a² + ab + b² − 3p; c = √((a² + ab + b²)/3).
                let s = a * a + a * b + b * b;
                let (chord, _) = row(m.as_ref(), "chord's slope");
                let (c, _) = row(m.as_ref(), "c, where the slope is the chord's");
                let (at_c, _) = row(m.as_ref(), "slope at c");
                assert!((chord - (s - 3. * p)).abs() < 1e-12, "{a} {b} {p}");
                assert!((c - (s / 3.).sqrt()).abs() < 1e-9 && a < c && c < b, "{c}");
                assert!((at_c - chord).abs() < 1e-8, "{at_c} {chord}");
                // Rolle's way: f less the chord's line turns at the same c.
                let (turn, _) = row(m.as_ref(), "c, the turn of f less the chord");
                assert!((turn - c).abs() < 1e-9, "{turn} {c}");
            }
        }
    }
}

#[test]
fn without_the_cube_no_slope_meets_the_chord() {
    let mut m = MEAN_VALUE.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (at_c, chord) = row(m.as_ref(), "slope at c");
    // The curve's slope is −3p everywhere; the chord's (from the ends) is not.
    assert!(
        (at_c + 3.).abs() < 1e-9 && (chord - at_c).abs() > 1.,
        "{at_c} {chord}"
    );
}

#[test]
fn zero_over_zero_comes_to_the_ratio_of_the_slopes() {
    for &a in &[0.5, 1.2, 2.] {
        for m in 1..=5 {
            for n in 1..=5 {
                let (m, n) = (f64::from(m), f64::from(n));
                let run = ran(&LHOPITAL, &[a, m, n], 0.1);
                let law = m / n * a.powf(m - n);
                let (lim, _) = row(run.as_ref(), "what f/g comes to");
                let (slopes, _) = row(run.as_ref(), "f′(a)/g′(a)");
                assert!((lim - law).abs() < 1e-6 * law.max(1.), "{a} {m} {n}: {lim}");
                assert!(
                    (slopes - law).abs() < 1e-12 * law.max(1.),
                    "{a} {m} {n}: {slopes}"
                );
                // Cauchy's mean value: a c between a and x where f′(c)/g′(c) is f(x)/g(x),
                // the ratio worked out apart (where m = n every c is one, and the theorem's
                // code, looking for a change of sign, finds none).
                if m == n {
                    continue;
                }
                let x = a + 0.4;
                let ratio = (x.powf(m) - a.powf(m)) / (x.powf(n) - a.powf(n));
                let (at_c, _) = row(run.as_ref(), "f′(c)/g′(c), c between a and x");
                let (c, _) = row(run.as_ref(), "c, the mean value theorem's");
                assert!(a < c && c < x, "{a} {m} {n}: {c}");
                assert!(
                    (at_c - ratio).abs() < 1e-9 * ratio.max(1.),
                    "{a} {m} {n}: {at_c} {ratio}"
                );
            }
        }
    }
    // The path (g, f): its slope by the chain rule, (df/dx)/(dg/dx), against it worked apart,
    // (m·xᵐ⁻¹)/(n·xⁿ⁻¹) at x = a + 0.4.
    for &(a, m, n) in &[(0.5, 3., 2.), (1.2, 2., 5.), (2., 4., 1.)] {
        let run = ran(&LHOPITAL, &[a, m, n], 0.1);
        let x: f64 = a + 0.4;
        let apart = m * x.powf(m - 1.) / (n * x.powf(n - 1.));
        let (chain, seen) = row(run.as_ref(), "the path's slope df/dg, by the chain rule");
        assert!(
            (chain - apart).abs() < 1e-9 * apart && (seen - apart).abs() < 1e-6 * apart,
            "{a} {m} {n}: {chain} {seen} {apart}"
        );
    }
    let mut run = LHOPITAL.start(1);
    run.switch(5, false);
    run.step(crate::dt!(0.1));
    let (chain, seen) = row(run.as_ref(), "the path's slope df/dg, by the chain rule");
    assert!(chain.abs() < 1e-12 && seen > 0.1, "{chain} {seen}");
}

#[test]
fn without_x_to_the_m_the_top_is_no_longer_zero_and_the_ratio_has_no_limit() {
    let mut m = LHOPITAL.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (lim, law) = row(m.as_ref(), "what f/g comes to");
    assert!(lim.abs() > 1e6 * law, "{lim}");
}

#[test]
fn the_slope_of_the_sine_is_the_cosine_and_of_the_cosine_minus_the_sine() {
    for &x in &[0., 0.7, 2., 3.5, 5.9] {
        for &w in &[0.5, 1., 2.] {
            let m = ran(&TRIG_DERIVATIVES, &[x, w], 0.1);
            let (ds, _) = row(m.as_ref(), "slope of sin ωx");
            let (dc, _) = row(m.as_ref(), "slope of cos ωx");
            let (r, _) = row(m.as_ref(), "sin h / h as h → 0");
            let (wx, w2) = (w * x, w);
            assert!((ds - w2 * wx.cos()).abs() < 1e-6, "{x} {w}: {ds}");
            assert!((dc + w2 * wx.sin()).abs() < 1e-6, "{x} {w}: {dc}");
            assert!((r - 1.).abs() < 1e-9, "{r}");
            let (by_rule, law) = row(m.as_ref(), "rise over h, by the addition rule");
            assert!((by_rule - law).abs() < 1e-9, "{x} {w}: {by_rule} {law}");
        }
    }
}

#[test]
fn without_the_sine_the_height_does_not_rise() {
    let mut m = TRIG_DERIVATIVES.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.1));
    let (ds, law) = row(m.as_ref(), "slope of sin ωx");
    assert!(ds == 0. && (law - 1f64.cos()).abs() < 1e-12, "{ds}");
}

#[test]
fn the_area_so_far_rises_at_the_height_of_the_curve_and_the_whole_is_f_b_less_f_0() {
    for &b in &[0.5, 1.3, 2.5] {
        for &c in &[-1., 0., 0.5, 1.] {
            // F(t) = t⁴/4 − 3t²/2 + c·t, apart.
            let big_f = |t: f64| t.powi(4) / 4. - 1.5 * t * t + c * t;
            let m = ran(&FUNDAMENTAL_THEOREM, &[b, c], 0.1);
            let (whole, _) = row(m.as_ref(), "area from 0 to b");
            assert!(
                (whole - (big_f(b) - big_f(0.))).abs() < 1e-9,
                "{b} {c}: {whole}"
            );
            // Mid sweep, the slope of A at x is f(x).
            let m = ran(&FUNDAMENTAL_THEOREM, &[b, c], 3.);
            let (x, _) = row(m.as_ref(), "x");
            let (slope, _) = row(m.as_ref(), "slope of A at x");
            assert!(
                (slope - (x.powi(3) - 3. * x + c)).abs() < 1e-5,
                "{b} {c} {x}: {slope}"
            );
        }
    }
}

#[test]
fn without_the_area_so_far_its_slope_is_nothing() {
    let mut m = FUNDAMENTAL_THEOREM.start(1);
    m.switch(1, false);
    for _ in 0..180 {
        m.step(crate::dt!(1. / 60.));
    }
    let (slope, law) = row(m.as_ref(), "slope of A at x");
    assert!(slope == 0. && law.abs() > 0.1, "{slope} {law}");
}

#[test]
fn the_pieces_settle_to_one_over_p_less_one_only_when_p_is_past_one() {
    for &p in &[1.5f64, 2., 3.] {
        let m = ran(&IMPROPER, &[p], 0.1);
        let (v, _) = row(m.as_ref(), "what it comes to as R grows");
        assert!((v - 1. / (p - 1.)).abs() < 1e-6, "{p}: {v}");
        // No jump at the start: near t = 1 the curve comes to 1⁻ᵖ = 1.
        let (near, _) = row(m.as_ref(), "t^(−p) as t nears 1");
        assert!((near - 1.).abs() < 1e-6, "{p}: {near}");
        let (far, _) = row(m.as_ref(), "area from 1 to R = 2⁴⁰");
        let r: f64 = 2f64.powi(40);
        assert!(
            (far - (r.powf(1. - p) - 1.) / (1. - p)).abs() < 1e-9,
            "{p}: {far}"
        );
    }
    for &p in &[0.5f64, 1.] {
        let m = ran(&IMPROPER, &[p], 0.1);
        let (v, _) = row(m.as_ref(), "the area to R = 2⁵¹², no limit");
        // At p = 1 the area to 2ᴷ is K·ln 2: it grows with every doubling.
        let want = if p == 1. {
            512. * std::f64::consts::LN_2
        } else {
            1e70
        };
        assert!(
            if p == 1. {
                (v - want).abs() < 1e-6
            } else {
                v > want
            },
            "{p}: {v}"
        );
    }
}

#[test]
fn without_the_pieces_added_there_is_no_area() {
    let mut m = IMPROPER.start(1);
    m.switch(3, false);
    m.step(crate::dt!(0.1));
    let (v, law) = row(m.as_ref(), "what it comes to as R grows");
    assert!(v == 0. && law == 1., "{v}");
}

#[test]
fn the_area_and_the_solid_turned_from_it_are_their_integrals_and_thin_discs_come_to_the_solid() {
    for &b in &[0.5, 1.5, 2.] {
        for &p in &[0.3, 0.5, 1., 2.] {
            let m = ran(&AREA_VOLUME, &[b, p, 40.], 0.05);
            let a = b.powf(p + 1.) / (p + 1.);
            let v = std::f64::consts::PI * b.powf(2. * p + 1.) / (2. * p + 1.);
            let (area, _) = row(m.as_ref(), "area under r");
            let (vol, _) = row(m.as_ref(), "volume turned");
            assert!((area - a).abs() < 1e-4 * a, "{b} {p}: {area} {a}");
            assert!((vol - v).abs() < 1e-4 * v, "{b} {p}: {vol} {v}");
            // Doubling the discs quarters their miss (p = 1 and 2: smooth slices).
            if p >= 1. {
                let miss = |n: f64| {
                    let m = ran(&AREA_VOLUME, &[b, p, n], 0.05);
                    row(m.as_ref(), "the discs miss by").0
                };
                let ratio = miss(10.) / miss(20.);
                assert!((ratio - 4.).abs() < 0.2, "{b} {p}: {ratio}");
            }
        }
    }
}

#[test]
fn without_the_discs_area_the_solid_is_only_as_big_as_its_length() {
    let mut m = AREA_VOLUME.start(1);
    m.switch(1, false);
    m.step(crate::dt!(0.05));
    let (vol, law) = row(m.as_ref(), "volume turned");
    assert!(
        (vol - 1.5).abs() < 1e-9 && (law - vol).abs() > 0.5,
        "{vol} {law}"
    );
}

#[test]
fn the_table_finds_f_whose_area_the_definite_integral_measures() {
    for n in 0..=3 {
        for &s in &[-2., 0., 1.] {
            for &c in &[-1., 0., 0.5] {
                for &b in &[0.5, 2., 3.] {
                    let n = f64::from(n);
                    let m = ran(&ANTIDERIVATIVES, &[n, s, c, b], 0.05);
                    let ex = if c == 0. { b } else { ((c * b).exp() - 1.) / c };
                    let law = b.powf(n + 1.) / (n + 1.) + s * (1. - b.cos()) + ex;
                    let (area, _) = row(m.as_ref(), "area from 0 to b");
                    let (table, _) = row(m.as_ref(), "F(b) − F(0) by the table");
                    assert!(
                        (area - law).abs() < 1e-7 * law.abs().max(1.),
                        "{n} {s} {c} {b}: {area}"
                    );
                    assert!(
                        (table - law).abs() < 1e-9 * law.abs().max(1.),
                        "{n} {s} {c} {b}: {table}"
                    );
                }
            }
        }
    }
}

#[test]
fn without_t_to_the_n_both_the_area_and_the_table_lose_it() {
    let mut m = ANTIDERIVATIVES.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.05));
    let (area, law) = row(m.as_ref(), "area from 0 to b");
    let (table, _) = row(m.as_ref(), "F(b) − F(0) by the table");
    // Without t² (n = 2, b = 2; taken away, the power is 1) both are 8/3 − 2 less.
    assert!(
        (law - area - (8. / 3. - 2.)).abs() < 1e-7 && (table - area).abs() < 1e-9,
        "{area} {table}"
    );
}

#[test]
fn the_area_in_x_is_the_area_in_u_strip_for_strip() {
    for &b in &[0.5f64, 1.2, 2.] {
        for &c in &[0f64, 0.7, 1.5] {
            let m = ran(&SUBSTITUTION, &[b, c], 3.);
            let law = (b * b + c).sin() - c.sin();
            let (in_x, _) = row(m.as_ref(), "area in x");
            let (in_u, _) = row(m.as_ref(), "area in u");
            assert!(
                (in_x - law).abs() < 1e-6 && (in_u - law).abs() < 1e-9,
                "{b} {c}: {in_x} {in_u}"
            );
            // A thin strip in x and its image in u have the same area, to the strip's width².
            let (sx, su) = (
                row(m.as_ref(), "the strip in x").0,
                row(m.as_ref(), "its image in u").0,
            );
            assert!((sx - su).abs() < 1e-4, "{b} {c}: {sx} {su}");
        }
    }
}

#[test]
fn without_the_stretch_the_area_in_x_is_another() {
    let mut m = SUBSTITUTION.start(1);
    m.switch(0, false);
    m.step(crate::dt!(0.05));
    let (in_x, law) = row(m.as_ref(), "area in x");
    assert!((in_x - law).abs() > 0.1, "{in_x} {law}");
}

#[test]
fn u_dv_is_the_rectangle_less_v_du() {
    for &s in &[0.2, 0.5, 0.8, 1.] {
        for &k in &[0.5, 1., 2.] {
            let m = ran(&BY_PARTS, &[s, k], 0.05);
            let b = s * std::f64::consts::PI / k;
            let law = ((k * b).sin() - k * b * (k * b).cos()) / (k * k);
            let (left, _) = row(m.as_ref(), "∫u dv");
            let (right, _) = row(m.as_ref(), "uv − ∫v du");
            assert!(
                (left - law).abs() < 1e-9 * law.abs().max(1.),
                "{s} {k}: {left} {law}"
            );
            assert!(
                (right - law).abs() < 1e-9 * law.abs().max(1.),
                "{s} {k}: {right} {law}"
            );
        }
    }
}

#[test]
fn without_v_du_the_rectangle_alone_is_too_much() {
    let mut m = BY_PARTS.start(1);
    m.switch(3, false);
    m.step(crate::dt!(0.05));
    let (right, law) = row(m.as_ref(), "uv − ∫v du");
    assert!((right - law).abs() > 0.1, "{right} {law}");
}

#[test]
fn covering_up_each_root_gives_its_share_and_the_pieces_add_to_the_area() {
    for &p in &[-1.5f64, -0.5, 0.] {
        for &q in &[-4f64, -3., -2.] {
            for &b in &[1.5f64, 4.] {
                let m = ran(&PARTIAL_FRACTIONS, &[p, q, b], 0.05);
                let a = 1. / (p - q);
                let area = a * ((b - p) / (1. - p)).ln() - a * ((b - q) / (1. - q)).ln();
                let (ma, _) = row(m.as_ref(), "A, (x − p)·f at p");
                let (mb, _) = row(m.as_ref(), "B, (x − q)·f at q");
                let (marea, _) = row(m.as_ref(), "area from 1 to b");
                let (pieces, _) = row(m.as_ref(), "pieces' area");
                assert!(
                    (ma - a).abs() < 1e-6 && (mb + a).abs() < 1e-6,
                    "{p} {q}: {ma} {mb}"
                );
                assert!(
                    (marea - area).abs() < 1e-9 && (pieces - area).abs() < 1e-6,
                    "{marea} {pieces} {area}"
                );
                let (at_b, _) = row(m.as_ref(), "the pieces added, at b");
                assert!((at_b - 1. / ((b - p) * (b - q))).abs() < 1e-6, "{at_b}");
            }
        }
    }
}

#[test]
fn without_the_first_share_the_pieces_miss() {
    let mut m = PARTIAL_FRACTIONS.start(1);
    m.switch(1, false);
    m.step(crate::dt!(0.05));
    let (a, law) = row(m.as_ref(), "A, (x − p)·f at p");
    assert!(a == 0. && (law - 0.4).abs() < 1e-12, "{a}");
}

#[test]
fn each_tangent_s_zero_comes_to_the_root_squaring_the_miss() {
    for &a in &[0.5f64, 2., 7., 10.] {
        for m in 2..=4 {
            for &x0 in &[0.8f64, 2., 4.] {
                let m = f64::from(m);
                let run = ran(&NEWTON_METHOD, &[a, m, x0], 0.05);
                let r = a.powf(1. / m);
                let (root, _) = row(run.as_ref(), "root");
                assert!((root - r).abs() < 1e-12 * r, "{a} {m} {x0}: {root}");
                // Where the misses are small, the next is (m − 1)/(2r) times the square.
                let o = run.observables();
                if let Some(s) = o.iter().find(|o| o.name() == "next miss ÷ miss²") {
                    let law = (m - 1.) / (2. * r);
                    assert!(
                        (s.value() - law).abs() < 0.02 * law,
                        "{a} {m} {x0}: {}",
                        s.value()
                    );
                }
                let (steps, _) = row(run.as_ref(), "steps to within 10⁻¹²");
                assert!(steps < 12., "{a} {m} {x0}: {steps}");
            }
        }
    }
}

#[test]
fn without_the_tangents_zero_there_is_no_root() {
    let mut m = NEWTON_METHOD.start(1);
    m.switch(2, false);
    for _ in 0..120 {
        m.step(crate::dt!(1. / 60.));
    }
    let (guess, law) = row(m.as_ref(), "the guess after k tangents");
    assert!(guess == 0. && law > 1., "{guess} {law}");
}

#[test]
fn each_small_step_multiplies_by_one_less_k_h_and_the_miss_shrinks_with_the_step() {
    for &h in &[0.02f64, 0.1, 0.4, 0.8] {
        for &k in &[0.2f64, 1., 2.] {
            let m = ran(&SMALL_STEP, &[h, k], 6.);
            let (n, _) = row(m.as_ref(), "steps taken");
            let (y, _) = row(m.as_ref(), "y after n steps");
            assert_eq!(n, (5. / h).ceil(), "{h}");
            assert!((y - (1. - k * h).powf(n)).abs() < 1e-12, "{h} {k}: {y}");
            let (lim, _) = row(m.as_ref(), "y at t = 5 as h → 0");
            assert!((lim - (-5. * k).exp()).abs() < 1e-6, "{k}: {lim}");
        }
    }
    // Euler's miss from e^(−kt) at the end is in proportion to the step.
    let miss = |h: f64| {
        let m = ran(&SMALL_STEP, &[h, 1.], 6.);
        row(m.as_ref(), "miss from e^(−kt)").0
    };
    let (big, small) = (miss(0.05), miss(0.025));
    assert!((big / small - 2.).abs() < 0.1, "{big} {small}");
}

/// The next point is the line's own law (`line::along_in`): taken away, a step lands nowhere.
#[test]
fn without_the_line_a_step_lands_nowhere() {
    let mut m = SMALL_STEP.start(1);
    m.switch(0, false);
    for _ in 0..360 {
        m.step(crate::dt!(1. / 60.));
    }
    let (y, law) = row(m.as_ref(), "y after n steps");
    assert!(y == 0. && law < 0.01, "{y} {law}");
}

/// At p = 1.001 the area to infinity is 1/(p − 1) = 1000, but the area through R = 2⁵¹² is only
/// (1 − 2^(−0.512))/0.001 ≈ 298.8: an area that has not settled is not scored as the limit.
#[test]
fn an_area_that_has_not_settled_is_not_scored_as_its_limit() {
    let hand = (1. - 2f64.powf(-0.512)) / 0.001;
    assert!((hand - 298.8).abs() < 0.5, "{hand}");
    let m = ran(&IMPROPER, &[1.001], 0.1);
    // Shown against its limit while it waits, never judged by it.
    for o in m.observables() {
        if let Some(p) = o
            .predicted()
            .filter(|p| (p - 1000.).abs() < 1e-6 && o.off().is_some())
        {
            assert!(
                (o.value() - p).abs() < 0.05 * p,
                "{}: {} against {p}",
                o.name(),
                o.value()
            );
        }
    }
}

/// A row's law that takes a limit is worked apart, not through the limit's own law: asked
/// wrong, the limit moves the measured side alone (the laws at the measured point move with
/// the point, so only the limit is asked here).
#[test]
fn no_prediction_takes_its_limit_by_the_limit_s_law() {
    let moved: Vec<String> = [
        (
            &IMPLICIT,
            ["d(y³)/dx, by the chain rule", "slope along the curve"],
        ),
        (
            &LHOPITAL,
            [
                "the path's slope df/dg, by the chain rule",
                "what f/g comes to",
            ],
        ),
    ]
    .into_iter()
    .flat_map(|(l, rows)| crate::math::differential::tests::predictions_moved(l, &rows, &["limit"]))
    .collect();
    assert!(moved.is_empty(), "{moved:#?}");
}
