//! What a game may rely on, as the README's "Guarantees" lists it: each test here holds the
//! solver to one of them, at a game's step (1/300 s, 8 substeps) unless it says otherwise.

mod common;

use common::*;
use xpbd::*;

/// One of each kind of thing that falls, by a number.
fn thing(k: usize, at: DVec3, turn: DQuat, material: Material) -> Result<Body, Error> {
    match k % 3 {
        0 => ball(at, 0.2, material),
        1 => capsule(at, turn, 0.25, 0.12, material),
        _ => crate_of(at, turn, DVec3::new(0.25, 0.15, 0.2), material),
    }
}

// ----- 1. Energy only leaves -----

#[test]
fn a_falling_pile_never_gains_energy() -> Result<(), Error> {
    for bounce in [0.0, 0.3] {
        let mut seq = Seq(40);
        let mut sim = game();
        let material = Material::new(0.8, 0.6, bounce);
        for k in 0..12 {
            let at = DVec3::new(
                seq.range(-0.6, 0.6),
                0.6 + 0.5 * k as f64,
                seq.range(-0.6, 0.6),
            );
            let body = thing(k, at, seq.turn(), material)?.with_velocity(seq.point(2.0));
            sim.add_body(body)?;
        }
        let ground = level(material);
        let start = energy(&sim);
        let mut most = start;
        for _ in 0..750 {
            sim.step(DT, Some(&ground))?;
            most = most.max(energy(&sim));
        }
        assert!(
            most <= start * 1.01,
            "bounce {bounce}: {start} J rose to {most} J"
        );
        // It did fall, land and lose most of it.
        assert!(
            energy(&sim) < 0.35 * start && sound(&sim),
            "bounce {bounce}: {} of {start}",
            energy(&sim)
        );
        assert!(
            sim.bodies().all(|(_, b)| b.position.y > -0.01),
            "bounce {bounce}: through the ground"
        );
    }
    Ok(())
}

/// Fourteen bodies thrown together in empty space never gain energy, and
/// do collide: every scene of seeds 0-63, the bounce of scene `s` a tenth
/// of `s % 4`.
#[test]
fn bodies_colliding_in_empty_space_never_gain_energy() -> Result<(), Error> {
    for seed in 0..64 {
        let mut seq = Seq(41 + seed);
        let mut sim = space();
        let material = Material::new(0.7, 0.5, 0.1 * (seed % 4) as f64);
        for k in 0..14 {
            let at = seq.dir() * seq.range(1.0, 2.5);
            let mut body =
                thing(k, at, seq.turn(), material)?.with_velocity(-at * seq.range(1.0, 4.0));
            body.angular_velocity = seq.point(6.0);
            sim.add_body(body)?;
        }
        let start = energy(&sim);
        let (mut most, mut touched) = (start, 0);
        for _ in 0..450 {
            sim.step(DT, None)?;
            most = most.max(energy(&sim));
            touched += sim.contacts().len();
        }
        assert!(
            most <= start * 1.005,
            "seed {seed}: {start} J rose to {most} J"
        );
        assert!(
            touched > 20 && energy(&sim) < start * 0.999,
            "seed {seed}: they did collide"
        );
    }
    Ok(())
}

#[test]
fn a_pendulum_never_gains_energy_and_loses_less_with_smaller_substeps() -> Result<(), Error> {
    let mut lost = Vec::new();
    // The arm's length is kept to the square of the substep: 4 mm at 4 substeps, 16 times less at 16.
    for (substeps, arm) in [(4, 5e-3), (16, 4e-4)] {
        let mut sim = game();
        sim.settings.substeps = substeps;
        let bob = sim.add_body(ball(DVec3::new(1.0, 2.0, 0.0), 0.1, rubber())?)?;
        let pivot = DVec3::new(0.0, 2.0, 0.0);
        sim.add_joint(
            BodyId::WORLD,
            bob,
            pivot,
            DQuat::IDENTITY,
            JointKind::ball(),
        )?;
        let start = energy(&sim);
        let swing = sim.body(bob).map_or(0.0, |b| b.mass() * G * 1.0);
        let (mut most, mut lowest) = (start, f64::INFINITY);
        for _ in 0..900 {
            sim.step(DT, None)?;
            most = most.max(energy(&sim));
            let at = sim.body(bob).map_or(DVec3::NAN, |b| b.position);
            lowest = at.y.min(lowest);
            assert!(
                (at.distance(pivot) - 1.0).abs() < arm,
                "{substeps} substeps: the arm is {} long",
                at.distance(pivot)
            );
        }
        assert!(
            most <= start + 1e-6 * swing,
            "{substeps} substeps: gained {} J of {swing}",
            most - start
        );
        assert!(lowest < 1.01, "it swung through the bottom: {lowest}");
        lost.push((start - energy(&sim)) / swing);
    }
    assert!(
        lost[1] < 0.5 * lost[0] && lost[0] < 0.1,
        "lost {lost:?} of the swing's energy in 3 s"
    );
    Ok(())
}

#[test]
fn a_tumbling_body_keeps_its_energy_and_its_angular_momentum() -> Result<(), Error> {
    let mut seq = Seq(45);
    for case in 0..6 {
        let mut sim = space();
        // Long thin parts, flat ones and lumps, spun about no axis of their own at up to 60 rad/s.
        let inertia = DVec3::new(
            seq.range(0.02, 1.0),
            seq.range(0.02, 1.0),
            seq.range(0.02, 1.0),
        );
        let mut body =
            Body::dynamic(DVec3::ZERO, seq.turn(), 5.0, inertia)?.with_velocity(seq.point(3.0));
        body.angular_velocity = seq.dir() * (10.0 + 10.0 * case as f64);
        let id = sim.add_body(body)?;
        let momentum = |sim: &Sim| {
            sim.body(id).map_or(DVec3::NAN, |b| {
                b.rotation * (b.inertia() * (b.rotation.inverse() * b.angular_velocity))
            })
        };
        let (energy_before, momentum_before) = (energy(&sim), momentum(&sim));
        for step in 0..900 {
            sim.step(DT, None)?;
            // Its energy and how much it spins, to rounding; the axis it spins about wanders
            // by the square of what it turns in a substep, under 2% here.
            let (e, l) = (energy(&sim), momentum(&sim));
            assert!(
                (e - energy_before).abs() < 1e-9 * energy_before,
                "case {case} step {step}: {energy_before} J became {e} J"
            );
            assert!(
                (l.length() - momentum_before.length()).abs() < 1e-9 * momentum_before.length(),
                "case {case} step {step}"
            );
            assert!(
                l.distance(momentum_before) < 0.02 * momentum_before.length(),
                "case {case} step {step}: {l} from {momentum_before}"
            );
        }
        // Nothing pushed it: it flew straight.
        let velocity = sim.body(id).map_or(DVec3::NAN, |b| b.velocity);
        assert!(
            sim.body(id)
                .is_some_and(|b| b.position.distance(velocity * 3.0) < 1e-6)
        );
    }
    Ok(())
}

// ----- 2. A body set down inside another is moved out, not thrown out -----

#[test]
fn things_set_down_inside_a_block_are_pushed_out_without_being_thrown() -> Result<(), Error> {
    let mut seq = Seq(46);
    for k in 0..3 {
        for depth in [0.01, 0.05, 0.1, 0.15] {
            let mut sim = game();
            sim.add_body(block(DVec3::ZERO, DVec3::new(2.0, 1.0, 2.0), rubber())?)?;
            // Its lowest point `depth` under the block's top.
            let turn = if k == 1 {
                DQuat::from_rotation_z(seq.range(-1.5, 1.5))
            } else {
                DQuat::IDENTITY
            };
            let mut body = thing(k, DVec3::ZERO, turn, rubber())?;
            let low = match k {
                0 => 0.2,
                1 => 0.12 + 0.25 * (turn * DVec3::Y).y.abs(),
                _ => 0.15,
            };
            body.position.y = 1.0 + low - depth;
            let id = sim.add_body(body)?;
            assert!(sim.overlapping(&[id]) == (depth > 0.005));
            let mut fastest = 0.0f64;
            for _ in 0..300 {
                sim.step(DT, None)?;
                let b = sim.body(id).ok_or(Error::UnknownId)?;
                fastest = fastest.max(b.velocity.length() + b.angular_velocity.length() * 0.3);
            }
            assert!(
                fastest < 4.0,
                "thing {k}, {depth} m in: left at {fastest} m/s"
            );
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            assert!(
                !sim.overlapping(&[id]) && b.position.y < 1.6,
                "thing {k}, {depth} m in: ended at {}",
                b.position
            );
        }
    }
    Ok(())
}

// ----- 3. Nothing passes through -----

#[test]
fn nothing_passes_through_a_wall_or_a_free_slab_at_any_speed() -> Result<(), Error> {
    let mut seq = Seq(47);
    for dt in [DT, 1.0 / 60.0] {
        for speed in [10.0, 45.0, 110.0, 180.0, 240.0, 290.0] {
            // A fixed wall 2 cm and 40 cm thick, and a slab 10 cm thick that is free to move.
            for (thickness, fixed) in [(0.02, true), (0.4, true), (0.1, false)] {
                for sample in 0..9 {
                    let k = sample % 3;
                    // A box is found against another hull once a step, where it is then: at
                    // 1/60 s it is held only while a substep moves it less than its own size.
                    if k == 2 && dt > DT && speed > 110.0 {
                        continue;
                    }
                    let mut sim = space();
                    let half = DVec3::new(2.5, 2.5, thickness / 2.0);
                    let wall = if fixed {
                        block(DVec3::ZERO, half, rubber())?
                    } else {
                        crate_of(DVec3::ZERO, DQuat::IDENTITY, half, rubber())?
                    };
                    let wall = sim.add_body(wall)?;
                    let from = DVec3::new(
                        seq.range(-0.5, 0.5),
                        seq.range(-0.5, 0.5),
                        -seq.range(1.0, 2.0),
                    );
                    // Square on, and turned any way.
                    let turn = if sample < 3 {
                        DQuat::IDENTITY
                    } else {
                        seq.turn()
                    };
                    let id = sim.add_body(
                        thing(k, from, turn, rubber())?.with_velocity(DVec3::Z * speed),
                    )?;
                    let mut hit = false;
                    for step in 0..(0.4 / dt) as usize {
                        sim.step(dt, None)?;
                        hit |= !sim.contacts().is_empty();
                        let (Some(thing), Some(wall)) = (sim.body(id), sim.body(wall)) else {
                            panic!("both are there");
                        };
                        // Where it is in the wall's own frame: beside it, or on the side it came from.
                        let at = wall.local_point(thing.position);
                        assert!(
                            at.z < 0.0 || at.x.abs() > 2.5 || at.y.abs() > 2.5,
                            "thing {k} at {speed} m/s, {thickness} m thick (fixed: {fixed}), step {step} of {dt}: at {at}"
                        );
                    }
                    assert!(hit, "thing {k} at {speed} m/s never reached it");
                    assert!(
                        fixed || sim.body(wall).is_some_and(|b| b.velocity.z > 0.01),
                        "the slab took the push"
                    );
                }
            }
        }
    }
    Ok(())
}

/// A thing at rest near a wall, struck within a step by one fast enough to drive it through the
/// wall before the step ends, is stopped by the wall all the same: what it may touch is found for
/// the speed it may be given in the step, not only the speed it had when the step began. Also a
/// row of two at rest, the first struck and passing it on to the second. Over 60 cases.
#[test]
fn a_thing_struck_within_a_step_does_not_pass_through_a_wall_behind_it() -> Result<(), Error> {
    let mut seq = Seq(53);
    for case in 0..60 {
        let dt = if case % 2 == 0 { DT } else { 1.0 / 60.0 };
        let k = seq.below(3);
        let row = 1 + case % 3 / 2;
        // At 1/60 s a box is held by another hull only while a substep moves it less than its
        // own size (see above).
        let top = if k == 2 && dt > DT { 100.0 } else { 220.0 };
        let speed = seq.range(25.0, top);
        let thickness = seq.range(0.02, 0.3);
        let gap = seq.range(0.03, 0.4);
        let mut sim = space();
        // The things at rest on the z axis, the last `gap` short of the wall.
        let mut z = 0.0;
        let mut still = Vec::new();
        for _ in 0..row {
            still.push(sim.add_body(thing(k, DVec3::Z * z, seq.turn(), rubber())?)?);
            z += 0.8;
        }
        let face = z - 0.8 + 0.4 + gap;
        let wall = sim.add_body(block(
            DVec3::Z * (face + thickness / 2.0),
            DVec3::new(2.5, 2.5, thickness / 2.0),
            rubber(),
        )?)?;
        // The striker a little way off, so it meets the first within the step.
        let from = -0.6 - seq.range(0.0, speed * dt * 0.5);
        sim.add_body(ball(DVec3::Z * from, 0.2, rubber())?.with_velocity(DVec3::Z * speed))?;
        for step in 0..(0.3 / dt) as usize {
            sim.step(dt, None)?;
            let wall = sim.body(wall).map_or(DVec3::NAN, |b| b.position);
            for &id in &still {
                let p = sim.body(id).map_or(DVec3::NAN, |b| b.position);
                assert!(
                    p.z < wall.z,
                    "case {case}: thing {k} of {row} struck at {speed:.0} m/s, {gap:.2} m from a \
                     wall {thickness:.2} m thick, step {step} of {dt}: at {p}"
                );
            }
        }
        assert!(sound(&sim), "case {case}");
    }
    Ok(())
}

/// A ridge across x: flat ground with a roof-shaped hill 1 m high, its sides at 60 degrees.
struct Ridge;

impl Terrain for Ridge {
    fn height(&self, at: DVec3) -> f64 {
        let x = at.x;
        (1.0 - x.abs() * 3f64.sqrt()).max(0.0)
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), {
            let x = at.x;
            if x.abs() * 3f64.sqrt() >= 1.0 {
                DVec3::Y
            } else {
                DVec3::new(x.signum() * 3f64.sqrt(), 1.0, 0.0).normalize()
            }
        })
    }
    fn material(&self, _at: DVec3) -> Material {
        rubber()
    }
}

#[test]
fn a_ball_flying_at_the_ground_or_a_ridge_stays_above_it() -> Result<(), Error> {
    for dt in [DT, 1.0 / 60.0] {
        for speed in [20.0, 90.0, 250.0] {
            for aim in [
                DVec3::new(1.0, -0.2, 0.0),
                DVec3::new(1.0, -1.0, 0.3),
                DVec3::new(1.0, 0.0, 0.0),
            ] {
                let mut sim = game();
                let from = DVec3::new(-3.0, 0.6, 0.0);
                let id = sim
                    .add_body(ball(from, 0.1, rubber())?.with_velocity(aim.normalize() * speed))?;
                let mut met = false;
                for step in 0..(0.5 / dt) as usize {
                    sim.step(dt, Some(&Ridge))?;
                    met |= !sim.contacts().is_empty();
                    let p = sim.body(id).map_or(DVec3::NAN, |b| b.position);
                    let under = Ridge.height(p) - p.y;
                    assert!(
                        under < 0.02,
                        "at {speed} m/s towards {aim}, step {step} of {dt}: {under} m under at {p}"
                    );
                }
                assert!(
                    met && sound(&sim),
                    "at {speed} m/s towards {aim}: it met the ground"
                );
            }
        }
    }
    Ok(())
}

/// Level ground with a narrow crest along z, `height` high and `half` wide each side of x = 0.
struct Crest {
    height: f64,
    half: f64,
}

impl Terrain for Crest {
    fn height(&self, at: DVec3) -> f64 {
        let x = at.x;
        (self.height * (1.0 - x.abs() / self.half)).max(0.0)
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), {
            let x = at.x;
            if x.abs() >= self.half {
                DVec3::Y
            } else {
                DVec3::new(x.signum() * self.height / self.half, 1.0, 0.0).normalize()
            }
        })
    }
    fn material(&self, _at: DVec3) -> Material {
        rubber()
    }
}

/// A long box set down across a crest narrower than it, its corners well clear of the ground on
/// either side, rests on the crest: the ground meets a hull wherever it comes up into one, along
/// its edges and across its faces, not only at its corners. Over 30 crests, boxes and drops, no
/// point of the box's surface is ever more than 3 cm into the ground.
#[test]
fn a_long_box_across_a_narrow_crest_rests_on_it() -> Result<(), Error> {
    let mut seq = Seq(61);
    let half = DVec3::new(2.25, 0.2, 0.6);
    for case in 0..30 {
        let height = seq.range(0.15, 0.8);
        let crest = Crest {
            height,
            half: height * seq.range(0.6, 1.5),
        };
        let dt = if case % 3 == 2 { 1.0 / 60.0 } else { DT };
        let mut sim = game();
        let at = DVec3::new(
            seq.range(-1.0, 1.0),
            crest.height + half.y + seq.range(0.05, 0.6),
            0.0,
        );
        let turn = DQuat::from_rotation_y(seq.range(-0.4, 0.4));
        let id = sim.add_body(crate_of(at, turn, half, rubber())?)?;
        for step in 0..(2.0 / dt) as usize {
            sim.step(dt, Some(&crest))?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            // The box's surface, 9 by 9 points on each face.
            let mut deepest = (0.0f64, DVec3::ZERO);
            for axis in 0..3 {
                for side in [-1.0, 1.0] {
                    for i in 0..9 {
                        for j in 0..9 {
                            let (u, v) = (i as f64 / 4.0 - 1.0, j as f64 / 4.0 - 1.0);
                            let local = match axis {
                                0 => DVec3::new(side, u, v),
                                1 => DVec3::new(u, side, v),
                                _ => DVec3::new(u, v, side),
                            } * half;
                            let p = b.world_point(local);
                            let into = crest.height(p) - p.y;
                            if into > deepest.0 {
                                deepest = (into, p);
                            }
                        }
                    }
                }
            }
            assert!(
                deepest.0 < 0.03,
                "case {case}: a crest {:.2} m high, {:.2} m wide, step {step} of {dt}: {:.3} m into \
                 the box at {}",
                crest.height,
                2.0 * crest.half,
                deepest.0,
                deepest.1
            );
        }
        assert!(sound(&sim), "case {case}");
    }
    Ok(())
}

// ----- 4. Round things touch what is nearest now -----

#[test]
fn a_ball_passing_just_over_a_box_or_along_a_floor_of_blocks_is_not_caught() -> Result<(), Error> {
    // 2 cm over a box's top, across its corners, at speed: nothing touches it.
    for (speed, dt) in [(30.0, DT), (5.0, DT), (30.0, 1.0 / 60.0)] {
        let mut sim = space();
        sim.add_body(block(DVec3::ZERO, DVec3::splat(0.5), rubber())?)?;
        let velocity = DVec3::new(speed, 0.0, speed * 0.3);
        let id = sim
            .add_body(ball(DVec3::new(-2.0, 0.62, -0.6), 0.1, rubber())?.with_velocity(velocity))?;
        for _ in 0..(4.0 / speed / dt) as usize {
            sim.step(dt, None)?;
            assert!(sim.contacts().is_empty(), "at {speed} m/s: touched");
        }
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        assert!(
            b.velocity.distance(velocity) < 1e-9 && b.position.x > 1.0,
            "at {speed} m/s: now {} at {}",
            b.velocity,
            b.position
        );
    }

    // Sliding and rolling along a floor of flush blocks: the seams are not kerbs.
    for k in 0..2 {
        let mut sim = game();
        for tile in 0..12 {
            let at = DVec3::new(tile as f64, -0.5, 0.0);
            sim.add_body(block(
                at,
                DVec3::new(0.5, 0.5, 2.0),
                Material::new(0.5, 0.4, 0.0),
            )?)?;
        }
        let rest = [0.1, 0.12][k];
        let turn = DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
        let body = thing(
            k,
            DVec3::new(0.2, rest, 0.0),
            turn,
            Material::new(0.5, 0.4, 0.0),
        )?;
        let body = if k == 0 {
            ball(DVec3::new(0.2, rest, 0.0), 0.1, rubber())?
        } else {
            body
        };
        let id = sim.add_body(body.with_velocity(DVec3::X * 8.0))?;
        let mut last = 0.2;
        for step in 0..360 {
            sim.step(DT, None)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            assert!(
                (b.position.y - rest).abs() < 0.003,
                "thing {k} step {step}: lifted to {}",
                b.position.y
            );
            assert!(
                b.position.x >= last && b.velocity.y.abs() < 0.15,
                "thing {k} step {step}: {}",
                b.velocity
            );
            last = b.position.x;
        }
        assert!(last > 4.0, "thing {k} crossed the seams: reached {last}");
    }

    // A ball running along a lying capsule is held off it all the way.
    let mut sim = space();
    let rail = Body::fixed(
        DVec3::ZERO,
        DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
    )
    .with_collider(Collider::new(
        Shape::Capsule {
            half_height: 3.0,
            radius: 0.1,
        },
        rubber(),
    ));
    sim.add_body(rail)?;
    let id = sim.add_body(
        ball(DVec3::new(-2.5, 0.2, 0.0), 0.1, rubber())?.with_velocity(DVec3::new(40.0, -1.0, 0.0)),
    )?;
    for step in 0..36 {
        sim.step(DT, None)?;
        let p = sim.body(id).map_or(DVec3::NAN, |b| b.position);
        assert!(p.y > 0.2 - 0.002 && p.z.abs() < 1e-9, "step {step}: {p}");
    }
    assert!(
        sim.body(id)
            .is_some_and(|b| b.position.x > 2.0 && b.velocity.y > -0.05)
    );
    Ok(())
}

// ----- 5. Friction holds and lets go at the friction angle -----

#[test]
fn friction_holds_a_box_on_a_slope_and_lets_it_slide_past_the_friction_angle() -> Result<(), Error>
{
    // `steepness` is the slope's tangent over the static friction: 1 at the friction angle.
    // A box is held up to 0.6 of it (each corner judges its own hold, and the first solved
    // carries the most: nearer the angle it lets go early), and slides past it.
    for (grip, half) in [
        (0.6, DVec3::new(0.3, 0.1, 0.3)),
        (0.9, DVec3::splat(0.2)),
        (0.3, DVec3::new(0.2, 0.3, 0.2)),
    ] {
        let friction = Material::new(grip, 0.8 * grip, 0.0);
        for steepness in [0.0, 0.3, 0.6, 1.1, 1.5] {
            let slope = (grip * steepness).atan();
            let mut sim = game();
            let ground = Plane::tilted(DVec3::ZERO, slope, friction);
            let from = ground.normal * half.y;
            let id = sim.add_body(crate_of(
                from,
                DQuat::from_rotation_z(-slope),
                half,
                friction,
            )?)?;
            run(&mut sim, Some(&ground), DT, 600)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            let (slid, speed) = (b.position.distance(from), b.velocity.length());
            if steepness < 1.0 {
                assert!(
                    slid < 0.015 && speed < 0.01,
                    "grip {grip}, {steepness} of the way: slid {slid} m, moves at {speed} m/s"
                );
            } else {
                // Two seconds of sliding: the friction that slowed it, from how far it got.
                let slowed = (G * slope.sin() - 2.0 * slid / 4.0) / (G * slope.cos());
                assert!(
                    slowed > 0.8 * 0.8 * grip && slowed < 1.03 * 0.8 * grip,
                    "grip {grip}, {steepness} of the way: slid {slid} m, slowed by a friction of {slowed}"
                );
            }
            assert!(
                (b.position.dot(ground.normal) - half.y).abs() < 0.003,
                "grip {grip}: it stays on the slope"
            );
        }
    }
    Ok(())
}

#[test]
fn a_sliding_body_is_slowed_by_its_friction_times_its_weight_and_says_so() -> Result<(), Error> {
    let ground = level(Material::new(0.9, 0.5, 0.0));
    let surface = Material::new(0.4, 0.32, 0.0); // against the ground: sliding friction 0.4
    // A node, which touches at one point, is slowed by all of it, within 3%. A box's corners
    // share its weight between a substep's two passes and only the first pass's share rubs:
    // a wide flat box is slowed by 80% of it or more, never by more than all of it.
    let node = Body::particle(DVec3::Y * 0.1, 30.0)?
        .with_collider(Collider::new(Shape::Sphere { radius: 0.1 }, surface));
    let flat = crate_of(
        DVec3::Y * 0.1,
        DQuat::IDENTITY,
        DVec3::new(0.5, 0.1, 0.5),
        surface,
    )?;
    for (name, body, least) in [("node", node, 0.97), ("box", flat, 0.8)] {
        let mut sim = game();
        let id = sim.add_body(body.with_velocity(DVec3::X * 6.0))?;
        let mass = sim.body(id).map_or(0.0, Body::mass);
        let (mut pushed, mut dragged) = (0.0, DVec3::ZERO);
        for _ in 0..240 {
            sim.step(DT, Some(&ground))?;
            for c in sim.contacts() {
                assert!(
                    c.a == id && c.b == BodyId::WORLD && c.normal == DVec3::Y,
                    "{name}: {c:?}"
                );
                let (grip, slide) = (c.material.static_friction, c.material.dynamic_friction);
                assert!(
                    (grip - 0.6).abs() < 1e-12 && (slide - 0.4).abs() < 1e-12,
                    "{name}: {c:?}"
                );
                assert!(
                    (c.point.y).abs() < 1e-3 && c.point.distance(DVec3::Y * 0.1) < 6.0,
                    "{name}: {c:?}"
                );
                pushed += c.impulse;
                dragged += c.friction;
            }
        }
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        let slowed = (6.0 - b.velocity.x) / (0.4 * G * 0.8);
        assert!(
            slowed > least && slowed < 1.03,
            "{name}: slowed by {slowed} of its friction times its weight"
        );
        let spin = b.angular_velocity.length();
        assert!(
            b.velocity.y.abs() < 0.02 && b.velocity.z.abs() < 1e-3 && spin < 0.2,
            "{name}: {} and {spin}",
            b.velocity
        );
        // The contacts' reports add up to its weight held and its slide slowed.
        let weight = mass * G * 0.8;
        assert!(
            (pushed - weight).abs() < 0.03 * weight,
            "{name}: {pushed} N s for a weight of {}",
            mass * G
        );
        assert!(
            (dragged.x + mass * (6.0 - b.velocity.x)).abs() < 0.03 * mass * 3.0,
            "{name}: {dragged}"
        );
        assert!(
            dragged.y.abs() < 1e-9 && dragged.z.abs() < 1e-3 * mass,
            "{name}: {dragged}"
        );
    }
    Ok(())
}

#[test]
fn a_stack_of_boxes_rests_without_jitter() -> Result<(), Error> {
    let mut sim = game();
    let ground = level(rubber());
    let half = DVec3::new(0.3, 0.2, 0.3);
    let mut stack = Vec::new();
    for k in 0..5 {
        let at = DVec3::new(0.02 * k as f64, 0.2 + 0.4 * k as f64, 0.0);
        stack.push(sim.add_body(crate_of(
            at,
            DQuat::from_rotation_y(0.3 * k as f64),
            half,
            rubber(),
        )?)?);
    }
    // Two seconds to settle; then it is still, to what gravity gives a body in two substeps.
    run(&mut sim, Some(&ground), DT, 600)?;
    let rest: Vec<DVec3> = stack
        .iter()
        .filter_map(|id| sim.body(*id))
        .map(|b| b.position)
        .collect();
    for _ in 0..300 {
        sim.step(DT, Some(&ground))?;
        for (k, id) in stack.iter().enumerate() {
            let b = sim.body(*id).ok_or(Error::UnknownId)?;
            let speed = b.velocity.length() + b.angular_velocity.length() * 0.3;
            assert!(speed < 0.01, "box {k} moves at {speed} m/s");
            assert!(
                b.position.distance(rest[k]) < 1e-4,
                "box {k} crept {} m",
                b.position.distance(rest[k])
            );
            assert!(
                (b.position.y - (0.2 + 0.4 * k as f64)).abs() < 0.004,
                "box {k} is at {}",
                b.position.y
            );
        }
    }
    // Each box's contacts carry everything above it: the ground's hold up all five.
    let weight: f64 = stack
        .iter()
        .filter_map(|id| sim.body(*id))
        .map(|b| b.mass() * G)
        .sum();
    let on_ground: f64 = sim
        .contacts()
        .iter()
        .filter(|c| c.b == BodyId::WORLD)
        .map(|c| c.impulse)
        .sum();
    assert!(
        (on_ground / DT - weight).abs() < 0.05 * weight,
        "{} N for {weight} N",
        on_ground / DT
    );
    Ok(())
}

#[test]
fn forces_and_impulses_move_a_body_as_newton_says_and_at_once() -> Result<(), Error> {
    let mut seq = Seq(49);
    for case in 0..40 {
        let mut sim = space();
        let inertia = DVec3::new(
            seq.range(0.5, 2.0),
            seq.range(0.5, 2.0),
            seq.range(0.5, 2.0),
        );
        let (mass, turn) = (seq.range(0.5, 20.0), seq.turn());
        let id = sim.add_body(Body::dynamic(seq.point(3.0), turn, mass, inertia)?)?;
        let centre = sim.body(id).map_or(DVec3::NAN, |b| b.position);
        // What a turning push does to the spin: the inverse inertia, in the body's frame.
        let spun = |torque: DVec3| turn * ((turn.inverse() * torque) / inertia);

        // An impulse changes the velocities now, before any step.
        let (impulse, at) = (seq.point(10.0), centre + seq.point(1.0));
        sim.apply_impulse(id, impulse, at)?;
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        assert!(b.velocity.distance(impulse / mass) < 1e-12, "case {case}");
        assert!(
            b.angular_velocity
                .distance(spun((at - centre).cross(impulse)))
                < 1e-12,
            "case {case}"
        );

        // Forces and torques add up until the step, act through it, and are gone after it.
        let mut body = b.clone();
        (body.velocity, body.angular_velocity) = (DVec3::ZERO, DVec3::ZERO);
        sim.remove_body(id);
        let id = sim.add_body(body)?;
        let (force, torque) = (seq.point(50.0), seq.point(0.5));
        sim.apply_force(id, force * 0.25, centre)?;
        sim.apply_force(id, force * 0.75, centre)?;
        sim.apply_torque(id, torque)?;
        sim.step(DT, None)?;
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        assert!(
            b.velocity.distance(force / mass * DT) < 1e-9 * force.length(),
            "case {case}"
        );
        assert!(
            b.angular_velocity.distance(spun(torque) * DT) < 1e-4 * torque.length(),
            "case {case}: {}",
            b.angular_velocity
        );
        let (velocity, spin) = (b.velocity, b.angular_velocity.length());
        sim.step(DT, None)?;
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        assert!(
            b.velocity.distance(velocity) < 1e-12
                && (b.angular_velocity.length() - spin).abs() < 1e-6,
            "case {case}"
        );

        // A force off the centre also turns it, by its lever.
        let mut sim = space();
        let id = sim.add_body(Body::dynamic(centre, turn, mass, inertia)?)?;
        let at = centre + seq.point(1.0);
        sim.apply_force(id, force, at)?;
        sim.step(DT, None)?;
        let b = sim.body(id).ok_or(Error::UnknownId)?;
        let expected = spun((at - centre).cross(force)) * DT;
        assert!(
            b.angular_velocity.distance(expected) < 1e-3 * expected.length().max(1e-6),
            "case {case}"
        );
    }
    Ok(())
}

// ----- 6. A collider that gives is one spring -----

#[test]
fn a_ball_that_gives_sinks_in_by_its_load_over_its_stiffness() -> Result<(), Error> {
    let give = Give {
        stiffness: 4.0e4,
        damping: 400.0,
    };
    let slick = Material::new(0.0, 0.0, 0.0);
    // At rest on one block, at rest on the seam between two flush blocks (one spring, not two),
    // sliding along one block, and sliding over seams, where it dips and comes back.
    let cases = [
        ("one block", 1, 0.0, 0.1),
        ("a seam", 2, 0.0, 0.1),
        ("sliding", 1, 1.5, 0.1),
        ("over seams", 6, 1.5, 2.0),
        ("slowly over seams", 6, 0.3, 2.0),
    ];
    for (name, blocks, velocity, within) in cases {
        let mut sim = game();
        for k in 0..blocks {
            let (x, half) = if blocks == 1 {
                (0.0, 8.0)
            } else {
                (k as f64 - 0.5, 0.5)
            };
            sim.add_body(block(
                DVec3::new(x, -0.5, 0.0),
                DVec3::new(half, 0.5, 1.0),
                slick,
            )?)?;
        }
        let collider = Collider::new(Shape::Sphere { radius: 0.2 }, rubber()).with_give(give);
        let body = Body::solid(DVec3::new(0.0, 0.2, 0.0), DQuat::IDENTITY, collider, 1000.0)?;
        let id = sim.add_body(body.with_velocity(DVec3::X * velocity))?;
        let sink = sim.body(id).map_or(0.0, |b| b.mass() * G / give.stiffness);
        assert!(sink > 0.005);
        run(&mut sim, None, DT, 300)?;
        for _ in 0..600 {
            sim.step(DT, None)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            let sunk = 0.2 - b.position.y;
            assert!(
                sunk > 0.0 && (sunk - sink).abs() < within * sink,
                "{name}: sunk {sunk} m, for {sink}"
            );
            assert!(
                (b.velocity.x - velocity).abs() < 0.1 * within,
                "{name}: now at {} m/s",
                b.velocity.x
            );
        }
    }
    // A hard ball does not sink, on a block or on the ground; one that gives sinks into the
    // ground as into a block, by its load over its stiffness (a tyre gives against a kerb in
    // the terrain as against a rail); and one resting on the seam of a block and the ground,
    // pressed by both the same way, is still the one spring, as on the seam of two blocks.
    for (soft, on_ground, x) in [
        (false, false, 0.0),
        (false, true, 5.0),
        (true, true, 5.0),
        (true, true, 0.5),
    ] {
        let mut sim = game();
        sim.add_body(block(
            DVec3::new(0.0, -0.5, 0.0),
            DVec3::new(0.5, 0.5, 1.0),
            rubber(),
        )?)?;
        let collider = Collider::new(Shape::Sphere { radius: 0.2 }, rubber());
        let collider = if soft {
            collider.with_give(give)
        } else {
            collider
        };
        let at = DVec3::new(x, 0.2, 0.0);
        let id = sim.add_body(Body::solid(at, DQuat::IDENTITY, collider, 1000.0)?)?;
        let ground = level(rubber());
        run(
            &mut sim,
            on_ground.then_some(&ground as &dyn Terrain),
            DT,
            300,
        )?;
        let sunk = sim.body(id).map_or(f64::NAN, |b| 0.2 - b.position.y);
        let sink = if soft {
            sim.body(id).map_or(0.0, |b| b.mass() * G / give.stiffness)
        } else {
            0.0
        };
        assert!(
            (sunk - sink).abs() < 0.1 * sink + 5e-4,
            "soft {soft}, on the ground {on_ground}, at {x}: sunk {sunk} m, for {sink}"
        );
    }
    Ok(())
}

// ----- 7. The same inputs give the same motion, bit for bit -----

fn heap(sim: &mut Sim, at: DVec3, seed: u64) -> Result<(), Error> {
    let mut seq = Seq(seed);
    for k in 0..6 {
        let offset = DVec3::new(
            seq.range(-0.3, 0.3),
            0.5 + 0.45 * k as f64,
            seq.range(-0.3, 0.3),
        );
        sim.add_body(thing(k, at + offset, seq.turn(), rubber())?.with_velocity(seq.point(1.0)))?;
    }
    ragdoll(
        sim,
        at + DVec3::new(1.5, 1.6, 0.0),
        Some(Drive {
            stiffness: 200.0,
            damping: 8.0,
            max_force: 150.0,
        }),
    )?;
    // A square of nodes braced by beams, falling on a corner.
    let corner = |i: usize| {
        at + DVec3::new(
            -1.5 + 0.4 * (i % 2) as f64,
            1.0 + 0.4 * (i / 2) as f64,
            0.1 * i as f64,
        )
    };
    let mut nodes = Vec::new();
    for i in 0..4 {
        let collider = Collider::new(Shape::Sphere { radius: 0.05 }, rubber());
        nodes.push(sim.add_body(Body::particle(corner(i), 0.6)?.with_collider(collider))?);
    }
    let spec = BeamSpec {
        stiffness: f64::INFINITY,
        damping: 20.0,
        yield_force: 300.0,
        break_strain: 0.4,
    };
    let ends: Vec<(BodyId, DVec3)> = nodes.iter().copied().zip((0..4).map(corner)).collect();
    for (i, (a, at_a)) in ends.iter().enumerate() {
        for (b, at_b) in ends.iter().skip(i + 1) {
            sim.add_beam(*a, *b, *at_a, *at_b, spec)?;
        }
    }
    Ok(())
}

#[test]
fn the_same_inputs_give_the_same_motion_and_things_apart_move_as_each_would_alone()
-> Result<(), Error> {
    let scene = |others: bool| -> Result<Vec<u64>, Error> {
        let mut sim = game();
        heap(&mut sim, DVec3::ZERO, 50)?;
        let own = sim.bodies().count();
        if others {
            // Far enough apart never to touch, added after: the first heap's places stay.
            heap(&mut sim, DVec3::new(40.0, 0.0, 0.0), 51)?;
            heap(&mut sim, DVec3::new(0.0, 0.0, -40.0), 52)?;
        }
        for _ in 0..150 {
            sim.step(DT, Some(&Hills))?;
        }
        assert!(sound(&sim), "a heap went wrong");
        assert!(
            !sim.contacts().is_empty(),
            "{} contacts",
            sim.contacts().len()
        );
        let mut all = state(&sim);
        all.truncate(13 * own);
        Ok(all)
    };
    let alone = scene(false)?;
    assert!(
        alone.len() == 13 * 21,
        "the world, six things, ten parts, four nodes"
    );
    assert!(
        scene(false)? == alone,
        "the same scene moved otherwise the second time"
    );
    assert!(
        scene(true)? == alone,
        "a heap moved otherwise for others being far away"
    );
    Ok(())
}

// ----- 8. Bad numbers never escape -----

#[test]
fn a_body_given_bad_numbers_is_put_back_at_rest_and_reported() -> Result<(), Error> {
    let mut sim = game();
    let mut ids = Vec::new();
    for k in 0..7 {
        let at = DVec3::new(k as f64, 5.0, 0.0);
        ids.push(sim.add_body(Body::dynamic(at, DQuat::IDENTITY, 2.0, DVec3::ONE)?)?);
    }
    run(&mut sim, None, DT, 5)?;
    assert_eq!(sim.events(), &Events::default());
    let before: Vec<Body> = ids.iter().filter_map(|id| sim.body(*id).cloned()).collect();
    let nan = f64::NAN;
    let spoil: [&dyn Fn(&mut Body); 7] = [
        &|b| b.velocity.x = f64::INFINITY,
        &|b| b.angular_velocity = DVec3::new(nan, 0.0, 0.0),
        &|b| b.position.y = nan,
        &|b| b.rotation = DQuat::from_xyzw(nan, nan, nan, nan),
        &|b| b.position.x = 2.0e6, // lost: too far away to matter
        &|b| b.velocity = DVec3::new(5.0e3, 0.0, 0.0), // only fast: slowed to the limit
        &|_| {},
    ];
    for (id, spoil) in ids.iter().zip(spoil) {
        if let Some(b) = sim.body_mut(*id) {
            spoil(b);
        }
    }
    sim.step(DT, None)?;
    assert_eq!(sim.events().recovered, ids[..5]);
    assert!(sound(&sim));
    for (k, id) in ids.iter().enumerate() {
        let b = sim.body(*id).ok_or(Error::UnknownId)?;
        match k {
            // Put back at rest (a step of falling since): where it was, if its place was
            // still known, else at the origin.
            0..5 => {
                let expected = if k < 2 {
                    before[k].position
                } else {
                    DVec3::ZERO
                };
                assert!(
                    b.position.distance(expected) < 1e-3,
                    "body {k} is at {}",
                    b.position
                );
                assert!(
                    b.velocity.length() < 0.05 && b.angular_velocity == DVec3::ZERO,
                    "body {k} is at rest"
                );
            }
            5 => assert!(
                (b.velocity.length() - 300.0).abs() < 1.0,
                "it moves at {}",
                b.velocity.length()
            ),
            // The one beside them never knew.
            _ => assert!(
                (b.velocity.y - before[k].velocity.y + G * DT).abs() < 1e-9 && b.position.x == 6.0
            ),
        }
    }
    // The next step has nothing more to report.
    sim.step(DT, None)?;
    assert!(sim.events().recovered.is_empty());

    // A push that is a number, but more than numbers can carry through a step: the body it
    // made nonsense of is put back where the step began, and what holds it stays whole.
    let mut sim = game();
    let at = DVec3::new(1.0, 2.0, 3.0);
    let pushed = sim.add_body(Body::dynamic(at, DQuat::IDENTITY, 2.0, DVec3::ONE)?)?;
    let node = sim.add_body(Body::particle(at + DVec3::X, 1.0)?)?;
    let far = sim.add_body(Body::particle(at + DVec3::Z * 50.0, 1.0)?)?;
    let joint = sim.add_joint(
        BodyId::WORLD,
        pushed,
        at,
        DQuat::IDENTITY,
        JointKind::hinge(),
    )?;
    let spec = BeamSpec {
        stiffness: 1.0e4,
        damping: 5.0,
        yield_force: 50.0,
        break_strain: 0.5,
    };
    let beam = sim.add_beam(pushed, node, at, at + DVec3::X, spec)?;
    sim.apply_force(
        pushed,
        DVec3::new(1.0e308, -1.0e308, 1.0e308),
        at + DVec3::Y,
    )?;
    sim.apply_torque(pushed, DVec3::splat(-1.0e308))?;
    sim.step(DT, None)?;
    assert!(
        sound(&sim) && sim.events().recovered.contains(&pushed),
        "{:?}",
        sim.events()
    );
    assert!(!sim.events().recovered.contains(&far));
    let b = sim.body(pushed).ok_or(Error::UnknownId)?;
    assert!(b.position == at && b.velocity == DVec3::ZERO && b.angular_velocity == DVec3::ZERO);
    if let Some(j) = sim.joint(joint) {
        assert!(j.force().is_finite() && j.torque().is_finite());
    }
    if let Some(b) = sim.beam(beam) {
        assert!(
            b.rest_length().is_finite() && b.force().is_finite() && b.absorbed().is_finite(),
            "{b:?}"
        );
        assert!(b.rest_length() == 1.0 || !sim.events().recovered_beams.contains(&beam));
    }
    assert!(sim.events().recovered_beams.iter().all(|id| *id == beam));
    run(&mut sim, None, DT, 30)?;
    assert!(sound(&sim) && sim.events().recovered.is_empty());
    Ok(())
}

/// A ground that answers with numbers that are not numbers, here and there.
struct Broken(u32);

impl Terrain for Broken {
    fn height(&self, at: DVec3) -> f64 {
        let (x, z) = (at.x, at.z);
        match ((x * 7.0).floor() as i64)
            .wrapping_add((z * 5.0).floor() as i64)
            .wrapping_add(self.0 as i64)
            .rem_euclid(5)
        {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => -f64::INFINITY,
            _ => 0.0,
        }
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), {
            let x = at.x;
            match ((x * 3.0).floor() as i64)
                .wrapping_add(self.0 as i64)
                .rem_euclid(4)
            {
                0 => DVec3::NAN,
                1 => DVec3::ZERO,
                _ => DVec3::Y,
            }
        })
    }
    fn material(&self, at: DVec3) -> Material {
        let x = at.x;
        if (x * 2.0).floor() as i64 % 2 == 0 {
            Material::new(f64::NAN, f64::INFINITY, f64::NAN)
        } else {
            Material::new(-1.0, 1.0e300, 50.0)
        }
    }
}

/// A body put back where the step began (here knocked past the edge of the world within the step)
/// touched nothing in it: the contact that knocked it is not reported, and the body is. Over
/// strikes at 100 to 290 m/s, both step lengths.
#[test]
fn a_body_put_back_has_no_contacts_reported() -> Result<(), Error> {
    let edge = 1.0e6;
    let mut seq = Seq(71);
    for case in 0..12 {
        let dt = if case % 2 == 0 { DT } else { 1.0 / 60.0 };
        let speed = seq.range(100.0, 290.0);
        let mut sim = space();
        let struck = sim.add_body(ball(DVec3::X * (edge - 0.45), 0.2, rubber())?)?;
        let striker = sim.add_body(
            ball(DVec3::X * (edge - 0.9), 0.2, rubber())?.with_velocity(DVec3::X * speed),
        )?;
        let mut put_back = false;
        for _ in 0..4 {
            sim.step(dt, None)?;
            if sim.events().recovered.contains(&struck) {
                put_back = true;
                assert!(
                    sim.contacts()
                        .iter()
                        .all(|c| c.a != struck && c.b != struck),
                    "case {case} at {speed:.0} m/s: {:?}",
                    sim.contacts()
                );
            }
        }
        assert!(
            put_back,
            "case {case}: the struck ball never left the world"
        );
        assert!(sim.body(striker).is_some() && sound(&sim));
    }
    Ok(())
}

#[test]
fn wild_scenes_stay_finite_and_within_the_speed_limits() -> Result<(), Error> {
    let mut seq = Seq(53);
    for case in 0..40 {
        let mut sim = Sim::new(Settings {
            substeps: 1 + seq.below(12) as u32,
            gravity: seq.point(30.0),
            max_speed: seq.range(1.0, 400.0),
            max_angular_speed: seq.range(1.0, 600.0),
            sleep: case % 2 == 0,
        });
        let wild = |seq: &mut Seq, lo: f64, hi: f64| 10f64.powf(seq.range(lo, hi));
        let mut ids = vec![BodyId::WORLD];
        for k in 0..10 {
            let material = Material::new(
                wild(&mut seq, -3.0, 3.0),
                wild(&mut seq, -3.0, 3.0),
                seq.range(-1.0, 2.0),
            );
            let size = wild(&mut seq, -2.5, 0.7);
            let shape = match k % 3 {
                0 => Shape::Sphere { radius: size },
                1 => Shape::Capsule {
                    half_height: size * seq.range(0.0, 3.0),
                    radius: size,
                },
                _ => Shape::cuboid(DVec3::new(size, size * seq.range(0.1, 5.0), size))?,
            };
            let mut collider = Collider::new(shape, material);
            if k % 4 == 0 {
                collider = collider.with_give(Give {
                    stiffness: wild(&mut seq, -3.0, 9.0),
                    damping: wild(&mut seq, -3.0, 6.0),
                });
            }
            let at = seq.point(1.5);
            let mut body = match k % 5 {
                0 => Body::particle(at, wild(&mut seq, -6.0, 6.0))?.with_collider(collider),
                1 => Body::fixed(at, seq.turn()).with_collider(collider),
                _ => Body::solid(at, seq.turn(), collider, wild(&mut seq, -3.0, 5.0))?,
            };
            body.velocity = seq.dir() * wild(&mut seq, -2.0, 4.0);
            body.angular_velocity = seq.dir() * wild(&mut seq, -2.0, 4.0);
            ids.push(sim.add_body(body)?);
        }
        for _ in 0..12 {
            let (a, b) = (ids[seq.below(ids.len())], ids[seq.below(ids.len())]);
            let drive = Some(Drive {
                stiffness: wild(&mut seq, -3.0, 12.0),
                damping: wild(&mut seq, -3.0, 9.0),
                max_force: wild(&mut seq, -3.0, 12.0),
            });
            let kind = match seq.below(5) {
                0 => JointKind::Fixed,
                1 => JointKind::Hinge {
                    limits: Some((-0.3, 0.2)),
                    drive,
                    target: 9.0,
                    target_speed: 1.0e6,
                },
                2 => JointKind::Prismatic {
                    limits: Some((-0.01, 0.0)),
                    drive,
                    target: -50.0,
                    target_speed: -1.0e6,
                },
                3 => JointKind::Ball {
                    swing: Some(0.0),
                    twist: Some((0.0, 0.0)),
                    drive,
                    target: seq.turn(),
                },
                _ => JointKind::ball(),
            };
            // Joints that cannot be (a body to itself, a node to be turned) are refused: fine.
            if let Ok(joint) = sim.add_joint(a, b, seq.point(2.0), seq.turn(), kind) {
                sim.set_joint_strength(joint, wild(&mut seq, 0.0, 12.0), f64::INFINITY)?;
                let plastic = Plastic {
                    stiffness: wild(&mut seq, 0.0, 9.0),
                    damping: wild(&mut seq, -3.0, 6.0),
                    yield_torque: wild(&mut seq, -2.0, 6.0),
                    break_angle: seq.range(0.01, 3.0),
                };
                if seq.below(2) == 0
                    && sim.set_joint_plastic(joint, Some(plastic)) == Err(Error::PlasticBall)
                {
                    assert!(matches!(kind, JointKind::Ball { .. }));
                }
                sim.set_joint_collide(joint, seq.below(2) == 0)?;
            }
            let spec = BeamSpec {
                stiffness: wild(&mut seq, -6.0, 15.0),
                damping: wild(&mut seq, -3.0, 9.0),
                yield_force: wild(&mut seq, -3.0, 9.0),
                break_strain: wild(&mut seq, -3.0, 1.0),
            };
            let _ = sim.add_beam(a, b, seq.point(2.0), seq.point(2.0), spec);
        }
        let ground = Broken(case);
        let flat = level(rubber());
        for step in 0..40 {
            for &id in &ids {
                if seq.below(4) == 0 && id != BodyId::WORLD && sim.body(id).is_some() {
                    sim.apply_force(id, seq.dir() * wild(&mut seq, 0.0, 14.0), seq.point(3.0))?;
                    sim.apply_torque(id, seq.dir() * wild(&mut seq, 0.0, 14.0))?;
                    sim.apply_impulse(id, seq.dir() * wild(&mut seq, -3.0, 9.0), seq.point(3.0))?;
                }
            }
            let ground: Option<&dyn Terrain> = match case % 3 {
                0 => None,
                1 => Some(&ground),
                _ => Some(&flat),
            };
            sim.step(wild(&mut seq, -4.0, -1.0), ground)?;
            assert!(sound(&sim), "case {case} step {step}");
            for c in sim.contacts() {
                assert!(
                    c.impulse.is_finite() && c.point.is_finite() && c.normal.is_finite(),
                    "case {case} step {step}: {c:?}"
                );
            }
            assert!(sim.joints().all(|(_, j)| j.force().is_finite()
                && j.torque().is_finite()
                && j.bent().is_finite()));
            assert!(sim.beams().all(|(_, b)| b.rest_length().is_finite()
                && b.rest_length() > 0.0
                && b.force().is_finite()
                && b.absorbed() >= 0.0));
            // What broke is gone, and says which bodies it joined.
            let events = sim.events();
            assert!(
                events
                    .broken_joints
                    .iter()
                    .all(|j| sim.joint(j.id).is_none() && j.absorbed >= 0.0)
            );
            assert!(
                events
                    .broken_beams
                    .iter()
                    .all(|b| sim.beam(b.id).is_none() && b.absorbed >= 0.0)
            );
        }
    }
    Ok(())
}

// ----- 9. What rests sleeps, and wakes when anything reaches it -----

/// Crates and balls set down on the level, some stacked two high, all fall asleep within 1.5 s,
/// lie exactly where they fell asleep from then on, and the ground is still reported holding
/// their weight; a ball rolling on at 0.2 m/s never sleeps. Over 12 scenes.
#[test]
fn things_at_rest_fall_asleep_where_they_lie() -> Result<(), Error> {
    let mut seq = Seq(83);
    let ground = level(rubber());
    for case in 0..12 {
        let mut sim = sleepy();
        let mut ids = Vec::new();
        let half = DVec3::new(0.3, 0.2, 0.25);
        for k in 0..6 {
            let at = DVec3::new(1.5 * f64::from(k), half.y, seq.range(-0.2, 0.2));
            let turn = DQuat::from_rotation_y(seq.range(-1.0, 1.0));
            ids.push(sim.add_body(crate_of(at, turn, half, rubber())?)?);
            if k % 2 == 0 {
                let on = at + DVec3::Y * (2.0 * half.y + 0.01);
                ids.push(sim.add_body(crate_of(on, turn, half, rubber())?)?);
            }
        }
        ids.push(sim.add_body(ball(DVec3::new(-2.0, 0.2, 0.0), 0.2, rubber())?)?);
        let rolling = sim.add_body(
            ball(DVec3::new(0.0, 0.2, 4.0), 0.2, Material::new(0.9, 0.7, 0.0))?
                .with_velocity(DVec3::X * 0.2),
        )?;
        run(&mut sim, Some(&ground), DT, (1.5 / DT) as usize)?;
        let lying: Vec<DVec3> = ids
            .iter()
            .filter_map(|id| sim.body(*id))
            .map(|b| b.position)
            .collect();
        for (id, at) in ids.iter().zip(&lying) {
            let b = sim.body(*id).ok_or(Error::UnknownId)?;
            assert!(b.is_asleep(), "case {case}: {id:?} at {at} is awake");
        }
        run(&mut sim, Some(&ground), DT, (2.0 / DT) as usize)?;
        for (id, at) in ids.iter().zip(&lying) {
            let b = sim.body(*id).ok_or(Error::UnknownId)?;
            assert!(
                b.is_asleep() && b.position == *at,
                "case {case}: {id:?} moved"
            );
        }
        let weight: f64 = ids
            .iter()
            .filter_map(|id| sim.body(*id))
            .map(|b| b.mass() * G)
            .sum();
        let held: f64 = sim
            .contacts()
            .iter()
            .filter(|c| c.b == BodyId::WORLD && c.a != rolling)
            .map(|c| c.impulse / DT)
            .sum();
        assert!(
            (held - weight).abs() < 0.05 * weight,
            "case {case}: {held} N for {weight} N"
        );
        let r = sim.body(rolling).ok_or(Error::UnknownId)?;
        assert!(
            !r.is_asleep() && r.velocity.length() > 0.1,
            "case {case}: the rolling ball stopped"
        );
    }
    Ok(())
}

/// Ground whose height is set by the test.
struct Floor(f64);

impl Terrain for Floor {
    fn height(&self, _at: DVec3) -> f64 {
        self.0
    }
    fn material(&self, _at: DVec3) -> Material {
        rubber()
    }
}

/// A crate asleep on a block, or on the ground, or on a driven hinge, wakes and moves when
/// anything reaches it: a ball thrown at it, an impulse, its block taken away or lowered, the
/// ground raised under it, the hinge's drive set to another angle, a kinematic body driven into
/// it. Each of these, for crates set down at 8 places.
#[test]
fn a_sleeper_wakes_when_anything_reaches_it() -> Result<(), Error> {
    let mut seq = Seq(89);
    let half = DVec3::new(0.3, 0.2, 0.25);
    for case in 0..8 {
        let x = seq.range(-5.0, 5.0);
        for stir in 0..7 {
            let mut sim = sleepy();
            let mut ground = Floor(-1.0);
            let slab = sim.add_body(block(
                DVec3::new(x, -0.25, 0.0),
                DVec3::new(1.0, 0.25, 1.0),
                rubber(),
            )?)?;
            let on = if stir == 4 { -0.5 } else { 0.0 };
            if stir == 4 {
                sim.remove_body(slab);
                ground = Floor(on);
            }
            let id = sim.add_body(crate_of(
                DVec3::new(x, on + half.y, 0.0),
                DQuat::IDENTITY,
                half,
                rubber(),
            )?)?;
            let hinge = if stir == 5 {
                let kind = |target| JointKind::Hinge {
                    limits: None,
                    drive: Some(Drive {
                        stiffness: 2000.0,
                        damping: 100.0,
                        max_force: f64::INFINITY,
                    }),
                    target,
                    target_speed: 0.0,
                };
                // About the crate's bottom edge along z: turned, it lifts its far side.
                let at = DVec3::new(x - half.x, on, 0.0);
                let frame = DQuat::from_rotation_y(-std::f64::consts::FRAC_PI_2);
                Some((
                    sim.add_joint(BodyId::WORLD, id, at, frame, kind(0.0))?,
                    kind,
                ))
            } else {
                None
            };
            run(&mut sim, Some(&ground), DT, (1.0 / DT) as usize)?;
            let before = sim.body(id).ok_or(Error::UnknownId)?.position;
            assert!(
                sim.body(id).is_some_and(Body::is_asleep),
                "case {case}, stir {stir}: never fell asleep"
            );
            match stir {
                0 => {
                    let at = before + DVec3::new(-2.0, 0.0, 0.0);
                    sim.add_body(ball(at, 0.15, rubber())?.with_velocity(DVec3::X * 8.0))?;
                }
                1 => sim.apply_impulse(id, DVec3::X * 120.0, before)?,
                2 => {
                    sim.remove_body(slab);
                }
                3 => {
                    if let Some(b) = sim.body_mut(slab) {
                        b.position.y -= 0.3;
                    }
                }
                4 => ground = Floor(on + 0.1),
                5 => {
                    if let Some((joint, kind)) = hinge {
                        sim.set_joint_kind(joint, kind(0.5))?;
                    }
                }
                _ => {
                    let pusher = block(
                        before + DVec3::new(half.x + 0.1 + 0.3, 0.0, 0.0),
                        DVec3::splat(0.3),
                        rubber(),
                    )?;
                    sim.add_body(pusher.with_velocity(DVec3::NEG_X * 1.0))?;
                }
            }
            run(&mut sim, Some(&ground), DT, (0.6 / DT) as usize)?;
            let after = sim.body(id).ok_or(Error::UnknownId)?.position;
            assert!(
                after.distance(before) > 0.03,
                "case {case}, stir {stir}: it lay on, {} m from where it slept",
                after.distance(before)
            );
            assert!(sound(&sim), "case {case}, stir {stir}");
        }
    }
    Ok(())
}

/// Ground that is `trench` deep for |x| under `half`, with banks at `left` and `right` either
/// side; `rise` higher where x is past `step` (a lip coming up under one corner).
struct Banks {
    half: f64,
    trench: f64,
    left: f64,
    right: f64,
    step: f64,
    rise: f64,
}

impl Terrain for Banks {
    fn height(&self, at: DVec3) -> f64 {
        let base = if at.x.abs() < self.half {
            self.trench
        } else if at.x < 0.0 {
            self.left
        } else {
            self.right
        };
        base + if at.x > self.step { self.rise } else { 0.0 }
    }
    fn material(&self, _at: DVec3) -> Material {
        rubber()
    }
}

/// A sleeper notices the ground move under any point it rests on, not only under its middle: a
/// plank asleep across a trench comes down when both banks drop (the ground under its middle,
/// the trench's floor, is as it was) or tilts down when one does, and a crate asleep on the
/// level wakes when the ground rises under one corner and is pushed out of it. At 8 places each.
#[test]
fn a_sleeper_wakes_when_the_ground_moves_under_any_point_it_rests_on() -> Result<(), Error> {
    let mut seq = Seq(97);
    let flat = Banks {
        half: 0.8,
        trench: -1.0,
        left: 0.0,
        right: 0.0,
        step: f64::INFINITY,
        rise: 0.0,
    };
    for case in 0..8 {
        let z = seq.range(-3.0, 3.0);
        for change in 0..3 {
            let mut sim = sleepy();
            let (half, ground) = if change < 2 {
                (DVec3::new(1.5, 0.1, 0.2), Banks { ..flat })
            } else {
                (DVec3::new(0.3, 0.2, 0.25), Banks { half: 0.0, ..flat })
            };
            let x = if change < 2 { 0.0 } else { 3.0 };
            let id = sim.add_body(crate_of(
                DVec3::new(x, half.y, z),
                DQuat::IDENTITY,
                half,
                rubber(),
            )?)?;
            run(&mut sim, Some(&ground), DT, (1.0 / DT) as usize)?;
            assert!(
                sim.body(id).is_some_and(Body::is_asleep),
                "case {case}, change {change}: never fell asleep"
            );
            let moved = match change {
                0 => Banks {
                    left: -0.3,
                    right: -0.3,
                    ..ground
                },
                1 => Banks {
                    right: -0.3,
                    ..ground
                },
                _ => Banks {
                    step: x + half.x - 0.1,
                    rise: 0.05,
                    ..ground
                },
            };
            run(&mut sim, Some(&moved), DT, (1.0 / DT) as usize)?;
            let b = sim.body(id).ok_or(Error::UnknownId)?;
            // Where its corners stand: none in the ground, and on it.
            let corners: Vec<DVec3> = (0..8)
                .map(|k| {
                    let s = |bit: i32| if k & bit == 0 { -1.0 } else { 1.0 };
                    b.world_point(DVec3::new(s(1), s(2), s(4)) * half)
                })
                .collect();
            let deepest = corners
                .iter()
                .map(|p| moved.height(*p) - p.y)
                .fold(f64::NEG_INFINITY, f64::max);
            let lowest = corners
                .iter()
                .map(|p| p.y - moved.height(*p))
                .fold(f64::INFINITY, f64::min);
            assert!(
                deepest < 0.01 && lowest < 0.01,
                "case {case}, change {change}: {deepest:.3} m into the ground, lowest corner {lowest:.3} m over it"
            );
        }
    }
    Ok(())
}
