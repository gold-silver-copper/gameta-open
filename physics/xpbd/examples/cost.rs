//! What the solver costs: vehicle-sized soft-body frames (nodes and beams) and ragdolls dropped on
//! hills, a field of rocks with things tumbling through it, and crates resting on the level, timed
//! per step. (Two vehicles ridden: `cargo run --release -p vehicles --example cost`.) Run on the
//! measuring machine:
//!
//!     cargo run --release -p xpbd --example cost

use std::time::Instant;

use xpbd::*;

#[path = "../tests/common/mod.rs"]
mod common;

use common::{Hills, Seq, ball, crate_of, level, ragdoll, rubber};

/// A box lattice of nodes `n` = (x, y, z) counts at 0.15 m spacing, every node joined to its
/// neighbours along edges and face diagonals by steel-like beams: about the node and beam count of
/// a vehicle frame.
fn frame(
    sim: &mut Sim,
    at: DVec3,
    n: (usize, usize, usize),
    group: u32,
) -> Result<(usize, usize), Error> {
    let s = 0.15;
    let mat = Material::new(0.8, 0.6, 0.1);
    let filter = Filter {
        group,
        ..Filter::ALL
    };
    let mut ids = Vec::new();
    for i in 0..n.0 {
        for j in 0..n.1 {
            for k in 0..n.2 {
                let p = at + DVec3::new(i as f64, j as f64, k as f64) * s;
                let c = Collider::new(Shape::Sphere { radius: 0.03 }, mat).with_filter(filter);
                ids.push((p, sim.add_body(Body::particle(p, 0.6)?.with_collider(c))?));
            }
        }
    }
    let mut beams = 0;
    for (a, &(pa, ia)) in ids.iter().enumerate() {
        for &(pb, ib) in ids.iter().skip(a + 1) {
            let d = pa.distance(pb);
            if d < s * 1.5 {
                let spec = BeamSpec {
                    stiffness: f64::INFINITY, // as stiff as the substep resolves
                    damping: 50.0,
                    yield_force: 2.0e4,
                    break_strain: 0.3,
                };
                sim.add_beam(ia, ib, pa, pb, spec)?;
                beams += 1;
            }
        }
    }
    Ok((ids.len(), beams))
}

fn measure(
    name: &str,
    frames: usize,
    dims: (usize, usize, usize),
    ragdolls: usize,
    hz: f64,
    substeps: u32,
) -> Result<(), Error> {
    let mut sim = Sim::new(Settings {
        substeps,
        ..Settings::default()
    });
    let (mut nodes, mut beams) = (0, 0);
    for f in 0..frames {
        let (n, b) = frame(
            &mut sim,
            DVec3::new(3.0 * f as f64, 0.8, 0.0),
            dims,
            100 + f as u32,
        )?;
        nodes += n;
        beams += b;
    }
    for r in 0..ragdolls {
        let muscle = Drive {
            stiffness: 300.0,
            damping: 10.0,
            max_force: 200.0,
        };
        ragdoll(&mut sim, DVec3::new(3.0 * r as f64, 2.5, 3.0), Some(muscle))?;
    }
    let ground = Hills;
    let dt = 1.0 / hz;
    let steps = (2.0 * hz) as usize;
    let mut contacts = 0;
    let start = Instant::now();
    for _ in 0..steps {
        sim.step(dt, Some(&ground))?;
        contacts += sim.contacts().len();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    let joints = sim.joints().count();
    let solves = (2 * beams + joints) as f64 * substeps as f64 / ms;
    println!(
        "{name}: {nodes} nodes, {beams} beams, {joints} joints, {:.1} contacts per step, {hz} Hz x {substeps} substeps: \
         {ms:.3} ms per step ({:.0}% of real time), {solves:.0} beam and joint solves per ms, {:.0} nodes per ms",
        contacts as f64 / steps as f64,
        ms * hz / 10.0,
        nodes as f64 * substeps as f64 / ms,
    );
    Ok(())
}

/// Steps `sim` for `seconds` at `hz` against `ground` and prints the time per step.
fn time(
    name: &str,
    sim: &mut Sim,
    ground: &dyn Terrain,
    hz: f64,
    seconds: f64,
) -> Result<(), Error> {
    let dt = 1.0 / hz;
    let steps = (seconds * hz) as usize;
    let mut contacts = 0;
    let start = Instant::now();
    for _ in 0..steps {
        sim.step(dt, Some(ground))?;
        contacts += sim.contacts().len();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    println!(
        "{name}: {} bodies, {:.1} contacts per step, {hz} Hz x {} substeps: {ms:.3} ms per step",
        sim.bodies().count(),
        contacts as f64 / steps as f64,
        sim.settings.substeps,
    );
    Ok(())
}

/// 200 fixed rocks (hulls of a dozen points, 0.3 to 1.2 m) on hills over 40 m square, and 30 balls
/// and crates thrown through them.
fn rock_field() -> Result<(), Error> {
    let mut sim = Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    });
    let mut seq = Seq(5);
    for _ in 0..200 {
        let size = seq.range(0.3, 1.2);
        let points: Vec<DVec3> = (0..12).map(|_| seq.dir() * size).collect();
        let (x, z) = (seq.range(-20.0, 20.0), seq.range(-20.0, 20.0));
        let at = DVec3::new(x, Hills.height(DVec3::new(x, 0.0, z)), z);
        sim.add_body(
            Body::fixed(at, DQuat::IDENTITY)
                .with_collider(Collider::new(Shape::hull(&points)?, rubber())),
        )?;
    }
    for k in 0..30 {
        let at = DVec3::new(seq.range(-18.0, 18.0), 3.0, seq.range(-18.0, 18.0));
        let thrown = if k % 2 == 0 {
            ball(at, 0.25, rubber())?
        } else {
            crate_of(at, seq.turn(), DVec3::new(0.3, 0.2, 0.25), rubber())?
        };
        sim.add_body(thrown.with_velocity(seq.dir().with_y(0.0) * 6.0))?;
    }
    time("a rock field", &mut sim, &Hills, 300.0, 3.0)
}

/// 50 crates resting on the level, ten by five, each 1.5 m from the next: timed once they have
/// settled.
fn resting_crates() -> Result<(), Error> {
    let mut sim = Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    });
    let half = DVec3::new(0.4, 0.3, 0.4);
    for i in 0..10 {
        for j in 0..5 {
            let at = DVec3::new(1.5 * f64::from(i), half.y, 1.5 * f64::from(j));
            sim.add_body(crate_of(at, DQuat::IDENTITY, half, rubber())?)?;
        }
    }
    let ground = level(rubber());
    for _ in 0..300 {
        sim.step(1.0 / 300.0, Some(&ground))?;
    }
    time("50 resting crates", &mut sim, &ground, 300.0, 3.0)
}

fn main() -> Result<(), Error> {
    rock_field()?;
    resting_crates()?;
    measure("one frame", 1, (10, 4, 6), 0, 300.0, 16)?;
    measure("one frame, 8 substeps", 1, (10, 4, 6), 0, 300.0, 8)?;
    measure("one frame at 200 Hz", 1, (10, 4, 6), 0, 200.0, 16)?;
    measure("four ragdolls", 0, (1, 1, 1), 4, 300.0, 16)?;
    measure("four frames and four ragdolls", 4, (10, 4, 6), 4, 300.0, 16)?;
    Ok(())
}
