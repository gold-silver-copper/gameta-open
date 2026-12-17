//! What the shapes, `lift` and `Frustum` promise whoever builds with them:
//! tried over many seeded frames, sizes and places.

use glam::camera::rh::proj::directx::{orthographic, perspective_infinite_reverse};
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use mesh::check::{self, Fault};
use mesh::{Corner, Frustum, LIFT, THIN, Tri, aabb, across, cuboid, cylinder, degenerate, disc};
use mesh::{flat, lift, normal, ring, tris};
use seed::Rng;

/// Tries of each property.
const ROUNDS: usize = 60;

fn point(rng: &mut Rng, reach: f32) -> Vec3 {
    Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()) * reach
}

/// Any turn of space.
fn turn(rng: &mut Rng) -> Mat3 {
    let q = Quat::from_xyzw(rng.bipolar(), rng.bipolar(), rng.bipolar(), rng.bipolar());
    if q.length() < 0.1 {
        Mat3::IDENTITY
    } else {
        Mat3::from_quat(q.normalize())
    }
}

fn way(rng: &mut Rng) -> Vec3 {
    turn(rng) * Vec3::Y
}

fn near(a: Vec3, b: Vec3, by: f32) -> bool {
    (a - b).length() <= by
}

/// Whether a triangle is wound counter-clockwise seen from where each of
/// its corners' normals points.
fn wound(t: &Tri) -> bool {
    let n = normal(&t.map(|c| c.p));
    t.iter().all(|c| c.n.is_finite() && c.n.dot(n) > 0.0)
}

/// A shape that should be a solid: wound as its normals face, nothing
/// fighting, closed and outward, no back to be seen from anywhere.
fn assert_solid(what: &str, solid: &[Tri], rng: &mut Rng) {
    assert!(
        solid.iter().all(wound),
        "{what}: a face is wound against its normals"
    );
    assert_eq!(check::surface(solid), vec![], "{what}");
    assert_eq!(check::closed(solid), vec![], "{what}");
    assert_eq!(check::backs(solid, way(rng)), vec![], "{what}");
}

/// A cylinder's side and its two caps, less the faces with no area (a
/// cone's tip).
fn round_solid(base: Vec3, axis: Vec3, (r0, r1): (f32, f32), sides: usize) -> Vec<Tri> {
    cylinder(base, axis, (r0, r1), sides)
        .flat_map(tris)
        .chain(disc(base, -axis, r0, sides))
        .chain(disc(base + axis, axis, r1, sides))
        .filter(|t| !degenerate(t.map(|c| c.p)))
        .collect()
}

#[test]
fn every_shape_is_a_clean_solid_wound_outward_in_any_frame() {
    let mut rng = Rng::new(1);
    for round in 0..ROUNDS {
        let (centre, frame) = (point(&mut rng, 50.0), turn(&mut rng));
        let half = Vec3::new(
            rng.range(0.05, 5.0),
            rng.range(0.05, 5.0),
            rng.range(0.05, 5.0),
        );
        let solid: Vec<Tri> = cuboid(centre, half, frame)
            .into_iter()
            .flat_map(tris)
            .collect();
        assert_solid(&format!("box {round}"), &solid, &mut rng);

        let (a, b) = (point(&mut rng, 50.0), point(&mut rng, 50.0));
        if (a - b).abs().min_element() > 0.01 {
            let solid: Vec<Tri> = aabb(a, b).into_iter().flat_map(tris).collect();
            assert_solid(&format!("square box {round}"), &solid, &mut rng);
        }

        let axis = way(&mut rng) * rng.range(0.2, 6.0);
        // A frustum, and now and then a cone on its base or on its tip.
        let radii = match round % 5 {
            0 => (rng.range(0.05, 3.0), 0.0),
            1 => (0.0, rng.range(0.05, 3.0)),
            _ => (rng.range(0.05, 3.0), rng.range(0.05, 3.0)),
        };
        let sides = 3 + rng.below(22);
        let solid = round_solid(centre, axis, radii, sides);
        assert_solid(
            &format!("round {round}: {radii:?}, {sides} sides"),
            &solid,
            &mut rng,
        );
    }
}

#[test]
fn a_box_lists_its_faces_in_order_each_on_its_side() {
    let mut rng = Rng::new(2);
    for _ in 0..ROUNDS {
        let (centre, frame) = (point(&mut rng, 50.0), turn(&mut rng));
        // Sizes count as their magnitudes.
        let half = point(&mut rng, 4.0);
        let half = half.signum() * half.abs().max(Vec3::splat(0.1));
        let out = [
            frame.x_axis,
            -frame.x_axis,
            frame.y_axis,
            -frame.y_axis,
            frame.z_axis,
            -frame.z_axis,
        ];
        let faces = cuboid(centre, half, frame);
        for (face, out) in faces.iter().zip(out) {
            for c in face {
                assert!(
                    near(c.n, out, 1e-5),
                    "normal {} of the face toward {out}",
                    c.n
                );
                assert!((c.p - centre).dot(out) > 0.0);
                // Each corner is a corner of the box.
                let local = frame.transpose() * (c.p - centre);
                assert!(near(local.abs(), half.abs(), 1e-3), "{local} of {half}");
            }
            let [a, b, c, d] = face.map(|c| c.p);
            assert!(!degenerate([a, b, c]) && !degenerate([a, c, d]));
        }
        // A mirrored frame turns the box inside out: every face against
        // its normals, the solid holding less than nothing.
        let mirrored = Mat3::from_cols(-frame.x_axis, frame.y_axis, frame.z_axis);
        let solid: Vec<Tri> = cuboid(centre, half, mirrored)
            .into_iter()
            .flat_map(tris)
            .collect();
        let against = check::surface(&solid);
        assert_eq!(against.len(), 12);
        assert!(
            against
                .iter()
                .all(|f| matches!(f, Fault::AgainstNormals { .. }))
        );
        let volume = 8.0 * half.x * half.y * half.z;
        match check::closed(&solid).as_slice() {
            [Fault::InsideOut { volume: v, .. }] => {
                assert!(
                    (v + volume.abs()).abs() < 1e-3 * (1.0 + volume.abs()),
                    "{v} of {volume}"
                );
            }
            other => panic!("an inside-out box gave {other:?}"),
        }
    }
}

#[test]
fn a_square_box_reaches_from_corner_to_corner_whichever_is_given_first() {
    let mut rng = Rng::new(3);
    for _ in 0..ROUNDS {
        let (a, b) = (point(&mut rng, 80.0), point(&mut rng, 80.0));
        for faces in [aabb(a, b), aabb(b, a)] {
            let corners = || faces.iter().flatten().map(|c| c.p);
            let lo = corners().fold(Vec3::MAX, Vec3::min);
            let hi = corners().fold(Vec3::MIN, Vec3::max);
            assert!(near(lo, a.min(b), 1e-4) && near(hi, a.max(b), 1e-4));
            // Every corner is at one end or the other on each axis.
            assert!(corners().all(|p| near((p - lo).min(hi - p), Vec3::ZERO, 2e-4)));
        }
    }
}

#[test]
fn a_normal_is_the_way_a_polygon_winds_wherever_it_starts() {
    let mut rng = Rng::new(4);
    for round in 0..ROUNDS {
        // A convex polygon in some plane, near the origin and far from it.
        let (frame, corners) = (turn(&mut rng), 3 + rng.below(8));
        let centre = point(&mut rng, if round % 2 == 0 { 2.0 } else { 2_000.0 });
        let radius = rng.range(0.5, 5.0);
        let polygon: Vec<Vec3> = (0..corners)
            .map(|k| {
                let a = (k as f32 + rng.range(-0.3, 0.3)) / corners as f32 * std::f32::consts::TAU;
                centre + frame * Vec3::new(a.cos(), 0.0, -a.sin()) * radius
            })
            .collect();
        let n = normal(&polygon);
        assert!(near(n, frame.y_axis, 5e-3), "{n} of {}", frame.y_axis);
        assert!((n.length() - 1.0).abs() < 1e-5);
        let mut other = polygon.clone();
        other.rotate_left(1 + rng.below(corners - 1));
        assert!(near(normal(&other), n, 5e-3), "started at another corner");
        other.reverse();
        assert!(near(normal(&other), -n, 5e-3), "wound the other way");
    }
    // No area, no normal; and never a number that is none.
    let p = Vec3::new(1.0, 2.0, 3.0);
    for none in [
        &[][..],
        &[p],
        &[p, p * 2.0],
        &[p, p * 2.0, p * 3.0],
        &[p, p, p, p],
    ] {
        assert_eq!(normal(none), Vec3::ZERO, "{none:?}");
    }
    assert!(normal(&[p, Vec3::NAN, Vec3::X]).is_finite());
    assert!(normal(&[p, Vec3::INFINITY, Vec3::X]).is_finite());
}

#[test]
fn a_flat_face_carries_its_normal_and_a_quad_is_its_two_triangles() {
    let mut rng = Rng::new(5);
    for _ in 0..ROUNDS {
        let (o, frame) = (point(&mut rng, 30.0), turn(&mut rng));
        let (u, v) = (
            frame.x_axis * rng.range(0.1, 9.0),
            frame.z_axis * rng.range(0.1, 9.0),
        );
        let at = [o, o + u, o + u + v, o + v];
        let quad = flat(at);
        assert_eq!(quad.map(|c| c.p), at);
        assert!(
            quad.iter().all(|c| near(c.n, -frame.y_axis, 1e-3)),
            "x cross z is -y"
        );
        let [first, second] = tris(quad);
        assert!(wound(&first) && wound(&second));
        // The two halves share the diagonal and cover the quad between them.
        let area = |t: &Tri| {
            let [a, b, c] = t.map(|c| c.p);
            (b - a).cross(c - a).length() * 0.5
        };
        let whole = u.length() * v.length();
        assert!((area(&first) + area(&second) - whole).abs() < 1e-3 * (1.0 + whole));
        let shared = first.iter().filter(|c| second.contains(c)).count();
        assert_eq!(shared, 2);
        // A triangle too.
        let three = flat([o, o + u, o + v]);
        assert!(wound(&three) && three.iter().all(|c| near(c.n, -frame.y_axis, 1e-3)));
    }
}

#[test]
fn a_triangle_has_no_area_when_it_is_thinner_than_thin() {
    let mut rng = Rng::new(6);
    for _ in 0..ROUNDS {
        let (o, frame) = (point(&mut rng, 3.0), turn(&mut rng));
        let base = rng.range(0.05, 4.0);
        let along = rng.range(-1.0, 2.0) * base;
        let tall = |height: f32| {
            [
                o,
                o + frame.x_axis * base,
                o + frame.x_axis * along + frame.z_axis * height,
            ]
        };
        assert!(!degenerate(tall(rng.range(0.01, 4.0))));
        assert!(!degenerate(tall(THIN * 4.0)), "base {base}");
        assert!(degenerate(tall(THIN * 0.25)), "base {base}");
        assert!(degenerate(tall(0.0)), "corners in a line");
        let [a, b, c] = tall(1.0);
        assert!(degenerate([a, a, c]) && degenerate([a, b, b]) && degenerate([a, a, a]));
        assert!(degenerate([a, b, Vec3::NAN]) && degenerate([Vec3::INFINITY, b, c]));
    }
}

#[test]
fn a_lifted_decal_does_not_fight_its_surface_near_or_far() {
    let mut rng = Rng::new(7);
    for round in 0..ROUNDS {
        let far = [0.0, 1.0, 100.0, 1_000.0, 10_000.0, 50_000.0];
        let far = far.get(round % far.len()).copied().unwrap_or_default();
        let (n, centre) = (way(&mut rng), way(&mut rng) * far);
        let (u, v) = across(n);
        let on = [
            centre - u - v,
            centre + u - v,
            centre + u + v,
            centre - u + v,
        ];
        let surface = tris(on.map(|p| Corner { p, n }));
        // The normal's length does not matter.
        let long = n * rng.range(0.1, 10.0);
        let decal = tris(on.map(|p| Corner {
            p: lift(p, long),
            n,
        }));
        for p in on {
            let gap = (lift(p, long) - p).dot(n);
            assert!(gap > 0.5 * LIFT && gap < 1.0, "lifted {gap} m at {far} m");
        }
        let both = [surface, decal].concat();
        assert_eq!(check::surface(&both), vec![], "at {far} m");
        // Not lifted, it fights.
        let fights = check::surface(&[surface, surface].concat());
        assert!(
            fights.iter().any(|f| matches!(f, Fault::Overlap { .. })),
            "at {far} m"
        );
        // No way to lift: left where it is.
        assert_eq!(lift(centre, Vec3::ZERO), centre);
        assert_eq!(lift(centre, Vec3::NAN), centre);
    }
}

#[test]
fn across_gives_two_square_directions_turning_round_the_axis() {
    let mut rng = Rng::new(8);
    let special = mesh::AXES.into_iter().chain([
        Vec3::new(0.9, 0.0, 0.435_889_9),
        Vec3::new(0.899, 0.3, 0.3),
        Vec3::splat(1e-12),
        Vec3::splat(1e12),
    ]);
    let random: Vec<Vec3> = (0..ROUNDS)
        .map(|_| way(&mut rng) * rng.range(0.01, 100.0))
        .collect();
    for axis in special.into_iter().chain(random) {
        let (w, (u, v)) = (axis.normalize(), across(axis));
        assert!(
            (u.length() - 1.0).abs() < 1e-5 && (v.length() - 1.0).abs() < 1e-5,
            "{axis}"
        );
        assert!(
            u.dot(w).abs() < 1e-5 && v.dot(w).abs() < 1e-5 && u.dot(v).abs() < 1e-5,
            "{axis}"
        );
        assert!(
            near(u.cross(v), w, 1e-5),
            "{axis}: counter-clockwise seen from where it points"
        );
        // About the other way: the same first, the second turned round.
        assert_eq!(across(-axis), (u, -v), "{axis}");
    }
    assert_eq!(across(Vec3::Y), (Vec3::X, Vec3::NEG_Z));
    // No axis: upright, and never a number that is none.
    for none in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY, Vec3::splat(f32::MAX)] {
        assert_eq!(across(none), across(Vec3::Y), "{none}");
    }
}

#[test]
fn a_ring_goes_round_its_axis_and_the_same_points_serve_the_other_way() {
    let mut rng = Rng::new(9);
    for round in 0..ROUNDS {
        let (centre, axis) = (point(&mut rng, 1.0) * (round % 3) as f32, way(&mut rng));
        let (r, sides) = (rng.range(0.05, 8.0), round % 26);
        let points: Vec<Corner> = ring(centre, axis, r, sides).collect();
        // Never fewer than a triangle's.
        assert_eq!(points.len(), sides.max(3));
        assert!(near(
            points.first().map_or(Vec3::ZERO, |c| c.n),
            across(axis).0,
            1e-6
        ));
        for (k, c) in points.iter().enumerate() {
            assert!((c.n.length() - 1.0).abs() < 1e-5 && c.n.dot(axis).abs() < 1e-5);
            assert!(near(c.p, centre + c.n * r, 1e-5 * (1.0 + r)));
            let next = points
                .get((k + 1) % points.len())
                .map_or(Vec3::ZERO, |c| c.n);
            assert!(
                c.n.cross(next).dot(axis) > 0.0,
                "counter-clockwise seen from the axis"
            );
        }
        // About the other way: the same points, exactly, in the other order.
        let back: Vec<Corner> = ring(centre, -axis, r, sides).collect();
        for (k, c) in points.iter().enumerate() {
            let same = back.get((points.len() - k) % points.len());
            assert_eq!(
                same.map(|c| c.p),
                Some(c.p),
                "point {k} of {} about {axis}",
                points.len()
            );
        }
    }
}

#[test]
fn a_cap_meets_its_cylinder_corner_for_corner() {
    let mut rng = Rng::new(10);
    for round in 0..ROUNDS {
        let base = point(&mut rng, 1.0) * (round % 4) as f32 * 10.0;
        let axis = way(&mut rng) * rng.range(0.05, 9.0);
        let (r0, r1) = (rng.range(0.0, 4.0), rng.range(0.0, 4.0));
        let sides = 3 + round % 22;
        let side: Vec<_> = cylinder(base, axis, (r0, r1), sides).collect();
        assert_eq!(side.len(), sides);
        for (k, [a, b, c, d]) in side.iter().enumerate() {
            // Each face starts where the one before it ended.
            let before = side.get((k + sides - 1) % sides);
            assert_eq!(before.map(|q| (q[1].p, q[2].p)), Some((a.p, d.p)));
            // Smooth and outward, square to the slant from rim to rim.
            for (corner, slant) in [
                (a, d.p - a.p),
                (b, c.p - b.p),
                (c, c.p - b.p),
                (d, d.p - a.p),
            ] {
                let (n, from_base) = (corner.n, corner.p - base);
                assert!((n.length() - 1.0).abs() < 1e-5);
                assert!(
                    n.dot(slant).abs() < 1e-4 * slant.length().max(1.0),
                    "{}",
                    n.dot(slant)
                );
                let from_axis = from_base - axis * from_base.dot(axis) / axis.length_squared();
                assert!(n.dot(from_axis) >= -1e-4);
            }
        }
        // The caps, facing along the axis or against it: the same rim.
        for (centre, r, rim) in [(base, r0, 0), (base + axis, r1, 3)] {
            let rim: Vec<Vec3> = side
                .iter()
                .filter_map(|q| q.get(rim))
                .map(|c| c.p)
                .collect();
            let rim = |k: usize| rim.get(k % sides).copied();
            for (k, [middle, a, b]) in disc(centre, axis, r, sides).enumerate() {
                assert_eq!(
                    (middle.p, Some(a.p), Some(b.p)),
                    (centre, rim(k), rim(k + 1))
                );
                assert!(near(a.n, axis.normalize(), 1e-6) && a.n == b.n && a.n == middle.n);
            }
            for (k, [middle, a, b]) in disc(centre, -axis, r, sides).enumerate() {
                let (at, next) = (rim(sides - k), rim(2 * sides - k - 1));
                assert_eq!(
                    (middle.p, Some(a.p), Some(b.p)),
                    (centre, at, next),
                    "{sides} sides, face {k}"
                );
                assert!(near(a.n, -axis.normalize(), 1e-6));
            }
        }
    }
}

#[test]
fn a_shape_with_no_axis_no_size_or_no_sides_is_still_made_of_numbers() {
    let nothing = [Vec3::ZERO, Vec3::splat(1e-30)];
    for axis in nothing {
        for sides in [0, 1, 2, 3] {
            let side: Vec<_> = cylinder(Vec3::ONE, axis, (1.0, 0.0), sides).collect();
            let caps: Vec<_> = disc(Vec3::ONE, axis, 0.0, sides).collect();
            let rim: Vec<_> = ring(Vec3::ONE, axis, 0.0, sides).collect();
            assert_eq!((side.len(), caps.len(), rim.len()), (3, 3, 3));
            let corners = side
                .iter()
                .flatten()
                .chain(caps.iter().flatten())
                .chain(&rim);
            assert!(corners.clone().all(|c| c.p.is_finite() && c.n.is_finite()));
            // No axis is upright.
            assert!(caps.iter().flatten().all(|c| c.n == Vec3::Y));
        }
    }
    let flat_box = cuboid(Vec3::ONE, Vec3::ZERO, Mat3::ZERO);
    assert!(
        flat_box
            .iter()
            .flatten()
            .all(|c| c.p == Vec3::ONE && c.n == Vec3::ZERO)
    );
}

/// Where a view puts a point, in clip space.
fn clip(view_proj: Mat4, p: Vec3) -> Vec4 {
    view_proj * p.extend(1.0)
}

/// How far inside the sides of the view a point in clip space is
/// (negative: outside), and how far inside the near plane of reversed
/// depth; with how much of either is rounding.
fn inside(c: Vec4) -> (f32, f32, f32) {
    let sides = (c.w - c.x.abs()).min(c.w - c.y.abs());
    (sides, c.w - c.z, 1e-3 * (1.0 + c.abs().max_element()))
}

/// A camera somewhere, looking somewhere, and a shadow map's box.
fn views(rng: &mut Rng) -> [(Vec3, Mat4); 2] {
    let (eye, ahead, up) = (point(rng, 100.0), way(rng), way(rng));
    let up = if ahead.cross(up).length() < 0.1 {
        across(ahead).0
    } else {
        up
    };
    let view = look_to_mat4(eye, ahead, up);
    let lens = perspective_infinite_reverse(
        rng.range(0.3, 2.2),
        rng.range(0.5, 2.5),
        rng.range(0.05, 2.0),
    );
    let (w, h) = (rng.range(1.0, 60.0), rng.range(1.0, 60.0));
    let map = orthographic(-w, w, -h, h, 0.0, rng.range(10.0, 200.0));
    [(eye, lens * view), (eye, map * view)]
}

#[test]
fn a_view_sees_a_point_exactly_when_it_projects_into_it() {
    let mut rng = Rng::new(11);
    let (mut seen, mut unseen) = (0, 0);
    for _ in 0..ROUNDS {
        for (eye, view_proj) in views(&mut rng) {
            let (whole, sides) = (Frustum::new(view_proj), Frustum::sides(view_proj));
            for _ in 0..40 {
                let p = eye + point(&mut rng, 80.0);
                let (within, before, rounding) = inside(clip(view_proj, p));
                if within.abs() < rounding || before.abs() < rounding {
                    continue;
                }
                // The sides alone take what is nearer than the near plane too.
                assert_eq!(sides.sees_sphere(p, 0.0), within > 0.0, "{p} by the sides");
                assert_eq!(sides.sees_box(p, p), within > 0.0, "{p} by the sides");
                let sees = within > 0.0 && before > 0.0;
                assert_eq!(whole.sees_sphere(p, 0.0), sees, "{p}");
                assert_eq!(whole.sees_box(p, p), sees, "{p}");
                if sees {
                    seen += 1;
                    // Whatever holds a point in view is seen.
                    let (lo, hi) = (
                        p - point(&mut rng, 30.0).abs(),
                        p + point(&mut rng, 30.0).abs(),
                    );
                    assert!(whole.sees_box(lo, hi) && sides.sees_box(lo, hi));
                    let off = point(&mut rng, 30.0);
                    assert!(whole.sees_sphere(p + off, off.length() * 1.001 + 1e-3));
                } else {
                    unseen += 1;
                    // A sphere out of view stays out until it is big enough
                    // to reach in, and then stays in.
                    let reach = (0..12)
                        .map(|k| 0.01 * 4f32.powi(k))
                        .find(|r| whole.sees_sphere(p, *r));
                    assert!(reach.is_none_or(
                        |r| whole.sees_sphere(p, r * 2.0) && whole.sees_sphere(p, r * 100.0)
                    ));
                }
            }
        }
    }
    assert!(
        seen > 200 && unseen > 200,
        "{seen} seen, {unseen} not: the test tries both"
    );
}

#[test]
fn a_camera_does_not_see_what_is_behind_it() {
    let mut rng = Rng::new(12);
    for _ in 0..ROUNDS {
        let (eye, ahead) = (point(&mut rng, 100.0), way(&mut rng));
        let view = look_to_mat4(eye, ahead, across(ahead).0);
        let lens = perspective_infinite_reverse(rng.range(0.3, 2.2), rng.range(0.5, 2.5), 0.1);
        let frustum = Frustum::new(lens * view);
        let behind = eye - ahead * 10.0;
        assert!(!frustum.sees_sphere(behind, 5.0));
        assert!(!frustum.sees_box(behind - Vec3::splat(2.0), behind + Vec3::splat(2.0)));
        // No far plane: however far ahead.
        let far = eye + ahead * 90_000.0;
        assert!(
            frustum.sees_sphere(far, 1.0) && frustum.sees_box(far - Vec3::ONE, far + Vec3::ONE)
        );
        // And a view is the same view whenever it is made.
        assert_eq!(frustum, Frustum::new(lens * view));
        assert_ne!(frustum, Frustum::sides(lens * view));
    }
}

#[test]
fn a_view_that_is_no_view_culls_nothing_it_could_not_place() {
    // Nothing to bound it: everything is in.
    for f in [Frustum::new(Mat4::ZERO), Frustum::sides(Mat4::ZERO)] {
        assert!(
            f.sees_box(Vec3::splat(-1e9), Vec3::splat(-1e8))
                && f.sees_sphere(Vec3::splat(1e9), 0.0)
        );
    }
    // A view made of numbers that are none sees nothing (nothing is
    // drawn, rather than everything), and says so without panicking.
    for bad in [Mat4::NAN, Mat4::from_scale(Vec3::splat(f32::INFINITY))] {
        let f = Frustum::new(bad);
        assert!(!f.sees_box(Vec3::ZERO, Vec3::ONE) && !f.sees_sphere(Vec3::ZERO, 1.0));
        assert!(
            !f.sees_box(Vec3::splat(-1e9), Vec3::splat(1e9))
                && !f.sees_sphere(Vec3::ZERO, f32::MAX)
        );
    }
    // Nor does a view see what is nowhere.
    let f = Frustum::new(perspective_infinite_reverse(1.0, 1.0, 0.1));
    assert!(!f.sees_box(Vec3::NAN, Vec3::NAN) && !f.sees_sphere(Vec3::NAN, 1.0));
    assert!(!f.sees_sphere(Vec3::new(0.0, 0.0, -10.0), f32::NAN));
    // A box with its corners the wrong way round: seen when all of it is
    // in view, not seen when all of it is out (the view looks down -z).
    let ahead = Vec3::new(0.0, 0.0, -10.0);
    assert!(f.sees_box(ahead + Vec3::ONE, ahead - Vec3::ONE));
    assert!(!f.sees_box(Vec3::ONE - ahead, Vec3::NEG_ONE - ahead));
    assert!(!f.sees_box(Vec3::new(101.0, 1.0, -9.0), Vec3::new(99.0, -1.0, -11.0)));
}

/// An icosphere is a closed ball of unit radius: 20 faces split in four
/// each time, every point made once and on the sphere, every face wound
/// counter-clockwise seen from outside, every edge shared by two faces.
#[test]
fn an_icosphere_is_a_closed_ball_with_each_point_once() {
    for (detail, points, faces) in [(0, 12, 20), (1, 42, 80), (2, 162, 320)] {
        let (p, f) = mesh::icosphere(detail);
        assert_eq!((p.len(), f.len()), (points, faces), "detail {detail}");
        assert!(p.iter().all(|p| (p.length() - 1.0).abs() < 1e-5));
        let mut edges = std::collections::HashMap::new();
        for face in &f {
            let [a, b, c] = face.map(|k| p[k as usize]);
            assert!((b - a).cross(c - a).dot(a + b + c) > 0.0, "wound inward");
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                *edges.entry((face[from], face[to])).or_insert(0) += 1;
            }
        }
        // (Where it lies is what those who shape it stand on: its first
        // point and face are the icosahedron's, whatever the detail.)
        let t = (1.0 + 5f32.sqrt()) / 2.0;
        assert!((p[0] - Vec3::new(-1.0, t, 0.0).normalize()).length() < 1e-6);
        assert_eq!(f[0].first(), Some(&0));
        // (Each edge once each way: the two faces it lies between.)
        assert!(
            edges
                .iter()
                .all(|(&(a, b), &n)| n == 1 && edges.contains_key(&(b, a)))
        );
    }
}
