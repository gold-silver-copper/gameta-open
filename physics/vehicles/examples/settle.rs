//! Where a bike comes to rest: standing ten seconds on flat ground, and after a 16 m/s wall
//! with twelve seconds to settle. Prints every body's place (mm) and how far it moved in the
//! last second, to compare one solver with another line by line.
//!
//!     cargo run --release -p vehicles --example settle

use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::{Body, Collider, DQuat, DVec3, Material, Settings, Shape, Sim};

const DT: f64 = 1.0 / 300.0;

fn run(sim: &mut Sim, v: &mut Vehicle, ground: &Flat, steps: usize) -> Result<(), String> {
    for _ in 0..steps {
        v.drive(sim, ground, &Controls::default(), DT)
            .map_err(|e| e.to_string())?;
        sim.step(DT, Some(ground)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn places(sim: &Sim, v: &Vehicle) -> Vec<DVec3> {
    v.bodies()
        .iter()
        .filter_map(|&b| sim.body(b).map(|b| b.position))
        .collect()
}

fn report(name: &str, sim: &mut Sim, v: &mut Vehicle, ground: &Flat) -> Result<(), String> {
    let before = places(sim, v);
    run(sim, v, ground, 300)?;
    let after = places(sim, v);
    let moved = before
        .iter()
        .zip(&after)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max);
    println!(
        "{name}: {} bodies, the most any moved in its last second {:.2} mm",
        after.len(),
        moved * 1000.0
    );
    for (i, p) in after.iter().enumerate() {
        println!(
            "{name} {i}: {:.1} {:.1} {:.1}",
            p.x * 1000.0,
            p.y * 1000.0,
            p.z * 1000.0
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let ground = Flat::new(0.0);
    let sim = || {
        Sim::new(Settings {
            substeps: 8,
            ..Settings::default()
        })
    };
    let mut s = sim();
    let mut v =
        Vehicle::spawn(&mut s, Kind::Bike, DVec3::ZERO, 0.0, DT, 1).map_err(|e| e.to_string())?;
    run(&mut s, &mut v, &ground, 2700)?;
    report("resting", &mut s, &mut v, &ground)?;

    let mut s = sim();
    let mut v =
        Vehicle::spawn(&mut s, Kind::Bike, DVec3::ZERO, 0.0, DT, 1).map_err(|e| e.to_string())?;
    let wall = Collider::new(
        Shape::cuboid(DVec3::new(3.0, 1.0, 0.5)).map_err(|e| e.to_string())?,
        Material::new(0.6, 0.5, 0.0),
    );
    s.add_body(Body::fixed(DVec3::new(0.0, 1.0, -6.0), DQuat::IDENTITY).with_collider(wall))
        .map_err(|e| e.to_string())?;
    v.launch(&mut s, 16.0);
    run(&mut s, &mut v, &ground, 3300)?;
    report("crashed", &mut s, &mut v, &ground)
}
