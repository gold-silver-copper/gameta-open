//! The branch's laws, each against its closed form computed apart, and each part shown
//! needed by taking it away (that every slider visibly changes what is seen is
//! `universe::sliders`'s test, over every lens).
use super::*;
use crate::Model;
use std::f64::consts::TAU;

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

fn time(m: &dyn Model) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.t())
}

#[test]
fn a_vector_s_components_give_back_its_length_and_angle() {
    for &r in &[0.5, 1.7, 4.] {
        for &f in &[0.1, 0.33] {
            for &th0 in &[-2.5, 0., 0.6, 3.] {
                let m = ran(&VECTOR, &[r, f, th0], &[], 2.3);
                let th = th0 + TAU * f * time(m.as_ref());
                let (x, y) = (get(m.as_ref(), "x"), get(m.as_ref(), "y"));
                assert!((x - r * th.cos()).abs() < 1e-12 && (y - r * th.sin()).abs() < 1e-12);
                assert!((get(m.as_ref(), "|v|") - r).abs() < 1e-12);
                let turn = (get(m.as_ref(), "angle") - th) / TAU;
                assert!((turn - turn.round()).abs() < 1e-12, "{turn}");
            }
        }
    }
    // Without the sine there is no up, and the length is only the across.
    for off in [0, 1] {
        let m = ran(&VECTOR, &[3., 0.1, 0.6], &[off], 1.);
        assert!((get(m.as_ref(), "|v|") - 3.).abs() > 0.3, "{off}");
    }
}

#[test]
fn the_sum_of_the_components_products_is_the_lengths_times_the_cosine_between() {
    for &la in &[0.5, 2., 3.] {
        for &lb in &[0.5, 1.5, 3.] {
            for &s in &[0.4, 1.3, 2.9, 6.1] {
                let m = ran(&DOT_PRODUCT, &[la, lb, 0.1], &[], s);
                let between = 1.2 + TAU * 0.1 * time(m.as_ref()) - 0.4;
                let dot = get(m.as_ref(), "a·b");
                assert!((dot - la * lb * between.cos()).abs() < 1e-12);
                let shadow = get(m.as_ref(), "shadow of b on a");
                assert!((shadow - lb * between.cos()).abs() < 1e-12);
            }
        }
    }
    // Square to each other at a quarter turn on: nothing.
    let quarter = (std::f64::consts::FRAC_PI_2 - 0.8) / (TAU * 0.1);
    let m = ran(&DOT_PRODUCT, &[2., 1.5, 0.1], &[], quarter);
    assert!(get(m.as_ref(), "a·b").abs() < 0.05);
    // Either product taken away misses.
    for off in [0, 1] {
        let m = ran(&DOT_PRODUCT, &[2., 1.5, 0.1], &[off], 1.);
        let between = 1.2 + TAU * 0.1 * time(m.as_ref()) - 0.4;
        assert!((get(m.as_ref(), "a·b") - 3. * between.cos()).abs() > 0.3);
    }
}

#[test]
fn a_matrix_by_its_columns_is_the_matrix_by_its_rows() {
    for entries in [
        [1.5, 0.5, -0.4, 1.],
        [-2., 1.3, 0.7, 0.2],
        [0., -1., 1., 0.],
    ] {
        for s in [0.5, 3.1, 9.7] {
            let m = ran(&MATRIX, &entries, &[], s);
            let th = TAU * 0.08 * time(m.as_ref());
            let (x, y) = (th.cos(), th.sin());
            let [a, b, c, d] = entries;
            assert!((get(m.as_ref(), "(Av)₁") - (a * x + b * y)).abs() < 1e-12);
            assert!((get(m.as_ref(), "(Av)₂") - (c * x + d * y)).abs() < 1e-12);
        }
    }
    // Without the second column's share, or without adding, Av misses.
    for off in [0, 1] {
        let m = ran(&MATRIX, &[1.5, 0.5, -0.4, 1.], &[off], 2.);
        let th = TAU * 0.08 * time(m.as_ref());
        let want = 1.5 * th.cos() + 0.5 * th.sin();
        let miss = (get(m.as_ref(), "(Av)₁") - want).abs()
            + (get(m.as_ref(), "(Av)₂") - (-0.4 * th.cos() + th.sin())).abs();
        assert!(miss > 0.2, "{off}: {miss}");
    }
}

#[test]
fn the_cross_product_is_square_to_both_and_as_long_as_their_parallelogram_is_wide() {
    for &(la, lb) in &[(0.5, 2.5), (2., 1.5), (2.5, 2.5)] {
        for s in [0.3, 2.2, 7.9] {
            let m = ran(&CROSS_PRODUCT, &[la, lb, 0.1], &[], s);
            let m = m.as_ref();
            let a = [la * 0.3f64.cos(), la * 0.3f64.sin(), 0.];
            let b = [get(m, "b₁"), get(m, "b₂"), get(m, "b₃")];
            let c = [get(m, "(a×b)₁"), get(m, "(a×b)₂"), get(m, "(a×b)₃")];
            let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
            assert!(dot(c, a).abs() < 1e-12 && dot(c, b).abs() < 1e-12);
            // |a×b|² + (a·b)² = |a|²|b|².
            let (len, ab) = (get(m, "|a×b|"), get(m, "a·b"));
            assert!((len * len + ab * ab - la * la * lb * lb).abs() < 1e-10);
            assert!((dot(b, b) - lb * lb).abs() < 1e-12);
        }
    }
    for off in [0, 1] {
        let rows = ran(&CROSS_PRODUCT, &[2., 1.5, 0.1], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn elimination_finds_what_cramer_s_rule_finds() {
    for &a11 in &[1., 1.6, 2., 2.5] {
        for b in [[8., -11., -3.], [0.5, 4., -7.], [-10., 12., 10.]] {
            let m = ran(&ELIMINATION, &[a11, b[0], b[1], b[2]], &[], 0.2);
            let a = [[a11, 1., -1.], [-3., -1., 2.], [-2., 1., 2.]];
            let x = [
                get(m.as_ref(), "x₁"),
                get(m.as_ref(), "x₂"),
                get(m.as_ref(), "x₃"),
            ];
            // A·x gives back b, row by row.
            for (row, bi) in a.iter().zip(b) {
                let ax: f64 = row.iter().zip(x).map(|(r, x)| r * x).sum();
                assert!((ax - bi).abs() < 1e-9, "{ax} {bi}");
            }
            let c = cramer(a, b);
            assert!(x.iter().zip(c).all(|(x, c)| (x - c).abs() < 1e-9));
        }
    }
    // The printed example: 2, 3, −1.
    let m = ran(&ELIMINATION, &[2., 8., -11., -3.], &[], 0.2);
    assert!((get(m.as_ref(), "x₁") - 2.).abs() < 1e-12);
    for off in [0, 1, 2] {
        let m = ran(&ELIMINATION, &[2., 8., -11., -3.], &[off], 0.2);
        assert!((get(m.as_ref(), "x₁") - 2.).abs() > 0.1, "{off}");
    }
}

#[test]
fn the_line_meets_the_plane_where_its_height_over_the_plane_is_nothing() {
    for &d in &[-1., 0.3, 1.] {
        for &tau in &[0., 0.4, 0.8] {
            for &lean in &[0.2, 0.6, 1.2] {
                let m = ran(&LINES_PLANES, &[d, tau, lean], &[], 3.3);
                let m = m.as_ref();
                let n = [tau.sin(), 0., tau.cos()];
                let x = [get(m, "x*₁"), get(m, "x*₂"), get(m, "x*₃")];
                assert!((n[0] * x[0] + n[1] * x[1] + n[2] * x[2] - d).abs() < 1e-12);
                // The meeting point is on the line: p + s*·u.
                let u = [
                    -lean.sin() * 0.6f64.cos(),
                    lean.sin() * 0.6f64.sin(),
                    -lean.cos(),
                ];
                let s = get(m, "s*");
                for (k, p) in [1.6, -1.2, 1.6].iter().enumerate() {
                    assert!((p + s * u[k] - x[k]).abs() < 1e-12);
                }
            }
        }
    }
    for off in [0, 1] {
        let rows = ran(&LINES_PLANES, &[0.3, 0.4, 0.6], &[off], 1.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn the_product_s_map_is_one_map_after_the_other() {
    for &phi in &[-3., 0., 0.8, 2.] {
        for &(s, h) in &[(0.5, -1.), (1.5, 0.5), (2., 1.)] {
            let m = ran(&MATRIX_PRODUCT, &[phi, s, h], &[], 4.4);
            let m = m.as_ref();
            let th = TAU * 0.08 * time(m);
            let (c, si) = (phi.cos(), phi.sin());
            // Row by column, written out.
            let ab = [[c * s, c * h - si], [si * s, si * h + c]];
            let got = [
                [get(m, "(AB)₁₁"), get(m, "(AB)₁₂")],
                [get(m, "(AB)₂₁"), get(m, "(AB)₂₂")],
            ];
            for i in 0..2 {
                for j in 0..2 {
                    assert!((ab[i][j] - got[i][j]).abs() < 1e-12);
                }
            }
            let bv = [s * th.cos() + h * th.sin(), th.sin()];
            let want = [c * bv[0] - si * bv[1], si * bv[0] + c * bv[1]];
            assert!((get(m, "(AB)v₁") - want[0]).abs() < 1e-12);
            assert!((get(m, "A(Bv)₂") - want[1]).abs() < 1e-12);
            // A turn keeps lengths: |ABv| = |Bv|.
            let len = get(m, "(AB)v₁").hypot(get(m, "(AB)v₂"));
            assert!((len - bv[0].hypot(bv[1])).abs() < 1e-12);
        }
    }
    for off in [0, 1] {
        let rows = ran(&MATRIX_PRODUCT, &[0.8, 1.5, 0.5], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

/// The grown map's τ and its pieces at time `t`, written out apart from the form.
fn grown_now(p: [f64; 4], t: f64) -> [[f64; 2]; 2] {
    let tau = (1. - (TAU * t / 12.).cos()) / 2.;
    let (s, c) = (tau * p[0]).sin_cos();
    let (d1, d2, h) = (1. + tau * (p[1] - 1.), 1. + tau * (p[2] - 1.), tau * p[3]);
    [[c * d1, c * d1 * h - s * d2], [s * d1, s * d1 * h + c * d2]]
}

#[test]
fn a_linear_map_is_its_turn_stretches_and_shear_and_keeps_sums() {
    for p in [
        [0.6, 1.5, 0.8, 0.4],
        [-3., 0.3, -1.5, -1.],
        [2., 2., 2., 1.],
    ] {
        for s in [1.1, 6., 9.5] {
            let m = ran(&LINEAR_MAP, &p, &[], s);
            let m = m.as_ref();
            let want = grown_now(p, time(m));
            let got = [["m₁₁", "m₁₂"], ["m₂₁", "m₂₂"]].map(|r| r.map(|n| get(m, n)));
            for i in 0..2 {
                for j in 0..2 {
                    assert!((want[i][j] - got[i][j]).abs() < 1e-12);
                }
            }
            for k in ["₁", "₂"] {
                let sum = get(m, &format!("(Mu){k}")) + get(m, &format!("(Mw){k}"));
                assert!((get(m, &format!("M(u + w){k}")) - sum).abs() < 1e-12);
            }
        }
    }
    for off in [0, 1, 2] {
        let rows = ran(&LINEAR_MAP, &[1., 1.5, 0.8, 0.4], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn the_determinant_is_how_the_map_scales_area_and_turns_over_below_zero() {
    for p in [
        [0.6, 1.5, 0.8, 0.4],
        [-3., 0.3, -1.5, -1.],
        [2., 2., 2., 1.],
    ] {
        for s in [1.1, 6., 9.5] {
            let m = ran(&DETERMINANT, &p, &[], s);
            let tau = (1. - (TAU * time(m.as_ref()) / 12.).cos()) / 2.;
            let want = (1. + tau * (p[1] - 1.)) * (1. + tau * (p[2] - 1.));
            assert!((get(m.as_ref(), "det M") - want).abs() < 1e-12);
            // The circle's image, measured by its outline of 720 sides, scales by det as well,
            // short of the curve by about (2π/720)²/6 ≈ 1.3e-5.
            let rows = m.observables();
            let off = |k: usize| rows.get(k).and_then(|o| o.off()).unwrap_or(1.);
            assert!(off(0) < 1e-9);
            assert!(off(1) < 1e-4 && off(1) > 1e-6, "{}", off(1));
        }
    }
    // A stretch up below zero turns the square over at the full map.
    let m = ran(&DETERMINANT, &[0.6, 1.5, -1., 0.4], &[], 6.);
    assert!(get(m.as_ref(), "det M") < -1.);
    for off in [0, 1] {
        let m = ran(&DETERMINANT, &[1., 1.5, 0.8, 0.4], &[off], 6.);
        assert!((get(m.as_ref(), "det M") - 1.5 * 0.8).abs() > 0.1, "{off}");
    }
}

#[test]
fn a_point_s_coordinates_in_a_basis_rebuild_it_and_are_cramer_s() {
    for &l2 in &[0.5, 1.2, 2.] {
        for &g in &[0.25, 1.2, 2.9] {
            for s in [0.4, 7.7, 13.] {
                let m = ran(&BASIS, &[l2, g, 1.8], &[], s);
                let m = m.as_ref();
                let th = TAU * 0.05 * time(m) + 0.7;
                let p = [1.8 * th.cos(), 1.8 * th.sin()];
                let row = |name: &str| {
                    m.observables()
                        .iter()
                        .find(|o| o.name() == name)
                        .map_or(f64::NAN, |o| o.value())
                };
                assert!((row("c₁b₁ + c₂b₂, across") - p[0]).abs() < 1e-9);
                assert!((row("c₁b₁ + c₂b₂, up") - p[1]).abs() < 1e-9);
                let b1 = [1.2 * 0.25f64.cos(), 1.2 * 0.25f64.sin()];
                let b2 = [l2 * (0.25 + g).cos(), l2 * (0.25 + g).sin()];
                let d = b1[0] * b2[1] - b2[0] * b1[1];
                assert!((get(m, "c₂") - (b1[0] * p[1] - p[0] * b1[1]) / d).abs() < 1e-9);
            }
        }
    }
    for off in [0, 1] {
        let rows = ran(&BASIS, &[1.2, 1.8, 1.8], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn eigenvalues_add_to_the_trace_multiply_to_the_determinant_and_only_stretch() {
    for p in [
        [1.5, 1., 0.5, 0.5],
        [-2., 2., 0.1, 2.],
        [0.3, 0.1, 1.7, -1.2],
    ] {
        let m = ran(&EIGEN, &p, &[], 2.);
        let m = m.as_ref();
        let [a, b, c, d] = p;
        let (l1, l2) = (get(m, "λ₁"), get(m, "λ₂"));
        assert!(l1 >= l2);
        // Each makes det(A − λI) nothing, and A e = λ e.
        for (l, k) in [(l1, "₁"), (l2, "₂")] {
            assert!(((a - l) * (d - l) - b * c).abs() < 1e-9);
            let e = [get(m, &format!("e{k} across")), get(m, &format!("e{k} up"))];
            let ae = [a * e[0] + b * e[1], c * e[0] + d * e[1]];
            assert!((ae[0] - l * e[0]).abs() < 1e-9 && (ae[1] - l * e[1]).abs() < 1e-9);
        }
    }
    for off in [0, 1] {
        let m = ran(&EIGEN, &[1.5, 1., 0.5, 0.5], &[off], 1.);
        let (l1, l2) = (get(m.as_ref(), "λ₁"), get(m.as_ref(), "λ₂"));
        assert!((l1 * l2 - 0.25).abs() > 0.1, "{off}");
    }
}

#[test]
fn the_inverse_undoes_the_matrix_and_solves_as_cramer_s_rule_does() {
    for p in [
        [1.5, 0.6, -0.5, 1.2],
        [1., -0.8, 0.8, 1.],
        [2., 0.8, 0.8, 2.],
    ] {
        for s in [0.7, 5.3, 12.1] {
            let m = ran(&INVERSE_MATRIX, &p, &[], s);
            let m = m.as_ref();
            let th = TAU * 0.05 * time(m) + 0.4;
            let q = [1.6 * th.cos(), 1.6 * th.sin()];
            let [a, b, c, d] = p;
            let det = a * d - b * c;
            assert!((get(m, "x₁") - (q[0] * d - b * q[1]) / det).abs() < 1e-12);
            assert!((get(m, "x₂") - (a * q[1] - c * q[0]) / det).abs() < 1e-12);
            assert!((get(m, "(Ax)₂") - q[1]).abs() < 1e-12);
            assert!((get(m, "(AA⁻¹)₁₁") - 1.).abs() < 1e-12);
        }
    }
    for off in [0, 1] {
        let rows = ran(&INVERSE_MATRIX, &[1.5, 0.6, -0.5, 1.2], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn a_projection_s_shadow_and_what_is_left_are_square_and_projecting_twice_is_once() {
    for &th in &[-3., 0.5, 2.] {
        for &len in &[0.5, 2., 2.5] {
            let m = ran(&PROJECTION, &[th, len, 0.05], &[], 3.7);
            let m = m.as_ref();
            let s = [get(m, "shadow, across"), get(m, "shadow, up")];
            let l = [get(m, "left, across"), get(m, "left, up")];
            assert!((s[0] * l[0] + s[1] * l[1]).abs() < 1e-12);
            // The shadow lies on the line.
            assert!((s[0] * th.sin() - s[1] * th.cos()).abs() < 1e-12);
            let between = TAU * 0.05 * time(m) + 1.3 - th;
            assert!((get(m, "p·u") - len * between.cos()).abs() < 1e-12);
            assert!((get(m, "(PPp)₁") - get(m, "(Pp)₁")).abs() < 1e-12);
            assert!((get(m, "(Pp)₁") - s[0]).abs() < 1e-12);
        }
    }
    for off in [0, 1] {
        let rows = ran(&PROJECTION, &[0.5, 2., 0.05], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn a_turning_matrix_has_complex_eigenvalues_of_its_step_s_size_and_turn() {
    for p in [[0.96, 0.45, 1.4], [0.85, 1.2, 0.5], [1.05, 0.1, 2.]] {
        let m = ran(&COMPLEX_EIGEN, &p, &[], 3.);
        let m = m.as_ref();
        assert!((get(m, "|λ|") - p[0]).abs() < 1e-12);
        assert!((get(m, "arg λ") - p[1]).abs() < 1e-12);
        // λ makes det(A − λI) nothing, as a complex number.
        let (a11, a12, a21, a22) = (get(m, "a₁₁"), get(m, "a₁₂"), get(m, "a₂₁"), get(m, "a₂₂"));
        let (re, im) = (get(m, "m"), get(m, "√(det A − m²)"));
        let real = (a11 - re) * (a22 - re) - im * im - a12 * a21;
        let imag = -im * (a11 - re + a22 - re);
        assert!(real.abs() < 1e-12 && imag.abs() < 1e-12);
    }
    for off in [0, 1] {
        let rows = ran(&COMPLEX_EIGEN, &[0.96, 0.45, 1.4], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn a_power_by_the_eigenvectors_is_the_matrix_taken_that_many_times() {
    for p in [
        [1.15, 0.6, 0.3, 1., 4.],
        [0.5, 1.2, -1.5, 2.7, 12.],
        [1.3, 0.3, 1.5, 0.4, 0.],
    ] {
        let m = ran(&DIAGONALIZE, &p, &[], 2.9);
        let m = m.as_ref();
        let a = [
            [get(m, "a₁₁"), get(m, "a₁₂")],
            [get(m, "a₂₁"), get(m, "a₂₂")],
        ];
        let th = TAU * 0.05 * time(m) + 0.4;
        let mut v = [th.cos(), th.sin()];
        for _ in 0..p[4] as usize {
            v = [
                a[0][0] * v[0] + a[0][1] * v[1],
                a[1][0] * v[0] + a[1][1] * v[1],
            ];
        }
        let scale = v[0].abs().max(v[1].abs()).max(1.);
        assert!((get(m, "(Aⁿv)₁") - v[0]).abs() < 1e-9 * scale);
        assert!((get(m, "(Aⁿv)₂") - v[1]).abs() < 1e-9 * scale);
        // A's eigenvalues are λ₁ and λ₂: its trace and determinant say so.
        let (tr, det) = (a[0][0] + a[1][1], a[0][0] * a[1][1] - a[0][1] * a[1][0]);
        assert!((tr - p[0] - p[1]).abs() < 1e-9 && (det - p[0] * p[1]).abs() < 1e-9);
    }
    for off in [0, 1] {
        let rows = ran(&DIAGONALIZE, &[1.15, 0.6, 0.3, 1., 4.], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn the_least_squares_line_is_the_line_through_the_means_and_misses_least() {
    for p in [
        [0.6, 0.3, 0.5, 10.],
        [-1., 1., 1.2, 4.],
        [0.2, -0.7, 0., 20.],
    ] {
        let m = ran(&LEAST_SQUARES, &p, &[], 4.1);
        let m = m.as_ref();
        let rows = m.observables();
        assert!(
            rows.iter()
                .take(2)
                .all(|o| o.off().is_some_and(|d| d < 1e-9))
        );
        // Turning the line a little either way only misses more.
        let (c0, c1) = (get(m, "c₀"), get(m, "c₁"));
        let t = time(m);
        let n = p[3];
        let miss = |a: f64, b: f64| -> f64 {
            (1..=n as usize)
                .map(|k| {
                    let k = k as f64;
                    let x = -1.5 + 4. * (k - 1.) / (n - 1.);
                    let y = p[1] + p[0] * x + p[2] * (2.7 * k + 0.5 * t).sin();
                    (y - a - b * x).powi(2)
                })
                .sum()
        };
        let best = miss(c0, c1);
        for (da, db) in [(0.01, 0.), (-0.01, 0.), (0., 0.01), (0., -0.01)] {
            assert!(miss(c0 + da, c1 + db) > best);
        }
    }
    for off in [0, 1] {
        let rows = ran(&LEAST_SQUARES, &[0.6, 0.3, 0.5, 10.], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.05)),
            "{off}"
        );
    }
}

#[test]
fn a_symmetric_matrix_is_its_eigenvalues_times_its_square_eigenvectors_shadows() {
    for p in [[1.4, 0.7, 0.4], [-1.5, -1.2, 2.], [0.5, 0., 0.5]] {
        let m = ran(&SPECTRAL, &p, &[], 6.2);
        let m = m.as_ref();
        let [a, b, d] = p;
        let th = TAU * 0.05 * time(m);
        let v = [th.cos(), th.sin()];
        assert!((get(m, "(Sv)₁") - (a * v[0] + b * v[1])).abs() < 1e-12);
        assert!((get(m, "(Sv)₂") - (b * v[0] + d * v[1])).abs() < 1e-12);
        // Each eigenvalue makes det(S − λI) nothing; λ₁ the larger.
        for k in ["λ₁", "λ₂"] {
            let l = get(m, k);
            assert!(((a - l) * (d - l) - b * b).abs() < 1e-12);
        }
        assert!(get(m, "λ₁") >= get(m, "λ₂"));
    }
    for off in [0, 1] {
        let rows = ran(&SPECTRAL, &[1.4, 0.7, 0.4], &[off], 20.).observables();
        assert!(
            rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)),
            "{off}"
        );
    }
}

#[test]
fn the_vector_sum_without_each_one_s_up_misses_its_sum() {
    let rows = ran(&VECTOR_SUM, &[6.], &[0], 20.).observables();
    assert!(rows.iter().any(|o| o.off().is_some_and(|d| d > 0.1)));
    let rows = ran(&VECTOR_SUM, &[6.], &[], 20.).observables();
    assert!(rows.iter().all(|o| o.off().is_none_or(|d| d < 1e-9)));
}
