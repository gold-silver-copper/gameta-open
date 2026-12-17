//! What the vehicles' scene tests share.
#![allow(dead_code)]

pub mod absorbed;

use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::{Body, BodyId, Collider, DQuat, DVec3, Error, Material, Settings, Shape, Sim};

/// A game's step: 300 a second, 8 substeps (borrego's, for the bike and the buggy).
pub const DT: f64 = 1.0 / 300.0;

/// The step each vehicle's game runs it at: nightline drives the coupé at 240 a second.
pub fn step_of(kind: Kind) -> f64 {
    if kind == Kind::Coupe { 1.0 / 240.0 } else { DT }
}
pub const G: f64 = 9.81;
pub const KINDS: [Kind; 3] = [Kind::Bike, Kind::Buggy, Kind::Coupe];

pub fn sim() -> Sim {
    Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    })
}

pub fn level() -> Flat {
    Flat::new(0.0)
}

/// Drives `vehicle` for `steps` of its game's step with `controls`, calling `each` after every step.
pub fn run(
    sim: &mut Sim,
    vehicle: &mut Vehicle,
    ground: &dyn vehicles::Ground,
    controls: Controls,
    steps: usize,
    mut each: impl FnMut(&Sim, &Vehicle),
) -> Result<(), Error> {
    let dt = step_of(vehicle.kind);
    for _ in 0..steps {
        vehicle.drive(sim, ground, &controls, dt)?;
        sim.step(dt, Some(ground))?;
        each(sim, vehicle);
    }
    Ok(())
}

pub fn throttle(share: f64) -> Controls {
    Controls {
        throttle: share,
        ..Controls::default()
    }
}

/// The mass of everything the vehicle put in the sim that moves (kg).
pub fn mass(sim: &Sim, vehicle: &Vehicle) -> f64 {
    let bodies = vehicle.bodies().iter().filter_map(|id| sim.body(*id));
    bodies.filter(|b| b.is_dynamic()).map(Body::mass).sum()
}

/// Whether every body of the sim has finite numbers.
pub fn sound(sim: &Sim) -> bool {
    sim.bodies().all(|(_, b)| {
        b.position.is_finite()
            && b.rotation.is_finite()
            && b.velocity.is_finite()
            && b.angular_velocity.is_finite()
    })
}

/// A wall nothing moves, across the way at `z`, its near face there: 16 m wide, 8 m tall.
pub fn wall(sim: &mut Sim, z: f64) -> Result<BodyId, Error> {
    let shape = Shape::cuboid(DVec3::new(8.0, 4.0, 0.5))?;
    let collider = Collider::new(shape, Material::new(0.8, 0.6, 0.0));
    sim.add_body(
        Body::fixed(DVec3::new(0.0, 4.0, z - 0.5), DQuat::IDENTITY).with_collider(collider),
    )
}

/// Whether anything (a joint or a beam) still holds `body` to another.
pub fn held(sim: &Sim, body: BodyId) -> bool {
    let has = |(a, b): (BodyId, BodyId)| a == body || b == body;
    sim.joints().any(|(_, j)| has(j.bodies())) || sim.beams().any(|(_, b)| has(b.bodies()))
}

/// The difference between two headings, the short way round.
pub fn turned(from: f64, to: f64) -> f64 {
    (to - from + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}
