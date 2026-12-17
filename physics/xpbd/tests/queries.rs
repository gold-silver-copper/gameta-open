//! Looking without stepping: rays against colliders and the ground, and whether bodies lie in
//! each other.

mod common;

use common::*;
use xpbd::*;

/// A shape to see, and how far a point in its own frame is from it (negative inside).
#[derive(Clone, Copy, Debug)]
enum Seen {
    Ball(f64),
    Capsule(f64, f64),
    Box(DVec3),
}

impl Seen {
    fn any(seq: &mut Seq) -> Seen {
        match seq.below(3) {
            0 => Seen::Ball(seq.range(0.1, 1.0)),
            1 => Seen::Capsule(seq.range(0.0, 1.0), seq.range(0.1, 0.6)),
            _ => Seen::Box(DVec3::new(
                seq.range(0.1, 1.0),
                seq.range(0.1, 1.0),
                seq.range(0.1, 1.0),
            )),
        }
    }

    fn shape(self) -> Result<Shape, Error> {
        Ok(match self {
            Seen::Ball(radius) => Shape::Sphere { radius },
            Seen::Capsule(half_height, radius) => Shape::Capsule {
                half_height,
                radius,
            },
            Seen::Box(half) => Shape::cuboid(half)?,
        })
    }

    fn distance(self, p: DVec3) -> f64 {
        match self {
            Seen::Ball(radius) => p.length() - radius,
            Seen::Capsule(half_height, radius) => {
                (p - DVec3::Y * p.y.clamp(-half_height, half_height)).length() - radius
            }
            Seen::Box(half) => {
                let q = p.abs() - half;
                q.max(DVec3::ZERO).length() + q.max_element().min(0.0)
            }
        }
    }
}

#[test]
fn a_ray_stops_where_it_first_meets_a_shape_and_sees_nothing_from_inside_one() -> Result<(), Error>
{
    let mut seq = Seq(30);
    let (mut hits, mut misses, mut inside) = (0, 0, 0);
    for case in 0..1500 {
        let seen = Seen::any(&mut seq);
        let (at, turn) = (seq.point(5.0), seq.turn());
        let mut sim = game();
        let collider = Collider::new(seen.shape()?, rubber());
        let id = sim.add_body(Body::fixed(at, turn).with_collider(collider))?;
        let origin = at + seq.point(if case % 5 == 0 { 0.7 } else { 2.5 });
        let dir = (at + seq.point(0.5) - origin).normalize();
        let max = seq.range(0.5, 6.0);
        let distance = |t: f64| seen.distance(turn.inverse() * (origin + dir * t - at));
        // Walk the ray by the distance to the shape each time: it cannot step over it.
        let (mut t, mut nearest) = (0.0, f64::INFINITY);
        while t <= max && distance(t) > 1e-9 {
            nearest = nearest.min(distance(t));
            t += distance(t).max(1e-9);
        }
        // A length of 3 for the direction: it is a direction only.
        let hit = sim.ray_cast(origin, dir * 3.0, max, Filter::ALL, None);
        if distance(0.0) < -1e-6 {
            inside += 1;
            assert_eq!(hit, None, "case {case}: from inside {seen:?}");
        } else if t <= max - 1e-6 && distance(0.0) > 1e-6 {
            hits += 1;
            let Some(hit) = hit else {
                panic!("case {case}: missed {seen:?} at {t}");
            };
            assert_eq!(hit.body, Some(id));
            assert!(
                (hit.distance - t).abs() < 1e-6,
                "case {case}: {} for {t} on {seen:?}",
                hit.distance
            );
            assert!(hit.point.distance(origin + dir * hit.distance) < 1e-9);
            // The normal is the way out of the shape there, against the ray.
            let out = |d: DVec3| {
                distance(hit.distance) - seen.distance(turn.inverse() * (hit.point - d * 1e-6 - at))
            };
            assert!(
                (hit.normal.length() - 1.0).abs() < 1e-9 && hit.normal.dot(dir) < 1e-6,
                "case {case}"
            );
            assert!(
                out(hit.normal) > 0.9e-6,
                "case {case}: {} on {seen:?}",
                hit.normal
            );
        } else if t > max + 1e-6 && nearest > 1e-6 {
            misses += 1;
            assert_eq!(hit, None, "case {case}: {seen:?} is not within {max}");
        }
    }
    assert!(
        hits > 400 && misses > 200 && inside > 50,
        "{hits} {misses} {inside}"
    );
    Ok(())
}

#[test]
fn a_ray_stops_at_the_nearest_thing_it_may_see_or_the_ground() -> Result<(), Error> {
    let mut sim = game();
    let seen = |layer| Filter {
        layer,
        mask: u32::MAX,
        group: 0,
    };
    let ball = |x: f64, layer| {
        let collider =
            Collider::new(Shape::Sphere { radius: 0.5 }, rubber()).with_filter(seen(layer));
        Body::fixed(DVec3::new(x, 1.0, 0.0), DQuat::IDENTITY).with_collider(collider)
    };
    let far = sim.add_body(ball(6.0, 1))?;
    let near = sim.add_body(ball(3.0, 2))?;
    sim.add_body(Body::fixed(DVec3::new(1.5, 1.0, 0.0), DQuat::IDENTITY))?; // nothing to see
    let eye = DVec3::new(0.0, 1.0, 0.0);
    let look = |sim: &Sim, dir: DVec3, max: f64, mask: u32, ground: Option<&dyn Terrain>| {
        let filter = Filter {
            layer: u32::MAX,
            mask,
            group: 0,
        };
        sim.ray_cast(eye, dir, max, filter, ground)
    };
    let hit = look(&sim, DVec3::X, 100.0, u32::MAX, None);
    assert_eq!(
        hit.map(|h| (h.body, h.distance, h.point, h.normal)),
        Some((Some(near), 2.5, DVec3::new(2.5, 1.0, 0.0), -DVec3::X))
    );
    // Looking only for the far one's layer; and no farther than asked.
    assert_eq!(
        look(&sim, DVec3::X, 100.0, 1, None).map(|h| (h.body, h.distance)),
        Some((Some(far), 5.5))
    );
    assert_eq!(look(&sim, DVec3::X, 2.4, u32::MAX, None), None);
    assert_eq!(look(&sim, DVec3::X, 100.0, 4, None), None);
    assert_eq!(look(&sim, -DVec3::X, 100.0, u32::MAX, None), None);

    // The ground, when given: where the ray comes down on it, with its normal there.
    let ground = Plane::tilted(DVec3::ZERO, 0.3, rubber());
    let down = DVec3::new(1.0, -1.0, 0.0).normalize();
    let Some(hit) = look(&sim, down, 100.0, u32::MAX, Some(&ground)) else {
        panic!("the ground is under the eye");
    };
    assert!(hit.body.is_none() && hit.normal == ground.normal);
    assert!((hit.point.y - ground.height(hit.point)).abs() < 1e-5);
    assert!(hit.point.distance(eye + down * hit.distance) < 1e-9);
    // Whichever is nearer, a body or the ground; and the ground only within reach.
    assert_eq!(
        look(&sim, DVec3::X, 100.0, u32::MAX, Some(&ground)).and_then(|h| h.body),
        Some(near)
    );
    let steep = DVec3::new(2.9, -1.0, 0.0).normalize();
    assert_eq!(
        look(&sim, steep, 100.0, u32::MAX, Some(&ground)).map(|h| h.body),
        Some(None)
    );
    assert_eq!(
        look(&sim, down, hit.distance - 0.01, u32::MAX, Some(&ground)),
        None
    );
    assert_eq!(look(&sim, DVec3::Y, 100.0, u32::MAX, Some(&ground)), None);
    // Hills, from a ray that skims them: the hit is on the surface, not a step past it.
    let mut seq = Seq(31);
    for case in 0..100 {
        let from = DVec3::new(
            seq.range(-20.0, 20.0),
            seq.range(0.5, 3.0),
            seq.range(-20.0, 20.0),
        );
        let dir = DVec3::new(
            seq.range(-1.0, 1.0),
            seq.range(-0.5, 0.05),
            seq.range(-1.0, 1.0),
        )
        .normalize();
        if let Some(hit) = sim.ray_cast(
            from,
            dir,
            60.0,
            Filter {
                layer: 0,
                mask: 0,
                group: 0,
            },
            Some(&Hills),
        ) {
            assert!(
                (hit.point.y - Hills.height(hit.point)).abs() < 1e-5,
                "case {case}"
            );
            assert!(hit.normal == Hills.sample(hit.point).1 && hit.distance <= 60.0);
        } else {
            let end = from + dir * 60.0;
            assert!(
                end.y > Hills.height(end),
                "case {case}: it ends under the hills unseen"
            );
        }
    }

    // Questions with no answer get none: no direction, no reach, numbers that are not numbers,
    // an eye under the ground, a ground that is not there.
    struct Hole;
    impl Terrain for Hole {
        fn height(&self, at: DVec3) -> f64 {
            let x = at.x;
            if x > 2.0 { f64::NAN } else { 0.0 }
        }
        fn sample(&self, at: DVec3) -> (f64, DVec3) {
            (self.height(at), { DVec3::Y })
        }
        fn material(&self, _at: DVec3) -> Material {
            rubber()
        }
    }
    let nan = f64::NAN;
    assert_eq!(
        look(&sim, DVec3::ZERO, 100.0, u32::MAX, Some(&ground)),
        None
    );
    assert_eq!(
        look(
            &sim,
            DVec3::new(nan, 0.0, 0.0),
            100.0,
            u32::MAX,
            Some(&ground)
        ),
        None
    );
    for max in [0.0, -1.0, nan] {
        assert_eq!(look(&sim, DVec3::X, max, u32::MAX, Some(&ground)), None);
    }
    let all = Filter::ALL;
    assert_eq!(
        sim.ray_cast(
            DVec3::new(nan, 1.0, 0.0),
            DVec3::X,
            100.0,
            all,
            Some(&ground)
        ),
        None
    );
    assert_eq!(
        sim.ray_cast(
            DVec3::new(0.0, -5.0, 9.0),
            DVec3::Y,
            100.0,
            all,
            Some(&ground)
        ),
        None
    );
    assert_eq!(
        sim.ray_cast(DVec3::new(0.0, 5.0, 9.0), down, 100.0, all, Some(&Hole)),
        None
    );
    assert_eq!(
        sim.ray_cast(DVec3::new(3.0, 1.0, 9.0), down, 100.0, all, Some(&Hole)),
        None
    );
    // A reach without end still ends: at the nearest thing, or with nothing.
    assert_eq!(
        look(&sim, DVec3::X, f64::INFINITY, u32::MAX, None).and_then(|h| h.body),
        Some(near)
    );
    assert_eq!(
        sim.ray_cast(
            DVec3::new(0.0, 1.0, 9.0),
            DVec3::Z,
            f64::INFINITY,
            all,
            Some(&level(rubber()))
        ),
        None
    );
    Ok(())
}

#[test]
fn a_body_lies_in_another_when_it_is_deeper_in_it_than_resting_leaves() -> Result<(), Error> {
    let mut seq = Seq(32);
    for case in 0..300 {
        let mut sim = game();
        let (first, second) = (Seen::any(&mut seq), Seen::any(&mut seq));
        let place = |sim: &mut Sim, seen: Seen, at: DVec3, turn: DQuat, group: u32| {
            let filter = Filter {
                group,
                ..Filter::ALL
            };
            let collider = Collider::new(seen.shape()?, rubber()).with_filter(filter);
            sim.add_body(Body::fixed(at, turn).with_collider(collider))
        };
        // A small ball at a known depth in the first shape, or height over it.
        let (at, turn) = (seq.point(5.0), seq.turn());
        let a = place(&mut sim, first, at, turn, 0)?;
        let local = seq.point(1.5);
        let depth = 0.05 - first.distance(local);
        let probe = place(
            &mut sim,
            Seen::Ball(0.05),
            at + turn * local,
            DQuat::IDENTITY,
            0,
        )?;
        let bare = sim.add_body(Body::fixed(at, turn))?;
        if (depth - 0.005).abs() > 1e-6 {
            let lies = depth > 0.005;
            assert_eq!(
                sim.overlapping(&[probe]),
                lies,
                "case {case}: {depth} in {first:?}"
            );
            assert_eq!(sim.overlapping(&[a]), lies, "case {case}");
            assert_eq!(sim.overlap(&[probe, bare], &[bare, a]), lies, "case {case}");
            assert_eq!(sim.overlap(&[a], &[probe]), lies, "case {case}");
            // Not in itself, nor in what is set down with it, nor in what has no collider.
            assert!(
                !sim.overlapping(&[probe, a])
                    && !sim.overlap(&[a], &[a])
                    && !sim.overlap(&[a], &[bare])
            );
            assert!(!sim.overlapping(&[bare]) && !sim.overlapping(&[]));
        }
        sim.remove_body(a);
        assert!(
            !sim.overlapping(&[probe]) && !sim.overlap(&[a], &[probe]),
            "case {case}: a body that is gone"
        );

        // Two shapes of any kind: with one's centre well inside the other they overlap, clear
        // of each other's reach they do not, and never when their filters keep them apart.
        let (centre, turn) = (seq.point(5.0), seq.turn());
        let reach = first.shape()?.bounding_radius() + second.shape()?.bounding_radius();
        let inside = centre + turn * (seq.dir() * 0.02);
        let clear = centre + seq.dir() * (reach + 0.1);
        for (place_at, lies) in [(inside, true), (clear, false)] {
            let mut sim = game();
            let a = place(&mut sim, first, centre, turn, 0)?;
            let b = place(&mut sim, second, place_at, seq.turn(), 0)?;
            assert_eq!(
                sim.overlapping(&[b]),
                lies,
                "case {case}: {second:?} in {first:?}"
            );
            assert_eq!(sim.overlap(&[a], &[b]), lies, "case {case}");
            let kin = place(&mut sim, second, place_at, DQuat::IDENTITY, 7)?;
            let own = place(&mut sim, first, centre, turn, 7)?;
            assert!(!sim.overlap(&[kin], &[own]), "case {case}: one group");
        }
    }
    Ok(())
}

/// A collider's core in the world and its rounding: a ball's centre, a capsule's two ends, a
/// box's eight corners, wherever its body stands and however it is turned on that body.
#[test]
fn a_colliders_points_are_its_core_in_the_world() -> Result<(), Error> {
    let at = DVec3::new(1.0, 2.0, 3.0);
    // The body turned a quarter about y (its x to -z); the capsule laid along the body's x,
    // 0.5 m out along the body's z.
    let turn = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
    let mut rod = Collider::new(
        Shape::Capsule {
            half_height: 0.4,
            radius: 0.1,
        },
        Material::new(0.5, 0.5, 0.0),
    );
    rod.offset = DVec3::new(0.0, 0.0, 0.5);
    rod.rotation = DQuat::from_rotation_z(-std::f64::consts::FRAC_PI_2);
    let body = Body::dynamic(at, turn, 1.0, DVec3::ONE)?.with_collider(rod);
    let (ends, round) = body.collider_points().ok_or(Error::UnknownId)?;
    // The body's z is the world's x, its x the world's -z: centre (1.5, 2, 3), ends 0.4 either
    // way along the world's z.
    let want = [DVec3::new(1.5, 2.0, 2.6), DVec3::new(1.5, 2.0, 3.4)];
    assert_eq!(round, 0.1);
    assert_eq!(ends.len(), 2);
    for w in want {
        assert!(
            ends.iter().any(|e| e.distance(w) < 1e-12),
            "{ends:?} lacks {w}"
        );
    }
    let ball = Body::dynamic(at, turn, 1.0, DVec3::ONE)?.with_collider(Collider::new(
        Shape::Sphere { radius: 0.3 },
        Material::new(0.5, 0.5, 0.0),
    ));
    assert_eq!(ball.collider_points(), Some((vec![at], 0.3)));
    let cube = Body::dynamic(at, DQuat::IDENTITY, 1.0, DVec3::ONE)?.with_collider(Collider::new(
        Shape::cuboid(DVec3::new(0.1, 0.2, 0.3))?,
        Material::new(0.5, 0.5, 0.0),
    ));
    let (corners, round) = cube.collider_points().ok_or(Error::UnknownId)?;
    assert_eq!((corners.len(), round), (8, 0.0));
    for x in [-0.1, 0.1] {
        for y in [-0.2, 0.2] {
            for z in [-0.3, 0.3] {
                let w = at + DVec3::new(x, y, z);
                assert!(corners.iter().any(|c| c.distance(w) < 1e-12), "{w} missing");
            }
        }
    }
    assert_eq!(
        Body::dynamic(at, turn, 1.0, DVec3::ONE)?.collider_points(),
        None
    );
    Ok(())
}

/// Kept statics: the keys wanted are in the sim, each once, built only when new; the keys no
/// longer wanted are taken out; a key given no body is asked again next time.
#[test]
fn statics_keep_exactly_the_keys_wanted() -> Result<(), Error> {
    let mut sim = game();
    let mut kept: Statics<i32> = Statics::default();
    let post = |k: i32| {
        Body::fixed(DVec3::new(f64::from(k), 0.0, 0.0), DQuat::IDENTITY)
            .with_collider(Collider::new(Shape::Sphere { radius: 0.2 }, rubber()))
    };
    let mut built = Vec::new();
    let added = kept.keep(&mut sim, [3, 1, 2, 1], |k| {
        built.push(k);
        Ok(Some(post(k)))
    })?;
    // Each once, in the order asked.
    assert_eq!(built, [3, 1, 2]);
    assert_eq!(added.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [3, 1, 2]);
    let at = |sim: &Sim, k: i32| {
        kept.get(k)
            .and_then(|id| sim.body(id))
            .map(|b| b.position.x)
    };
    assert_eq!(
        (at(&sim, 1), at(&sim, 2), at(&sim, 3)),
        (Some(1.0), Some(2.0), Some(3.0))
    );
    let two = kept.get(2).ok_or(Error::UnknownId)?;
    let one = kept.get(1).ok_or(Error::UnknownId)?;
    // 1 goes, 2 stays as it was (not built again), 4 is given nothing this time.
    built.clear();
    let added = kept.keep(&mut sim, [2, 3, 4], |k| {
        built.push(k);
        Ok((k != 4).then(|| post(k)))
    })?;
    assert!(added.is_empty() && built == [4]);
    assert!(sim.body(one).is_none(), "an unwanted key's body stays");
    assert_eq!(kept.get(2), Some(two));
    assert_eq!(kept.iter().map(|(k, _)| k).collect::<Vec<_>>(), [2, 3]);
    // Asked again, 4 is built.
    let added = kept.keep(&mut sim, [2, 3, 4], |k| Ok(Some(post(k))))?;
    assert_eq!(added.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [4]);
    // Nothing wanted: nothing kept, nothing left in the sim but the world.
    kept.keep(&mut sim, [], |k| Ok(Some(post(k))))?;
    assert!(kept.is_empty());
    assert_eq!(sim.bodies().count(), 1);
    // A failed build stops there; what came before it stays.
    let failed = kept.keep(&mut sim, [7, 8, 9], |k| {
        if k == 8 {
            Err(Error::FlatHull)
        } else {
            Ok(Some(post(k)))
        }
    });
    assert_eq!(failed, Err(Error::FlatHull));
    assert_eq!(kept.iter().map(|(k, _)| k).collect::<Vec<_>>(), [7]);
    Ok(())
}
