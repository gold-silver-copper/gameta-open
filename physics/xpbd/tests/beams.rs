//! Beams: springs up to what the substep resolves, flowing for good past their yield force and
//! snapping past their break strain.

mod common;

use common::*;
use xpbd::*;

const INF: f64 = f64::INFINITY;

fn spring(stiffness: f64, damping: f64) -> BeamSpec {
    BeamSpec {
        stiffness,
        damping,
        yield_force: INF,
        break_strain: INF,
    }
}

/// A node of `mass` hung a metre under the world on a beam, after `steps`.
fn hung(mass: f64, spec: BeamSpec, steps: usize) -> Result<(Sim, BodyId, BeamId), Error> {
    let mut sim = game();
    let node = sim.add_body(Body::particle(DVec3::new(2.0, -1.0, 0.0), mass)?)?;
    let beam = sim.add_beam(
        BodyId::WORLD,
        node,
        DVec3::new(2.0, 0.0, 0.0),
        DVec3::new(2.0, -1.0, 0.0),
        spec,
    )?;
    run(&mut sim, None, DT, steps)?;
    Ok((sim, node, beam))
}

#[test]
fn a_beam_is_a_spring_no_stiffer_than_the_substep_resolves() -> Result<(), Error> {
    let mass = 4.0;
    for stiffness in [500.0, 2.0e3, 2.0e4] {
        let (sim, node, id) = hung(mass, spring(stiffness, 60.0), 900)?;
        let (body, beam) = (
            sim.body(node).ok_or(Error::UnknownId)?,
            sim.beam(id).ok_or(Error::UnknownId)?,
        );
        // It stretches by the load over its stiffness and reads the load, as tension.
        let stretch = -1.0 - body.position.y;
        let expected = mass * G / stiffness;
        assert!(
            (stretch - expected).abs() < 0.01 * expected,
            "{stiffness} N/m: stretched {stretch}, for {expected}"
        );
        assert!(
            (beam.force() - mass * G).abs() < 0.01 * mass * G,
            "{stiffness} N/m: reads {} N",
            beam.force()
        );
        assert!(
            body.velocity.length() < 1e-3
                && beam.rest_length() == 1.0
                && beam.plastic_strain() == 0.0
        );
        assert!(beam.absorbed() == 0.0 && sim.events() == &Events::default());
    }
    // Stiffer than the limit acts as the limit: whatever is asked beyond it moves the same.
    let limit =
        hung(mass, spring(1.0, 0.0), 0)?
            .0
            .beam_stiffness_limit(BodyId::WORLD, BodyId::WORLD, DT);
    assert_eq!(limit, Ok(INF));
    let (probe, node, _) = hung(mass, spring(1.0, 0.0), 0)?;
    let limit = probe.beam_stiffness_limit(BodyId::WORLD, node, DT)?;
    let at_limit = state(&hung(mass, spring(limit * 1.0001, 60.0), 300)?.0);
    for stiffness in [limit * 10.0, 1.0e15, INF] {
        assert!(
            state(&hung(mass, spring(stiffness, 60.0), 300)?.0) == at_limit,
            "{stiffness} N/m moved otherwise"
        );
    }
    let (sim, node, _) = hung(mass, spring(INF, 60.0), 900)?;
    let stretch = sim.body(node).map_or(f64::NAN, |b| -1.0 - b.position.y);
    assert!(
        (stretch - mass * G / limit).abs() < 0.02 * mass * G / limit,
        "at the limit of {limit} N/m it stretched {stretch}"
    );
    // Pushed together it reads compression: a strut under a load, in no gravity.
    let mut sim = space();
    let node = sim.add_body(Body::particle(DVec3::Y, 2.0)?)?;
    let strut = sim.add_beam(
        BodyId::WORLD,
        node,
        DVec3::ZERO,
        DVec3::Y,
        spring(5.0e3, 80.0),
    )?;
    for _ in 0..600 {
        sim.apply_force(node, DVec3::Y * -70.0, DVec3::Y)?;
        sim.step(DT, None)?;
    }
    let force = sim.beam(strut).map_or(f64::NAN, Beam::force);
    assert!((force + 70.0).abs() < 0.7, "it reads {force} N");
    assert!(
        sim.body(node)
            .is_some_and(|b| (1.0 - b.position.y - 70.0 / 5.0e3).abs() < 2e-4)
    );
    // A softer spec set later takes over.
    sim.set_beam_spec(strut, spring(1.0e3, 80.0))?;
    for _ in 0..900 {
        sim.apply_force(node, DVec3::Y * -70.0, DVec3::Y)?;
        sim.step(DT, None)?;
    }
    assert!(
        sim.body(node)
            .is_some_and(|b| (1.0 - b.position.y - 70.0 / 1.0e3).abs() < 1e-3)
    );
    Ok(())
}

#[test]
fn a_beam_past_its_yield_force_flows_for_good_and_snaps_past_its_break_strain() -> Result<(), Error>
{
    // Pulled or pushed with 100 N for a moment, then let go, in no gravity.
    for push in [1.0, -1.0] {
        for (yield_force, break_strain, flows, snaps) in [
            (150.0, 0.5, false, false),
            (60.0, 0.5, true, false),
            (60.0, 0.03, true, true),
        ] {
            let mut sim = space();
            let node = sim.add_body(Body::particle(DVec3::X, 2.0)?)?;
            let spec = BeamSpec {
                stiffness: 2.0e4,
                damping: 100.0,
                yield_force,
                break_strain,
            };
            let id = sim.add_beam(BodyId::WORLD, node, DVec3::ZERO, DVec3::X, spec)?;
            let (mut most, mut broken, mut rest_before) = (0.0f64, None, 1.0);
            for step in 0..600 {
                if step < 30 {
                    sim.apply_force(node, DVec3::X * 100.0 * push, DVec3::X)?;
                }
                sim.step(DT, None)?;
                if let Some(beam) = sim.beam(id) {
                    most = most.max(beam.force().abs());
                    // It flows only the way it is forced, and absorbs its yield force over the flow.
                    let flowed = (beam.rest_length() - rest_before) * push;
                    assert!(flowed >= -1e-12, "step {step}: {} N", beam.force());
                    rest_before = beam.rest_length();
                    let strain = beam.rest_length() / beam.original_length() - 1.0;
                    assert!(beam.plastic_strain() == strain && beam.original_length() == 1.0);
                    assert!(
                        (beam.absorbed() - yield_force * strain.abs()).abs() < 1e-9,
                        "absorbed {} J",
                        beam.absorbed()
                    );
                }
                if let [b] = sim.events().broken_beams.as_slice() {
                    assert!(b.id == id && b.a == BodyId::WORLD && b.b == node && broken.is_none());
                    broken = Some(b.absorbed);
                }
            }
            let name = format!("yield {yield_force} N, break {break_strain}, pushed {push}");
            assert_eq!(broken.is_some(), snaps, "{name}");
            let body = sim.body(node).ok_or(Error::UnknownId)?;
            match (sim.beam(id), broken) {
                (Some(beam), None) if !flows => {
                    assert!(
                        beam.plastic_strain() == 0.0 && most > 90.0 && most < yield_force,
                        "{name}: held {most} N"
                    );
                    assert!(
                        (body.position.x - 1.0).abs() < 1e-4 && body.velocity.length() < 1e-3,
                        "{name}: it sprang back"
                    );
                }
                (Some(beam), None) => {
                    // Longer (or shorter) for good, the node at rest at its new length.
                    assert!(
                        beam.plastic_strain() * push > 0.01 && most > 0.95 * yield_force,
                        "{name}: strain {}",
                        beam.plastic_strain()
                    );
                    assert!(
                        (body.position.x - beam.rest_length()).abs() < 1e-4
                            && body.velocity.length() < 1e-3,
                        "{name}"
                    );
                    assert!(beam.force().abs() < 0.5, "{name}: nothing loads it now");
                }
                (None, Some(absorbed)) => {
                    // Gone, having absorbed its yield force over its break strain; the node flies on.
                    assert!(
                        absorbed > yield_force * break_strain
                            && absorbed < yield_force * break_strain * 1.5,
                        "{name}: {absorbed} J"
                    );
                    assert!(
                        body.velocity.x * push > 0.1 && sim.beams().count() == 0,
                        "{name}"
                    );
                }
                other => panic!("{name}: {other:?}"),
            }
        }
    }
    Ok(())
}

#[test]
fn beams_between_bodies_hold_their_anchors_and_keep_the_pairs_momentum() -> Result<(), Error> {
    let mut seq = Seq(70);
    for case in 0..30 {
        let mut sim = space();
        let (pa, pb) = (seq.point(0.5), seq.point(0.5) + DVec3::X * 1.5);
        // Nodes and bodies that turn, in any pairing, anchored at or off their centres.
        let mut end = |seq: &mut Seq, at: DVec3, rigid: bool| -> Result<(BodyId, DVec3), Error> {
            let mass = seq.range(0.5, 4.0);
            let mut body = if rigid {
                Body::dynamic(at, seq.turn(), mass, DVec3::splat(0.2 * mass))?
            } else {
                Body::particle(at, mass)?
            };
            body.velocity = seq.point(2.0);
            body.angular_velocity = seq.point(3.0);
            let anchor = if rigid { at + seq.point(0.3) } else { at };
            Ok((sim.add_body(body)?, anchor))
        };
        let ((a, at_a), (b, at_b)) = (
            end(&mut seq, pa, case % 2 == 0)?,
            end(&mut seq, pb, case % 3 == 0)?,
        );
        let limit = sim.beam_stiffness_limit(a, b, DT)?;
        let id = sim.add_beam(a, b, at_a, at_b, spring(limit, 0.2 * limit.sqrt()))?;
        let momentum = |sim: &Sim| {
            sim.bodies()
                .filter(|(_, b)| b.is_dynamic())
                .map(|(_, b)| b.velocity * b.mass())
                .sum::<DVec3>()
        };
        let (before, start) = (momentum(&sim), energy(&sim));
        let rest = at_a.distance(at_b);
        for step in 0..300 {
            sim.step(DT, None)?;
            let (Some(beam), Some(body_a), Some(body_b)) = (sim.beam(id), sim.body(a), sim.body(b))
            else {
                panic!("all there");
            };
            let (la, lb) = beam.anchors();
            let length = body_a.world_point(la).distance(body_b.world_point(lb));
            assert!(
                (length - rest).abs() < 0.05 * rest,
                "case {case} step {step}: {length} m for {rest}"
            );
            assert!(
                momentum(&sim).distance(before) < 1e-9 * (1.0 + before.length()),
                "case {case} step {step}"
            );
            assert!(
                energy(&sim) < start * 1.001 + 1e-9,
                "case {case} step {step}: {start} J became {} J",
                energy(&sim)
            );
            assert!(beam.force().abs() < limit * rest);
        }
    }
    Ok(())
}

#[test]
fn a_frame_of_beams_crumples_where_it_is_hit_and_its_nodes_do_not_touch_their_neighbours()
-> Result<(), Error> {
    // A cube of eight nodes, every pair joined, dropped on a corner from 3 m.
    let build = |yield_force: f64| -> Result<(Sim, Vec<BodyId>, Vec<BeamId>), Error> {
        let mut sim = game();
        let tip = DQuat::from_rotation_z(0.6) * DQuat::from_rotation_x(0.5);
        let mut nodes = Vec::new();
        let corner = |i: usize| {
            DVec3::Y * 3.0
                + tip * (DVec3::new((i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64) * 0.4)
        };
        for i in 0..8 {
            // Fat nodes: neighbours' balls overlap, and being joined, do not push each other.
            let collider = Collider::new(Shape::Sphere { radius: 0.25 }, rubber());
            nodes.push(sim.add_body(Body::particle(corner(i), 2.0)?.with_collider(collider))?);
        }
        let mut beams = Vec::new();
        let spec = BeamSpec {
            stiffness: INF,
            damping: 30.0,
            yield_force,
            break_strain: 0.6,
        };
        for i in 0..8 {
            for j in i + 1..8 {
                beams.push(sim.add_beam(nodes[i], nodes[j], corner(i), corner(j), spec)?);
            }
        }
        Ok((sim, nodes, beams))
    };
    let ground = level(rubber());
    for (yield_force, crumples) in [(INF, false), (400.0, true)] {
        let (mut sim, nodes, beams) = build(yield_force)?;
        let start = energy(&sim);
        let (mut most, mut hit) = (start, 0.0f64);
        for _ in 0..750 {
            sim.step(DT, Some(&ground))?;
            most = most.max(energy(&sim));
            for c in sim.contacts() {
                assert!(
                    c.b == BodyId::WORLD,
                    "a node touched a node it is joined to: {c:?}"
                );
                hit = hit.max(c.approach_speed);
            }
        }
        assert!(
            most < start * 1.01 && sound(&sim),
            "{start} J rose to {most} J"
        );
        assert!(
            (hit - (2.0 * G * 2.6).sqrt()).abs() < 1.0,
            "it hit at {hit} m/s"
        );
        let strains: Vec<f64> = beams
            .iter()
            .filter_map(|id| sim.beam(*id))
            .map(Beam::plastic_strain)
            .collect();
        let absorbed: f64 = beams
            .iter()
            .filter_map(|id| sim.beam(*id))
            .map(Beam::absorbed)
            .sum();
        let bent = strains.iter().filter(|s| s.abs() > 1e-3).count();
        if crumples {
            // Some members bent for good, most by shortening, and took up a good part of the fall.
            assert!(
                bent >= 3 && strains.iter().sum::<f64>() < 0.0,
                "{bent} bent: {strains:?}"
            );
            assert!(
                absorbed > 0.1 * start && absorbed < start,
                "absorbed {absorbed} of {start} J"
            );
        } else {
            assert!(bent == 0 && absorbed == 0.0, "{strains:?}");
        }
        // Either way it lies on the ground in one piece, every node resting on it or above it.
        assert!(sim.beams().count() == 28 && sim.events().broken_beams.is_empty());
        for id in &nodes {
            let b = sim.body(*id).ok_or(Error::UnknownId)?;
            assert!(
                b.position.y > 0.25 - 3e-3 && b.position.y < 1.0,
                "a node at {}",
                b.position
            );
        }
    }
    Ok(())
}
