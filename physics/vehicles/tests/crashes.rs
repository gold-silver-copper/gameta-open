//! The three vehicles crashed, and picked up again: what breaks, what is reported, and that a
//! wreck can be set down, stood up and ridden away.

mod support;

use support::absorbed::Absorbed;
use support::*;
use vehicles::{Controls, Kind, Vehicle};
use xpbd::{BodyId, DQuat, DVec3, Error};

fn crashed(kind: Kind) -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let wall = wall(&mut sim, -10.0)?;
    let mut v = Vehicle::spawn(&mut sim, kind, DVec3::ZERO, 0.0, step_of(kind), 1)?;
    let (joints, beams) = (sim.joints().count(), sim.beams().count());
    v.launch(&mut sim, 25.0);
    v.in_gear(&sim);
    let moving: f64 = v
        .bodies()
        .iter()
        .filter_map(|id| sim.body(*id))
        .map(|b| b.kinetic_energy())
        .sum();
    let mut absorbed = Absorbed::default();
    let (mut broken, mut hardest, mut on_rider, mut thrown_at) = (0, 0.0f64, 0, None);
    let mut first_hit = None;
    for step in 0..540 {
        v.drive(&mut sim, &ground, &Controls::default(), step_of(kind))?;
        sim.step(step_of(kind), Some(&ground))?;
        absorbed.after_step(&sim);
        let t = v.telemetry();
        broken += t.broken;
        for hit in &t.impacts {
            // Hits are where things touched: at the wall, on the ground, or part on part.
            assert!(
                hit.point.is_finite() && hit.speed > 1.5 && hit.speed < 45.0,
                "{kind:?}: {hit:?}"
            );
            hardest = hardest.max(hit.speed);
            on_rider += usize::from(hit.rider);
            first_hit.get_or_insert(step);
        }
        if !t.ridden && thrown_at.is_none() {
            thrown_at = Some(step);
        }
        // Nothing goes through the wall, whatever comes off.
        for id in v.bodies() {
            let z = sim.body(*id).map_or(f64::NAN, |b| b.position.z);
            assert!(z > -10.4, "{kind:?} step {step}: a part at z = {z}");
        }
    }
    assert!(sound(&sim) && sim.events().recovered.is_empty());
    // It reached the wall after 0.4 s at 25 m/s, hit it hard, and things broke: beams snapped,
    // and the work of bending is a good part of the energy it came with.
    let lost = (beams - sim.beams().count(), joints - sim.joints().count());
    assert!(
        first_hit.is_some_and(|s| s > 60 && s < 130) && hardest > 15.0,
        "{kind:?}: first hit at {first_hit:?}, hardest {hardest} m/s"
    );
    assert!(
        broken >= 5 && lost.0 >= broken && lost.0 < beams / 2,
        "{kind:?}: {broken} reported broken, {lost:?} gone"
    );
    let bent = absorbed.total(&sim);
    assert!(
        bent > 0.05 * moving && bent < moving,
        "{kind:?}: {bent} J absorbed of {moving} J"
    );
    let stopped = v.frame(&sim).ok_or(Error::UnknownId)?.0;
    assert!(
        stopped.z > -10.2 && stopped.z < -6.0 && v.telemetry().speed.abs() < 3.0,
        "{kind:?} ended at {stopped}"
    );
    let rider = v.rider().ok_or(Error::UnknownId)?;
    match v.car() {
        None => {
            // The bike's rider is thrown off within the half second after the hit, takes hits
            // of his own, and the engine dies.
            assert!(
                thrown_at.is_some_and(|s| s < 300)
                    && rider.thrown
                    && !rider.steering()
                    && on_rider > 0,
                "thrown at {thrown_at:?}"
            );
            assert!(!v.telemetry().running && !v.telemetry().ridden);
        }
        Some(car) => {
            // A car's driver is held by the harness; the chassis is bent out of the shape it
            // was built in, and something that could come off did.
            assert!(
                thrown_at.is_none() && !rider.thrown && v.telemetry().ridden,
                "{kind:?}: thrown at {thrown_at:?}"
            );
            let (origin, turn) = v.frame(&sim).ok_or(Error::UnknownId)?;
            let dents = car.nodes.iter().zip(&car.rest).filter_map(|(id, rest)| {
                let b = sim.body(*id)?;
                Some((turn.inverse() * (b.position - origin)).distance(*rest))
            });
            let deepest = dents.fold(0.0, f64::max);
            assert!(
                deepest > 0.05 && deepest < 2.0,
                "{kind:?}: its deepest dent is {deepest} m"
            );
            let off = car.loose.iter().filter(|id| !held(&sim, **id)).count();
            assert!(
                off >= 1 && off < car.loose.len(),
                "{kind:?}: {off} of {} loose parts came off",
                car.loose.len()
            );
        }
    }

    // Picking the wreck up. The rider gets off (his parts and looks with him); the wreck is set
    // down level, at rest, just clear of the ground, at the first spot that is clear: not in the
    // wall, where the first is.
    let (bodies, looks) = (v.bodies().len(), v.looks().len());
    assert!(v.dismount(&mut sim) && !v.dismount(&mut sim));
    assert!(v.bodies().len() == bodies - 11 && v.looks().len() < looks && v.rider().is_none());
    let lying: Vec<(BodyId, DVec3)> = v
        .bodies()
        .iter()
        .filter_map(|id| Some((*id, sim.body(*id)?.position)))
        .collect();
    let in_wall = ((0.0, -10.3), 0.0);
    assert!(
        !v.set_down_clear(&mut sim, &ground, [in_wall, in_wall]),
        "{kind:?}: no room in a wall"
    );
    assert!(sim.overlap(v.bodies(), &[wall]));
    let spot = ((30.0, 5.0), 1.0);
    assert!(
        v.set_down_clear(&mut sim, &ground, [in_wall, spot, ((60.0, 0.0), 0.0)]),
        "{kind:?}"
    );
    let (origin, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
    assert!(
        (origin.x - 30.0).abs() < 1e-6 && (origin.z - 5.0).abs() < 1e-6 && origin.y.abs() < 0.6,
        "{kind:?} set down at {origin}"
    );
    assert!(
        turned(1.0, v.heading(&sim).ok_or(Error::UnknownId)?).abs() < 1e-6
            && !sim.overlapping(v.bodies())
    );
    let (mut moved, mut lowest) = (0, f64::INFINITY);
    for (id, was) in &lying {
        let b = sim.body(*id).ok_or(Error::UnknownId)?;
        if b.position.distance(*was) > 1.0 {
            // What is still part of it came along, at rest.
            assert!(
                b.velocity == DVec3::ZERO
                    && b.angular_velocity == DVec3::ZERO
                    && b.position.distance(origin) < 6.0
            );
            moved += 1;
            lowest = lowest.min(b.position.y);
        } else {
            // What was knocked off stays where it lay.
            assert!(
                !held(&sim, *id) || *id == v.car().map_or(*id, |c| c.steering),
                "{kind:?}: a held part was left behind"
            );
        }
    }
    assert!(
        moved > lying.len() / 2 && moved <= lying.len() && lowest > 0.0 && lowest < 0.7,
        "{kind:?}: {moved} of {} parts moved",
        lying.len()
    );

    // Stood up with a new rider: not where there is no room (then it is left exactly as it
    // lay, nobody on it), but at the first clear spot after.
    let before: Vec<DVec3> = v
        .bodies()
        .iter()
        .filter_map(|id| sim.body(*id))
        .map(|b| b.position)
        .collect();
    assert_eq!(
        v.stand_up_clear(&mut sim, &ground, [in_wall]).err(),
        Some(Error::NoRoom),
        "{kind:?}"
    );
    assert_eq!(
        v.stand_up_clear(&mut sim, &ground, []).err(),
        Some(Error::NoRoom),
        "{kind:?}"
    );
    let after: Vec<DVec3> = v
        .bodies()
        .iter()
        .filter_map(|id| sim.body(*id))
        .map(|b| b.position)
        .collect();
    assert!(
        before == after && v.rider().is_none() && !v.telemetry().ridden,
        "{kind:?}: put back as it lay"
    );
    let seated = v.stand_up_clear(&mut sim, &ground, [in_wall, ((45.0, -8.0), -2.0)])?;
    assert!(
        !seated.is_empty()
            && v.bodies().len() == bodies
            && v.telemetry().ridden
            && !sim.overlapping(v.bodies())
    );
    assert!(
        v.rider().is_some_and(|r| !r.thrown && r.bodies.len() == 11)
            && v.looks().iter().all(|look| look.drawn(&sim))
    );
    let (origin, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
    assert!(
        (origin.x - 45.0).abs() < 1e-6
            && (origin.z + 8.0).abs() < 1e-6
            && turned(-2.0, v.heading(&sim).unwrap_or(9.0)).abs() < 1e-6
    );
    // And it can be started and sat on again: a second later it is still there, nothing thrown.
    let start = Controls {
        start: true,
        ..Controls::default()
    };
    run(&mut sim, &mut v, &ground, start, 240, |_, _| {})?;
    let t = v.telemetry();
    let (now, _) = v.frame(&sim).ok_or(Error::UnknownId)?;
    assert!(
        sound(&sim)
            && now.distance(origin) < 1.5
            && t.speed.abs() < 1.5
            && t.impacts.iter().all(|hit| hit.speed < 10.0),
        "{kind:?}: {t:?}"
    );
    assert!(kind == Kind::Bike || t.running, "{kind:?}: its engine runs");
    Ok(())
}

#[test]
fn a_bike_crashed_into_a_wall_throws_its_rider_and_is_picked_up() -> Result<(), Error> {
    crashed(Kind::Bike)
}

#[test]
fn a_buggy_crashed_into_a_wall_crumples_and_is_picked_up() -> Result<(), Error> {
    crashed(Kind::Buggy)
}

#[test]
fn a_coupe_crashed_into_a_wall_crumples_and_is_picked_up() -> Result<(), Error> {
    crashed(Kind::Coupe)
}

/// A bike lying on its side with its thrown rider on the ground beside it is set down upright on
/// its wheels: the rider has let go of it, so is not carried with it (carried, they swing under
/// the bike as it is stood up, and the bike is set down floating over them).
#[test]
fn a_thrown_rider_is_left_where_they_lie_when_their_bike_is_set_down() -> Result<(), Error> {
    let (mut sim, ground) = (sim(), level());
    let mut bike = Vehicle::spawn(&mut sim, Kind::Bike, DVec3::ZERO, 0.0, DT, 1)?;
    let rider = bike.rider().ok_or(Error::UnknownId)?.clone();
    for hold in rider.holds.iter().flatten() {
        sim.remove_joint(*hold);
    }
    bike.drive(&mut sim, &ground, &Controls::default(), DT)?;
    assert!(bike.rider().is_some_and(|r| r.thrown));
    // On its side, and the rider lying a metre off on the side its wheels now point to.
    let (at, turn) = bike.frame(&sim).ok_or(Error::UnknownId)?;
    let side = DQuat::from_axis_angle(turn * DVec3::Z, std::f64::consts::FRAC_PI_2);
    for id in bike.bodies().iter().filter(|id| !rider.bodies.contains(id)) {
        if let Some(b) = sim.body_mut(*id) {
            b.position = at + side * (b.position - at);
            b.rotation = (side * b.rotation).normalize();
        }
    }
    let pelvis = sim.body(rider.pelvis).ok_or(Error::UnknownId)?.position;
    let lying = at + side * DVec3::NEG_Y - pelvis;
    for id in rider.bodies.iter() {
        if let Some(b) = sim.body_mut(*id) {
            b.position += lying;
        }
    }
    assert!(bike.set_down_clear(&mut sim, &ground, [((10.0, 0.0), 0.0)]));
    // Its tyres stand on the ground.
    let low = bike
        .bodies()
        .iter()
        .filter(|id| !rider.bodies.contains(id))
        .filter_map(|id| sim.body(*id))
        .filter_map(|b| match &b.collider.as_ref()?.shape {
            xpbd::Shape::Sphere { radius } => Some(b.position.y - radius),
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        low.abs() < 0.05,
        "the bike's lowest wheel is {low:.2} m off the ground"
    );
    // And the rider lies where they were.
    let now = sim.body(rider.pelvis).ok_or(Error::UnknownId)?.position;
    assert!(
        now.distance(pelvis + lying) < 1e-9,
        "the rider was moved to {now}"
    );
    Ok(())
}

/// A buggy and a bike meet head on, over six meetings (the bike off to one side or the other,
/// each a little faster or slower): they meet and each feels the hit, no vehicle's own parts touch
/// each other, neither goes through the other, the buggy is slowed and the bike goes no further its
/// way; and the bike cannot be set down on the buggy, only where there is room.
#[test]
fn two_vehicles_meet_each_other_and_a_tyre_stands_on_what_it_is_on() -> Result<(), Error> {
    let ground = level();
    for (case, (across, buggy_speed, bike_speed)) in [
        (0.2, 7.0, 7.0),
        (-0.3, 7.0, 7.0),
        (0.5, 6.0, 8.0),
        (0.0, 8.0, 6.0),
        (-0.6, 7.5, 7.0),
        (0.35, 6.5, 7.5),
    ]
    .into_iter()
    .enumerate()
    {
        let mut sim = sim();
        // Towards each other, 9 m apart.
        let mut buggy = Vehicle::spawn(&mut sim, Kind::Buggy, DVec3::ZERO, 0.0, DT, 1)?;
        let mut bike = Vehicle::spawn(
            &mut sim,
            Kind::Bike,
            DVec3::new(across, 0.0, -9.0),
            std::f64::consts::PI,
            DT,
            2,
        )?;
        assert!(!sim.overlap(buggy.bodies(), bike.bodies()));
        buggy.launch(&mut sim, buggy_speed);
        bike.launch(&mut sim, bike_speed);
        let (mut met, mut felt) = (false, (0, 0));
        for _ in 0..360 {
            buggy.drive(&mut sim, &ground, &Controls::default(), DT)?;
            bike.drive(&mut sim, &ground, &Controls::default(), DT)?;
            sim.step(DT, Some(&ground))?;
            let (ours, theirs) = (buggy.bodies(), bike.bodies());
            met |= sim.contacts().iter().any(|c| {
                ours.contains(&c.a) && theirs.contains(&c.b)
                    || ours.contains(&c.b) && theirs.contains(&c.a)
            });
            // One vehicle's own parts never touch each other (but its rider, who sits on its seat).
            let riders: Vec<BodyId> = [&buggy, &bike]
                .iter()
                .filter_map(|v| v.rider())
                .flat_map(|r| r.bodies)
                .collect();
            let own = |c: &xpbd::ContactReport| {
                ours.contains(&c.a) && ours.contains(&c.b)
                    || theirs.contains(&c.a) && theirs.contains(&c.b)
            };
            assert!(
                !sim.contacts()
                    .iter()
                    .any(|c| own(c) && !riders.contains(&c.a) && !riders.contains(&c.b)),
                "case {case}"
            );
            felt = (
                felt.0 + buggy.telemetry().impacts.len(),
                felt.1 + bike.telemetry().impacts.len(),
            );
        }
        assert!(
            met && felt.0 > 0 && felt.1 > 0 && sound(&sim),
            "case {case}: they met: {met}, hits felt {felt:?}"
        );
        // Neither went through the other: the buggy was slowed, and the bike stopped or was
        // thrown back (it was going +z; which way it now faces is the tumble's).
        let (b, k) = (
            buggy.frame(&sim).ok_or(Error::UnknownId)?.0,
            bike.frame(&sim).ok_or(Error::UnknownId)?.0,
        );
        let on = sim
            .body(bike.focus_body())
            .ok_or(Error::UnknownId)?
            .velocity
            .z;
        assert!(
            b.z > k.z - 1.0 && buggy.telemetry().speed < buggy_speed - 0.5 && on < 1.0,
            "case {case}: buggy at {b}, bike at {k} going on at {on:.2} m/s"
        );
        // The bike cannot be set down on the buggy, and is where there is room.
        let on_buggy = ((b.x, b.z), 0.0);
        assert!(
            !bike.set_down_clear(&mut sim, &ground, [on_buggy]),
            "case {case}"
        );
        assert!(
            bike.set_down_clear(&mut sim, &ground, [on_buggy, ((b.x + 6.0, b.z), 0.0)]),
            "case {case}"
        );
    }

    let mut sim = sim();
    // A tyre on a body grips by that body's surface and says which body it stands on.
    let slab = xpbd::Body::fixed(DVec3::new(20.0, 0.25, 0.0), xpbd::DQuat::IDENTITY).with_collider(
        xpbd::Collider::new(
            xpbd::Shape::cuboid(DVec3::new(4.0, 0.25, 4.0))?,
            xpbd::Material::new(0.55, 0.5, 0.0),
        ),
    );
    let slab = sim.add_body(slab)?;
    let mut coupe = Vehicle::spawn(
        &mut sim,
        Kind::Coupe,
        DVec3::new(20.0, 0.5, 0.0),
        0.0,
        step_of(Kind::Coupe),
        3,
    )?;
    run(
        &mut sim,
        &mut coupe,
        &ground,
        Controls::default(),
        150,
        |_, _| {},
    )?;
    let wheels = &coupe.telemetry().wheels;
    assert!(
        wheels.len() == 4
            && wheels.iter().all(|w| w.is_some_and(|c| c.on == slab
                && c.grip.grip == 0.55
                && c.grip.firmness == 1.0
                && (c.point.y - 0.5).abs() < 0.03)),
        "{wheels:?}"
    );
    assert!(coupe.telemetry().speed.abs() < 0.1);
    Ok(())
}
