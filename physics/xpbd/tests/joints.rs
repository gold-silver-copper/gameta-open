//! Joints: what each kind holds and lets move, its limits, drives, readouts, breaking and
//! plastic bending; kinematic bodies; and a jointed figure.

mod common;

use common::*;
use xpbd::*;

const INF: f64 = f64::INFINITY;

fn rigid(at: DVec3, mass: f64) -> Result<Body, Error> {
    Body::dynamic(at, DQuat::IDENTITY, mass, DVec3::new(0.3, 0.5, 0.4) * mass)
}

fn drive(stiffness: f64, damping: f64, max_force: f64) -> Option<Drive> {
    Some(Drive {
        stiffness,
        damping,
        max_force,
    })
}

fn hinge(limits: Option<(f64, f64)>, drive: Option<Drive>, target: f64, speed: f64) -> JointKind {
    JointKind::Hinge {
        limits,
        drive,
        target,
        target_speed: speed,
    }
}

fn slider(limits: Option<(f64, f64)>, drive: Option<Drive>, target: f64) -> JointKind {
    JointKind::Prismatic {
        limits,
        drive,
        target,
        target_speed: 0.0,
    }
}

/// The angle a body has turned from where it was built, about `axis`.
fn turned_about(sim: &Sim, id: BodyId, axis: DVec3) -> f64 {
    let q = sim.body(id).map_or(DQuat::IDENTITY, |b| b.rotation);
    let other = axis.any_orthonormal_vector();
    let now = q * other;
    other.cross(now).dot(axis).atan2(other.dot(now))
}

#[test]
fn a_joint_holds_a_weight_and_reads_the_force_and_torque_it_holds_it_with() -> Result<(), Error> {
    let mass = 12.0;
    let kinds = [
        JointKind::Fixed,
        slider(Some((0.0, 0.0)), None, 0.0),
        hinge(Some((0.0, 0.0)), None, 0.0, 0.0),
        JointKind::Ball {
            swing: Some(0.0),
            twist: Some((0.0, 0.0)),
            drive: None,
            target: DQuat::IDENTITY,
        },
        JointKind::ball(),
    ];
    for kind in kinds {
        // Held at its centre, and (by all but the bare ball joint) out on an arm half a metre long.
        for arm in [0.0, 0.5] {
            if arm > 0.0 && kind == JointKind::ball() {
                continue;
            }
            for world_first in [true, false] {
                let mut sim = game();
                let at = DVec3::new(1.0, 2.0, 3.0);
                let id = sim.add_body(rigid(at, mass)?)?;
                let anchor = at + DVec3::Z * arm;
                let (a, b) = if world_first {
                    (BodyId::WORLD, id)
                } else {
                    (id, BodyId::WORLD)
                };
                let joint = sim.add_joint(a, b, anchor, DQuat::IDENTITY, kind)?;
                run(&mut sim, None, DT, 150)?;
                let body = sim.body(id).ok_or(Error::UnknownId)?;
                assert!(
                    body.position.distance(at) < 2e-3 && body.velocity.length() < 0.02,
                    "{kind:?}: at {}",
                    body.position
                );
                assert!(
                    turned_about(&sim, id, DVec3::X).abs() < 4e-3,
                    "{kind:?} on an arm of {arm}"
                );
                // The readout is what the joint does to its second body: holds the weight up,
                // or (the second being the world) hangs the weight on it.
                let j = sim.joint(joint).ok_or(Error::UnknownId)?;
                let up = if world_first { 1.0 } else { -1.0 };
                let weight = DVec3::Y * (mass * G * up);
                assert!(
                    j.force().distance(weight) < 0.02 * mass * G,
                    "{kind:?}: {} N",
                    j.force()
                );
                // And the turning it takes to hold the arm level: the weight times the arm.
                let turning = j.torque().length();
                assert!(
                    (turning - mass * G * arm).abs() < 0.03 * mass * G * arm + 0.05,
                    "{kind:?}: {} N m on an arm of {arm}",
                    j.torque()
                );
                assert!(sim.events().broken_joints.is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn a_hinge_turns_about_its_axis_only_within_its_limits() -> Result<(), Error> {
    let mut seq = Seq(60);
    for case in 0..12 {
        let mut sim = game();
        // A hinge any way round in space, between the world or another body and a bar.
        let frame = seq.turn();
        let (axis, anchor) = (frame * DVec3::X, seq.point(2.0));
        let bar = sim.add_body(rigid(anchor + seq.point(0.6), 3.0)?)?;
        let base = if case % 2 == 0 {
            BodyId::WORLD
        } else {
            sim.add_body(rigid(anchor + seq.point(0.6), 40.0)?)?
        };
        let limits = (case % 3 != 0).then(|| (-seq.range(0.1, 1.0), seq.range(0.1, 1.0)));
        let joint = sim.add_joint(base, bar, anchor, frame, hinge(limits, None, 0.0, 0.0))?;
        if let Some(b) = sim.body_mut(bar) {
            // Spun about the hinge, and a little about everything else.
            b.angular_velocity = axis * 6.0 + seq.point(1.0);
            b.velocity = seq.point(2.0);
        }
        let mut reached = (0.0f64, 0.0f64);
        for step in 0..450 {
            sim.step(DT, None)?;
            let (Some(a), Some(b), Some(j)) = (sim.body(base), sim.body(bar), sim.joint(joint))
            else {
                panic!("all there");
            };
            // The anchors stay together and the bar's axis stays on the base's.
            let (la, lb) = j.anchors_local();
            let apart = a.world_point(la).distance(b.world_point(lb));
            let (fa, fb) = j.frames_local();
            let (xa, xb) = (a.rotation * fa * DVec3::X, b.rotation * fb * DVec3::X);
            assert!(
                apart < 3e-3 && xa.angle_between(xb) < 5e-3,
                "case {case} step {step}: {apart} m apart, axes {} rad apart",
                xa.angle_between(xb)
            );
            if base == BodyId::WORLD {
                assert!(xb.angle_between(axis) < 5e-3, "case {case}");
            }
            // Its angle is the turn of the bar's frame from the base's about the axis.
            let Some((angle, rate)) = sim.joint_coordinate(joint) else {
                panic!("a hinge has an angle");
            };
            let (ya, yb) = (a.rotation * fa * DVec3::Y, b.rotation * fb * DVec3::Y);
            assert!(
                (ya.cross(yb).dot(xa).atan2(ya.dot(yb)) - angle).abs() < 1e-9,
                "case {case}"
            );
            assert!(
                (rate - (b.angular_velocity - a.angular_velocity).dot(xa)).abs() < 1e-9,
                "case {case}"
            );
            if let Some((lo, hi)) = limits {
                assert!(
                    angle > lo - 0.01 && angle < hi + 0.01,
                    "case {case} step {step}: {angle} outside {lo} to {hi}"
                );
            }
            reached = (reached.0.min(angle), reached.1.max(angle));
        }
        match limits {
            // Swinging under gravity with the spin it was given, it came to at least one stop.
            Some((lo, hi)) => assert!(
                reached.0 < lo + 0.02 || reached.1 > hi - 0.02,
                "case {case}: only {reached:?} of {lo} to {hi}"
            ),
            None => assert!(
                reached.1 - reached.0 > 0.3,
                "case {case}: it turned {reached:?}"
            ),
        }
    }
    Ok(())
}

#[test]
fn a_hinge_drive_is_a_spring_a_damper_and_a_motor_capped_at_its_force() -> Result<(), Error> {
    let inertia = 0.3 * 2.0; // about x, of `rigid` at 2 kg
    let wheel = |kind: JointKind, steps: usize| -> Result<(f64, f64, f64), Error> {
        let mut sim = space();
        let id = sim.add_body(rigid(DVec3::ZERO, 2.0)?)?;
        let joint = sim.add_joint(BodyId::WORLD, id, DVec3::ZERO, DQuat::IDENTITY, kind)?;
        run(&mut sim, None, DT, steps)?;
        let (angle, rate) = sim.joint_coordinate(joint).ok_or(Error::UnknownId)?;
        Ok((
            angle,
            rate,
            sim.joint(joint).map_or(f64::NAN, |j| j.torque().x),
        ))
    };
    // A spring and damper bring it to the target angle, the short way round, and hold it there.
    for target in [0.7, -2.0, 3.0, 9.0] {
        let (angle, rate, _) = wheel(hinge(None, drive(400.0, 30.0, INF), target, 0.0), 600)?;
        let short = (target + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        assert!(
            (angle - short).abs() < 0.01 && rate.abs() < 0.01,
            "towards {target}: at {angle}, turning at {rate}"
        );
    }
    // But not past a limit.
    let (angle, _, _) = wheel(
        hinge(Some((-0.2, 0.3)), drive(400.0, 30.0, INF), 0.7, 0.0),
        600,
    )?;
    assert!((angle - 0.3).abs() < 0.005, "stopped at {angle}");
    // No spring and a target speed: a motor, which reaches the speed and turns on at it.
    let (angle, rate, _) = wheel(hinge(None, drive(0.0, 20.0, INF), 0.0, 3.0), 600)?;
    assert!(
        (rate - 3.0).abs() < 0.01 && angle.abs() > 0.1,
        "turning at {rate}"
    );
    // Capped at 0.5 N m, it speeds up by no more than that gives: 0.5 / inertia a second.
    let (_, rate, torque) = wheel(hinge(None, drive(0.0, 20.0, 0.5), 0.0, 30.0), 300)?;
    assert!(
        (rate - 0.5 / inertia).abs() < 0.02 * 0.5 / inertia,
        "after a second at {rate} rad/s"
    );
    assert!((torque - 0.5).abs() < 0.01, "it reads {torque} N m");
    // A capped spring pulls with its cap, however far the target.
    let (_, rate, _) = wheel(hinge(None, drive(1.0e4, 0.0, 0.5), 2.5, 0.0), 30)?;
    assert!(
        (rate - 0.5 / inertia * 0.1).abs() < 0.03 * 0.5 / inertia * 0.1,
        "after a tenth of a second at {rate} rad/s"
    );
    // A damper alone slows a spin and never turns it back.
    let mut sim = space();
    let id = sim.add_body(rigid(DVec3::ZERO, 2.0)?)?;
    let joint = sim.add_joint(
        BodyId::WORLD,
        id,
        DVec3::ZERO,
        DQuat::IDENTITY,
        hinge(None, drive(0.0, 1.0e6, INF), 0.0, 0.0),
    )?;
    if let Some(b) = sim.body_mut(id) {
        b.angular_velocity = DVec3::X * 50.0;
    }
    let mut last = 50.0;
    for _ in 0..10 {
        sim.step(DT, None)?;
        let (_, rate) = sim.joint_coordinate(joint).ok_or(Error::UnknownId)?;
        assert!(
            rate >= 0.0 && rate <= last,
            "however strong, it does not overshoot: {rate} after {last}"
        );
        last = rate;
    }
    assert!(last < 1e-3);
    Ok(())
}

#[test]
fn a_slider_moves_along_its_axis_only_within_its_stops() -> Result<(), Error> {
    let mut seq = Seq(61);
    for case in 0..10 {
        let frame = seq.turn();
        let axis = frame * DVec3::X;
        let mut sim = game();
        let from = seq.point(2.0);
        let id = sim.add_body(rigid(from, 5.0)?)?;
        let stops = (case % 2 == 0).then(|| (-seq.range(0.05, 0.4), seq.range(0.05, 0.4)));
        let anchor = from + seq.point(0.5);
        let joint = sim.add_joint(BodyId::WORLD, id, anchor, frame, slider(stops, None, 0.0))?;
        sim.apply_impulse(id, seq.point(20.0), from + seq.point(0.5))?;
        for step in 0..300 {
            sim.apply_torque(id, DVec3::new(3.0, -2.0, 5.0))?;
            sim.step(DT, None)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            let moved = b.position - from;
            let (along, rate) = sim.joint_coordinate(joint).ok_or(Error::UnknownId)?;
            // Only along the axis, without turning, and the coordinate says how far and how fast.
            assert!(
                (moved - axis * moved.dot(axis)).length() < 3e-3,
                "case {case} step {step}: off the axis by {}",
                moved
            );
            assert!(
                b.rotation.angle_between(DQuat::IDENTITY) < 5e-3,
                "case {case} step {step}: turned"
            );
            let at_anchor = sim.joint(joint).map_or(DVec3::NAN, |j| {
                b.point_velocity(b.world_point(j.anchors_local().1))
            });
            assert!(
                (along - moved.dot(axis)).abs() < 3e-3 && (rate - at_anchor.dot(axis)).abs() < 1e-9,
                "case {case} step {step}: {along} m at {rate} m/s"
            );
            if let Some((lo, hi)) = stops {
                assert!(
                    along > lo - 2e-3 && along < hi + 2e-3,
                    "case {case} step {step}: {along} outside {lo} to {hi}"
                );
            }
        }
        // Gravity along the axis moved it as on a frictionless rail (until a stop).
        let (along, _) = sim.joint_coordinate(joint).ok_or(Error::UnknownId)?;
        match stops {
            Some((lo, hi)) => assert!(
                along < lo + 5e-3 || along > hi - 5e-3 || axis.y.abs() < 0.3,
                "case {case}: {along}"
            ),
            None => assert!(
                along.abs() > 0.05 || axis.y.abs() < 0.2,
                "case {case}: {along}"
            ),
        }
    }

    // A drive is a spring towards its target along the axis: under a load it gives by the
    // load over its stiffness; capped, it holds only what its cap can.
    for (cap, damping, holds) in [(INF, 150.0, true), (30.0, 0.0, false)] {
        let mut sim = game();
        let id = sim.add_body(rigid(DVec3::ZERO, 5.0)?)?;
        let up = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
        let kind = slider(None, drive(2000.0, damping, cap), 0.3);
        let joint = sim.add_joint(BodyId::WORLD, id, DVec3::ZERO, up, kind)?;
        run(&mut sim, None, DT, 600)?;
        let (along, rate) = sim.joint_coordinate(joint).ok_or(Error::UnknownId)?;
        if holds {
            let sag = 5.0 * G / 2000.0;
            assert!(
                (along - (0.3 - sag)).abs() < 2e-3 && rate.abs() < 1e-3,
                "it rests at {along}"
            );
            let force = sim.joint(joint).map_or(DVec3::NAN, |j| j.force());
            assert!(force.distance(DVec3::Y * 5.0 * G) < 0.5, "it reads {force}");
        } else {
            assert!(
                along < -1.0 && rate < -1.0,
                "30 N cannot hold 49: at {along}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_ball_joint_swings_and_twists_within_its_limits_and_a_muscle_holds_a_pose() -> Result<(), Error>
{
    let mut seq = Seq(62);
    for case in 0..10 {
        let mut sim = space();
        let id = sim.add_body(rigid(DVec3::ZERO, 2.0)?)?;
        let (swing, twist) = (
            seq.range(0.1, 1.2),
            (-seq.range(0.1, 1.0), seq.range(0.1, 1.0)),
        );
        let kind = JointKind::Ball {
            swing: Some(swing),
            twist: Some(twist),
            drive: None,
            target: DQuat::IDENTITY,
        };
        let joint = sim.add_joint(BodyId::WORLD, id, DVec3::ZERO, DQuat::IDENTITY, kind)?;
        let mut most = (0.0f64, 0.0f64, 0.0f64);
        for step in 0..450 {
            if step % 90 == 0 {
                // Kicked a new way every so often, to find every stop.
                if let Some(b) = sim.body_mut(id) {
                    b.angular_velocity = seq.dir() * 6.0;
                }
            }
            sim.step(DT, None)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            // Swing: how far its x axis has left the world's. Twist: its turn about the two.
            let x = b.rotation * DVec3::X;
            let swung = x.angle_between(DVec3::X);
            let n = (x + DVec3::X).normalize();
            let flat = |v: DVec3| (v - n * v.dot(n)).normalize();
            let (u, v) = (flat(DVec3::Y), flat(b.rotation * DVec3::Y));
            let twisted = u.cross(v).dot(n).atan2(u.dot(v));
            assert!(
                swung < swing + 0.02,
                "case {case} step {step}: swung {swung} past {swing}"
            );
            assert!(
                twisted > twist.0 - 0.02 && twisted < twist.1 + 0.02,
                "case {case} step {step}: twisted {twisted} outside {twist:?}"
            );
            assert!(b.position.length() < 2e-3, "case {case}: the anchor holds");
            most = (most.0.max(swung), most.1.min(twisted), most.2.max(twisted));
        }
        assert!(
            most.0 > swing - 0.05 && (most.1 < twist.0 + 0.05 || most.2 > twist.1 - 0.05),
            "case {case}: reached {most:?}"
        );
        assert_eq!(sim.joint_coordinate(joint), Some((0.0, 0.0)));

        // A muscle turns the body to the pose it is given, within the joint's own frame.
        let mut sim = space();
        let frame = seq.turn();
        let id = sim.add_body(rigid(DVec3::ZERO, 2.0)?)?;
        let pose = DQuat::from_axis_angle(seq.dir(), seq.range(0.2, 2.5));
        let kind = JointKind::Ball {
            swing: None,
            twist: None,
            drive: drive(300.0, 25.0, INF),
            target: pose,
        };
        sim.add_joint(BodyId::WORLD, id, DVec3::ZERO, frame, kind)?;
        run(&mut sim, None, DT, 450)?;
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        let wanted = frame * pose * frame.inverse();
        assert!(
            b.rotation.angle_between(wanted) < 0.02 && b.angular_velocity.length() < 0.02,
            "case {case}: {} from the pose",
            b.rotation.angle_between(wanted)
        );
    }
    Ok(())
}

#[test]
fn a_joint_past_its_strength_breaks_and_says_so() -> Result<(), Error> {
    // 10 kg hung half a metre out: 98 N and 49 N m to hold.
    for (force, torque, breaks) in [
        (INF, INF, false),
        (120.0, 60.0, false),
        (80.0, INF, true),
        (INF, 40.0, true),
        (0.0, 0.0, true),
    ] {
        let mut sim = game();
        let id = sim.add_body(rigid(DVec3::X * 0.5, 10.0)?)?;
        let other = sim.add_body(rigid(DVec3::X * 3.0, 1.0)?)?;
        let joint = sim.add_joint(
            BodyId::WORLD,
            id,
            DVec3::ZERO,
            DQuat::IDENTITY,
            JointKind::Fixed,
        )?;
        let kept = sim.add_joint(
            BodyId::WORLD,
            other,
            DVec3::X * 3.0,
            DQuat::IDENTITY,
            JointKind::Fixed,
        )?;
        sim.set_joint_strength(joint, force, torque)?;
        let mut broke_at = None;
        for step in 0..90 {
            sim.step(DT, None)?;
            if let [broken] = sim.events().broken_joints.as_slice() {
                assert_eq!(
                    *broken,
                    BrokenJoint {
                        id: joint,
                        a: BodyId::WORLD,
                        b: id,
                        absorbed: 0.0
                    }
                );
                assert!(broke_at.is_none(), "it breaks once");
                broke_at = Some(step);
            } else {
                assert!(sim.events().broken_joints.is_empty());
            }
        }
        let fell = sim.body(id).map_or(0.0, |b| -b.position.y);
        assert_eq!(
            broke_at.is_some(),
            breaks,
            "strength {force} N, {torque} N m"
        );
        assert_eq!(sim.joint(joint).is_none(), breaks);
        assert!(
            if breaks { fell > 0.3 } else { fell < 0.01 },
            "it fell {fell} m"
        );
        assert!(sim.joint(kept).is_some() && sim.joints().count() == if breaks { 1 } else { 2 });
        if let Some(step) = broke_at {
            assert!(step < 30, "broke at step {step}");
        }
    }
    Ok(())
}

#[test]
fn a_plastic_joint_springs_back_below_its_yield_bends_for_good_above_and_snaps_past_its_break_angle()
-> Result<(), Error> {
    let plastic = Plastic {
        stiffness: 4000.0,
        damping: 60.0,
        yield_torque: 60.0,
        break_angle: 0.6,
    };
    // A weld, a hinge bent across its axis and a slider, each holding a bar by its end against
    // a torque about z applied for a quarter of a second and then let go.
    let kinds = [
        JointKind::Fixed,
        hinge(None, None, 0.0, 0.0),
        slider(Some((0.0, 0.0)), None, 0.0),
    ];
    for kind in kinds {
        for (torque, bends, snaps) in [
            (30.0, false, false),
            (90.0, true, false),
            (400.0, true, true),
        ] {
            let mut sim = space();
            let id = sim.add_body(Body::dynamic(
                DVec3::X * 0.5,
                DQuat::IDENTITY,
                4.0,
                DVec3::splat(1.5),
            )?)?;
            let joint = sim.add_joint(BodyId::WORLD, id, DVec3::ZERO, DQuat::IDENTITY, kind)?;
            sim.set_joint_plastic(joint, Some(plastic))?;
            let (mut sprung, mut broken, mut bent_before) = (0.0f64, None, 0.0);
            for step in 0..450 {
                if step < 75 {
                    sim.apply_torque(id, DVec3::Z * torque)?;
                }
                sim.step(DT, None)?;
                if let Some(j) = sim.joint(joint) {
                    // It only ever bends further, and what it absorbed is the yield torque
                    // times the bend.
                    assert!(
                        j.bent() >= bent_before
                            && (j.absorbed() - 60.0 * j.bent()).abs() <= 1e-9 * j.absorbed()
                    );
                    bent_before = j.bent();
                    assert!(
                        j.torque().length() < 2.0 * 60.0 + 1.0,
                        "{kind:?}: it reads {} N m",
                        j.torque()
                    );
                }
                if step < 75 {
                    sprung = sprung.max(turned_about(&sim, id, DVec3::Z));
                }
                if let [b] = sim.events().broken_joints.as_slice() {
                    assert!(b.id == joint && b.b == id && broken.is_none());
                    broken = Some(b.absorbed);
                }
            }
            let name = format!("{kind:?} under {torque} N m");
            assert_eq!(broken.is_some(), snaps, "{name}");
            let left = turned_about(&sim, id, DVec3::Z);
            match (sim.joint(joint), broken) {
                (Some(j), None) if !bends => {
                    // It gave by the torque over its stiffness and came back.
                    assert!(
                        j.bent() == 0.0 && j.absorbed() == 0.0,
                        "{name}: bent {}",
                        j.bent()
                    );
                    assert!(
                        sprung > 0.8 * torque / 4000.0 && sprung < 2.2 * torque / 4000.0,
                        "{name}: gave {sprung}"
                    );
                    assert!(left.abs() < 2e-3, "{name}: left at {left}");
                }
                (Some(j), None) => {
                    // It stays bent by what it flowed, the bar at rest at that angle.
                    assert!(
                        j.bent() > 0.02 && j.bent() < 0.6,
                        "{name}: bent {}",
                        j.bent()
                    );
                    assert!(
                        (left - j.bent()).abs() < 0.1 * j.bent() + 2e-3,
                        "{name}: left at {left}, bent {}",
                        j.bent()
                    );
                    let spin = sim
                        .body(id)
                        .map_or(f64::NAN, |b| b.angular_velocity.length());
                    assert!(spin < 0.02, "{name}: still turning at {spin}");
                }
                (None, Some(absorbed)) => {
                    // Gone, having absorbed its yield torque over at least its break angle.
                    assert!(
                        absorbed > 60.0 * 0.6 && absorbed < 60.0 * 0.9,
                        "{name}: absorbed {absorbed} J"
                    );
                    assert!(
                        sim.body(id)
                            .is_some_and(|b| b.position.distance(DVec3::X * 0.5) > 0.05),
                        "{name}: it came off"
                    );
                }
                other => panic!("{name}: {other:?}"),
            }
        }
    }
    Ok(())
}

#[test]
fn a_weld_that_snaps_lets_go_in_the_substep_it_snaps() -> Result<(), Error> {
    // Two free bodies welded at the first one's centre; the second spins so fast about its own
    // centre that the weld bends past its break angle within the first substep. From that
    // moment it holds nothing: the first body is not pulled along, not even for that substep.
    for kind in [
        JointKind::Fixed,
        hinge(None, None, 0.0, 0.0),
        slider(None, None, 0.0),
    ] {
        let mut sim = space();
        let still = sim.add_body(rigid(DVec3::ZERO, 2.0)?)?;
        let mut spinning = rigid(DVec3::X * 0.5, 2.0)?;
        spinning.angular_velocity = DVec3::Z * 200.0;
        let spinning = sim.add_body(spinning)?;
        let weld = sim.add_joint(still, spinning, DVec3::ZERO, DQuat::IDENTITY, kind)?;
        let plastic = Plastic {
            stiffness: 1.0e4,
            damping: 0.0,
            yield_torque: 1.0,
            break_angle: 0.02,
        };
        sim.set_joint_plastic(weld, Some(plastic))?;
        sim.step(DT, None)?;
        let broken = sim.events().broken_joints.as_slice();
        assert!(
            matches!(broken, [b] if b.id == weld) && sim.joint(weld).is_none(),
            "{kind:?}: {broken:?}"
        );
        let (a, b) = (
            sim.body(still).ok_or(Error::UnknownId)?,
            sim.body(spinning).ok_or(Error::UnknownId)?,
        );
        assert!(
            a.velocity.length() < 1e-9,
            "{kind:?}: the still body was pulled to {} m/s",
            a.velocity.length()
        );
        // The spinning one went on spinning where it was, slowed only by the yield torque.
        assert!(
            b.velocity.length() < 1e-9 && b.angular_velocity.z > 199.0,
            "{kind:?}: {} and {}",
            b.velocity,
            b.angular_velocity
        );
    }
    Ok(())
}

#[test]
fn jointed_bodies_keep_their_momentum_whatever_joins_them() -> Result<(), Error> {
    let mut seq = Seq(63);
    for case in 0..56 {
        let mut sim = space();
        // Two parts side by side, joined between them.
        let (pa, pb) = (seq.point(0.3), seq.point(0.3));
        let part = |seq: &mut Seq, at: DVec3| {
            let mass = seq.range(0.5, 5.0);
            let inertia = DVec3::new(
                seq.range(0.1, 0.5),
                seq.range(0.1, 0.5),
                seq.range(0.1, 0.5),
            ) * mass;
            Body::dynamic(at, seq.turn(), mass, inertia)
        };
        let a = sim.add_body(part(&mut seq, pa)?)?;
        let b = sim.add_body(part(&mut seq, pb)?)?;
        let spring = drive(
            seq.range(0.0, 300.0),
            seq.range(0.0, 20.0),
            seq.range(1.0, 500.0),
        );
        let kind = match case % 7 {
            0 => JointKind::Fixed,
            1 => JointKind::ball(),
            2 => hinge(
                Some((-0.5, 0.5)),
                spring,
                seq.range(-1.0, 1.0),
                seq.range(-2.0, 2.0),
            ),
            3 => JointKind::Prismatic {
                limits: Some((-0.3, 0.3)),
                drive: spring,
                target: seq.range(-0.5, 0.5),
                target_speed: seq.range(-1.0, 1.0),
            },
            4 => JointKind::Ball {
                swing: Some(0.5),
                twist: Some((-0.4, 0.4)),
                drive: spring,
                target: seq.turn(),
            },
            5 => hinge(None, None, 0.0, 0.0),
            // A rail with stops and nothing driving it. (Without stops, two free spinning parts
            // fly apart along it, gaining speed: "not promised".)
            _ => slider(Some((-0.3, 0.3)), None, 0.0),
        };
        let joint = sim.add_joint(a, b, (pa + pb) * 0.5 + seq.point(0.2), seq.turn(), kind)?;
        let plastic = case % 4 == 0 && !matches!(kind, JointKind::Ball { .. });
        if plastic {
            sim.set_joint_plastic(
                joint,
                Some(Plastic {
                    stiffness: 500.0,
                    damping: 5.0,
                    yield_torque: 3.0,
                    break_angle: 10.0,
                }),
            )?;
        }
        let beam = case % 5 == 0;
        if beam {
            let spec = BeamSpec {
                stiffness: 3000.0,
                damping: 20.0,
                yield_force: 40.0,
                break_strain: 0.5,
            };
            sim.add_beam(a, b, pa + seq.point(0.3), pb + seq.point(0.3), spec)?;
        }
        for id in [a, b] {
            if let Some(body) = sim.body_mut(id) {
                (body.velocity, body.angular_velocity) = (seq.point(3.0), seq.point(5.0));
            }
        }
        // Linear momentum, and angular momentum about the origin.
        let momentum = |sim: &Sim| {
            let mut total = (DVec3::ZERO, DVec3::ZERO);
            for (_, body) in sim.bodies().filter(|(_, body)| body.is_dynamic()) {
                let p = body.velocity * body.mass();
                let spin = body.rotation
                    * (body.inertia() * (body.rotation.inverse() * body.angular_velocity));
                total = (total.0 + p, total.1 + body.position.cross(p) + spin);
            }
            total
        };
        let (linear, angular) = momentum(&sim);
        let start = energy(&sim);
        let scale = start.sqrt() + 1.0;
        // A drive works on the parts, and a spring gives back what it took: only with neither
        // does the energy only leave.
        // Angular momentum is kept to the square of what a substep turns things, but by a
        // slider, whose side push acts on each part at its own anchor: the anchors are apart
        // by its travel, so off its middle it turns the pair by the push times the travel,
        // out of nothing, and without end on a rail without stops (see the README, "not
        // promised"): a slider is held to its linear momentum only.
        let slides = matches!(kind, JointKind::Prismatic { .. });
        let turning = if slides { f64::INFINITY } else { 0.02 };
        let passive = !beam && !plastic && matches!(case % 7, 0 | 1 | 5);
        for step in 0..300 {
            sim.step(DT, None)?;
            let (p, l) = momentum(&sim);
            assert!(
                p.distance(linear) < 1e-9 * scale,
                "case {case} step {step} {kind:?}: {p} from {linear}"
            );
            assert!(
                l.distance(angular) < turning * scale,
                "case {case} step {step} {kind:?}: angular momentum {l} from {angular}"
            );
            assert!(
                !passive || energy(&sim) < start * 1.001,
                "case {case} step {step} {kind:?}: {start} J became {} J",
                energy(&sim)
            );
        }
    }
    Ok(())
}

#[test]
fn joined_bodies_pass_through_each_other_unless_the_joint_says_they_touch() -> Result<(), Error> {
    for collide in [false, true] {
        let mut sim = space();
        // Two balls a quarter into each other on a rail along x.
        let a = sim.add_body(ball(DVec3::ZERO, 0.2, rubber())?)?;
        let b = sim.add_body(ball(DVec3::X * 0.3, 0.2, rubber())?)?;
        let joint = sim.add_joint(a, b, DVec3::ZERO, DQuat::IDENTITY, slider(None, None, 0.0))?;
        if collide {
            sim.set_joint_collide(joint, true)?;
        }
        let mut touched = 0;
        for _ in 0..90 {
            sim.step(DT, None)?;
            touched += sim.contacts().len();
        }
        let centre = |id| sim.body(id).map_or(DVec3::NAN, |body| body.position);
        let apart = centre(a).distance(centre(b));
        if collide {
            assert!(
                touched > 0 && apart > 0.399 && apart < 0.45,
                "pushed {apart} m apart"
            );
        } else {
            assert!(
                touched == 0 && (apart - 0.3).abs() < 1e-9,
                "left {apart} m apart"
            );
        }
        // Taking the joint away, they are two balls like any others.
        sim.set_joint_collide(joint, false)?;
        if let Some(body) = sim.body_mut(b) {
            body.position = DVec3::X * 0.3;
        }
        sim.remove_joint(joint);
        run(&mut sim, None, DT, 60)?;
        assert!(!sim.overlapping(&[a]));
    }
    Ok(())
}

#[test]
fn a_body_nothing_moves_goes_as_it_is_told_and_carries_what_rests_on_it() -> Result<(), Error> {
    let mut sim = game();
    let (velocity, spin) = (DVec3::new(0.4, 0.8, 0.0), DVec3::Y * 0.5);
    let mut lift = block(DVec3::ZERO, DVec3::new(1.5, 0.1, 1.5), rubber())?.with_velocity(velocity);
    lift.angular_velocity = spin;
    let lift = sim.add_body(lift)?;
    let rider = sim.add_body(crate_of(
        DVec3::new(0.3, 0.3, 0.2),
        DQuat::IDENTITY,
        DVec3::splat(0.2),
        rubber(),
    )?)?;
    // Something heavy lands on it too: it is not pushed back.
    let heavy = sim.add_body(ball(DVec3::new(-0.8, 1.0, -0.5), 0.3, rubber())?)?;
    sim.apply_force(lift, DVec3::splat(1.0e6), DVec3::ONE)?;
    for step in 1..=450 {
        sim.step(DT, None)?;
        let t = step as f64 * DT;
        let l = sim.body(lift).ok_or(Error::UnknownId)?;
        assert!(
            l.position.distance(velocity * t) < 1e-9
                && l.velocity == velocity
                && l.angular_velocity == spin
        );
        assert!(
            l.rotation.dot(DQuat::from_rotation_y(0.5 * t)).abs() > 1.0 - 1e-12,
            "step {step}"
        );
    }
    let l = sim.body(lift).ok_or(Error::UnknownId)?;
    for (name, id, height) in [("the box", rider, 0.3), ("the ball", heavy, 0.4)] {
        // Still on it, going up with it and round with it.
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        let on = l.local_point(b.position);
        assert!(
            (on.y - height).abs() < 3e-3 && on.x.abs() < 1.5 && on.z.abs() < 1.5,
            "{name} is at {on} on the lift"
        );
        assert!(
            (b.velocity.y - 0.8).abs() < 0.02,
            "{name} rises at {}",
            b.velocity.y
        );
        assert!(
            // (A ball rolls; the box is held by friction.)
            height > 0.3 || b.velocity.distance(l.point_velocity(b.position)) < 0.1,
            "{name} goes round with it"
        );
    }
    assert!(sim.events().recovered.is_empty());
    Ok(())
}

#[test]
fn a_jointed_figure_falls_in_a_heap_and_stays_in_one_piece() -> Result<(), Error> {
    for muscle in [None, drive(300.0, 10.0, 200.0)] {
        let mut sim = game();
        let doll = ragdoll(&mut sim, DVec3::new(0.3, 2.2, 0.4), muscle)?;
        if let Some(chest) = doll.parts.first().and_then(|id| sim.body_mut(*id)) {
            chest.angular_velocity = DVec3::new(2.0, 0.5, -3.0);
        }
        let start = energy(&sim);
        let mut most = start;
        for step in 0..900 {
            sim.step(DT, Some(&Hills))?;
            most = most.max(energy(&sim));
            for id in &doll.joints {
                let j = sim.joint(*id).ok_or(Error::UnknownId)?;
                let (a, b) = j.bodies();
                let (Some(a), Some(b)) = (sim.body(a), sim.body(b)) else {
                    panic!("a part is gone");
                };
                let (la, lb) = j.anchors_local();
                let apart = a.world_point(la).distance(b.world_point(lb));
                assert!(apart < 0.02, "step {step}: a joint is {apart} m apart");
                if let (
                    JointKind::Hinge {
                        limits: Some((lo, hi)),
                        ..
                    },
                    Some((angle, _)),
                ) = (j.kind(), sim.joint_coordinate(*id))
                {
                    assert!(
                        angle > lo - 0.1 && angle < hi + 0.1,
                        "step {step}: a knee or elbow at {angle}"
                    );
                }
            }
        }
        assert!(sound(&sim) && sim.events() == &Events::default());
        // It landed and lies on the hills, having gained nothing on the way (a muscle may work).
        if muscle.is_none() {
            assert!(most < start * 1.01, "{start} J rose to {most} J");
        }
        for id in &doll.parts {
            let b = sim.body(*id).ok_or(Error::UnknownId)?;
            let above = b.position.y - Hills.height(b.position);
            assert!(
                above > -0.02 && above < 0.8,
                "a part is {above} m above the ground"
            );
            assert!(
                b.velocity.length() < 1.5,
                "a part still moves at {} m/s",
                b.velocity.length()
            );
        }
    }
    Ok(())
}

#[test]
fn a_dropped_ball_hits_at_the_speed_of_its_fall_and_bounces_by_its_material() -> Result<(), Error> {
    for bounce in [0.0, 0.5, 0.8] {
        let mut sim = game();
        let ground = level(Material::new(0.5, 0.5, 0.0));
        let id = sim.add_body(ball(DVec3::Y * 1.2, 0.2, Material::new(0.5, 0.5, bounce))?)?;
        let mass = sim.body(id).map_or(0.0, Body::mass);
        let (mut hit, mut apex, mut landed) = (0.0f64, 0.0f64, false);
        for step in 0..600 {
            sim.step(DT, Some(&ground))?;
            let y = sim.body(id).map_or(f64::NAN, |b| b.position.y);
            for c in sim.contacts() {
                // The ball on the ground: under its centre, pushing up.
                assert!(
                    c.a == id && c.b == BodyId::WORLD && c.normal == DVec3::Y && c.impulse > 0.0
                );
                assert!(
                    c.point.distance(DVec3::ZERO) < 0.01 && c.material.restitution == bounce,
                    "step {step}: {c:?}"
                );
                hit = hit.max(c.approach_speed);
                landed = true;
            }
            if landed && sim.contacts().is_empty() {
                apex = apex.max(y - 0.2);
            }
            assert!(y > 0.2 - 2e-3, "step {step}: sank to {y}");
        }
        // A metre's fall: 4.43 m/s, and back up to the square of its bounce.
        assert!(
            (hit - (2.0 * G * 1.0).sqrt()).abs() < 0.05,
            "bounce {bounce}: it hit at {hit} m/s"
        );
        assert!(
            (apex - bounce * bounce).abs() < 0.05 * bounce + 1e-3,
            "bounce {bounce}: it rose {apex} m"
        );
        if bounce == 0.0 {
            // At rest on the ground: one contact, holding its weight.
            let [c] = sim.contacts() else {
                panic!("{} contacts at rest", sim.contacts().len());
            };
            assert!(
                (c.impulse - mass * G * DT).abs() < 0.02 * mass * G * DT
                    && c.friction.length() < 1e-6 * mass
            );
        }
    }
    // Between two bodies the report names the one added first as `a`, the normal from b to a.
    let mut sim = game();
    let lower = sim.add_body(block(DVec3::ZERO, DVec3::splat(0.5), rubber())?)?;
    let upper = sim.add_body(ball(DVec3::Y * 0.7, 0.2, rubber())?)?;
    run(&mut sim, None, DT, 30)?;
    let [c] = sim.contacts() else {
        panic!("{} contacts", sim.contacts().len());
    };
    assert!(
        c.a == lower
            && c.b == upper
            && c.normal.distance(-DVec3::Y) < 1e-9
            && c.point.distance(DVec3::Y * 0.5) < 2e-3,
        "{c:?}"
    );
    Ok(())
}
