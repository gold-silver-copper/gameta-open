//! Crash work at several substep counts: a vehicle (rider taken off) launched into a wall, and
//! the energy its beams and plastic joints absorbed by bending for good, snapped ones included,
//! with the bike's work split by the parts each beam or joint joins.
//!
//!     cargo run --release -p vehicles --example crashes

use std::collections::BTreeMap;

use vehicles::bike::Bike;
use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::{Body, BodyId, Collider, DQuat, DVec3, Error, Material, Settings, Shape, Sim};

#[path = "../tests/support/absorbed.rs"]
mod absorbed;
use absorbed::Absorbed;

const DT: f64 = 1.0 / 300.0;

/// What the bike's body `id` is, for the split.
fn part(bike: Option<&Bike>, id: BodyId) -> &'static str {
    let Some(b) = bike else {
        return "other";
    };
    if b.nodes.contains(&id) {
        "frame"
    } else if id == b.head {
        "head"
    } else if id == b.engine_body {
        "engine"
    } else if id == b.seat {
        "seat"
    } else if id == b.crown {
        "crown"
    } else if id == b.stanchions {
        "legs"
    } else if id == b.front.hub || id == b.front.rim {
        "front wheel"
    } else if id == b.rear.hub || id == b.rear.rim {
        "rear wheel"
    } else {
        "other"
    }
}

struct Crash {
    absorbed: f64,
    kinetic: f64,
    snapped: usize,
    split: BTreeMap<String, f64>,
}

fn crash(kind: Kind, speed: f64, substeps: u32, wall_z: f64) -> Result<Crash, Error> {
    let mut sim = Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    });
    let mut v = Vehicle::spawn(&mut sim, kind, DVec3::ZERO, 0.0, DT, 1)?;
    if kind == Kind::Bike {
        for b in v.rider().map(|r| r.bodies.to_vec()).unwrap_or_default() {
            sim.remove_body(b);
        }
    }
    sim.settings.substeps = substeps;
    sim.add_body(
        Body::fixed(DVec3::new(0.0, 1.0, wall_z - 0.5), DQuat::IDENTITY).with_collider(
            Collider::new(
                Shape::cuboid(DVec3::new(3.0, 1.0, 0.5))?,
                Material::new(0.6, 0.5, 0.0),
            ),
        ),
    )?;
    let ground = Flat::new(0.0);
    v.launch(&mut sim, speed);
    let kinetic = sim
        .bodies()
        .filter(|(_, b)| b.is_dynamic())
        .map(|(_, b)| b.kinetic_energy())
        .sum();
    let mut absorbed = Absorbed::default();
    let mut split: BTreeMap<String, f64> = BTreeMap::new();
    let mut snapped = 0;
    let bike = v.bike().cloned();
    let mut add = |a: BodyId, b: BodyId, work: f64, joint: bool| {
        let (x, y) = (part(bike.as_ref(), a), part(bike.as_ref(), b));
        let (x, y) = if x <= y { (x, y) } else { (y, x) };
        let key = format!("{}{x}-{y}", if joint { "joint " } else { "" });
        *split.entry(key).or_default() += work;
    };
    for _ in 0..300 {
        v.drive(&mut sim, &ground, &Controls::default(), DT)?;
        sim.step(DT, Some(&ground))?;
        absorbed.after_step(&sim);
        let e = sim.events();
        snapped += e.broken_beams.len() + e.broken_joints.len();
        for b in &e.broken_beams {
            add(b.a, b.b, b.absorbed, false);
        }
        for j in &e.broken_joints {
            add(j.a, j.b, j.absorbed, true);
        }
    }
    for (_, b) in sim.beams() {
        let (x, y) = b.bodies();
        add(x, y, b.absorbed(), false);
    }
    for (_, j) in sim.joints() {
        let (x, y) = j.bodies();
        add(x, y, j.absorbed(), true);
    }
    Ok(Crash {
        absorbed: absorbed.total(&sim),
        kinetic,
        snapped,
        split,
    })
}

fn main() -> Result<(), Error> {
    for (kind, speed, wall) in [
        (Kind::Bike, 7.0, -5.5),
        (Kind::Bike, 12.0, -5.5),
        (Kind::Bike, 18.0, -5.5),
        (Kind::Buggy, 7.0, -3.2),
        (Kind::Buggy, 12.0, -3.2),
    ] {
        for substeps in [8, 16, 32] {
            let c = crash(kind, speed, substeps, wall)?;
            println!(
                "{kind:?} {speed:>4} m/s x{substeps:<2}: absorbed {:>7.0} J of {:>7.0} J, {} snapped",
                c.absorbed, c.kinetic, c.snapped
            );
            if kind == Kind::Bike {
                let parts: Vec<String> = c
                    .split
                    .iter()
                    .filter(|(_, e)| **e > 1.0)
                    .map(|(k, e)| format!("{k} {e:.0}"))
                    .collect();
                println!("    {}", parts.join(", "));
            }
        }
    }
    Ok(())
}
