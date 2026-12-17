//! What both vehicles with their riders cost per step, together in one sim on flat ground,
//! riding, and what the road coupé costs alone: run on the measuring machine.
//!
//!     cargo run --release -p vehicles --example cost

use std::time::Instant;

use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::{DVec3, Error, Settings, Sim};

fn main() -> Result<(), Error> {
    let dt = 1.0 / 300.0;
    let ground = Flat::new(0.0);
    for substeps in [8, 16] {
        let mut sim = Sim::new(Settings {
            substeps: 8,
            ..Settings::default()
        });
        let mut bike = Vehicle::spawn(&mut sim, Kind::Bike, DVec3::ZERO, 0.0, dt, 1)?;
        let mut buggy =
            Vehicle::spawn(&mut sim, Kind::Buggy, DVec3::new(6.0, 0.0, 0.0), 0.0, dt, 2)?;
        sim.settings.substeps = substeps;
        bike.launch(&mut sim, 10.0);
        buggy.launch(&mut sim, 10.0);
        let c = Controls {
            throttle: 0.4,
            steer: 0.2,
            ..Controls::default()
        };
        let steps = 1500;
        let started = Instant::now();
        for _ in 0..steps {
            bike.drive(&mut sim, &ground, &c, dt)?;
            buggy.drive(&mut sim, &ground, &c, dt)?;
            sim.step(dt, Some(&ground))?;
        }
        let ms = started.elapsed().as_secs_f64() * 1e3 / f64::from(steps);
        println!(
            "bike and buggy with riders, 300 Hz x {substeps}: {ms:.3} ms/step ({} bodies, {} beams, {} joints); both still ridden: {}",
            sim.bodies().count(),
            sim.beams().count(),
            sim.joints().count(),
            bike.telemetry().ridden && buggy.telemetry().ridden
        );
    }
    // The road coupé with nobody in it, as nightline runs it.
    let dt = 1.0 / 240.0;
    for substeps in [8, 10] {
        let mut sim = Sim::new(Settings {
            substeps,
            ..Settings::default()
        });
        let plan = vehicles::coupe::unmanned();
        let mut coupe = Vehicle::spawn_car(&mut sim, Kind::Coupe, plan, DVec3::ZERO, 0.0, dt, 1)?;
        coupe.launch(&mut sim, 20.0);
        let c = Controls {
            throttle: 0.4,
            steer: 0.2,
            ..Controls::default()
        };
        let steps = 2400;
        let started = Instant::now();
        let mut driving = 0.0;
        for _ in 0..steps {
            let before = Instant::now();
            coupe.drive(&mut sim, &ground, &c, dt)?;
            driving += before.elapsed().as_secs_f64();
            sim.step(dt, Some(&ground))?;
        }
        let ms = started.elapsed().as_secs_f64() * 1e3 / f64::from(steps);
        println!(
            "coupe, nobody in it, 240 Hz x {substeps}: {ms:.3} ms/step, {:.3} of it the car's own drive ({} bodies, {} beams, {} joints, {} contacts)",
            driving * 1e3 / f64::from(steps),
            sim.bodies().count(),
            sim.beams().count(),
            sim.joints().count(),
            sim.contacts().len(),
        );
    }
    Ok(())
}
