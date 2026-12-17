//! The real vehicles' frames, as built with their riders: how far the frame bends under a 1 g
//! bump, its lowest ringing modes, and (bike) how stiffly the fork holds against pitch and twist.
//!
//!     cargo run --release -p vehicles --example frames

use vehicles::{Controls, Flat, Kind, Vehicle};
use xpbd::{BodyId, DQuat, DVec3, Error, Settings, Sim};

const DT: f64 = 1.0 / 300.0;
const SUBSTEPS: u32 = 8;

fn spawn(kind: Kind, gravity: bool) -> Result<(Sim, Vehicle), Error> {
    let mut sim = Sim::new(Settings {
        substeps: SUBSTEPS,
        ..Settings::default()
    });
    if !gravity {
        sim.settings.gravity = DVec3::ZERO;
    }
    let v = Vehicle::spawn(&mut sim, kind, DVec3::ZERO, 0.0, DT, 1)?;
    Ok((sim, v))
}

/// The chassis body (bike: engine; buggy: floor pan) and the frame nodes.
fn parts(v: &Vehicle) -> (BodyId, Vec<BodyId>) {
    match (v.bike(), v.buggy()) {
        (Some(b), _) => (b.engine_body, b.nodes.clone()),
        (_, Some(b)) => (b.floor, b.nodes.clone()),
        _ => (BodyId::WORLD, Vec::new()),
    }
}

/// Every pair of frame nodes' distance: the frame's own shape, whatever it rests on.
fn shape(sim: &Sim, nodes: &[BodyId]) -> Vec<f64> {
    let at: Vec<DVec3> = nodes
        .iter()
        .filter_map(|&n| Some(sim.body(n)?.position))
        .collect();
    let mut d = Vec::new();
    for (i, a) in at.iter().enumerate() {
        for b in at.iter().skip(i + 1) {
            d.push(a.distance(*b));
        }
    }
    d
}

fn mean(shapes: &[Vec<f64>]) -> Vec<f64> {
    let n = shapes.len().max(1) as f64;
    let len = shapes.first().map_or(0, Vec::len);
    (0..len)
        .map(|i| shapes.iter().filter_map(|s| s.get(i)).sum::<f64>() / n)
        .collect()
}

/// The frame's bend under a 1 g bump: resting on flat ground, then at 2 g; the largest change
/// of distance between two frame nodes (m), averaged over half a second each so ringing does
/// not count.
fn bump(kind: Kind) -> Result<f64, Error> {
    let (mut sim, mut v) = spawn(kind, true)?;
    let ground = Flat::new(0.0);
    let (_, nodes) = parts(&v);
    let settle = |sim: &mut Sim, v: &mut Vehicle| -> Result<Vec<f64>, Error> {
        let mut shapes = Vec::new();
        for i in 0..450 {
            v.drive(sim, &ground, &Controls::default(), DT)?;
            sim.step(DT, Some(&ground))?;
            if i >= 300 {
                shapes.push(shape(sim, &nodes));
            }
        }
        Ok(mean(&shapes))
    };
    let one = settle(&mut sim, &mut v)?;
    sim.settings.gravity *= 2.0;
    let two = settle(&mut sim, &mut v)?;
    Ok(one
        .iter()
        .zip(&two)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max))
}

/// Which bodies a mode test keeps.
#[derive(Clone, Copy, Debug)]
enum Keep {
    /// The frame nodes and the rigid parts beamed into them, nothing hung on joints.
    Frame,
    /// Everything but the rider.
    Vehicle,
    /// Everything, rider aboard.
    All,
}

/// The strongest ringing peaks: floating free, each of a few nodes tapped along each axis,
/// every node pair's change of distance summed into one spectrum sampled at the substep rate.
/// Returns the spectrum's local peaks (Hz) holding at least a tenth of the strongest, lowest
/// first.
fn modes(kind: Kind, keep: Keep) -> Result<Vec<f64>, Error> {
    let h = DT / f64::from(SUBSTEPS);
    let mut power = vec![0.0; 1000];
    for probe in [0usize, 3, 7] {
        for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
            let (mut sim, v) = spawn(kind, false)?;
            let (_, nodes) = parts(&v);
            let frame: Vec<BodyId> = match (v.bike(), v.buggy()) {
                (Some(b), _) => [b.head, b.engine_body, b.seat].into(),
                (_, Some(b)) => [b.floor, b.bulkhead, b.engine_body].into(),
                _ => Vec::new(),
            };
            let rider: Vec<BodyId> = v.rider().map_or(Vec::new(), |r| r.bodies.to_vec());
            for &b in v.bodies() {
                let drop = match keep {
                    Keep::Frame => !nodes.contains(&b) && !frame.contains(&b),
                    Keep::Vehicle => rider.contains(&b),
                    Keep::All => false,
                };
                if drop {
                    sim.remove_body(b);
                }
            }
            sim.settings.substeps = 1;
            let Some(&tapped) = nodes.get(probe) else {
                continue;
            };
            let at = sim.body(tapped).map_or(DVec3::ZERO, |b| b.position);
            sim.apply_impulse(tapped, axis * 5.0, at)?;
            let rest = shape(&sim, &nodes);
            let mut trace = Vec::new();
            for _ in 0..(1.0 / h) as usize {
                sim.step(h, None)?;
                trace.push(shape(&sim, &nodes));
            }
            // Each pair's straight-line drift over the record is taken out, so a slow settle
            // does not leak into the lowest bins.
            let n = trace.len().max(2) as f64;
            let len = trace.first().map_or(0, Vec::len);
            let line: Vec<(f64, f64)> = (0..len)
                .map(|i| {
                    let first = trace.first().and_then(|s| s.get(i)).copied().unwrap_or(0.0);
                    let last = trace.last().and_then(|s| s.get(i)).copied().unwrap_or(0.0);
                    (first, (last - first) / (n - 1.0))
                })
                .collect();
            let trace: Vec<Vec<f64>> = trace
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    s.iter()
                        .zip(&line)
                        .map(|(d, (a, slope))| d - a - slope * k as f64)
                        .collect()
                })
                .collect();
            let avg = mean(&trace);
            for (f, p) in power.iter_mut().enumerate() {
                let w = std::f64::consts::TAU * f as f64 * h;
                // A Hann window, so slow drift does not leak across the spectrum.
                let n = trace.len() as f64;
                let (cos, sin): (Vec<f64>, Vec<f64>) = (0..trace.len())
                    .map(|k| {
                        let hann = 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / n).cos();
                        (hann * (w * k as f64).cos(), hann * (w * k as f64).sin())
                    })
                    .unzip();
                for (i, _) in rest.iter().enumerate() {
                    let (mut re, mut im) = (0.0, 0.0);
                    for ((s, c), sn) in trace.iter().zip(&cos).zip(&sin) {
                        let d = s.get(i).zip(avg.get(i)).map_or(0.0, |(s, a)| s - a);
                        re += d * c;
                        im += d * sn;
                    }
                    *p += re * re + im * im;
                }
            }
        }
    }
    let top = power.iter().skip(3).copied().fold(0.0, f64::max);
    Ok(power
        .windows(3)
        .enumerate()
        .skip(2)
        .filter(|(_, w)| matches!(w, [a, b, c] if b > a && b >= c && *b > 0.1 * top))
        .map(|(f, _)| (f + 1) as f64)
        .collect())
}

/// The bike fork's hold: equal and opposite torques on the crown and the stanchions, about the
/// bike's right (pitch) and about the steering axis (twist), floating free; the turn between
/// them once settled (rad) gives N·m/rad.
fn fork(torque: f64, about_axis: bool) -> Result<f64, Error> {
    let (mut sim, v) = spawn(Kind::Bike, false)?;
    let Some(b) = v.bike() else {
        return Ok(0.0);
    };
    let (crown, legs) = (b.crown, b.stanchions);
    let turn = |sim: &Sim| -> DQuat {
        let (c, l) = (sim.body(crown), sim.body(legs));
        c.zip(l)
            .map_or(DQuat::IDENTITY, |(c, l)| c.rotation.inverse() * l.rotation)
    };
    let start = turn(&sim);
    let rake: f64 = 0.471;
    let dir = if about_axis {
        DVec3::new(0.0, rake.cos(), rake.sin())
    } else {
        DVec3::X
    };
    let mut angles = Vec::new();
    for i in 0..600 {
        sim.apply_torque(legs, dir * torque)?;
        sim.apply_torque(crown, -dir * torque)?;
        sim.step(DT, None)?;
        if i >= 450 {
            angles.push((start.inverse() * turn(&sim)).angle_between(DQuat::IDENTITY));
        }
    }
    Ok(angles.iter().sum::<f64>() / angles.len().max(1) as f64)
}

/// The frame's twist: equal and opposite torques about the vehicle's length on its front and
/// rear rigid parts (bike: head and engine; buggy: bulkhead and engine), floating free with
/// everything hung on joints removed; the turn between them once settled (rad).
fn torsion(kind: Kind, torque: f64) -> Result<f64, Error> {
    let (mut sim, v) = spawn(kind, false)?;
    let (_, nodes) = parts(&v);
    let (front, rear, keep): (BodyId, BodyId, Vec<BodyId>) = match (v.bike(), v.buggy()) {
        (Some(b), _) => (b.head, b.engine_body, vec![b.head, b.engine_body, b.seat]),
        (_, Some(b)) => (
            b.bulkhead,
            b.engine_body,
            vec![b.floor, b.bulkhead, b.engine_body],
        ),
        _ => return Ok(0.0),
    };
    for &b in v.bodies() {
        if !nodes.contains(&b) && !keep.contains(&b) {
            sim.remove_body(b);
        }
    }
    let turn = |sim: &Sim| -> DQuat {
        let (f, r) = (sim.body(front), sim.body(rear));
        f.zip(r)
            .map_or(DQuat::IDENTITY, |(f, r)| f.rotation.inverse() * r.rotation)
    };
    let start = turn(&sim);
    let mut angles = Vec::new();
    for i in 0..900 {
        sim.apply_torque(front, DVec3::Z * torque)?;
        sim.apply_torque(rear, -DVec3::Z * torque)?;
        sim.step(DT, None)?;
        if i >= 600 {
            angles.push((start.inverse() * turn(&sim)).angle_between(DQuat::IDENTITY));
        }
    }
    Ok(angles.iter().sum::<f64>() / angles.len().max(1) as f64)
}

/// The torque (N·m) at which the fork first bends for good: a pitching torque on the stanchions
/// against the crown, floating free, ramped up at 2 kN·m/s until the weld between them yields.
fn fork_strength() -> Result<f64, Error> {
    let (mut sim, v) = spawn(Kind::Bike, false)?;
    let Some(b) = v.bike() else {
        return Ok(0.0);
    };
    let (crown, legs) = (b.crown, b.stanchions);
    let weld = sim
        .joints()
        .find(|(_, j)| j.bodies() == (crown, legs))
        .map(|(id, _)| id);
    for i in 0..3000 {
        let torque = 2000.0 * i as f64 * DT;
        sim.apply_torque(legs, DVec3::X * torque)?;
        sim.apply_torque(crown, -DVec3::X * torque)?;
        sim.step(DT, None)?;
        if weld.is_none_or(|w| sim.joint(w).is_none_or(|j| j.bent() > 1e-4)) {
            return Ok(torque);
        }
    }
    Ok(f64::INFINITY)
}

fn main() -> Result<(), Error> {
    println!(
        "Bike fork: first bends for good under {:.0} N·m of pitch",
        fork_strength()?
    );
    for (kind, torque) in [(Kind::Bike, 200.0), (Kind::Buggy, 2000.0)] {
        let a = torsion(kind, torque)?;
        println!(
            "{kind:?}: {torque} N·m twists the frame {:.3}°: {:.0} N·m/°",
            a.to_degrees(),
            torque / a.to_degrees().max(1e-12)
        );
    }
    for kind in [Kind::Bike, Kind::Buggy] {
        let bend = bump(kind)?;
        println!(
            "{kind:?}: under a 1 g bump with the rider aboard, no two frame nodes change distance by more than {:.3} mm",
            bend * 1e3
        );
        for keep in [Keep::Frame, Keep::Vehicle, Keep::All] {
            println!(
                "{kind:?}: strongest ringing peaks (Hz, floating), keeping {keep:?}: {:?}",
                modes(kind, keep)?
            );
        }
    }
    for (name, torque, axis) in [("pitch", 300.0, false), ("twist", 50.0, true)] {
        let angle = fork(torque, axis)?;
        println!(
            "Bike fork {name}: {torque} N·m turns the stanchions {:.3}° against the crown: {:.2e} N·m/rad",
            angle.to_degrees(),
            torque / angle.max(1e-12)
        );
    }
    Ok(())
}
