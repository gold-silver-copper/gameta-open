//! What the solver takes and refuses, and what its parts say about themselves: errors, ids,
//! shapes and their mass, filters, the ground trait, and the accessors of joints and beams.

mod common;

use std::f64::consts::PI;

use common::*;
use xpbd::*;

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

/// Whether the call was refused for `what` being out of range at `value`.
fn out_of_range<T>(result: Result<T, Error>, what: &str, value: f64) -> bool {
    matches!(result.err(), Some(Error::OutOfRange(named, v)) if named == what && (v == value || v.is_nan() && value.is_nan()))
}

/// Whether the call was refused for `what` not being finite.
fn not_finite<T>(result: Result<T, Error>, what: &str) -> bool {
    matches!(result.err(), Some(Error::NotFinite(named)) if named == what)
}

fn refused<T>(result: Result<T, Error>, error: Error) -> bool {
    result.err() == Some(error)
}

fn spec() -> BeamSpec {
    BeamSpec {
        stiffness: 1.0e4,
        damping: 10.0,
        yield_force: INF,
        break_strain: INF,
    }
}

fn drive(stiffness: f64, damping: f64, max_force: f64) -> Option<Drive> {
    Some(Drive {
        stiffness,
        damping,
        max_force,
    })
}

#[test]
fn bodies_and_shapes_with_bad_numbers_are_refused_with_the_number() -> Result<(), Error> {
    let at = DVec3::ZERO;
    for (mass, bad) in [(0.0, false), (-2.0, false), (NAN, true), (INF, true)] {
        for result in [
            Body::particle(at, mass),
            Body::dynamic(at, DQuat::IDENTITY, mass, DVec3::ONE),
        ] {
            if bad {
                assert!(not_finite(result, "mass"), "{}", line!());
            } else {
                assert!(out_of_range(result, "mass", mass), "{}", line!());
            }
        }
    }
    let with_inertia = |inertia| Body::dynamic(at, DQuat::IDENTITY, 1.0, inertia);
    assert!(
        out_of_range(with_inertia(DVec3::new(1.0, 0.0, 1.0)), "inertia", 0.0),
        "{}",
        line!()
    );
    assert!(
        out_of_range(with_inertia(DVec3::new(1.0, 1.0, -3.0)), "inertia", -3.0),
        "{}",
        line!()
    );
    assert!(
        not_finite(with_inertia(DVec3::new(1.0, INF, 1.0)), "inertia"),
        "{}",
        line!()
    );
    assert!(with_inertia(DVec3::new(NAN, 1.0, 1.0)).is_err());

    let solid =
        |shape, density| Body::solid(at, DQuat::IDENTITY, Collider::new(shape, rubber()), density);
    let sphere = |radius| Shape::Sphere { radius };
    let capsule = |half_height, radius| Shape::Capsule {
        half_height,
        radius,
    };
    assert!(
        out_of_range(solid(sphere(0.5), 0.0), "density", 0.0),
        "{}",
        line!()
    );
    assert!(
        not_finite(solid(sphere(0.5), NAN), "density"),
        "{}",
        line!()
    );
    assert!(
        out_of_range(solid(sphere(0.0), 1.0), "sphere radius", 0.0),
        "{}",
        line!()
    );
    assert!(
        out_of_range(solid(sphere(-1.0), 1.0), "sphere radius", -1.0),
        "{}",
        line!()
    );
    assert!(
        not_finite(solid(sphere(INF), 1.0), "sphere radius"),
        "{}",
        line!()
    );
    assert!(
        out_of_range(solid(capsule(1.0, 0.0), 1.0), "capsule radius", 0.0),
        "{}",
        line!()
    );
    assert!(
        not_finite(solid(capsule(1.0, NAN), 1.0), "capsule radius"),
        "{}",
        line!()
    );
    assert!(
        not_finite(solid(capsule(INF, 1.0), 1.0), "capsule half height"),
        "{}",
        line!()
    );
    // A capsule's segment has a length or none, never less than none.
    assert!(
        out_of_range(solid(capsule(-0.2, 0.5), 1.0), "capsule half height", -0.2),
        "{}",
        line!()
    );
    assert!(
        out_of_range(solid(capsule(-1.0, 0.5), 1.0), "capsule half height", -1.0),
        "{}",
        line!()
    );
    assert!(solid(capsule(0.0, 0.5), 1.0).is_ok());

    // What a body is given after it is made is checked when it is added.
    let mut sim = game();
    let free = || Body::dynamic(at, DQuat::IDENTITY, 1.0, DVec3::ONE);
    assert!(
        not_finite(
            sim.add_body(Body::fixed(DVec3::new(0.0, NAN, 0.0), DQuat::IDENTITY)),
            "position",
        ),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.add_body(free()?.with_velocity(DVec3::new(INF, 0.0, 0.0))),
            "velocity",
        ),
        "{}",
        line!()
    );
    let mut spinning = free()?;
    spinning.angular_velocity.z = NAN;
    assert!(
        not_finite(sim.add_body(spinning), "angular velocity"),
        "{}",
        line!()
    );
    for rotation in [
        DQuat::from_xyzw(0.0, 0.0, 0.0, 2.0),
        DQuat::from_xyzw(NAN, 0.0, 0.0, 1.0),
    ] {
        let mut turned = free()?;
        turned.rotation = rotation;
        assert!(not_finite(sim.add_body(turned), "rotation"), "{}", line!());
    }
    let mut collider = Collider::new(sphere(0.5), rubber());
    collider.offset.x = NAN;
    assert!(
        not_finite(
            sim.add_body(free()?.with_collider(collider)),
            "collider offset",
        ),
        "{}",
        line!()
    );
    let flat = Collider::new(sphere(-0.5), rubber());
    assert!(
        out_of_range(
            sim.add_body(free()?.with_collider(flat)),
            "sphere radius",
            -0.5,
        ),
        "{}",
        line!()
    );
    assert_eq!(sim.bodies().count(), 1, "nothing refused was added");

    // A rotation that is only not unit length is made so.
    let stretched = Body::fixed(at, DQuat::from_xyzw(0.0, 0.0, 0.0, 5.0));
    assert_eq!(stretched.rotation, DQuat::IDENTITY);
    Ok(())
}

#[test]
fn a_hull_needs_four_to_sixty_four_finite_points_not_in_one_plane() {
    let square = [DVec3::ZERO, DVec3::X, DVec3::Z, DVec3::X + DVec3::Z];
    let line: Vec<DVec3> = (0..6).map(|k| DVec3::splat(k as f64)).collect();
    for flat in [
        &[][..],
        &square[..3],
        &square[..],
        &line[..],
        &[DVec3::ONE; 9][..],
    ] {
        assert_eq!(Hull::new(flat).err(), Some(Error::FlatHull), "{flat:?}");
        assert_eq!(Shape::hull(flat).err(), Some(Error::FlatHull));
    }
    let mut points = square.to_vec();
    points.push(DVec3::new(0.0, NAN, 0.0));
    assert_eq!(
        Hull::new(&points).err(),
        Some(Error::NotFinite("hull point"))
    );
    assert_eq!(
        Shape::cuboid(DVec3::new(1.0, INF, 1.0)).err(),
        Some(Error::NotFinite("hull point"))
    );
    assert_eq!(
        Shape::cuboid(DVec3::new(1.0, 0.0, 1.0)).err(),
        Some(Error::FlatHull)
    );

    // Points all round a ball are all corners: 64 make a hull, 65 are too many, and the same
    // point given again and again counts once.
    let mut seq = Seq(20);
    let mut round: Vec<DVec3> = (0..Hull::MAX_POINTS).map(|_| seq.dir()).collect();
    let mut repeated = round.clone();
    repeated.extend(round.clone());
    for points in [&round, &repeated] {
        let hull = Hull::new(points).map(|h| h.points().len());
        assert_eq!(hull, Ok(Hull::MAX_POINTS));
    }
    round.push(seq.dir());
    assert_eq!(Hull::new(&round).err(), Some(Error::TooManyPoints(65)));
}

#[test]
fn points_within_a_hulls_faces_and_along_its_edges_are_not_corners() -> Result<(), Error> {
    // A box given as a mesh would be: every face a 5 x 5 grid of points.
    let grid = [-1.0, -0.5, 0.0, 0.5, 1.0];
    let mut points = Vec::new();
    for x in grid {
        for y in grid {
            for z in grid {
                if DVec3::new(x, y, z).abs().max_element() == 1.0 {
                    points.push(DVec3::new(x, y * 2.0, z * 3.0));
                }
            }
        }
    }
    assert_eq!(points.len(), 98);
    let mut seq = Seq(26);
    let mut box_and_more: Vec<DVec3> = points
        .iter()
        .copied()
        .filter(|p| (p.abs() - DVec3::new(1.0, 2.0, 3.0)).abs().max_element() == 0.0)
        .collect();
    assert_eq!(box_and_more.len(), 8);
    box_and_more.extend((0..50).map(|k| points[(k * 7 + seq.below(3)) % 98]));
    let hull = Hull::new(&box_and_more)?;
    assert_eq!(hull.points().len(), 8, "only the box's corners are corners");
    assert_eq!(hull.faces().count(), 6);
    assert!(hull.faces().all(|(_, face)| face.len() == 4));
    Ok(())
}

#[test]
fn a_hull_is_the_convex_shell_of_its_points_each_face_wound_outward() -> Result<(), Error> {
    let mut seq = Seq(21);
    for case in 0..120 {
        let scale = 10f64.powf(seq.range(-2.0, 2.0));
        let centre = seq.point(scale);
        let mut cloud: Vec<DVec3> = (0..4 + seq.below(20))
            .map(|_| centre + seq.point(scale))
            .collect();
        if case % 3 == 0 {
            // A box with points inside it and on its faces.
            cloud = (0..8)
                .map(|i| {
                    centre
                        + scale * DVec3::new((i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64)
                })
                .chain(
                    cloud
                        .iter()
                        .map(|p| centre + ((*p - centre) / scale).abs().fract() * scale),
                )
                .collect();
        }
        let hull = Hull::new(&cloud)?;
        let corners = hull.points();
        let tolerance = 1e-4 * (scale + centre.abs().max_element());
        assert!(
            corners
                .iter()
                .all(|c| cloud.iter().any(|p| p.distance(*c) <= tolerance)),
            "case {case}: a corner that was no point"
        );
        let mut edges = 0;
        for (normal, face) in hull.faces() {
            assert!(
                (normal.length() - 1.0).abs() < 1e-9 && face.len() >= 3,
                "case {case}"
            );
            let at = |k: usize| corners[face[k % face.len()] as usize];
            let offset = normal.dot(at(0));
            // Every point given is on the inner side of every face, the face's own corners on it.
            assert!(
                cloud.iter().all(|p| normal.dot(*p) - offset <= tolerance),
                "case {case}"
            );
            for k in 0..face.len() {
                assert!(
                    (normal.dot(at(k)) - offset).abs() <= tolerance,
                    "case {case}"
                );
                let wound = (at(k + 1) - at(k)).cross(at(k + 2) - at(k + 1)).dot(normal);
                assert!(wound > -tolerance * scale, "case {case}: clockwise at {k}");
            }
            edges += face.len();
        }
        // Euler: corners - edges + faces = 2, each edge shared by two faces.
        let faces = hull.faces().count();
        assert_eq!(2 * corners.len() + 2 * faces, edges + 4, "case {case}");
        if case % 3 == 0 {
            assert_eq!((corners.len(), faces), (8, 6), "case {case}: a box");
        }
        let farthest = corners.iter().map(|c| c.length()).fold(0.0, f64::max);
        let shape = Shape::Hull(std::sync::Arc::new(hull));
        assert_eq!(shape.bounding_radius(), farthest);
    }
    assert_eq!(Shape::Sphere { radius: 0.3 }.bounding_radius(), 0.3);
    let capsule = Shape::Capsule {
        half_height: 0.5,
        radius: 0.3,
    };
    assert_eq!(capsule.bounding_radius(), 0.8);
    assert_eq!(
        Shape::cuboid(DVec3::new(3.0, 4.0, 12.0))?.bounding_radius(),
        13.0
    );
    Ok(())
}

/// The mass, and the moments about the axis and across it, of a capsule of density 1, summed
/// over thin slices along its axis.
fn capsule_by_slices(half_height: f64, radius: f64) -> (f64, f64, f64) {
    let slices = 200_000;
    let top = half_height + radius;
    let dy = 2.0 * top / slices as f64;
    let (mut mass, mut along, mut across) = (0.0, 0.0, 0.0);
    for k in 0..slices {
        let y = -top + (k as f64 + 0.5) * dy;
        let beyond = (y.abs() - half_height).max(0.0);
        let r2 = radius * radius - beyond * beyond;
        let disc = PI * r2 * dy;
        mass += disc;
        along += disc * r2 / 2.0;
        across += disc * (r2 / 4.0 + y * y);
    }
    (mass, along, across)
}

#[test]
fn a_solid_body_has_the_mass_centre_and_moments_of_its_shape() -> Result<(), Error> {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1e-12);
    let sorted = |v: DVec3| {
        let mut a = v.to_array();
        a.sort_by(f64::total_cmp);
        a
    };
    let mut seq = Seq(22);
    for case in 0..60 {
        let (at, turn, density) = (seq.point(5.0), seq.turn(), seq.range(100.0, 3000.0));
        let solid = |shape: Shape| Body::solid(at, turn, Collider::new(shape, rubber()), density);

        let r = seq.range(0.05, 2.0);
        let ball = solid(Shape::Sphere { radius: r })?;
        let mass = density * 4.0 / 3.0 * PI * r.powi(3);
        assert!(
            near(ball.mass(), mass) && ball.position == at,
            "case {case}"
        );
        assert!(
            ball.inertia()
                .to_array()
                .iter()
                .all(|i| near(*i, 0.4 * mass * r * r))
        );

        let half_height = seq.range(0.0, 2.0);
        let capsule = solid(Shape::Capsule {
            half_height,
            radius: r,
        })?;
        let (m, along, across) = capsule_by_slices(half_height, r);
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b;
        assert!(
            close(capsule.mass(), m * density),
            "case {case}: {}",
            capsule.mass()
        );
        let i = capsule.inertia();
        assert!(
            close(i.y, along * density) && close(i.x, across * density) && i.x == i.z,
            "case {case}: {i}"
        );

        // A box, built off-centre: the body sits at its centre of mass, its frame along its
        // principal axes, and its collider is placed back where the points were given.
        let half = DVec3::new(
            seq.range(0.1, 2.0),
            seq.range(0.1, 2.0),
            seq.range(0.1, 2.0),
        );
        let off = seq.point(3.0);
        let corners: Vec<DVec3> = (0..8)
            .map(|i| {
                off + half
                    * DVec3::new(
                        (i & 1) as f64 * 2.0 - 1.0,
                        (i >> 1 & 1) as f64 * 2.0 - 1.0,
                        (i >> 2) as f64 * 2.0 - 1.0,
                    )
            })
            .collect();
        let boxed = solid(Shape::hull(&corners)?)?;
        let mass = density * 8.0 * half.x * half.y * half.z;
        assert!((boxed.mass() - mass).abs() < 1e-9 * mass, "case {case}");
        assert!(
            boxed.position.distance(at + turn * off) < 1e-9,
            "case {case}"
        );
        let h2 = half * half;
        let expected = DVec3::new(h2.y + h2.z, h2.x + h2.z, h2.x + h2.y) * (mass / 3.0);
        for (found, expected) in sorted(boxed.inertia()).iter().zip(sorted(expected)) {
            assert!(
                (found - expected).abs() < 1e-6 * expected,
                "case {case}: {found} for {expected}"
            );
        }
        let Some(collider) = &boxed.collider else {
            panic!("a solid keeps its collider");
        };
        assert!(
            boxed.world_point(collider.offset).distance(at) < 1e-9,
            "case {case}"
        );
        let placed = boxed.rotation * collider.rotation;
        assert!(placed.dot(turn).abs() > 1.0 - 1e-9, "case {case}");
        // Each principal axis is one of the box's own (they are all different lengths).
        let spread = sorted(half);
        if spread[1] - spread[0] > 0.2 && spread[2] - spread[1] > 0.2 {
            for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
                let in_box = collider.rotation * axis;
                assert!(
                    in_box.abs().max_element() > 1.0 - 1e-6,
                    "case {case}: {in_box}"
                );
            }
        }
    }
    // A pyramid on three axes: a sixth of the box's volume, centred on the mean of its corners.
    let corner = [DVec3::ZERO, DVec3::X * 3.0, DVec3::Y * 2.0, DVec3::Z];
    let pyramid = Body::solid(
        DVec3::ZERO,
        DQuat::IDENTITY,
        Collider::new(Shape::hull(&corner)?, rubber()),
        600.0,
    )?;
    assert!(
        near(pyramid.mass(), 600.0)
            && pyramid.position.distance(DVec3::new(0.75, 0.5, 0.25)) < 1e-12
    );
    Ok(())
}

#[test]
fn a_body_says_how_it_moves() -> Result<(), Error> {
    let mut seq = Seq(23);
    let fixed = Body::fixed(seq.point(3.0), seq.turn()).with_velocity(DVec3::X);
    assert!(!fixed.is_dynamic() && fixed.mass() == INF && fixed.inertia() == DVec3::INFINITY);
    assert_eq!(fixed.kinetic_energy(), 0.0);
    let mut node = Body::particle(seq.point(3.0), 2.5)?.with_velocity(DVec3::new(3.0, 4.0, 0.0));
    node.angular_velocity = DVec3::Y * 100.0;
    assert!(node.is_dynamic() && node.mass() == 2.5 && node.inertia() == DVec3::INFINITY);
    assert!(
        (node.kinetic_energy() - 0.5 * 2.5 * 25.0).abs() < 1e-12,
        "a node has no spin to store"
    );
    assert!(node.collider.is_none());

    for _ in 0..50 {
        let inertia = DVec3::new(
            seq.range(0.1, 3.0),
            seq.range(0.1, 3.0),
            seq.range(0.1, 3.0),
        );
        let mut body = Body::dynamic(seq.point(3.0), seq.turn(), 4.0, inertia)?;
        assert!(body.inertia().distance(inertia) < 1e-12 && (body.mass() - 4.0).abs() < 1e-12);
        body.velocity = seq.point(5.0);
        // A spin given in the body's own frame, where the moments are.
        let spin = seq.point(5.0);
        body.angular_velocity = body.rotation * spin;
        let energy =
            0.5 * (4.0 * body.velocity.length_squared() + (inertia * spin * spin).element_sum());
        assert!((body.kinetic_energy() - energy).abs() < 1e-9 * energy);
        // Points go to the world and back, and a point's velocity is the body's plus its swing.
        let local = seq.point(2.0);
        let world = body.world_point(local);
        assert!(body.local_point(world).distance(local) < 1e-12);
        assert!((world.distance(body.position) - local.length()).abs() < 1e-12);
        assert_eq!(body.world_point(DVec3::ZERO), body.position);
        let swing = body.angular_velocity.cross(world - body.position);
        assert!(body.point_velocity(world).distance(body.velocity + swing) < 1e-12);
    }
    Ok(())
}

#[test]
fn colliders_touch_when_each_is_in_the_others_mask_and_they_share_no_group() {
    let filter = |layer, mask, group| Filter { layer, mask, group };
    let cases = [
        (Filter::ALL, Filter::ALL, true),
        (filter(1, 2, 0), filter(2, 1, 0), true),
        (filter(1, 2, 0), filter(2, 4, 0), false), // b does not look for a
        (filter(1, 4, 0), filter(2, 1, 0), false), // a does not look for b
        (filter(0, u32::MAX, 0), Filter::ALL, false), // on no layer
        (filter(1, 1, 7), filter(1, 1, 7), false), // one vehicle's own parts
        (filter(1, 1, 7), filter(1, 1, 8), true),
        (filter(1, 1, 7), filter(1, 1, 0), true),
        (filter(3, 3, 0), filter(3, 3, 0), true), // no group is not a shared group
    ];
    for (a, b, touch) in cases {
        assert_eq!(a.allows(&b), touch, "{a:?} {b:?}");
        assert_eq!(b.allows(&a), touch, "{b:?} {a:?}");
    }
    let collider = Collider::new(Shape::Sphere { radius: 1.0 }, rubber());
    assert!(collider.filter == Filter::ALL && collider.give.is_none());
    assert!(collider.offset == DVec3::ZERO && collider.rotation == DQuat::IDENTITY);
    let give = Give {
        stiffness: 5.0,
        damping: 1.0,
    };
    let collider = collider.with_filter(filter(1, 1, 7)).with_give(give);
    assert!(collider.filter == filter(1, 1, 7) && collider.give == Some(give));
    assert_eq!(collider.material, rubber());
}

/// A ground that gives only its heights is given a normal by default, from three of them: on
/// rolling hills within 0.005 rad of the hills' own, at the hills' own height, over 500 points.
#[test]
fn a_ground_of_heights_alone_gets_its_normal_from_three() {
    struct Heights;
    impl Terrain for Heights {
        fn height(&self, at: DVec3) -> f64 {
            Hills.height(at)
        }
        fn material(&self, at: DVec3) -> Material {
            Hills.material(at)
        }
    }
    let mut seq = Seq(29);
    for _ in 0..500 {
        let at = DVec3::new(
            seq.range(-30.0, 30.0),
            seq.range(-1.0, 1.0),
            seq.range(-30.0, 30.0),
        );
        let ((h, n), (exact_h, exact_n)) = (Heights.sample(at), Hills.sample(at));
        assert!(h == exact_h && (n.length() - 1.0).abs() < 1e-12, "at {at}");
        assert!(
            n.angle_between(exact_n) < 0.005,
            "at {at}: {n} against {exact_n}"
        );
    }
}

#[test]
fn a_plane_is_a_ground_and_gives_its_own_height_and_normal() {
    let mut seq = Seq(24);
    for _ in 0..100 {
        let (point, slope) = (seq.point(10.0), seq.range(-1.2, 1.2));
        let plane = Plane::tilted(point, slope, rubber());
        assert!((plane.normal.length() - 1.0).abs() < 1e-12);
        assert!((plane.height(point) - point.y).abs() < 1e-12);
        let (x, z) = (seq.range(-20.0, 20.0), seq.range(-20.0, 20.0));
        let at = |x: f64, z: f64| DVec3::new(x, 0.0, z);
        // Downhill towards +x, the same along z, and every point of it on the plane.
        let fall = plane.height(at(x, z)) - plane.height(at(x + 1.0, z + 3.0));
        assert!((fall - slope.tan()).abs() < 1e-9);
        let on = DVec3::new(x, plane.height(at(x, z)), z);
        assert!((on - point).dot(plane.normal).abs() < 1e-9);
        assert_eq!(plane.sample(at(x, z)).1, plane.normal);
        assert_eq!(plane.material(at(x, z)), rubber());
        // One level: how high the point asked about is makes no difference.
        assert_eq!(
            plane.height(DVec3::new(x, -1e3, z)),
            plane.height(DVec3::new(x, 1e3, z))
        );
        // Asked for both at once, it gives the height and its own normal:
        // the height worked out here by hand from the slope.
        let (height, normal) = plane.sample(at(x, z));
        let by_hand = point.y - slope.tan() * (x - point.x);
        assert!(
            (height - by_hand).abs() < 1e-9 && normal == DVec3::new(slope.sin(), slope.cos(), 0.0)
        );
    }
    // A wall has no height above a point: its own, rather than a division by nothing.
    let wall = Plane {
        point: DVec3::new(1.0, 2.0, 3.0),
        normal: DVec3::X,
        material: rubber(),
    };
    assert_eq!(wall.height(DVec3::new(50.0, 0.0, -50.0)), 2.0);
}

#[test]
fn every_error_says_what_was_wrong_with_the_value_it_refused() {
    let errors = [
        (Error::NotFinite("mass"), "mass"),
        (Error::OutOfRange("substeps", 1001.0), "substeps"),
        (Error::OutOfRange("substeps", 1001.0), "1001"),
        (Error::UnknownId, "no such"),
        (Error::SameBody, "itself"),
        (Error::FlatHull, "plane"),
        (Error::ParticleCannotTurn(BodyId::WORLD), "particle"),
        (Error::PlasticBall, "ball"),
        (Error::TooManyPoints(65), "65"),
        (Error::TooManyPoints(65), "64"),
        (Error::NoRoom, "no room"),
    ];
    let mut said = Vec::new();
    for (error, word) in errors {
        let text = error.to_string();
        assert!(text.contains(word), "{text:?} lacks {word:?}");
        let as_error: &dyn std::error::Error = &error;
        assert!(as_error.source().is_none());
        said.push(text);
    }
    said.sort();
    said.dedup();
    assert_eq!(said.len(), 9, "one message for each kind of error");
}

#[test]
fn ids_name_what_was_added_until_it_is_removed_and_the_world_stays() -> Result<(), Error> {
    let mut sim = game();
    assert_eq!(
        sim.bodies().map(|(id, _)| id).collect::<Vec<_>>(),
        [BodyId::WORLD]
    );
    let world = sim.body(BodyId::WORLD).cloned();
    assert!(world.is_some_and(|w| !w.is_dynamic() && w.position == DVec3::ZERO));
    assert!(sim.body_mut(BodyId::WORLD).is_none() && sim.remove_body(BodyId::WORLD).is_none());
    assert!(
        refused(
            sim.apply_force(BodyId::WORLD, DVec3::X, DVec3::ZERO),
            Error::UnknownId,
        ),
        "{}",
        line!()
    );

    let a = sim.add_body(Body::dynamic(DVec3::X, DQuat::IDENTITY, 1.0, DVec3::ONE)?)?;
    let b = sim.add_body(Body::dynamic(DVec3::Y, DQuat::IDENTITY, 2.0, DVec3::ONE)?)?;
    let c = sim.add_body(Body::particle(DVec3::Z, 3.0)?)?;
    let hinge = sim.add_joint(a, b, DVec3::ZERO, DQuat::IDENTITY, JointKind::hinge())?;
    let weld = sim.add_joint(
        BodyId::WORLD,
        b,
        DVec3::ZERO,
        DQuat::IDENTITY,
        JointKind::Fixed,
    )?;
    let ab = sim.add_beam(a, b, DVec3::X, DVec3::Y, spec())?;
    let bc = sim.add_beam(b, c, DVec3::Y, DVec3::Z, spec())?;
    assert_eq!(
        sim.bodies().map(|(id, _)| id).collect::<Vec<_>>(),
        [BodyId::WORLD, a, b, c]
    );
    assert_eq!(
        sim.joints().map(|(id, _)| id).collect::<Vec<_>>(),
        [hinge, weld]
    );
    assert_eq!(sim.beams().map(|(id, _)| id).collect::<Vec<_>>(), [ab, bc]);
    assert_eq!(sim.body(b).map(Body::mass), Some(2.0));

    // Removing a body takes its joints and beams with it, and only those.
    assert_eq!(sim.remove_body(a).map(|body| body.mass()), Some(1.0));
    assert!(sim.body(a).is_none() && sim.body_mut(a).is_none() && sim.remove_body(a).is_none());
    assert!(sim.joint(hinge).is_none() && sim.beam(ab).is_none());
    assert!(sim.joint_coordinate(hinge).is_none());
    assert!(sim.joint(weld).is_some() && sim.beam(bc).is_some());
    assert!(
        refused(sim.apply_torque(a, DVec3::X), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(sim.set_joint_collide(hinge, true), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(sim.set_beam_spec(ab, spec()), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(sim.beam_stiffness_limit(a, b, DT), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(
            sim.add_beam(a, b, DVec3::X, DVec3::Y, spec()),
            Error::UnknownId,
        ),
        "{}",
        line!()
    );
    assert!(
        refused(
            sim.add_joint(b, a, DVec3::ZERO, DQuat::IDENTITY, JointKind::ball()),
            Error::UnknownId,
        ),
        "{}",
        line!()
    );

    // What takes the freed places gets ids of its own: the old ones still name nothing.
    let d = sim.add_body(Body::particle(DVec3::NEG_X, 4.0)?)?;
    let rope = sim.add_beam(d, c, DVec3::NEG_X, DVec3::Z, spec())?;
    let pin = sim.add_joint(d, c, DVec3::ZERO, DQuat::IDENTITY, JointKind::ball())?;
    assert!(d != a && rope != ab && pin != hinge);
    assert!(sim.body(a).is_none() && sim.beam(ab).is_none() && sim.joint(hinge).is_none());
    assert_eq!(sim.body(d).map(Body::mass), Some(4.0));
    assert_eq!(sim.bodies().count(), 4);
    assert_eq!(sim.remove_joint(pin).map(|j| j.bodies()), Some((d, c)));
    assert_eq!(sim.remove_beam(rope).map(|b| b.bodies()), Some((d, c)));
    assert!(sim.remove_joint(pin).is_none() && sim.remove_beam(rope).is_none());
    run(&mut sim, None, DT, 3)?;
    assert!(sound(&sim));
    Ok(())
}

#[test]
fn joints_with_bad_numbers_or_nothing_to_turn_are_refused() -> Result<(), Error> {
    let mut sim = game();
    let rigid = sim.add_body(Body::dynamic(DVec3::Y, DQuat::IDENTITY, 1.0, DVec3::ONE)?)?;
    let other = sim.add_body(Body::dynamic(DVec3::X, DQuat::IDENTITY, 1.0, DVec3::ONE)?)?;
    let node = sim.add_body(Body::particle(DVec3::Z, 1.0)?)?;
    let (at, frame) = (DVec3::ZERO, DQuat::IDENTITY);
    assert!(
        not_finite(
            sim.add_joint(
                rigid,
                other,
                DVec3::new(NAN, 0.0, 0.0),
                frame,
                JointKind::Fixed,
            ),
            "joint anchor",
        ),
        "{}",
        line!()
    );
    for bad in [
        DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0),
        DQuat::from_xyzw(0.0, INF, 0.0, 1.0),
    ] {
        assert!(
            not_finite(
                sim.add_joint(rigid, other, at, bad, JointKind::Fixed),
                "joint frame",
            ),
            "{}",
            line!()
        );
    }
    assert!(
        refused(
            sim.add_joint(rigid, rigid, at, frame, JointKind::Fixed),
            Error::SameBody,
        ),
        "{}",
        line!()
    );

    let hinge = |limits, drive, target, target_speed| JointKind::Hinge {
        limits,
        drive,
        target,
        target_speed,
    };
    let slider = |limits, drive, target, target_speed| JointKind::Prismatic {
        limits,
        drive,
        target,
        target_speed,
    };
    let ball = |swing, twist, drive, target| JointKind::Ball {
        swing,
        twist,
        drive,
        target,
    };
    let good = sim.add_joint(rigid, other, at, frame, JointKind::hinge())?;
    let mut check = |kind: JointKind, expect: &dyn Fn(Result<(), Error>)| {
        expect(sim.add_joint(rigid, other, at, frame, kind).map(|_| ()));
        expect(sim.set_joint_kind(good, kind));
        assert_eq!(sim.joint(good).map(Joint::kind), Some(JointKind::hinge()));
    };
    for make in [hinge, slider] {
        check(make(Some((1.0, 0.5)), None, 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "joint limits", -0.5), "{}", line!())
        });
        check(make(Some((NAN, 1.0)), None, 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "joint limits", NAN), "{}", line!())
        });
        check(make(Some((INF, INF)), None, 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "joint limits", NAN), "{}", line!())
        });
        check(make(Some((-INF, -INF)), None, 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "joint limits", NAN), "{}", line!())
        });
        check(make(None, drive(-1.0, 1.0, 1.0), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive stiffness", -1.0), "{}", line!())
        });
        check(make(None, drive(NAN, 1.0, 1.0), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive stiffness", NAN), "{}", line!())
        });
        check(make(None, drive(1.0, -1.0, 1.0), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive damping", -1.0), "{}", line!())
        });
        check(make(None, drive(1.0, INF, 1.0), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive damping", INF), "{}", line!())
        });
        check(make(None, drive(1.0, 1.0, -1.0), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive max force", -1.0), "{}", line!())
        });
        check(make(None, drive(1.0, 1.0, NAN), 0.0, 0.0), &|r| {
            assert!(out_of_range(r, "drive max force", NAN), "{}", line!())
        });
        check(make(None, None, NAN, 0.0), &|r| {
            assert!(not_finite(r, "drive target"), "{}", line!())
        });
        check(make(None, None, 0.0, INF), &|r| {
            assert!(not_finite(r, "drive target speed"), "{}", line!())
        });
    }
    check(ball(Some(-0.1), None, None, frame), &|r| {
        assert!(out_of_range(r, "swing limit", -0.1), "{}", line!())
    });
    check(ball(Some(NAN), None, None, frame), &|r| {
        assert!(out_of_range(r, "swing limit", NAN), "{}", line!())
    });
    check(ball(None, Some((0.5, -0.5)), None, frame), &|r| {
        assert!(out_of_range(r, "twist limits", -1.0), "{}", line!())
    });
    check(ball(None, None, drive(1.0, NAN, 1.0), frame), &|r| {
        assert!(out_of_range(r, "drive damping", NAN), "{}", line!())
    });
    check(
        ball(None, None, None, DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0)),
        &|r| assert!(not_finite(r, "ball target"), "{}", line!()),
    );
    check(
        ball(None, None, None, DQuat::from_xyzw(NAN, 0.0, 0.0, 1.0)),
        &|r| assert!(not_finite(r, "ball target"), "{}", line!()),
    );

    // Open ranges and drives without a spring or a cap are fine.
    for kind in [
        hinge(Some((-INF, INF)), drive(0.0, 0.0, INF), 1.0, -1.0),
        slider(Some((-INF, 2.0)), drive(INF, 5.0, 0.0), 1.0, 0.0),
        ball(
            Some(0.0),
            Some((-INF, INF)),
            drive(5.0, 0.0, INF),
            DQuat::from_rotation_x(1.0) * 3.0,
        ),
    ] {
        sim.set_joint_kind(good, kind)?;
        assert_eq!(sim.joint(good).map(Joint::kind), Some(kind));
    }
    sim.set_joint_kind(good, JointKind::hinge())?;

    // A node cannot turn, so nothing may try to turn it; a bare ball joint holds it by a point.
    assert!(
        JointKind::Fixed.turns() && JointKind::hinge().turns() && JointKind::prismatic().turns()
    );
    assert!(!JointKind::ball().turns());
    let turning = [
        JointKind::Fixed,
        JointKind::hinge(),
        JointKind::prismatic(),
        ball(Some(1.0), None, None, frame),
        ball(None, Some((-1.0, 1.0)), None, frame),
        ball(None, None, drive(1.0, 1.0, 1.0), frame),
    ];
    let pin = sim.add_joint(rigid, node, at, frame, JointKind::ball())?;
    for kind in turning {
        assert!(kind.turns());
        assert!(
            refused(
                sim.add_joint(rigid, node, at, frame, kind),
                Error::ParticleCannotTurn(node),
            ),
            "{}",
            line!()
        );
        assert!(
            refused(
                sim.add_joint(node, BodyId::WORLD, at, frame, kind),
                Error::ParticleCannotTurn(node),
            ),
            "{}",
            line!()
        );
        assert!(
            refused(
                sim.set_joint_kind(pin, kind),
                Error::ParticleCannotTurn(node),
            ),
            "{}",
            line!()
        );
    }

    // Strength and plastic bending.
    assert!(
        out_of_range(sim.set_joint_strength(good, -1.0, 1.0), "break force", -1.0),
        "{}",
        line!()
    );
    assert!(
        out_of_range(sim.set_joint_strength(good, 1.0, NAN), "break torque", NAN),
        "{}",
        line!()
    );
    assert_eq!(sim.joint(good).map(Joint::strength), Some((INF, INF)));
    sim.set_joint_strength(good, 0.0, 7.0)?;
    assert_eq!(sim.joint(good).map(Joint::strength), Some((0.0, 7.0)));
    let plastic = Plastic {
        stiffness: 1.0e4,
        damping: 10.0,
        yield_torque: 50.0,
        break_angle: 1.0,
    };
    assert!(
        out_of_range(
            sim.set_joint_plastic(
                good,
                Some(Plastic {
                    stiffness: 0.0,
                    ..plastic
                }),
            ),
            "plastic stiffness",
            0.0,
        ),
        "{}",
        line!()
    );
    assert!(
        out_of_range(
            sim.set_joint_plastic(
                good,
                Some(Plastic {
                    yield_torque: -2.0,
                    ..plastic
                }),
            ),
            "yield torque",
            -2.0,
        ),
        "{}",
        line!()
    );
    assert!(
        out_of_range(
            sim.set_joint_plastic(
                good,
                Some(Plastic {
                    break_angle: NAN,
                    ..plastic
                }),
            ),
            "break angle",
            NAN,
        ),
        "{}",
        line!()
    );
    assert!(
        out_of_range(
            sim.set_joint_plastic(
                good,
                Some(Plastic {
                    damping: -1.0,
                    ..plastic
                }),
            ),
            "plastic damping",
            -1.0,
        ),
        "{}",
        line!()
    );
    assert!(
        out_of_range(
            sim.set_joint_plastic(
                good,
                Some(Plastic {
                    damping: INF,
                    ..plastic
                }),
            ),
            "plastic damping",
            INF,
        ),
        "{}",
        line!()
    );
    assert!(
        refused(
            sim.set_joint_plastic(pin, Some(plastic)),
            Error::PlasticBall,
        ),
        "{}",
        line!()
    );
    sim.set_joint_plastic(pin, None)?;
    sim.set_joint_plastic(good, Some(plastic))?;
    assert!(
        refused(
            sim.set_joint_kind(good, JointKind::ball()),
            Error::PlasticBall,
        ),
        "{}",
        line!()
    );
    sim.set_joint_kind(good, JointKind::Fixed)?;

    sim.remove_joint(good);
    assert!(
        refused(sim.set_joint_kind(good, JointKind::Fixed), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(sim.set_joint_strength(good, 1.0, 1.0), Error::UnknownId),
        "{}",
        line!()
    );
    assert!(
        refused(sim.set_joint_plastic(good, None), Error::UnknownId),
        "{}",
        line!()
    );
    Ok(())
}

#[test]
fn beams_forces_and_steps_with_bad_numbers_are_refused_and_change_nothing() -> Result<(), Error> {
    let mut sim = game();
    let a = sim.add_body(Body::particle(DVec3::ZERO, 2.0)?.with_velocity(DVec3::X))?;
    let b = sim.add_body(Body::dynamic(DVec3::Y, DQuat::IDENTITY, 2.0, DVec3::ONE)?)?;
    let (pa, pb) = (DVec3::ZERO, DVec3::Y);
    assert!(
        refused(sim.add_beam(a, a, pa, pb, spec()), Error::SameBody),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.add_beam(a, b, DVec3::new(0.0, 0.0, NAN), pb, spec()),
            "beam anchor",
        ),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.add_beam(a, b, pa, DVec3::new(INF, 0.0, 0.0), spec()),
            "beam anchor",
        ),
        "{}",
        line!()
    );
    assert!(
        out_of_range(
            sim.add_beam(a, b, pa, pa + DVec3::X * 5e-5, spec()),
            "beam length",
            5e-5,
        ),
        "{}",
        line!()
    );
    let good = sim.add_beam(a, b, pa, pb, spec())?;
    let bad = [
        (
            BeamSpec {
                stiffness: 0.0,
                ..spec()
            },
            "beam stiffness",
            0.0,
        ),
        (
            BeamSpec {
                stiffness: MIN_STIFFNESS / 2.0,
                ..spec()
            },
            "beam stiffness",
            MIN_STIFFNESS / 2.0,
        ),
        (
            BeamSpec {
                stiffness: NAN,
                ..spec()
            },
            "beam stiffness",
            NAN,
        ),
        (
            BeamSpec {
                yield_force: 0.0,
                ..spec()
            },
            "beam yield force",
            0.0,
        ),
        (
            BeamSpec {
                yield_force: NAN,
                ..spec()
            },
            "beam yield force",
            NAN,
        ),
        (
            BeamSpec {
                break_strain: -0.1,
                ..spec()
            },
            "beam break strain",
            -0.1,
        ),
        (
            BeamSpec {
                break_strain: NAN,
                ..spec()
            },
            "beam break strain",
            NAN,
        ),
        (
            BeamSpec {
                damping: -1.0,
                ..spec()
            },
            "beam damping",
            -1.0,
        ),
        (
            BeamSpec {
                damping: INF,
                ..spec()
            },
            "beam damping",
            INF,
        ),
        (
            BeamSpec {
                damping: NAN,
                ..spec()
            },
            "beam damping",
            NAN,
        ),
    ];
    for (spec, what, value) in bad {
        assert!(
            out_of_range(sim.add_beam(a, b, pa, pb, spec), what, value),
            "{}",
            line!()
        );
        assert!(
            out_of_range(sim.set_beam_spec(good, spec), what, value),
            "{}",
            line!()
        );
    }
    assert_eq!(sim.beam(good).map(Beam::spec), Some(spec()));
    // The softest beam, and one as stiff, strong and lasting as can be.
    let extremes = BeamSpec {
        stiffness: MIN_STIFFNESS,
        damping: 0.0,
        yield_force: INF,
        break_strain: INF,
    };
    sim.set_beam_spec(good, extremes)?;
    sim.set_beam_spec(
        good,
        BeamSpec {
            stiffness: INF,
            ..extremes
        },
    )?;
    assert_eq!(sim.beams().count(), 1);

    assert!(
        not_finite(sim.beam_stiffness_limit(a, b, NAN), "time step"),
        "{}",
        line!()
    );
    assert!(
        out_of_range(sim.beam_stiffness_limit(a, b, 0.0), "time step", 0.0),
        "{}",
        line!()
    );
    assert!(
        out_of_range(sim.beam_stiffness_limit(a, b, -1.0), "time step", -1.0),
        "{}",
        line!()
    );

    let before = state(&sim);
    assert!(
        not_finite(sim.apply_force(b, DVec3::new(NAN, 0.0, 0.0), pb), "force"),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.apply_force(b, DVec3::X, DVec3::new(0.0, INF, 0.0)),
            "force point",
        ),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.apply_impulse(b, DVec3::new(0.0, 0.0, -INF), pb),
            "impulse",
        ),
        "{}",
        line!()
    );
    assert!(
        not_finite(
            sim.apply_impulse(b, DVec3::X, DVec3::new(NAN, NAN, NAN)),
            "impulse point",
        ),
        "{}",
        line!()
    );
    assert!(
        not_finite(sim.apply_torque(b, DVec3::new(0.0, NAN, 0.0)), "torque"),
        "{}",
        line!()
    );
    assert!(not_finite(sim.step(NAN, None), "time step"), "{}", line!());
    assert!(not_finite(sim.step(INF, None), "time step"), "{}", line!());
    assert!(
        out_of_range(sim.step(0.0, None), "time step", 0.0),
        "{}",
        line!()
    );
    assert!(
        out_of_range(sim.step(-DT, None), "time step", -DT),
        "{}",
        line!()
    );
    let settings = sim.settings;
    let bad = [
        (
            Settings {
                substeps: 0,
                ..settings
            },
            Error::OutOfRange("substeps", 0.0),
        ),
        (
            Settings {
                substeps: 1001,
                ..settings
            },
            Error::OutOfRange("substeps", 1001.0),
        ),
        (
            Settings {
                gravity: DVec3::new(0.0, INF, 0.0),
                ..settings
            },
            Error::NotFinite("gravity"),
        ),
        (
            Settings {
                max_speed: 0.0,
                ..settings
            },
            Error::OutOfRange("max speed", 0.0),
        ),
        (
            Settings {
                max_angular_speed: -1.0,
                ..settings
            },
            Error::OutOfRange("max angular speed", -1.0),
        ),
    ];
    for (settings, error) in bad {
        sim.settings = settings;
        assert!(refused(sim.step(DT, None), error), "{}", line!());
    }
    for settings in [
        Settings {
            max_speed: NAN,
            ..settings
        },
        Settings {
            max_angular_speed: NAN,
            ..settings
        },
    ] {
        sim.settings = settings;
        assert!(sim.step(DT, None).is_err());
    }
    assert!(state(&sim) == before, "a refused call moved something");
    // The most and fewest substeps there are, and no speed limit at all.
    for substeps in [1, 1000] {
        sim.settings = Settings {
            substeps,
            max_speed: INF,
            max_angular_speed: INF,
            ..settings
        };
        sim.step(DT, None)?;
    }
    assert!(state(&sim) != before && sim.bodies().all(|(_, b)| b.position.is_finite()));
    assert_eq!(Settings::default().substeps, 16);
    Ok(())
}

#[test]
fn joints_and_beams_say_how_they_were_made() -> Result<(), Error> {
    let mut seq = Seq(25);
    let mut sim = game();
    let a = sim.add_body(Body::dynamic(seq.point(2.0), seq.turn(), 1.0, DVec3::ONE)?)?;
    let b = sim.add_body(Body::dynamic(seq.point(2.0), seq.turn(), 2.0, DVec3::ONE)?)?;
    let (anchor, frame) = (seq.point(2.0), seq.turn());
    let kind = JointKind::Hinge {
        limits: Some((-0.5, 0.5)),
        drive: drive(10.0, 1.0, 100.0),
        target: 0.2,
        target_speed: 0.0,
    };
    let id = sim.add_joint(a, b, anchor, frame * 4.0, kind)?;
    let (Some(joint), Some(body_a), Some(body_b)) = (sim.joint(id), sim.body(a), sim.body(b))
    else {
        panic!("just added");
    };
    assert_eq!((joint.bodies(), joint.kind()), ((a, b), kind));
    // The anchor and frame it was given in the world, kept in each body's own frame.
    let (la, lb) = joint.anchors_local();
    assert!(
        body_a.world_point(la).distance(anchor) < 1e-12
            && body_b.world_point(lb).distance(anchor) < 1e-12
    );
    let (fa, fb) = joint.frames_local();
    for in_world in [body_a.rotation * fa, body_b.rotation * fb] {
        assert!(in_world.dot(frame).abs() > 1.0 - 1e-12);
    }
    assert_eq!(joint.strength(), (INF, INF));
    assert!(!joint.collide_connected());
    assert!(joint.bent() == 0.0 && joint.absorbed() == 0.0);
    assert!(joint.force() == DVec3::ZERO && joint.torque() == DVec3::ZERO);
    // Built at rest: no angle between the two frames yet, and none for kinds that have none.
    let Some((angle, rate)) = sim.joint_coordinate(id) else {
        panic!("a hinge has an angle");
    };
    assert!(angle.abs() < 1e-12 && rate == 0.0);
    assert_eq!(joint.coordinate(body_b, body_a).1, 0.0);
    sim.set_joint_collide(id, true)?;
    assert_eq!(sim.joint(id).map(Joint::collide_connected), Some(true));
    let pin = sim.add_joint(a, BodyId::WORLD, anchor, frame, JointKind::ball())?;
    assert_eq!(sim.joint_coordinate(pin), Some((0.0, 0.0)));
    assert_eq!(
        (
            JointKind::ball(),
            JointKind::hinge(),
            JointKind::prismatic()
        ),
        (
            JointKind::Ball {
                swing: None,
                twist: None,
                drive: None,
                target: DQuat::IDENTITY
            },
            JointKind::Hinge {
                limits: None,
                drive: None,
                target: 0.0,
                target_speed: 0.0
            },
            JointKind::Prismatic {
                limits: None,
                drive: None,
                target: 0.0,
                target_speed: 0.0
            },
        )
    );

    let (at_a, at_b) = (seq.point(2.0), seq.point(2.0));
    let id = sim.add_beam(a, b, at_a, at_b, spec())?;
    let Some(beam) = sim.beam(id) else {
        panic!("just added");
    };
    assert_eq!((beam.bodies(), beam.spec()), ((a, b), spec()));
    let (la, lb) = beam.anchors();
    assert!(
        body_point(&sim, a, la).distance(at_a) < 1e-12
            && body_point(&sim, b, lb).distance(at_b) < 1e-12
    );
    assert!((beam.rest_length() - at_a.distance(at_b)).abs() < 1e-12);
    assert_eq!(beam.original_length(), beam.rest_length());
    assert!(beam.plastic_strain() == 0.0 && beam.force() == 0.0 && beam.absorbed() == 0.0);

    // The stiffest beam a step resolves: 1 / (2 · (1/m_a + 1/m_b) · h²), h the substep.
    let h = DT / 8.0;
    let limit = sim.beam_stiffness_limit(a, b, DT)?;
    assert!((limit - 1.0 / (2.0 * 1.5 * h * h)).abs() < 1e-6 * limit);
    let to_world = sim.beam_stiffness_limit(BodyId::WORLD, b, DT)?;
    assert!((to_world - 1.0 / (2.0 * 0.5 * h * h)).abs() < 1e-6 * to_world);
    sim.settings.substeps = 16;
    assert!((sim.beam_stiffness_limit(a, b, DT)? - 4.0 * limit).abs() < 1e-6 * limit);
    let rock = sim.add_body(Body::fixed(DVec3::ZERO, DQuat::IDENTITY))?;
    assert_eq!(sim.beam_stiffness_limit(BodyId::WORLD, rock, DT)?, INF);
    Ok(())
}

fn body_point(sim: &Sim, id: BodyId, local: DVec3) -> DVec3 {
    sim.body(id).map_or(DVec3::NAN, |b| b.world_point(local))
}
