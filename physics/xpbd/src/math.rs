//! Small geometry helpers shared by collision, mass properties and joints.

use glam::{DMat3, DQuat, DVec3};

/// Parameters (s, t) of the closest points between segments p0→p1 and q0→q1.
pub fn segment_segment(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> (f64, f64) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    const EPS: f64 = 1e-12;
    if a <= EPS && e <= EPS {
        return (0.0, 0.0);
    }
    if a <= EPS {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = d1.dot(r);
    if e <= EPS {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let mut s = if denom > EPS * a * e {
        ((b * f - c * e) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}

/// Parameter of the point on segment p0→p1 closest to q.
pub fn segment_point(p0: DVec3, p1: DVec3, q: DVec3) -> f64 {
    let d = p1 - p0;
    let len2 = d.length_squared();
    if len2 <= 1e-12 {
        0.0
    } else {
        ((q - p0).dot(d) / len2).clamp(0.0, 1.0)
    }
}

/// The rotation vector (axis times angle, shortest way round) of a unit quaternion.
pub fn rotation_vector(q: DQuat) -> DVec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let v = DVec3::new(q.x, q.y, q.z);
    let s = v.length();
    if s < 1e-9 {
        return v * 2.0;
    }
    v * (2.0 * s.atan2(q.w) / s)
}

/// The rotation vector that turns unit vector `from` onto unit vector `to`.
pub fn rotation_between(from: DVec3, to: DVec3) -> DVec3 {
    let axis = from.cross(to);
    let s = axis.length();
    let angle = s.atan2(from.dot(to));
    if s < 1e-9 {
        if from.dot(to) > 0.0 {
            return DVec3::ZERO;
        }
        // Opposite: any axis at right angles will do.
        return from.any_orthonormal_vector() * angle;
    }
    axis * (angle / s)
}

/// Signed angle from `u` to `v` about unit axis `n` (both taken in the plane at right angles to n).
pub fn angle_about(u: DVec3, v: DVec3, n: DVec3) -> f64 {
    u.cross(v).dot(n).atan2(u.dot(v))
}

/// Eigenvalues and a right-handed rotation whose columns are the eigenvectors of a symmetric
/// matrix, by the closed form for 3x3 (no iteration, no indexing).
pub fn symmetric_eigen(m: DMat3) -> (DVec3, DQuat) {
    let (a00, a11, a22) = (m.x_axis.x, m.y_axis.y, m.z_axis.z);
    let (a01, a02, a12) = (m.y_axis.x, m.z_axis.x, m.z_axis.y);
    let trace = a00 + a11 + a22;
    let off = a01 * a01 + a02 * a02 + a12 * a12;
    let scale = trace.abs().max(1e-30);
    if off <= 1e-12 * scale * scale {
        return (DVec3::new(a00, a11, a22), DQuat::IDENTITY);
    }
    let q = trace / 3.0;
    let p2 = (a00 - q).powi(2) + (a11 - q).powi(2) + (a22 - q).powi(2) + 2.0 * off;
    let p = (p2 / 6.0).sqrt();
    let b = (m - DMat3::from_diagonal(DVec3::splat(q))) * (1.0 / p);
    let r = (b.determinant() / 2.0).clamp(-1.0, 1.0);
    let phi = r.acos() / 3.0;
    let e1 = q + 2.0 * p * phi.cos();
    let e3 = q + 2.0 * p * (phi + 2.0 * std::f64::consts::PI / 3.0).cos();
    let e2 = 3.0 * q - e1 - e3;
    let vector = |e: f64| {
        let a = m - DMat3::from_diagonal(DVec3::splat(e));
        let (r0, r1, r2) = (a.x_axis, a.y_axis, a.z_axis);
        let c = [r0.cross(r1), r0.cross(r2), r1.cross(r2)];
        c.into_iter()
            .max_by(|x, y| x.length_squared().total_cmp(&y.length_squared()))
            .unwrap_or(DVec3::X)
    };
    // e1 >= e2 >= e3, so at least one of the two gaps is half the spread: the eigenvector of the
    // value on the far side of it is well defined. The other comes from its own value if that is
    // apart from the middle one, else any perpendicular will do (the two are interchangeable).
    let gap = (e1 - e3).max(1e-30);
    let (apart12, apart23) = ((e1 - e2) / gap, (e2 - e3) / gap);
    let unit = |v: DVec3, fallback: DVec3| v.normalize_or(fallback);
    let (v1, v3) = if apart12 >= apart23 {
        let v1 = unit(vector(e1), DVec3::X);
        let v = vector(e3);
        let v3 = if apart23 > 1e-3 {
            unit(v - v1 * v.dot(v1), v1.any_orthonormal_vector())
        } else {
            v1.any_orthonormal_vector()
        };
        (v1, v3)
    } else {
        let v3 = unit(vector(e3), DVec3::Z);
        let v = vector(e1);
        let v1 = if apart12 > 1e-3 {
            unit(v - v3 * v.dot(v3), v3.any_orthonormal_vector())
        } else {
            v3.any_orthonormal_vector()
        };
        (v1, v3)
    };
    let v2 = v3.cross(v1);
    let rot = DQuat::from_mat3(&DMat3::from_cols(v1, v2, v3)).normalize();
    // The closed form loses digits when two values nearly coincide (acos near ±1); the Rayleigh
    // quotient of each vector recovers them.
    let r = DMat3::from_quat(rot);
    let value = |v: DVec3| v.dot(m * v);
    (
        DVec3::new(value(r.x_axis), value(r.y_axis), value(r.z_axis)),
        rot,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seq::Seq;

    /// A segment's ends; one case in five has no length, to reach the cases that divide by it.
    fn segment(seq: &mut Seq) -> (DVec3, DVec3) {
        let a = seq.point(2.0);
        if seq.below(5) == 0 {
            (a, a)
        } else {
            (a, seq.point(2.0))
        }
    }

    #[test]
    fn no_two_points_of_two_segments_are_nearer_than_the_closest_found() {
        let mut seq = Seq(1);
        for case in 0..400 {
            let ((p0, p1), (q0, mut q1)) = (segment(&mut seq), segment(&mut seq));
            if case % 7 == 0 {
                // Parallel, where the general formula has nothing to divide by.
                q1 = q0 + (p1 - p0) * seq.range(-2.0, 2.0);
            }
            let (s, t) = segment_segment(p0, p1, q0, q1);
            assert!(
                (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t),
                "case {case}: {s} {t}"
            );
            let found = (p0 + (p1 - p0) * s).distance(q0 + (q1 - q0) * t);
            for i in 0..=12 {
                for j in 0..=12 {
                    let (u, v) = (i as f64 / 12.0, j as f64 / 12.0);
                    let d = (p0 + (p1 - p0) * u).distance(q0 + (q1 - q0) * v);
                    assert!(found <= d + 1e-9, "case {case}: {found} > {d} at {u} {v}");
                }
            }
            // And a segment's point nearest one point, the same way.
            let s = segment_point(p0, p1, q0);
            assert!((0.0..=1.0).contains(&s));
            let found = (p0 + (p1 - p0) * s).distance(q0);
            for i in 0..=12 {
                let d = (p0 + (p1 - p0) * (i as f64 / 12.0)).distance(q0);
                assert!(found <= d + 1e-9, "case {case}");
            }
        }
    }

    #[test]
    fn a_rotation_vector_is_the_axis_times_the_angle_the_short_way_round() {
        let mut seq = Seq(2);
        for case in 0..300 {
            // From nothing at all to just short of half a turn.
            let angle = match case % 3 {
                0 => seq.range(0.0, 3.1),
                1 => seq.range(0.0, 1e-6),
                _ => seq.range(0.0, 1e-12),
            };
            let v = seq.dir() * angle;
            let q = DQuat::from_scaled_axis(v);
            for q in [q, -q] {
                let back = rotation_vector(q);
                assert!(back.distance(v) < 1e-12, "case {case}: {back} for {v}");
            }
        }
        assert_eq!(rotation_vector(DQuat::IDENTITY), DVec3::ZERO);
        // More than half a turn is less than half a turn the other way.
        let far = rotation_vector(DQuat::from_axis_angle(DVec3::Z, 4.0));
        assert!(far.distance(DVec3::Z * (4.0 - std::f64::consts::TAU)) < 1e-12);
    }

    #[test]
    fn the_turn_between_two_directions_takes_one_onto_the_other() {
        let mut seq = Seq(3);
        for case in 0..300 {
            let from = seq.dir();
            let to = match case % 4 {
                0 => from,
                1 => -from,
                2 => (from + seq.dir() * 1e-7).normalize(),
                _ => seq.dir(),
            };
            let turn = rotation_between(from, to);
            assert!(turn.is_finite() && turn.length() <= std::f64::consts::PI + 1e-12);
            let turned = DQuat::from_scaled_axis(turn) * from;
            assert!(turned.distance(to) < 1e-7, "case {case}: {turned} for {to}");
            // The shortest way: at right angles to both.
            assert!(turn.dot(from).abs() < 1e-7 && turn.dot(to).abs() < 1e-7);
        }
        assert_eq!(rotation_between(DVec3::X, DVec3::X), DVec3::ZERO);
    }

    #[test]
    fn the_angle_about_an_axis_is_the_turn_that_was_made_about_it() {
        let mut seq = Seq(4);
        for _ in 0..300 {
            let n = seq.dir();
            let u = n.any_orthonormal_vector();
            let angle = seq.range(-3.1, 3.1);
            let v = DQuat::from_axis_angle(n, angle) * u;
            assert!((angle_about(u, v, n) - angle).abs() < 1e-12);
            assert!((angle_about(v, u, n) + angle).abs() < 1e-12);
            // What either has along the axis does not count.
            let lifted = v * 2.0 + n * seq.range(-1.0, 1.0);
            assert!((angle_about(u, lifted, n) - angle).abs() < 1e-12);
        }
    }

    #[test]
    fn eigenvalues_and_axes_put_a_symmetric_matrix_back_together() {
        let mut seq = Seq(5);
        for case in 0..600 {
            let scale = 10f64.powf(seq.range(-6.0, 6.0));
            let mut d = DVec3::new(seq.unit(), seq.unit(), seq.unit()) * scale;
            // Values that coincide, nearly coincide, or vanish: where the closed form is weakest.
            // It is good to a part in a million of the largest value; values within a
            // thousandth of the spread of each other share any pair of axes in their plane,
            // which is that far from exact.
            let mut within = 1e-6;
            match case % 8 {
                0 => d.y = d.x,
                1 => d.z = d.y,
                2 => d = DVec3::splat(d.x),
                3 => d.y = d.x * (1.0 + 1e-9),
                4 => d.z = 0.0,
                5 => d = DVec3::ZERO,
                6 => {
                    d.y = d.x * (1.0 + 3e-4);
                    within = 1e-3;
                }
                _ => {}
            }
            let turn = match case % 5 {
                0 => DQuat::IDENTITY,
                1 => DQuat::from_axis_angle(seq.dir(), 1e-7),
                _ => seq.turn(),
            };
            let r = DMat3::from_quat(turn);
            let m = r * DMat3::from_diagonal(d) * r.transpose();
            // Exactly symmetric, as the function is told it is.
            let m = (m + m.transpose()) * 0.5;
            let (values, axes) = symmetric_eigen(m);
            assert!(
                values.is_finite() && (axes.length() - 1.0).abs() < 1e-12,
                "case {case}"
            );
            let a = DMat3::from_quat(axes);
            let back = a * DMat3::from_diagonal(values) * a.transpose();
            let error = (back - m)
                .to_cols_array()
                .iter()
                .fold(0.0f64, |e, x| e.max(x.abs()));
            assert!(
                error <= within * scale,
                "case {case}: off by {error} at scale {scale}: {d}"
            );
            // The same values, in some order.
            let sorted = |v: DVec3| {
                let mut a = v.to_array();
                a.sort_by(f64::total_cmp);
                DVec3::from_array(a)
            };
            assert!(
                sorted(values).distance(sorted(d)) <= within * scale,
                "case {case}"
            );
        }
    }
}
