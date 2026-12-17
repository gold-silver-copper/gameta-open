//! The branch's laws, each against its closed form computed apart, and each part taken away
//! breaking it (that every slider visibly changes what is seen is `universe::sliders`'s test).
use super::*;
use crate::Model;
use std::f64::consts::{PI, TAU};

/// A lens at `values`, run `seconds` of the viewer's time.
fn ran(lens: &Lens, values: &[f64], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

/// The same with switch `off` taken away.
fn without(lens: &Lens, values: &[f64], off: usize, seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    m.switch(off, false);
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
fn the_hypotenuse_is_the_root_of_the_squares_added() {
    for &a in &[0.001, 0.3, 1., 3., 7.5, 10.] {
        for &b in &[0.002, 0.5, 4., 9.] {
            let m = ran(&PYTHAGORAS, &[a, b], 0.1);
            let c = get(m.as_ref(), "c");
            assert!(close(c, a.hypot(b), 1e-12), "{a} {b}: {c}");
        }
    }
    // Whole triangles: 3, 4, 5 and 5, 12, 13 (as far as the sliders go).
    assert_eq!(get(ran(&PYTHAGORAS, &[3., 4.], 0.1).as_ref(), "c"), 5.);
    assert_eq!(get(ran(&PYTHAGORAS, &[6., 8.], 0.1).as_ref(), "c"), 10.);
    // Without the square on a (taken away, the power is 1), the hypotenuse is √(1 + b²).
    let m = without(&PYTHAGORAS, &[3., 4.], 0, 0.1);
    assert!(close(get(m.as_ref(), "c"), 17f64.sqrt(), 1e-12));
}

#[test]
fn the_polygons_inside_the_circle_reach_pi_from_below() {
    for &r in &[0.5, 1., 2.] {
        let mut last = 0.;
        for k in 0..=6 {
            let m = ran(&CIRCLE, &[r, f64::from(k)], 5.);
            let ratio = get(m.as_ref(), "P/(2r)");
            // N sides of a polygon inscribed in a circle: N·sin(π/N).
            let n = 6. * 2f64.powi(k);
            assert!(close(ratio, n * (PI / n).sin(), 1e-9), "{r} {k}: {ratio}");
            assert!(ratio > last && ratio < PI);
            let area = get(m.as_ref(), "A/r²");
            assert!(close(area, n / 2. * (2. * PI / n).sin(), 1e-9));
            last = ratio;
        }
    }
    // Without the apothem the sides do not shrink as they double: no π.
    let m = without(&CIRCLE, &[1., 5.], 0, 5.);
    assert!(get(m.as_ref(), "P/(2r)") > 2. * PI);
}

#[test]
fn an_angle_is_its_arc_in_radii() {
    for &s in &[0.2, 1., PI, 15.] {
        for &r in &[0.5, 1., 2.] {
            let m = ran(&RADIANS, &[s, r], 0.1);
            assert!(close(get(m.as_ref(), "θ"), s / r, 1e-12));
            // π the circle's: its polygon of 384 sides, 2·10⁻⁵ short of π's.
            assert!(close(get(m.as_ref(), "degrees"), s / r * 180. / PI, 1e-4));
        }
    }
    // A whole circumference is one turn, whatever the radius.
    let m = ran(&RADIANS, &[2. * PI, 1.], 0.1);
    assert!(close(get(m.as_ref(), "turns"), 1., 1e-4));
    // Without the ratio of arc to radius (taken away, it is 1), the angle reads 1.
    let m = without(&RADIANS, &[2., 2.], 0, 0.1);
    assert!(close(get(m.as_ref(), "θ"), 1., 1e-12));
    // Without the circle's π the degrees are π times too many.
    let m = without(&RADIANS, &[1.5, 1.5], 1, 0.1);
    assert!(close(get(m.as_ref(), "degrees"), 360. / 2., 1e-12));
}

/// Node `name` of a model's form at the point x along the axis.
fn at_x(m: &dyn Model, name: &str, x: f64) -> f64 {
    m.algebra().map_or(f64::NAN, |a| {
        a.run
            .form
            .named(name)
            .map_or(f64::NAN, |i| a.run.value_at(i, [x, 0., 0.]))
    })
}

#[test]
fn every_point_of_a_conic_is_e_times_as_far_from_the_focus_as_from_the_directrix() {
    for &p in &[0.5, 1.5, 2.5] {
        for &e in &[0.2, 0.6, 1., 1.6] {
            let m = ran(&CONICS, &[p, e], 0.1);
            let mut seen = 0;
            for i in 0..=200 {
                let x = -4. + 6.5 * f64::from(i) / 200.;
                if (e * (p - x)).powi(2) < x * x || x >= p {
                    continue;
                }
                seen += 1;
                let pf = at_x(m.as_ref(), "PF", x);
                assert!(close(pf / (p - x), e, 1e-9), "{p} {e} {x}");
            }
            assert!(seen > 3, "{p} {e}");
            // The polar closed form: at angle θ from the axis the curve is e·p/(1 + e cos θ)
            // from the focus.
            for &th in &[0., 0.7, 1.9] {
                let r = e * p / (1. + e * f64::cos(th));
                if r > 0. {
                    let pf = at_x(m.as_ref(), "PF", r * th.cos());
                    assert!(close(pf, r, 1e-9), "{p} {e} {th}");
                }
            }
        }
    }
    // Without Pythagoras (taken away, 0) there is no distance to the focus.
    let m = without(&CONICS, &[1.5, 0.6], 3, 0.1);
    assert_eq!(at_x(m.as_ref(), "PF", 0.3), 0.);
}

#[test]
fn an_ellipse_holds_pi_times_its_half_axes() {
    for &p in &[0.5, 1.5, 2.5] {
        for &e in &[0.2, 0.6, 0.9] {
            let m = ran(&CONICS, &[p, e], 0.1);
            let area = get(m.as_ref(), "πab");
            // The closed form: π·(e·p)²/(1 − e²)^(3/2).
            let law = PI * (e * p).powi(2) / (1. - e * e).powf(1.5);
            // π the circle's: its polygon of 384 sides, 2·10⁻⁵ short of π's.
            assert!(close(area, law, 1e-4 * law), "{p} {e}: {area}");
            // The curve the form draws encloses it, strip by strip.
            let run = m.algebra().map(|a| &a.run);
            let strips = run.map_or(f64::NAN, conics::strips);
            assert!(close(strips, law, 1e-3), "{p} {e}: {strips} {law}");
        }
    }
    // Without the circle's π the area is a·b, short of what the curve encloses.
    let m = without(&CONICS, &[1.5, 0.6], 5, 0.1);
    let law = (0.9f64).powi(2) / 0.64f64.powf(1.5);
    assert!(close(get(m.as_ref(), "πab"), law, 1e-12));
}

#[test]
fn the_cosine_is_the_sine_a_quarter_turn_ahead_and_the_tangent_their_ratio() {
    for i in 0..=60 {
        let th = TAU * f64::from(i) / 60.;
        let m = ran(&COSINE_TANGENT, &[th], 0.1);
        let (c, t) = (get(m.as_ref(), "cos θ"), get(m.as_ref(), "tan θ"));
        assert!(close(c, th.cos(), 1e-12), "{th}");
        if th.cos().abs() > 1e-3 {
            assert!(close(t, th.tan(), 1e-9), "{th}");
        }
    }
    // Without the quarter turn the "cosine" is the sine again, and the tangent one.
    let m = without(&COSINE_TANGENT, &[0.9], 0, 0.1);
    assert!(close(get(m.as_ref(), "cos θ"), 0.9f64.sin(), 1e-12));
    assert!(close(get(m.as_ref(), "tan θ"), 1., 1e-12));
}

#[test]
fn two_turns_add_their_angles_and_the_point_stays_on_the_circle() {
    for i in 0..=12 {
        for j in 0..=12 {
            let (a, b) = (PI * f64::from(i) / 12., PI * f64::from(j) / 12.);
            let m = ran(&IDENTITIES, &[a, b], 4.);
            assert!(close(get(m.as_ref(), "sin(α + β)"), (a + b).sin(), 1e-12));
            assert!(close(get(m.as_ref(), "cos(α + β)"), (a + b).cos(), 1e-12));
            assert!(close(get(m.as_ref(), "sin²α + cos²α"), 1., 1e-12));
        }
    }
    // Each part away: no cosine, no lift, no squares on the legs.
    let (a, b) = (0.6f64, 0.8f64);
    // Without the cosines (taken away, each is 1): sin α + sin β.
    let m = without(&IDENTITIES, &[a, b], 0, 4.);
    assert!(close(
        get(m.as_ref(), "sin(α + β)"),
        a.sin() + b.sin(),
        1e-12
    ));
    let m = without(&IDENTITIES, &[a, b], 2, 4.);
    assert!((get(m.as_ref(), "sin(α + β)") - (a + b).sin()).abs() > 0.3);
    let m = without(&IDENTITIES, &[a, b], 3, 4.);
    assert_eq!(get(m.as_ref(), "sin²α + cos²α"), 0.);
}

#[test]
fn the_inverse_finds_the_angle_and_the_function_gives_the_value_back() {
    for i in 0..=40 {
        let v = -1. + 2. * f64::from(i) / 40.;
        let m = ran(&INVERSE_TRIG, &[v], 0.1);
        assert!(close(get(m.as_ref(), "arcsin v"), v.asin(), 1e-12), "{v}");
        assert!(close(get(m.as_ref(), "arccos v"), v.acos(), 1e-12), "{v}");
        assert!(close(get(m.as_ref(), "sin(arcsin v)"), v, 1e-12), "{v}");
        assert!(close(get(m.as_ref(), "cos(arccos v)"), v, 1e-12), "{v}");
        // The two angles make a quarter turn.
        let sum = get(m.as_ref(), "arcsin v") + get(m.as_ref(), "arccos v");
        assert!(close(sum, PI / 2., 1e-12));
    }
    // Without the reach across, every angle is a quarter turn up or none.
    let m = without(&INVERSE_TRIG, &[0.6], 0, 0.1);
    assert!(close(get(m.as_ref(), "arcsin v"), PI / 2., 1e-12));
    assert_eq!(get(m.as_ref(), "arccos v"), 0.);
}

#[test]
fn a_point_put_on_the_plane_by_distance_and_angle_reads_back_the_same() {
    for &(a, b) in &[(1., 0.6), (0.5, 1.), (1.5, 0.), (1., 1.)] {
        let mut m = POLAR.start(1);
        m.set(&[a, b]);
        for k in 0..600 {
            m.step(crate::dt!(1. / 60.));
            let th = 2. * PI / 7. * (f64::from(k + 1) / 60.);
            let r = a + b * th.cos();
            let (x, y) = (get(m.as_ref(), "x"), get(m.as_ref(), "y"));
            assert!(close(x, r * th.cos(), 1e-9) && close(y, r * th.sin(), 1e-9));
            assert!(close(get(m.as_ref(), "√(x² + y²)"), r.abs(), 1e-9));
            if r.abs() > 1e-6 {
                let back = get(m.as_ref(), "angle to (x, y)");
                let want = if r < 0. { th + PI } else { th };
                let d = (back - want).rem_euclid(2. * PI);
                assert!(d < 1e-9 || 2. * PI - d < 1e-9, "{a} {b} {th}");
            }
        }
    }
    // Without the angle to the point, every point reads back along the axis.
    let m = without(&POLAR, &[1., 0.6], 3, 3.);
    assert_eq!(get(m.as_ref(), "angle to (x, y)"), 0.);
}

#[test]
fn the_law_of_cosines_closes_the_triangle_and_its_angles_make_a_half_turn() {
    for &a in &[0.5, 1.3, 3.] {
        for &b in &[0.5, 2.6, 3.] {
            for &g in &[0.2, 1., PI / 2., 2.9] {
                let m = ran(&TRIANGLES, &[a, b, g], 0.1);
                // The corners A = (b, 0) and B = a(cos γ, sin γ), measured apart.
                let ab = (b - a * g.cos()).hypot(a * g.sin());
                assert!(close(get(m.as_ref(), "c"), ab, 1e-12), "{a} {b} {g}");
                assert!(close(get(m.as_ref(), "α + β + γ"), PI, 1e-9), "{a} {b} {g}");
                let ratio = get(m.as_ref(), "a/sin α") / get(m.as_ref(), "c/sin γ");
                assert!(close(ratio, 1., 1e-9));
            }
        }
    }
    // Without the correction, the third side is Pythagoras's whatever the angle.
    let m = without(&TRIANGLES, &[2., 2.6, 1.], 1, 0.1);
    assert!(close(get(m.as_ref(), "c"), 2f64.hypot(2.6), 1e-12));
}

#[test]
fn the_roots_of_a_quadratic_that_misses_zero_are_complex_and_satisfy_it() {
    for &a in &[0.25, 1., 2.] {
        for &b in &[-3., 0., 1., 3.] {
            for &c in &[-2., 0.5, 2.5, 5.] {
                let m = ran(&COMPLEX, &[a, b, c], 5.);
                let (re, im) = (get(m.as_ref(), "re z₁"), get(m.as_ref(), "im z₁"));
                // a·z² + b·z + c, multiplied out apart: both parts vanish.
                let pr = a * (re * re - im * im) + b * re + c;
                let pi = a * 2. * re * im + b * im;
                assert!(pr.abs() < 1e-9 && pi.abs() < 1e-9, "{a} {b} {c}: {re} {im}");
                assert!(close(get(m.as_ref(), "a·z₁² + b·z₁"), -c, 1e-9));
                assert!(close(get(m.as_ref(), "z₁·z₂"), c / a, 1e-9));
                assert!(close(get(m.as_ref(), "z₁ + z₂"), -b / a, 1e-9));
                assert_eq!(im > 0., b * b < 4. * a * c, "{a} {b} {c}");
            }
        }
    }
    // With i² taken as 0, the root put back leaves more than −c.
    let m = without(&COMPLEX, &[1., 1., 2.5], 3, 5.);
    assert!((get(m.as_ref(), "a·z₁² + b·z₁") + 2.5).abs() > 1.);
}

#[test]
fn a_product_of_complex_numbers_multiplies_the_lengths_and_adds_the_angles() {
    for &(rz, az, rw, aw) in &[
        (1.2, 0.5, 1.4, 1.1),
        (0.3, -3., 2., 2.5),
        (1.5, 2., 0.5, -1.),
    ] {
        let m = ran(&COMPLEX_PRODUCT, &[rz, az, rw, aw], 4.);
        // (a + b·i)(c + d·i) multiplied out apart.
        let (a, b) = (rz * f64::cos(az), rz * f64::sin(az));
        let (c, d) = (rw * f64::cos(aw), rw * f64::sin(aw));
        assert!(close(get(m.as_ref(), "re z·w"), a * c - b * d, 1e-9));
        assert!(close(get(m.as_ref(), "im z·w"), a * d + b * c, 1e-9));
        assert!(close(get(m.as_ref(), "|z·w|"), rz * rw, 1e-9));
        let turn = (get(m.as_ref(), "angle of z·w") - az - aw).rem_euclid(2. * PI);
        assert!(turn < 1e-9 || 2. * PI - turn < 1e-9);
    }
    // With i² taken as 0, the product is no longer z turned by w's angle.
    let m = without(&COMPLEX_PRODUCT, &[1.2, 0.5, 1.4, 1.1], 2, 4.);
    assert!((get(m.as_ref(), "|z·w|") - 1.2 * 1.4).abs() > 0.1);
}

#[test]
fn the_powers_by_de_moivre_are_the_powers_by_multiplying() {
    for &(r, th) in &[(1.06, 0.5), (0.7, 3.), (1.2, 0.1)] {
        let mut m = COMPLEX_POLAR.start(1);
        m.set(&[r, th, 12.]);
        let (mut p, mut seen) = ([1f64, 0f64], 0.);
        for _ in 0..(8 * 60) {
            m.step(crate::dt!(1. / 60.));
            let n = get(m.as_ref(), "n");
            while seen < n {
                p = [
                    p[0] * r * th.cos() - p[1] * r * th.sin(),
                    p[0] * r * th.sin() + p[1] * r * th.cos(),
                ];
                seen += 1.;
            }
            assert!(close(get(m.as_ref(), "re zⁿ"), p[0], 1e-9), "{r} {th} {n}");
            assert!(close(get(m.as_ref(), "im zⁿ"), p[1], 1e-9), "{r} {th} {n}");
        }
        assert_eq!(seen, 12.);
    }
    // Without the angles adding, zⁿ stays on the real line.
    let m = without(&COMPLEX_POLAR, &[1.06, 0.5, 9.], 4, 6.);
    assert_eq!(get(m.as_ref(), "im zⁿ"), 0.);
}

#[test]
fn each_root_of_unity_to_the_n_is_one_and_together_they_add_to_nothing() {
    for n in 2..=12 {
        let mut m = ROOTS_OF_UNITY.start(1);
        m.set(&[f64::from(n)]);
        for _ in 0..(12 * 60) {
            m.step(crate::dt!(1. / 60.));
            assert!((get(m.as_ref(), "re z(k)ⁿ") - 1.).abs() < 1e-9, "{n}");
        }
        assert_eq!(get(m.as_ref(), "k"), f64::from(n - 1));
        assert!(get(m.as_ref(), "Σ re z(k)").abs() < 1e-9, "{n}");
    }
    // Without the n turns, z(k)ⁿ is z(k) itself.
    let m = without(&ROOTS_OF_UNITY, &[6.], 3, 6.);
    assert!(close(
        get(m.as_ref(), "re z(k)ⁿ"),
        get(m.as_ref(), "re z(k)"),
        1e-12
    ));
}

/// Every part node of the roots' form is read by a row: asked wrong alone, a row leaves its
/// law (a sine taken at a whole turn, 0 at every root, could never be).
#[test]
fn every_part_node_of_the_roots_is_read_by_a_row() {
    let unread = crate::gate::instances_unread(&ROOTS_OF_UNITY);
    assert!(unread.is_empty(), "{unread:?}");
}

#[test]
fn the_hypotenuse_is_the_square_root_of_the_sum_of_squares() {
    let mut m = PYTHAGORAS.start(1);
    m.set(&[3., 4.]);
    for _ in 0..(8 * 60) {
        m.step(crate::dt!(1. / 60.));
    }
    assert!(close(get(m.as_ref(), "c"), 5., 1e-9));
    // Without the square root, no hypotenuse.
    let m = without(&PYTHAGORAS, &[3., 4.], 2, 0.1);
    assert_eq!(get(m.as_ref(), "c"), 0.);
}

#[test]
fn the_caught_share_is_the_solid_angle_and_falls_as_the_inverse_square() {
    for &(r, s) in &[(1.5, 1.), (2., 0.5), (5., 0.2)] {
        let m = ran(&SPREAD, &[r, s], 10.);
        let sent = get(m.as_ref(), "rays sent");
        assert!(sent > 2e5, "{sent}");
        let law = spread_law(s, r);
        let share = get(m.as_ref(), "share caught");
        assert!(
            (share - law).abs() < 4. * (law / sent).sqrt(),
            "{r} {s}: {share} {law}"
        );
    }
    // Far off, the share is the window over the whole sphere 4πr².
    assert!((spread_law(0.2, 10.) / (0.04 / (4. * PI * 100.)) - 1.).abs() < 1e-3);
    // Without the circle's whole turn, the rays go only a radian round and miss the law.
    let m = without(&SPREAD, &[2., 0.5], 0, 5.);
    let share = get(m.as_ref(), "share caught");
    assert!(
        (share - spread_law(0.5, 2.)).abs() > 0.2 * spread_law(0.5, 2.),
        "{share}"
    );
}

#[test]
fn two_turning_vectors_added_beat_at_the_difference_of_their_rates() {
    for &(f1, f2) in &[(1.2, 1.45), (0.5, 1.5), (1., 1.1)] {
        let mut m = SUPERPOSITION.start(1);
        m.set(&[f1, f2, 1.]);
        let mut lows = Vec::new();
        let mut last = [f64::NAN; 2];
        for i in 1..=1200 {
            m.step(crate::dt!(1. / 60.));
            let t = f64::from(i) / 60.;
            // The length found apart: the tips (0.5 cos θ₁ + 0.5 cos θ₂, …) from the time.
            let (t1, t2) = (TAU * f1 * t, TAU * f2 * t + PI / 3.);
            let (x, y) = (0.5 * (t1.cos() + t2.cos()), 0.5 * (t1.sin() + t2.sin()));
            let l = get(m.as_ref(), "|sum|");
            // Squared: where the two cancel, the root of a rounding error is far above it.
            assert!(close(l * l, x * x + y * y, 1e-9), "{f1} {f2} at {t}: {l}");
            // Where the length stops falling near nothing, the two cancel.
            if last[1] < last[0] && last[1] <= l && last[1] < 0.05 {
                lows.push(t - 1. / 60.);
            }
            last = [last[1], l];
        }
        // The two cancel once every beat, 1/|f₁ − f₂| apart.
        let beat = 1. / (f2 - f1);
        let first = lows.first().copied().unwrap_or(f64::NAN);
        let end = lows.last().copied().unwrap_or(f64::NAN);
        let beats = ((end - first) / beat).round();
        assert!(beats >= 1., "{f1} {f2}: {lows:?}");
        assert!(
            (end - first - beats * beat).abs() < 0.04,
            "{f1} {f2}: {lows:?}"
        );
    }
    // Without the cosine of the angle between, the length never changes: no beats.
    let mut m = SUPERPOSITION.start(1);
    m.switch(3, false);
    let mut seen = Vec::new();
    for _ in 0..600 {
        m.step(crate::dt!(1. / 60.));
        seen.push(get(m.as_ref(), "|sum|"));
    }
    assert!(
        seen.iter().all(|l| close(*l, 0.5_f64.hypot(0.5), 1e-12)),
        "{seen:?}"
    );
}

/// Every row the spread scores agrees with its law at every corner of its sliders: the
/// share × r² against the solid angle the window takes times r² (the rays spread evenly over
/// the sphere obey it at every distance; s²/4π is only where it goes far off).
#[test]
fn every_spread_row_agrees_with_its_law_at_every_corner() {
    for &r in &[1., 2., 5.] {
        for &s in &[0.2, 0.5, 1.] {
            let m = ran(&SPREAD, &[r, s], 10.);
            for o in m.observables() {
                let (Some(p), Some(sd)) = (o.predicted(), o.sd()) else {
                    continue;
                };
                assert!(
                    (o.value() - p).abs() <= 2. * sd,
                    "r {r}, s {s}, {}: {} against {p} ± {sd}",
                    o.name(),
                    o.value()
                );
            }
        }
    }
}

/// A trigonometric law called is worked as its lens works it, never the closed form its rows
/// are set against: the cosine and the tangent by the sine a quarter turn ahead, the inverse
/// sine and cosine as the angle to the point Pythagoras's other side reaches. Asking the law
/// beneath wrong moves each.
#[test]
fn a_trigonometric_law_called_is_worked_as_its_lens_works_it() {
    let (x, v) = (0.9, 0.6);
    assert!((cos(x) - x.cos()).abs() < 1e-12 && (tan(x) - x.tan()).abs() < 1e-12);
    assert!((arcsine(v) - v.asin()).abs() < 1e-12 && (arccosine(v) - v.acos()).abs() < 1e-12);
    let moved = |a: f64, b: f64| (a - b).abs() > 1e-3;
    assert!(moved(crate::law::wrong("sine", || cos(x)), x.cos()));
    // The tangent is the same sine over the sine ahead, so a sine wrong by a factor cancels
    // there, as it does in the lens's own tan θ.
    assert!(moved(
        crate::law::wrong("pythagoras", || arcsine(v)),
        v.asin()
    ));
    assert!(moved(
        crate::law::wrong("pythagoras", || arccosine(v)),
        v.acos()
    ));
}
