//! The branch's laws, each against its closed form computed apart, and each part shown
//! needed by taking it away (that every slider visibly changes what is seen is
//! `universe::sliders`'s test, over every lens).
use super::*;
use crate::Model;

/// A lens of the branch at `values`, run `seconds`, with the parts in `off` taken away.
fn ran(lens: &Lens, values: &[f64], off: &[usize], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for &i in off {
        m.switch(i, false);
    }
    for _ in 0..(seconds * 60.).round() as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

fn get(m: &dyn Model, name: &str) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.get(name))
}

/// How many parts a lens of the branch's form has, each a switch.
fn parts(lens: &'static Lens) -> usize {
    crate::algebra::derived(lens).switches.len()
}

/// The stepper's time: the closed forms are read where the steps are.
fn time(m: &dyn Model) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.steps.t)
}

/// y(t) of dy/dt = k·(2 + sin(t + 1) − y) from y₀, written out apart.
fn forced(k: f64, y0: f64, t: f64) -> f64 {
    let (a, b) = (k * k / (1. + k * k), -k / (1. + k * k));
    let p = |t: f64| 2. + a * (t + 1.).sin() + b * (t + 1.).cos();
    p(t) + (y0 - p(0.)) * (-k * t).exp()
}

#[test]
fn the_path_through_the_slope_field_is_the_closed_form() {
    for &(k, y0) in &[(0.2, -1.), (0.6, 0.3), (2., 4.)] {
        let m = ran(&SLOPE_FIELD, &[k, y0], &[], 7.3);
        let m = m.as_ref();
        let t = time(m);
        assert!((get(m, "y") - forced(k, y0, t)).abs() < 1e-6);
        // The path's slope is the field's where the path is.
        let y = get(m, "y");
        assert!((get(m, "dy/dt") - k * (2. + (t + 1.).sin() - y)).abs() < 1e-9);
    }
    for off in [0, 1] {
        let m = ran(&SLOPE_FIELD, &[0.6, 0.3], &[off], 20.);
        let rows = m.observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn euler_s_steps_miss_by_about_the_step_and_close_in_as_it_shrinks() {
    // The largest miss over eight seconds.
    let miss = |h: f64| {
        let mut m = EULER_METHOD.start(1);
        m.set(&[0.6, 0.3, h]);
        let mut most: f64 = 0.;
        for _ in 0..480 {
            m.step(crate::dt!(1. / 60.));
            let m = m.as_ref();
            most = most.max((get(m, "y") - forced(0.6, 0.3, time(m))).abs());
        }
        most
    };
    let (big, half, small) = (miss(0.4), miss(0.2), miss(0.02));
    // The miss is first order: half the step, about half the miss.
    assert!(small < half && half < big, "{small} {half} {big}");
    assert!((big / half - 2.).abs() < 0.5, "{}", big / half);
    assert!(small < 0.02);
    for off in 0..parts(&EULER_METHOD) {
        let rows = ran(&EULER_METHOD, &[0.6, 0.3, 0.05], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn both_sides_of_a_separated_equation_add_up_alike() {
    for &(k, y0) in &[(0.2, 0.2), (0.8, 0.6), (1.5, 2.)] {
        let m = ran(&SEPARABLE, &[k, y0], &[], 9.1);
        let m = m.as_ref();
        let t = time(m);
        assert!((get(m, "y") - y0 * (k * t.sin()).exp()).abs() < 1e-5 * y0.max(1.) * 5.);
        assert!((get(m, "∫dy/y") - get(m, "∫g dt")).abs() < 1e-6);
        assert!((get(m, "∫g dt") - k * t.sin()).abs() < 1e-6);
    }
    for off in [0, 1] {
        let rows = ran(&SEPARABLE, &[0.8, 0.6], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

/// With a part taken away, y may cross zero, where ln(y/y₀) is no number: every row it shows
/// is a finite number at every moment (the gate keeps a fault seen at any of its samples).
#[test]
fn a_separated_equation_shows_no_row_that_is_not_a_number() {
    for off in 0..parts(&SEPARABLE) {
        let mut m = SEPARABLE.start(1);
        m.switch(off, false);
        for k in 0..1200 {
            m.step(crate::dt!(1. / 60.));
            for o in m.observables() {
                assert!(o.value().is_finite(), "part {off} off, step {k}: {o:?}");
            }
        }
    }
}

#[test]
fn a_first_order_linear_equation_is_its_integrating_factor_s_sum() {
    for &(p, q, w) in &[(0.1, 0.5, 0.3), (0.4, 1.2, 1.), (0.8, 2., 2.)] {
        let m = ran(&FIRST_ORDER_LINEAR, &[p, q, w], &[], 6.7);
        let m = m.as_ref();
        let t = time(m);
        let d = p * p + w * w;
        let law =
            q * (p * (w * t).cos() + w * (w * t).sin()) / d + (1.5 - q * p / d) * (-p * t).exp();
        assert!((get(m, "y") - law).abs() < 1e-6);
        let (mu_y, sum) = (get(m, "μ·y"), get(m, "y₀ + ∫μ·q·cos ωt dt"));
        assert!((mu_y - sum).abs() < 1e-6 * sum.abs().max(1.));
        assert!((get(m, "μ") - (p * t).exp()).abs() < 1e-9 * (p * t).exp());
    }
    for off in [0, 1] {
        let rows = ran(&FIRST_ORDER_LINEAR, &[0.4, 1.2, 1.], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn runge_kutta_s_big_steps_keep_to_the_closed_form_where_euler_s_wander() {
    let miss = |lens: &Lens, h: f64| {
        let m = ran(lens, &[0.6, 0.3, h], &[], 9.);
        let m = m.as_ref();
        (get(m, "y") - forced(0.6, 0.3, time(m))).abs()
    };
    // Four slopes a step: halving the step takes the miss down about sixteen times.
    let (big, half) = (miss(&RUNGE_KUTTA, 0.6), miss(&RUNGE_KUTTA, 0.3));
    assert!(big < 1e-2 && half < big / 6., "{big} {half}");
    assert!(miss(&EULER_METHOD, 0.6) > 20. * big);
    for off in 0..parts(&RUNGE_KUTTA) {
        let rows = ran(&RUNGE_KUTTA, &[0.6, 0.3, 0.6], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn the_characteristic_roots_give_the_motion_turning_critical_or_apart() {
    for &(w, z) in &[(2.5, 0.25), (1., 0.), (2., 1.), (3., 1.8)] {
        let m = ran(&CHARACTERISTIC, &[w, z], &[], 3.3);
        let m = m.as_ref();
        let t = time(m);
        let mm = -z * w;
        let d = mm * mm - w * w;
        let law = if d.abs() < 1e-12 {
            (1. - mm * t) * (mm * t).exp()
        } else if d < 0. {
            let wd = (-d).sqrt();
            (mm * t).exp() * ((wd * t).cos() - mm / wd * (wd * t).sin())
        } else {
            let (l1, l2) = (mm + d.sqrt(), mm - d.sqrt());
            let c1 = -l2 / (l1 - l2);
            c1 * (l1 * t).exp() + (1. - c1) * (l2 * t).exp()
        };
        assert!((get(m, "y") - law).abs() < 1e-6, "{w} {z}");
        // Each root makes λ² + 2ζωλ + ω² nothing, as a complex number.
        let (re, im) = (mm + get(m, "√(m² − ω²)"), get(m, "√(ω² − m²)"));
        let real = re * re - im * im + 2. * z * w * re + w * w;
        let imag = 2. * re * im + 2. * z * w * im;
        assert!(real.abs() < 1e-9 && imag.abs() < 1e-9, "{w} {z}");
    }
    for off in [0, 1, 2] {
        let rows = ran(&CHARACTERISTIC, &[2.5, 0.25], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn a_driven_swing_settles_to_the_size_and_lag_the_complex_quotient_gives() {
    for &(w, z, f) in &[(1.8, 0.15, 1.), (2., 0.3, 0.5), (3.5, 0.6, 2.)] {
        let m = ran(&DAMPED_DRIVEN, &[w, z, f], &[], 25.);
        let m = m.as_ref();
        let (re, im) = (4. - w * w, 2. * z * 2. * w);
        let amp = f / re.hypot(im);
        assert!((get(m, "|Y|") - amp).abs() < 1e-12);
        assert!((get(m, "lag") - im.atan2(re)).abs() < 1e-12);
        let rows = m.observables();
        let swing = rows
            .iter()
            .find(|o| o.name() == "swing of y")
            .map_or(0., |o| o.value());
        assert!((swing - amp).abs() < 0.02 * amp, "{w} {z}: {swing} {amp}");
    }
    for off in [0, 1, 2] {
        let rows = ran(&DAMPED_DRIVEN, &[1.8, 0.15, 1.], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn a_linear_system_moves_along_its_eigenvectors_each_as_its_exponential() {
    for p in [
        [-1., 0.5, 0.8, -1.5],
        [-2., 1.5, 0.1, 0.5],
        [0.5, 0.3, 0.3, -2.],
    ] {
        let m = ran(&LINEAR_SYSTEMS, &p, &[], 2.7);
        let m = m.as_ref();
        let t = time(m);
        let [a, b, c, d] = p;
        let mm = (a + d) / 2.;
        let r = (mm * mm - (a * d - b * c)).sqrt();
        let (l1, l2) = (mm + r, mm - r);
        let (e1, e2) = ([b, l1 - a], [b, l2 - a]);
        let det = e1[0] * e2[1] - e2[0] * e1[1];
        let c1 = (1.8 * e2[1] + 1.2 * e2[0]) / det;
        let c2 = (-1.2 * e1[0] - 1.8 * e1[1]) / det;
        let x1 = c1 * (l1 * t).exp() * e1[0] + c2 * (l2 * t).exp() * e2[0];
        assert!((get(m, "x₁") - x1).abs() < 1e-6 * x1.abs().max(1.), "{p:?}");
        assert!((get(m, "λ₁") - l1).abs() < 1e-12 && (get(m, "λ₂") - l2).abs() < 1e-12);
    }
    for off in 0..parts(&LINEAR_SYSTEMS) {
        let rows = ran(&LINEAR_SYSTEMS, &[-1., 0.5, 0.8, -1.5], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn the_swinging_arm_loses_what_its_damping_takes_and_its_resting_points_are_a_spiral_and_a_saddle()
{
    for &(g, th0) in &[(0.05, 0.3), (0.25, 2.8), (1., 3.1)] {
        let m = ran(&PHASE_PLANE, &[g, th0], &[], 6.4);
        let m = m.as_ref();
        let (th, w) = (get(m, "θ"), get(m, "ω"));
        let lost = (1. - th0.cos()) - (w * w / 2. + 1. - th.cos());
        assert!((get(m, "∫γω² dt") - lost).abs() < 1e-6);
        assert!((get(m, "Re λ₀") + g / 2.).abs() < 1e-12);
        assert!((get(m, "Im λ₀") - (1. - g * g / 4.).sqrt()).abs() < 1e-12);
        let top = (-g + (g * g + 4.).sqrt()) / 2.;
        assert!((get(m, "λ₊") - top).abs() < 1e-12 && top > 0.);
        assert!(get(m, "λ₋") < 0.);
    }
    for off in [0, 1] {
        let rows = ran(&PHASE_PLANE, &[0.25, 2.8], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn the_logistic_without_its_growth_stays_where_it_starts() {
    let m = ran(&LOGISTIC, &[0.8, 500., 5.], &[1], 3.);
    assert!((get(m.as_ref(), "N") - 5.).abs() < 1e-9);
    let rows = m.observables();
    assert!(rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)));
}

/// The rows named in `closed` of `lens` (each a law worked apart: a closed form of the sliders
/// and the time, or of what is measured) whose law moves when a law the lens calls is asked
/// wrong (each of `keys`, or every law it calls when none), a second and a half in.
pub(crate) fn predictions_moved(lens: &Lens, closed: &[&str], keys: &[&str]) -> Vec<String> {
    let laws = || {
        let mut m = lens.start(1);
        for _ in 0..90 {
            m.step(crate::dt!(1. / 60.));
        }
        m.observables()
    };
    let (rows, heard) = crate::law::tally(laws);
    let mut out = Vec::new();
    for name in closed {
        if !rows
            .iter()
            .any(|o| o.name() == *name && o.predicted().is_some())
        {
            out.push(format!("{}: no law on {name}", lens.key));
        }
    }
    let asked = heard.iter().map(|a| a.key);
    for key in asked.filter(|k| keys.is_empty() || keys.contains(k)) {
        let wrong = crate::law::wrong(key, laws);
        for (o, w) in rows.iter().zip(&wrong) {
            if let (Some(p), Some(q)) = (o.predicted(), w.predicted())
                && closed.contains(&o.name())
                && (p - q).abs() > 1e-9 * p.abs().max(1e-12)
            {
                out.push(format!("{}: {} moves with {key}", lens.key, o.name()));
            }
        }
    }
    out
}

/// No prediction calls a law: each row's law that is a closed form is worked apart, so a law
/// asked wrong moves the measured side alone, the gate's proof of that part.
#[test]
fn a_closed_form_prediction_moves_with_no_law() {
    let closed: [(&Lens, &[&str]); 4] = [
        (
            &LINEAR_SYSTEMS,
            &["x₁", "x₁ along the eigenvectors", "x₂", "λ₁", "λ₂"],
        ),
        (&FIRST_ORDER_LINEAR, &["y"]),
        (&CHARACTERISTIC, &["y", "λ₁·λ₂"]),
        (&OSCILLATOR, &["place", "the next place, by Euler's law"]),
    ];
    let moved: Vec<String> = closed
        .into_iter()
        .flat_map(|(l, rows)| predictions_moved(l, rows, &[]))
        .collect();
    assert!(moved.is_empty(), "{moved:#?}");
}
