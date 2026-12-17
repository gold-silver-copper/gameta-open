//! The three vehicles driven: built where asked, at rest on their wheels, pulling away, turning,
//! braking, and the driver's other controls.

mod support;

use support::*;
use vehicles::{Controls, Grip, Ground, Kind, Vehicle, bike::Bike, buggy, car::Plan, coupe};
use xpbd::{BodyId, DQuat, DVec3, Error, Sim, Terrain};

macro_rules! each_kind {
    ($scene:ident: $bike:ident, $buggy:ident, $coupe:ident) => {
        #[test]
        fn $bike() -> Result<(), Error> {
            $scene(Kind::Bike)
        }
        #[test]
        fn $buggy() -> Result<(), Error> {
            $scene(Kind::Buggy)
        }
        #[test]
        fn $coupe() -> Result<(), Error> {
            $scene(Kind::Coupe)
        }
    };
}

#[test]
fn a_vehicle_is_built_where_and_how_it_is_asked_or_not_at_all() -> Result<(), Error> {
    let mut sim = sim();
    let at = DVec3::new(4.0, 0.0, -7.0);
    let nan = f64::NAN;
    for kind in KINDS {
        let refused = [
            (
                Vehicle::spawn(&mut sim, kind, at, 0.3, step_of(kind), 0).err(),
                Error::OutOfRange("collision group", 0.0),
            ),
            (
                Vehicle::spawn(&mut sim, kind, at, 0.3, 0.0, 1).err(),
                Error::OutOfRange("time step", 0.0),
            ),
            (
                Vehicle::spawn(&mut sim, kind, at, 0.3, -step_of(kind), 1).err(),
                Error::OutOfRange("time step", -step_of(kind)),
            ),
            (
                Vehicle::spawn(&mut sim, kind, at, f64::INFINITY, step_of(kind), 1).err(),
                Error::NotFinite("spawn pose"),
            ),
            (
                Vehicle::spawn(
                    &mut sim,
                    kind,
                    DVec3::new(0.0, nan, 0.0),
                    0.3,
                    step_of(kind),
                    1,
                )
                .err(),
                Error::NotFinite("spawn pose"),
            ),
        ];
        for (found, expected) in refused {
            assert_eq!(found, Some(expected), "{kind:?}");
        }
        assert!(matches!(
            Vehicle::spawn(&mut sim, kind, at, 0.3, nan, 1),
            Err(Error::OutOfRange("time step", _))
        ));
    }
    assert_eq!(
        (
            sim.bodies().count(),
            sim.joints().count(),
            sim.beams().count()
        ),
        (1, 0, 0)
    );

    let mut group = 0;
    for kind in KINDS {
        for heading in [0.0, 0.4, -2.0, 3.0] {
            group += 1;
            let mut v = Vehicle::spawn(&mut sim, kind, at, heading, step_of(kind), group)?;
            // Its own frame is where and how it was asked for, and its heading reads back.
            let (origin, turn) = v.frame(&sim).ok_or(Error::UnknownId)?;
            assert!(
                origin.distance(at) < 1e-9
                    && turn.dot(DQuat::from_rotation_y(heading)).abs() > 1.0 - 1e-12,
                "{kind:?}"
            );
            assert!(
                turned(heading, v.heading(&sim).ok_or(Error::UnknownId)?).abs() < 1e-9,
                "{kind:?} facing {heading}"
            );
            // The body a camera follows is in the middle of it.
            assert!(
                v.focus(&sim)
                    .is_some_and(|f| f.0.distance(at) < 1.5 && f.0.y > 0.2)
            );
            // Everything it put in is its own, in its collision group, about where it stands,
            // on or over the ground; and it comes with a rider of eleven parts.
            let bodies = v.bodies().to_vec();
            let mut unique = bodies.clone();
            unique.sort();
            unique.dedup();
            assert!(
                unique.len() == bodies.len()
                    && bodies.contains(&v.focus_body())
                    && sim.bodies().count() == bodies.len() + 1
            );
            for id in &bodies {
                let b = sim.body(*id).ok_or(Error::UnknownId)?;
                assert!(
                    b.position.distance(at) < 4.0
                        && b.position.y > 0.0
                        && b.velocity == DVec3::ZERO,
                    "{kind:?}: a part at {}",
                    b.position
                );
                assert!(
                    b.collider.as_ref().is_none_or(
                        |c| c.filter.group == group || c.filter.layer == vehicles::rig::SEAT
                    ),
                    "{kind:?}"
                );
            }
            let rider = v.rider().ok_or(Error::UnknownId)?;
            assert!(
                rider.bodies.len() == 11
                    && !rider.thrown
                    && rider.steering()
                    && rider.bodies.iter().all(|b| bodies.contains(b))
            );
            assert!(
                v.telemetry().ridden
                    && !v.looks().is_empty()
                    && v.looks().iter().all(|look| look.drawn(&sim))
            );
            assert!(
                !sim.overlapping(&bodies),
                "{kind:?} is built clear of the ground and of itself"
            );
            // What it is.
            assert_eq!(
                (v.bike().is_some(), v.buggy().is_some(), v.car().is_some()),
                (kind == Kind::Bike, kind == Kind::Buggy, kind != Kind::Bike)
            );
            if let Some(car) = v.car() {
                // A plan's own sums say what was built: its mass, and what each spring holds.
                let (planned, centre) = car.plan.balance();
                assert!(
                    (planned - mass(&sim, &v)).abs() < 0.03 * planned,
                    "{kind:?}: planned {planned} kg, built {}",
                    mass(&sim, &v)
                );
                assert!(
                    centre.x.abs() < 0.1 && centre.y > 0.2 && centre.y < 0.8,
                    "{kind:?}: balanced at {centre}"
                );
                let (front, rear) = car.plan.sprung_loads();
                let sprung = 2.0 * (front + rear);
                assert!(
                    front > 0.0 && rear > 0.0 && sprung < planned * G && sprung > 0.7 * planned * G,
                    "{kind:?}: {front} and {rear} N"
                );
                assert!(
                    car.wheels.len() == 4
                        && car.hung.len() == 4
                        && car.nodes.len() == car.rest.len()
                        && car.loose.len() == car.plan.loose.len()
                );
                assert_eq!(car.wheel_turn(), 0.0);
                let travel = car.travel(&sim);
                assert!(
                    travel.len() == 4 && travel.iter().all(|t| *t > 0.0 && *t < 0.4),
                    "{kind:?}: {travel:?}"
                );
            }
            // Mounting again swaps the rider for a new one; getting off takes his parts and looks.
            let looks = v.looks().len();
            let seated = v.mount(&mut sim)?;
            assert!(
                !seated.is_empty() && v.looks().len() == looks && v.bodies().len() == bodies.len()
            );
            assert!(
                v.dismount(&mut sim)
                    && !v.dismount(&mut sim)
                    && v.rider().is_none()
                    && !v.telemetry().ridden
            );
            assert!(
                v.bodies().len() == bodies.len() - 11 && v.looks().len() == looks - seated.len()
            );
            assert!(
                v.looks().iter().all(|look| look.drawn(&sim))
                    && sim.bodies().count() == v.bodies().len() + 1
            );
            // Taken out, it leaves nothing behind.
            v.remove(&mut sim);
            assert_eq!(
                (
                    sim.bodies().count(),
                    sim.joints().count(),
                    sim.beams().count()
                ),
                (1, 0, 0),
                "{kind:?}"
            );
        }
    }
    Ok(())
}

fn at_rest(kind: Kind) -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let (at, heading) = (DVec3::new(-3.0, 0.0, 2.0), 1.1);
    let mut v = Vehicle::spawn(&mut sim, kind, at, heading, step_of(kind), 3)?;
    assert!(matches!(
        v.drive(&mut sim, &ground, &Controls::default(), 0.0),
        Err(Error::OutOfRange("time step", _))
    ));
    let weight = mass(&sim, &v) * G;
    // Two and a half seconds to settle: a bike leans onto its rider's foot over its first two,
    // turning about a degree as it does; with its wheels held by their brakes its tyres give
    // fore and aft as its axles move through their arcs, and its pitch on them dies out in one
    // and a half (its load within 2 % of its weight from then on).
    let settle = (2.5 / step_of(kind)) as usize;
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        settle,
        |_, _| {},
    )?;
    let bodies = v.bodies().to_vec();
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        60,
        |sim, v| {
            let t = v.telemetry();
            // Standing where it was built, idling in first, nobody hurt, nothing broken.
            let (origin, _) = v.frame(sim).unwrap_or((DVec3::NAN, DQuat::IDENTITY));
            assert!(
                origin.distance(at) < 0.06
                    && turned(heading, v.heading(sim).unwrap_or(9.0)).abs() < 0.02,
                "{kind:?} stands at {origin}"
            );
            assert!(
                t.speed.abs() < 0.1
                    && t.running
                    && t.gear == 1
                    && t.ridden
                    && !t.cut
                    && t.broken == 0
                    && t.impacts.is_empty(),
                "{kind:?}: {t:?}"
            );
            assert!(
                t.rpm > 500.0
                    && t.rpm < 2000.0
                    && t.limit > 5000.0
                    && t.cylinders >= 1.0
                    && t.opening < 0.3,
                "{kind:?}: {t:?}"
            );
            // Its weight is on its wheels: every tyre on the ground under its hub, gripping, and
            // together carrying all of it.
            let expected = if kind == Kind::Bike { 2 } else { 4 };
            assert!(t.wheels.len() == expected && t.hubs.len() == expected);
            let mut carried = 0.0;
            for (wheel, (centre, spin, radius)) in t.wheels.iter().zip(&t.hubs) {
                assert!(wheel.is_some(), "{kind:?}: a wheel in the air at rest");
                let Some(c) = wheel else {
                    continue;
                };
                assert!(
                    c.on == BodyId::WORLD
                        && c.normal == DVec3::Y
                        && c.grip == Grip::FIRM
                        && !c.sliding,
                    "{kind:?}: {c:?}"
                );
                assert!(
                    c.point.y.abs() < 0.02
                        && c.slip.length() < 0.1
                        && c.load > 0.2 * weight / expected as f64,
                    "{kind:?}: {c:?}"
                );
                let over = DVec3::new(c.point.x - centre.x, 0.0, c.point.z - centre.z).length();
                assert!(
                    over < 0.1
                        && (centre.y - radius).abs() < 0.04
                        && spin.abs() < 0.5
                        && *radius > 0.2,
                    "{kind:?}: hub at {centre}"
                );
                carried += c.load;
            }
            assert!(
                (carried - weight).abs() < 0.05 * weight,
                "{kind:?}: {carried} N on its wheels for {weight} N"
            );
        },
    )?;
    assert!(sound(&sim) && bodies == v.bodies() && !sim.overlapping(&bodies));
    if let Some(bike) = v.bike() {
        // The rider holds it up with a foot down, bars near straight.
        let rider = v.rider().ok_or(Error::UnknownId)?;
        let gaps = [rider.boot_gap(&sim, 0), rider.boot_gap(&sim, 1)];
        assert!(
            bike.lean(&sim).abs() < 0.1
                && bike.steer(&sim).0.abs() < 0.4
                && bike.speed(&sim).abs() < 0.1
        );
        assert!(
            gaps.iter().any(|g| g.is_some_and(|g| g > 0.2)),
            "a boot is off its peg and down: {gaps:?}"
        );
        assert!(
            rider.boot(&sim, 0).is_some_and(|b| b.y < 0.6)
                && rider.boot(&sim, 2).is_none()
                && rider.boot_gap(&sim, 2).is_none()
        );
    }
    if let Some(car) = v.car() {
        // Sitting at about the sag its springs were given, level.
        let travel = car.travel(&sim);
        let sag = car.plan.front.curves.sag;
        assert!(
            travel.iter().all(|t| *t > 0.3 * sag && *t < 3.0 * sag)
                && travel
                    .first()
                    .zip(travel.get(1))
                    .is_some_and(|(l, r)| (l - r).abs() < 0.02),
            "{kind:?}: {travel:?} for a sag of {sag}"
        );
        assert!(car.speed(&sim).abs() < 0.1);
    }
    Ok(())
}

each_kind!(at_rest: a_bike_at_rest_stands_on_its_wheels_idling, a_buggy_at_rest_stands_on_its_wheels_idling, a_coupe_at_rest_stands_on_its_wheels_idling);

fn driven(kind: Kind) -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let heading = -0.7;
    let mut v = Vehicle::spawn(&mut sim, kind, DVec3::ZERO, heading, step_of(kind), 1)?;
    let forward = DQuat::from_rotation_y(heading) * DVec3::NEG_Z;
    let right = DQuat::from_rotation_y(heading) * DVec3::X;
    let front = if kind == Kind::Bike { 1 } else { 2 };
    // The load on the front wheels and on the rear, and the fastest the engine has turned.
    let loads = |v: &Vehicle| {
        let load = |w: &Option<vehicles::Contact>| w.map_or(0.0, |c| c.load);
        let wheels = &v.telemetry().wheels;
        (
            wheels.iter().take(front).map(load).sum::<f64>(),
            wheels.iter().skip(front).map(load).sum::<f64>(),
        )
    };
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        60,
        |_, _| {},
    )?;

    // Flat out for a second and a half: it pulls away the way it faces, its weight going to the rear.
    let (mut most_revs, mut squat, mut opened) = (0.0f64, (0.0, 0.0), 0.0f64);
    run(&mut sim, &mut v, &ground, throttle(1.0), 450, |_, v| {
        let t = v.telemetry();
        most_revs = most_revs.max(t.rpm);
        opened = opened.max(t.opening);
        let (f, r) = loads(v);
        squat = (squat.0 + f, squat.1 + r);
        assert!(
            t.running && t.ridden && t.rpm <= t.limit * 1.1 && t.gear >= 1 && t.load <= 1.0 + 1e-9,
            "{kind:?}: {t:?}"
        );
    })?;
    let (origin, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
    let speed = v.telemetry().speed;
    assert!(
        speed > 4.0 && speed < 20.0 && origin.dot(forward) > 3.0 && origin.dot(right).abs() < 2.5,
        "{kind:?}: {speed} m/s at {origin}"
    );
    assert!(
        turned(heading, v.heading(&sim).unwrap_or(9.0)).abs() < 0.2 && origin.y.abs() < 0.15,
        "{kind:?} went straight"
    );
    assert!(
        most_revs > 2500.0 && opened > 0.9 && squat.1 > 1.15 * squat.0,
        "{kind:?}: {most_revs} rpm, loads {squat:?}"
    );
    // Its wheels turn at the speed it goes: a car's fronts, which nothing drives, exactly (a
    // bike's front is light under power, and lags; driven wheels may spin a little faster).
    for (k, (_, spin, radius)) in v.telemetry().hubs.iter().enumerate() {
        let rolling = spin * radius;
        let slack = if k < front && kind != Kind::Bike {
            0.05
        } else {
            0.25
        };
        assert!(
            (rolling - speed).abs() < slack * speed
                || k >= front && rolling > speed && rolling < 1.6 * speed,
            "{kind:?}: wheel {k} rolls at {rolling} m/s, going {speed}"
        );
    }

    // A second of steering right on a light throttle: it turns right, leaning on its outer wheels.
    // (A bike leaning left first swings on left: to lean right it steers left, out from under
    // its lean. It is upright within half a second, the time a rider's countersteer takes, and
    // it swings left no further than its bars point it, at speed·tan(bars)/(wheelbase·cos lean),
    // as a wheel rolling where it points does. By the end of the second it is turning right,
    // its heading over the last tenth.)
    let before = v.heading(&sim).ok_or(Error::UnknownId)?;
    let (mut leaning_left, mut steps, mut pointed_left) = (0usize, 0usize, 0.0f64);
    let steer = Controls {
        throttle: 0.3,
        steer: 0.5,
        ..Controls::default()
    };
    let (mut leaned, mut outer, mut inner) = (0.0f64, 0.0, 0.0);
    let mut headings = Vec::new();
    run(&mut sim, &mut v, &ground, steer, 240, |sim, v| {
        headings.extend(v.heading(sim));
        steps += 1;
        if let (Some(b), [front, rear, ..]) = (v.bike(), v.telemetry().hubs.as_slice()) {
            let (bars, lean) = (b.steer(sim).0, b.lean(sim));
            if lean < 0.0 {
                leaning_left = steps;
            }
            let wheelbase = front.0.distance(rear.0);
            pointed_left +=
                v.telemetry().speed * (-bars).max(0.0).tan() / (wheelbase * lean.cos()) / 240.0;
        }
        leaned = leaned.max(v.bike().map_or(0.0, |b| b.lean(sim)));
        let wheels = &v.telemetry().wheels;
        if let [Some(fl), Some(fr), ..] = wheels.as_slice() {
            (outer, inner) = (outer + fl.load, inner + fr.load);
        }
    })?;
    let swung = turned(before, v.heading(&sim).ok_or(Error::UnknownId)?);
    let (now, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
    // Over the last tenth of the second (24 steps), and the most it swung left on the way.
    let ending = match (
        headings.len().checked_sub(25).and_then(|k| headings.get(k)),
        headings.last(),
    ) {
        (Some(&a), Some(&b)) => turned(a, b),
        _ => 0.0,
    };
    let most_left = headings
        .iter()
        .map(|&h| turned(before, h))
        .fold(0.0, f64::max);
    assert!(
        kind == Kind::Bike
            && ending < 0.0
            && leaning_left <= 120
            && most_left <= pointed_left
            && swung > -1.5
            || swung < -0.03 && swung > -1.5 && (now - origin).dot(right) > 0.0,
        "{kind:?} turned {swung} rad, ending {ending} rad over the last tenth, at most {most_left} \
         left where its bars pointed it {pointed_left}, upright after {leaning_left} steps"
    );
    match v.bike() {
        // A bike leans into its turn, bars turned into it; a car rolls onto its outside wheels.
        Some(bike) => assert!(
            leaned > 0.05 && leaned < 0.9 && bike.steer(&sim).0.abs() < 0.6,
            "the bike leaned {leaned}"
        ),
        None => assert!(
            outer > 1.1 * inner,
            "{kind:?}: outer {outer}, inner {inner}"
        ),
    }
    if let Some(car) = v.car() {
        assert!(
            car.wheel_turn() < -0.05,
            "the steering wheel is turned: {}",
            car.wheel_turn()
        );
    }

    // A second of full brake, wheel straight: it slows hard, its weight on the front.
    let before = v.telemetry().speed;
    let (mut dive, mut slid) = ((0.0, 0.0), false);
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls {
            brake: 1.0,
            ..Controls::default()
        },
        210,
        |_, v| {
            let (f, r) = loads(v);
            dive = (dive.0 + f, dive.1 + r);
            slid |= v.telemetry().wheels.iter().flatten().any(|c| c.sliding);
        },
    )?;
    let after = v.telemetry().speed;
    assert!(
        after < before - 1.5 && after > -0.5 && dive.0 > 1.05 * dive.1,
        "{kind:?}: braked from {before} to {after} m/s, loads {dive:?}"
    );
    assert!(
        v.telemetry().ridden && v.telemetry().broken == 0 && sound(&sim),
        "{kind:?}: {:?}",
        v.telemetry()
    );
    let _ = slid;
    Ok(())
}

each_kind!(driven: a_bike_pulls_away_turns_and_brakes, a_buggy_pulls_away_turns_and_brakes, a_coupe_pulls_away_turns_and_brakes);

/// Ground with its own grip everywhere, on a slope.
struct Slope {
    plane: xpbd::Plane,
    grip: Grip,
}

impl Terrain for Slope {
    fn height(&self, at: DVec3) -> f64 {
        self.plane.height(at)
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        self.plane.sample(at)
    }
    fn material(&self, at: DVec3) -> xpbd::Material {
        self.plane.material(at)
    }
}

impl Ground for Slope {
    fn grip(&self, _x: f64, _z: f64) -> Grip {
        self.grip
    }
}

fn rolling_start(kind: Kind) -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let mut v = Vehicle::spawn(&mut sim, kind, DVec3::ZERO, 2.0, step_of(kind), 5)?;
    let forward = DQuat::from_rotation_y(2.0) * DVec3::NEG_Z;
    // Launched: everything moves at the speed, the wheels turning to match, the box in the
    // gear for it with the crank at the wheels' speed.
    v.launch(&mut sim, 18.0);
    v.in_gear(&sim);
    for id in v.bodies() {
        let b = sim.body(*id).ok_or(Error::UnknownId)?;
        assert!(b.velocity.distance(forward * 18.0) < 1e-9, "{kind:?}");
    }
    run(&mut sim, &mut v, &ground, throttle(0.2), 1, |_, _| {})?;
    let t = v.telemetry().clone();
    assert!(
        (t.speed - 18.0).abs() < 0.3 && t.gear >= 2 && t.rpm > 1500.0 && t.rpm < t.limit,
        "{kind:?}: {t:?}"
    );
    assert!(
        t.hubs
            .iter()
            .all(|(_, spin, radius)| (spin * radius - 18.0).abs() < 0.5),
        "{kind:?}: {:?}",
        t.hubs
    );
    // It rolls on as it was, upright, in that gear (the box does not hunt).
    let mut gears = vec![t.gear];
    run(&mut sim, &mut v, &ground, throttle(0.2), 150, |_, v| {
        if gears.last() != Some(&v.telemetry().gear) {
            gears.push(v.telemetry().gear);
        }
    })?;
    let t = v.telemetry();
    assert!(
        (t.speed - 18.0).abs() < 2.0
            && gears.len() <= 2
            && t.ridden
            && t.wheels.iter().all(Option::is_some),
        "{kind:?}: {t:?}, gears {gears:?}"
    );

    // By hand: the driver's gear stays whatever the revs say; the handbrake and an asked wheel
    // angle are a car's.
    v.set_manual(true);
    v.shift(false);
    let chosen = gears.last().map_or(1, |g| g - 1).max(1);
    run(&mut sim, &mut v, &ground, throttle(1.0), 90, |_, v| {
        assert_eq!(v.telemetry().gear, chosen, "{kind:?}")
    })?;
    v.set_manual(false);
    let before = (
        v.telemetry().speed,
        v.heading(&sim).ok_or(Error::UnknownId)?,
    );
    v.set_handbrake(f64::NAN);
    v.set_handbrake(7.0);
    v.set_wheel(Some(f64::INFINITY));
    v.set_wheel(Some(0.12));
    let mut rear_spin = f64::INFINITY;
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        240,
        |_, v| {
            let hubs = &v.telemetry().hubs;
            let fronts = hubs.iter().take(2).map(|h| h.1.abs()).fold(0.0, f64::max);
            let rears = hubs.iter().skip(2).map(|h| h.1.abs()).fold(0.0, f64::max);
            rear_spin = rear_spin.min(rears / fronts.max(1.0));
        },
    )?;
    let (slowed, swung) = (
        before.0 - v.telemetry().speed,
        turned(before.1, v.heading(&sim).ok_or(Error::UnknownId)?),
    );
    match v.car() {
        Some(car) => {
            // The lever holds the rear wheels back; the fronts are held at the angle, to the right.
            assert!(
                car.handbrake == 1.0
                    && car.wheel == Some(0.12)
                    && (rear_spin < 0.7 || car.plan.handbrake == 0.0),
                "{kind:?}: rears at {rear_spin} of the fronts' speed"
            );
            assert!(
                (slowed > 2.0 || car.plan.handbrake == 0.0) && swung < -0.1,
                "{kind:?}: slowed {slowed} m/s, turned {swung}"
            );
        }
        // A bike has neither: it coasts straight on.
        None => assert!(
            slowed < 2.5 && swung.abs() < 0.3,
            "the bike slowed {slowed} m/s and turned {swung}"
        ),
    }
    v.set_wheel(None);
    v.set_handbrake(0.0);
    assert!(
        v.car()
            .is_none_or(|car| car.handbrake == 0.0 && car.wheel.is_none())
    );
    Ok(())
}

each_kind!(rolling_start: a_bike_launched_rolls_in_gear, a_buggy_launched_rolls_in_gear_and_takes_its_handbrake, a_coupe_launched_rolls_in_gear_and_takes_its_handbrake);

#[test]
fn a_tyre_pulls_what_the_ground_gives_it_and_spins_or_slides_past_that() -> Result<(), Error> {
    // The coupé flat out for a second on hard earth, on soft sand and on ice.
    let mut reached = Vec::new();
    for (name, grip) in [
        ("earth", Grip::FIRM),
        (
            "sand",
            Grip {
                grip: 0.7,
                firmness: 0.3,
                rolling: 0.12,
            },
        ),
        (
            "ice",
            Grip {
                grip: 0.08,
                firmness: 1.0,
                rolling: 0.01,
            },
        ),
    ] {
        let mut sim = sim();
        let ground = Slope {
            plane: level().plane,
            grip,
        };
        let mut v = Vehicle::spawn(
            &mut sim,
            Kind::Coupe,
            DVec3::ZERO,
            0.0,
            step_of(Kind::Coupe),
            1,
        )?;
        let (mut slid, mut steps) = (0, 0);
        run(&mut sim, &mut v, &ground, throttle(1.0), 300, |_, v| {
            for c in v.telemetry().wheels.iter().skip(2).flatten() {
                assert!(c.grip == grip, "{name}: {c:?}");
                slid += usize::from(c.sliding);
                steps += 1;
            }
        })?;
        let t = v.telemetry();
        // It can pull no harder than the ground's grip on its weight.
        assert!(
            t.speed > 0.2 && t.speed < grip.grip * G * 1.0 * 1.1 + 0.5,
            "on {name} it reached {} m/s",
            t.speed
        );
        reached.push((t.speed, slid as f64 / steps.max(1) as f64));
    }
    let [earth, sand, ice] = reached.as_slice() else {
        panic!("three grounds");
    };
    assert!(
        earth.0 > sand.0 && sand.0 > 2.0 * ice.0 && ice.1 > 0.8 && earth.1 < 0.5,
        "earth {earth:?}, sand {sand:?}, ice {ice:?}"
    );

    Ok(())
}

#[test]
fn a_bikes_rider_asks_for_the_lean_its_speed_and_grip_can_hold() {
    for speed in [0.0, 0.5, 1.0, 2.0, 4.0, 8.0, 15.0, 40.0] {
        for grip in [0.2, 0.6, 1.0, 1.4] {
            let mut last = 0.0;
            for k in 0..=20 {
                let steer = k as f64 / 20.0;
                let lean = Bike::lean_asked(steer, speed, grip);
                // Right for right, mirrored for left, more for more steer, and never past
                // lying the bike down.
                assert!((lean + Bike::lean_asked(-steer, speed, grip)).abs() < 1e-12);
                assert!(
                    lean >= last - 1e-12 && lean < 1.2,
                    "steer {steer} at {speed} m/s on {grip}: {lean}"
                );
                last = lean;
            }
            assert_eq!(Bike::lean_asked(0.0, speed, grip), 0.0);
            // Moving, more grip holds more lean.
            if speed >= 8.0 {
                assert!(
                    last > 0.1 && Bike::lean_asked(1.0, speed, grip + 0.2) > last,
                    "at {speed} m/s on {grip}: {last}"
                );
            }
        }
    }
}

#[test]
fn a_car_is_built_from_its_plan_and_one_without_a_seat_drives_itself() -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    // The coupé with nobody in it answers its controls; nobody can be seated in it.
    let plan = coupe::unmanned();
    assert!(plan.seat.is_none() && coupe::plan().seat.is_some() && buggy::plan().seat.is_some());
    let mut v = Vehicle::spawn_car(
        &mut sim,
        Kind::Coupe,
        plan,
        DVec3::ZERO,
        0.0,
        step_of(Kind::Coupe),
        2,
    )?;
    assert!(
        v.rider().is_none() && v.buggy().is_none() && v.car().is_some() && !v.dismount(&mut sim)
    );
    assert_eq!(
        v.mount(&mut sim).err(),
        Some(Error::OutOfRange("seats", 0.0))
    );
    let bodies = v.bodies().len();
    run(&mut sim, &mut v, &ground, throttle(1.0), 300, |_, _| {})?;
    let t = v.telemetry();
    assert!(
        t.ridden && t.speed > 3.0 && v.bodies().len() == bodies,
        "nobody aboard, it reached {} m/s",
        t.speed
    );
    assert_eq!(
        v.stand_up_clear(&mut sim, &ground, [((20.0, 0.0), 0.0)])
            .err(),
        Some(Error::OutOfRange("seats", 0.0))
    );
    v.remove(&mut sim);

    // Set up for drifting: the rear axle nearly locked, more steering lock, tyres as stiff
    // along as across.
    let (stock, mut drift) = (coupe::plan(), coupe::plan());
    coupe::for_drifting(&mut drift);
    assert!(
        drift.differential.lock > stock.differential.lock
            && drift.differential.preload >= stock.differential.preload
    );
    assert!(
        drift.steering.lock > stock.steering.lock && drift.steering.travel > stock.steering.travel
    );
    assert!(
        drift.front.wheel.tyre.driving == drift.front.wheel.tyre.cornering
            && drift.wheelspin != stock.wheelspin
    );

    // A plan with numbers changed builds that car: heavier, it weighs more; undressed, only
    // its driver is drawn.
    let weigh = |sim: &mut Sim, plan: Plan| -> Result<(f64, usize), Error> {
        let v = Vehicle::spawn_car(sim, Kind::Buggy, plan, DVec3::ZERO, 0.0, DT, 4)?;
        let found = (mass(sim, &v), v.looks().len());
        v.remove(sim);
        Ok(found)
    };
    let (stock, looks) = weigh(&mut sim, buggy::plan())?;
    let mut heavy = buggy::plan();
    heavy.floor.mass += 100.0;
    heavy.dress = None;
    let (heavier, bare) = weigh(&mut sim, heavy)?;
    assert!(
        (heavier - stock - 100.0).abs() < 1e-6 && bare < looks && bare >= 1,
        "{stock} kg and {heavier} kg; {looks} and {bare} looks"
    );
    // A plan that cannot be built is refused, and nothing of it is left in the sim.
    let mut broken = buggy::plan();
    broken.engine_block.mass = -1.0;
    assert!(Vehicle::spawn_car(&mut sim, Kind::Buggy, broken, DVec3::ZERO, 0.0, DT, 4).is_err());
    let mut broken = buggy::plan();
    broken.front.wheel.rim_mass = f64::NAN;
    assert!(Vehicle::spawn_car(&mut sim, Kind::Buggy, broken, DVec3::ZERO, 0.0, DT, 4).is_err());
    assert_eq!(
        (
            sim.bodies().count(),
            sim.joints().count(),
            sim.beams().count()
        ),
        (1, 0, 0)
    );
    Ok(())
}

#[test]
fn the_same_drive_goes_the_same_way_bit_for_bit() -> Result<(), Error> {
    let drive = |kind: Kind| -> Result<Vec<u64>, Error> {
        let (mut sim, ground) = (sim(), level());
        let mut v = Vehicle::spawn(
            &mut sim,
            kind,
            DVec3::new(1.0, 0.0, 2.0),
            0.3,
            step_of(kind),
            1,
        )?;
        v.launch(&mut sim, 6.0);
        let controls = Controls {
            throttle: 0.8,
            steer: -0.4,
            lean: 0.3,
            ..Controls::default()
        };
        run(&mut sim, &mut v, &ground, controls, 100, |_, _| {})?;
        let numbers = sim.bodies().flat_map(|(_, b)| {
            let (p, q, w) = (b.position, b.rotation, b.angular_velocity);
            [p.x, p.y, p.z, q.x, q.y, q.z, q.w, w.x, w.y, w.z]
        });
        Ok(numbers
            .map(f64::to_bits)
            .chain([v.telemetry().rpm.to_bits()])
            .collect())
    };
    for kind in KINDS {
        assert!(
            drive(kind)? == drive(kind)?,
            "{kind:?} went another way the second time"
        );
    }
    Ok(())
}

/// A car stopped on a hill with no one on the pedals stays where it stopped: it holds itself on
/// its brakes at a stop. Coupé and buggy, facing up, down and across slopes of 5 and 20 %
/// (a parking brake must hold about 18 %), on grippy ground, set down on it (`place`): over its
/// third and fourth seconds it moves under a centimetre.
#[test]
fn a_car_stopped_on_a_hill_stays_there() -> Result<(), Error> {
    let mut failures = Vec::new();
    for kind in [Kind::Coupe, Kind::Buggy] {
        for grade in [0.05f64, 0.2] {
            for heading in [
                -std::f64::consts::FRAC_PI_2,
                0.0,
                std::f64::consts::FRAC_PI_2,
            ] {
                let mut sim = sim();
                let ground = Slope {
                    plane: xpbd::Plane::tilted(
                        DVec3::ZERO,
                        grade.atan(),
                        xpbd::Material::new(0.9, 0.8, 0.0),
                    ),
                    grip: Grip {
                        grip: 1.0,
                        firmness: 1.0,
                        rolling: 0.015,
                    },
                };
                let mut v =
                    Vehicle::spawn(&mut sim, kind, DVec3::Y * 3.0, heading, step_of(kind), 1)?;
                v.place(&mut sim, &ground, (0.0, 0.0), heading);
                let second = (1.0 / step_of(kind)) as usize;
                run(
                    &mut sim,
                    &mut v,
                    &ground,
                    Controls::default(),
                    2 * second,
                    |_, _| {},
                )?;
                let (from, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
                run(
                    &mut sim,
                    &mut v,
                    &ground,
                    Controls::default(),
                    2 * second,
                    |_, _| {},
                )?;
                let (to, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
                let moved = to.distance(from);
                if moved > 0.01 {
                    failures.push(format!(
                        "{kind:?} on {:.0} % facing {heading:.2}: moved {moved:.3} m in two seconds",
                        grade * 100.0
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

/// A vehicle set down on a slope (`place`) stands along it on every wheel and settles on its
/// springs where it was put, as on the level: not dropped from level onto its downhill wheels,
/// nor set into the hill. Coupé and buggy facing up, down and across slopes of 10, 20 and 30 %;
/// the bike up and down them (across one it stands as its rider balances it). Over a second:
/// every wheel on the ground at its end, its chassis never faster than a drop of 2 cm would make
/// it (0.63 m/s: set down gently, not dropped); it moves
/// under 10 cm (half the shortest travel of the three, the coupé's: a settle on its springs, not
/// a slide; that it then stays is `a_car_stopped_on_a_hill_stays_there`). (Its light
/// parts, the steering wheel set each step where its column holds it and the rider's limbs,
/// move on their own as it settles, on the level too.)
#[test]
fn a_vehicle_set_down_on_a_slope_stands_on_its_wheels() -> Result<(), Error> {
    use std::f64::consts::FRAC_PI_2;
    let mut failures = Vec::new();
    for kind in KINDS {
        for grade in [0.1f64, 0.2, 0.3] {
            let headings: &[f64] = if kind == Kind::Bike {
                &[-FRAC_PI_2, FRAC_PI_2]
            } else {
                &[-FRAC_PI_2, 0.0, FRAC_PI_2]
            };
            for &heading in headings {
                let mut sim = sim();
                let ground = Slope {
                    plane: xpbd::Plane::tilted(
                        DVec3::ZERO,
                        grade.atan(),
                        xpbd::Material::new(0.9, 0.8, 0.0),
                    ),
                    grip: Grip {
                        grip: 1.0,
                        firmness: 1.0,
                        rolling: 0.015,
                    },
                };
                let mut v =
                    Vehicle::spawn(&mut sim, kind, DVec3::Y * 3.0, heading, step_of(kind), 1)?;
                v.place(&mut sim, &ground, (0.0, 0.0), heading);
                let (from, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
                let mut fastest = 0.0f64;
                let second = (1.0 / step_of(kind)) as usize;
                run(
                    &mut sim,
                    &mut v,
                    &ground,
                    Controls::default(),
                    second,
                    |sim, v| {
                        if let Some(b) = sim.body(v.focus_body()) {
                            fastest = fastest.max(b.velocity.length());
                        }
                    },
                )?;
                let (to, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
                let down = v.telemetry().wheels.iter().all(Option::is_some);
                let moved = to.distance(from);
                if !down || fastest > (2.0 * G * 0.02).sqrt() || moved > 0.1 {
                    failures.push(format!(
                        "{kind:?} on {:.0} % facing {heading:.2}: every wheel down {down}, its chassis at most {fastest:.2} m/s, moved {moved:.3} m",
                        grade * 100.0
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

/// A wheel braked while it turns slows at the brake's torque over its inertia and no faster (its
/// pads slide at their torque), and once stopped it stays stopped: the coupé's front wheel, its
/// carrier held, spun at 40 rad/s off the ground and braked hard, slows over its first two steps
/// at brake / inertia within a tenth; its hub, the disc the pads grip, comes to rest within their
/// give of where it stopped (not pulled back), and over the last half second nothing turns. (Its
/// rim rings on its spokes against the held hub, and springs back the spokes' wind-up.)
#[test]
fn a_wheel_braked_slows_at_its_brakes_torque_and_stays_stopped() -> Result<(), Error> {
    use vehicles::rig::Rig;
    use vehicles::wheel::Wheel;
    let mut sim = sim();
    let dt = step_of(Kind::Coupe);
    let centre = DVec3::Y * 5.0;
    let carrier = sim.add_body(xpbd::Body::fixed(centre, DQuat::IDENTITY))?;
    let spec = coupe::plan().front.wheel;
    let mut wheel = {
        let mut rig = Rig::new(&mut sim, DVec3::ZERO, 0.0, 1, dt);
        Wheel::build(&mut rig, carrier, centre, spec)?
    };
    let inertia = spec.rim_inertia.0 + 0.5 * spec.hub_mass * 0.1 * 0.1;
    for id in [wheel.hub, wheel.rim] {
        if let Some(b) = sim.body_mut(id) {
            b.angular_velocity = DVec3::NEG_X * 40.0;
        }
    }
    let from = wheel.spin(&sim);
    let axle = wheel.axle;
    let hub = |sim: &Sim| sim.joint_coordinate(axle).map_or(0.0, |(a, _)| a);
    let (mut slowed, mut stopped, mut late) = (0.0, None, 0.0f64);
    let (mut half, mut end) = (0.0, 0.0);
    for k in 1..=(1.0 / dt) as usize {
        wheel.hold(&mut sim, spec.brake, dt)?;
        sim.step(dt, None)?;
        let spin = wheel.spin(&sim);
        if k == 2 {
            slowed = (from - spin) / (2.0 * dt);
        }
        if stopped.is_none() && spin < 0.5 {
            stopped = Some(hub(&sim));
        }
        if k as f64 * dt <= 0.5 {
            half = hub(&sim);
        } else {
            late = late.max((hub(&sim) - half).abs());
        }
        end = hub(&sim);
    }
    let should = spec.brake / inertia;
    let back = stopped.map_or(f64::INFINITY, |s| (end - s).abs());
    assert!(
        (slowed - should).abs() < 0.1 * should && back < 0.005 && late < 0.001,
        "from {from:.1} rad/s it slowed at {slowed:.0} rad/s², at its brake's torque {should:.0}; its hub came to rest {back:.4} rad from where it stopped and turned {late:.4} rad over the last half second"
    );
    Ok(())
}

/// A tyre pulls less sliding than at its peak, as rubber does: a coupé sliding sideways over dry
/// asphalt at 15 m/s, its wheels square to the slide, slows over its first half second at about
/// four fifths of what its tyres hold at their peak (the share a passenger tyre keeps sliding
/// outright). Its tyres follow half a change in load, so at their peak they hold about 0.9 of
/// grip x g; sliding, between 0.65 and 0.85.
#[test]
fn a_car_sliding_sideways_slows_at_its_tyres_sliding_grip() -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let mut v = Vehicle::spawn(
        &mut sim,
        Kind::Coupe,
        DVec3::ZERO,
        0.0,
        step_of(Kind::Coupe),
        1,
    )?;
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        240,
        |_, _| {},
    )?;
    let car = v.car().ok_or(Error::UnknownId)?;
    let grip = car.wheels.iter().map(|w| w.spec.tyre.grip).sum::<f64>() / car.wheels.len() as f64;
    for id in v.bodies().to_vec() {
        if let Some(b) = sim.body_mut(id) {
            b.velocity = DVec3::X * 15.0;
        }
    }
    let mass_velocity = |sim: &Sim, v: &Vehicle| {
        let bodies = v
            .bodies()
            .iter()
            .filter_map(|id| sim.body(*id))
            .filter(|b| b.is_dynamic());
        let (m, p) = bodies.fold((0.0, DVec3::ZERO), |(m, p), b| {
            (m + b.mass(), p + b.velocity * b.mass())
        });
        p / m.max(1e-9)
    };
    let before = mass_velocity(&sim, &v).x;
    run(
        &mut sim,
        &mut v,
        &ground,
        Controls::default(),
        120,
        |_, _| {},
    )?;
    let after = mass_velocity(&sim, &v).x;
    let slowed = (before - after) / 0.5 / (grip * G);
    assert!(
        (0.65..0.85).contains(&slowed),
        "sliding sideways it slowed at {slowed:.2} of grip x g"
    );
    Ok(())
}
