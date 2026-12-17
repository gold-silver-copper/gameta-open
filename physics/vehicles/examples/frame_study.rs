//! Frame study: how stiff and how crushable each frame design is on `xpbd`, by measurement.
//!
//!     cargo run --release -p vehicles --example frame_study
//!
//! For each design it reports the seat's sag under the rider's weight (1 g) and under a 1 g bump
//! on top (2 g), the strongest ringing frequency after a tap (a Fourier peak over half a second,
//! sampled at the substep rate; for an off-centre tap this need not be the lowest bending mode,
//! so the sag's own frequency, √(g/sag)/2π, is printed beside it), and, without the rider, a
//! 10 m/s crash into a wall at 8 and 16 substeps: permanent shortening, energy absorbed by the
//! beams, and the cost of a step. Beam stiffness is chosen once from the frame's own masses, so
//! with and without the rider the frame is the same spring.
//!
//! These are two idealised frames for choosing a design; the real vehicles' frames are measured
//! by `examples/frames.rs`.

use std::time::Instant;

use xpbd::*;

const DT: f64 = 1.0 / 300.0;

#[derive(Clone, Copy)]
struct Node {
    at: DVec3,
    mass: f64,
    rider: f64,
    pinned: bool,
    probe: bool,
    front: bool,
    rear: bool,
}

struct Design {
    name: &'static str,
    nodes: Vec<Node>,
    beams: Vec<(usize, usize, f64)>,
}

fn node(at: DVec3, mass: f64, rider: f64) -> Node {
    Node {
        at,
        mass,
        rider,
        pinned: false,
        probe: false,
        front: false,
        rear: false,
    }
}

/// A naive lattice: 0.6 kg nodes 0.15 m apart filling the main frame's envelope (8 × 3 × 2),
/// pinned at both end faces, the rider spread on the top middle nodes.
fn lattice() -> Design {
    let s = 0.15;
    let mut nodes = Vec::new();
    let (nx, ny, nz) = (8, 3, 2);
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                let at = DVec3::new(0.5 + i as f64 * s, 0.4 + j as f64 * s, k as f64 * s);
                let mut n = node(at, 0.6, 0.0);
                n.pinned = i == 0 || i == nx - 1;
                if j == ny - 1 && (2..=5).contains(&i) {
                    n.rider = 70.0 / 8.0;
                    n.probe = i == 3;
                }
                n.front = i == nx - 1;
                n.rear = i == 0;
                nodes.push(n);
            }
        }
    }
    let mut beams = Vec::new();
    for a in 0..nodes.len() {
        for b in a + 1..nodes.len() {
            if let (Some(na), Some(nb)) = (nodes.get(a), nodes.get(b))
                && na.at.distance(nb.at) < s * 1.5
            {
                beams.push((a, b, 2.0e4));
            }
        }
    }
    Design {
        name: "naive lattice, 48 x 0.6 kg nodes",
        nodes,
        beams,
    }
}

/// A 450 enduro's main frame and subframe as 14 heavy nodes where the mass is: the head tube,
/// the tank and seat (with the rider), the swingarm pivot, the engine cradle and the subframe.
/// Pinned at the head tube (through the fork) and the swingarm pivot; the shock's top mount is
/// left free, so this is softer than the real load path.
fn heavy(scale_mass: f64) -> Design {
    let v = |x, y, z| DVec3::new(x, y, z);
    let mut nodes = vec![
        node(v(1.109, 0.978, 0.0), 3.0, 6.0), // 0 head top (bars)
        node(v(1.20, 0.80, 0.0), 4.0, 0.0),   // 1 head bottom
    ];
    for z in [-1.0, 1.0] {
        nodes.push(node(v(0.52, 0.90, 0.08 * z), 6.0, 20.0)); // seat / tank / shock top
        nodes.push(node(v(0.58, 0.50, 0.08 * z), 6.0, 12.0)); // pivot (pegs)
        nodes.push(node(v(0.72, 0.30, 0.07 * z), 6.0, 0.0)); // cradle bottom (engine)
        nodes.push(node(v(0.98, 0.42, 0.07 * z), 4.0, 0.0)); // down tube (engine front)
        nodes.push(node(v(0.10, 0.92, 0.10 * z), 2.0, 0.0)); // subframe rear
        nodes.push(node(v(0.40, 0.62, 0.09 * z), 3.0, 0.0)); // subframe lower
    }
    for (i, n) in nodes.iter_mut().enumerate() {
        n.mass *= scale_mass;
        n.pinned = matches!(i, 0 | 1 | 3 | 9);
        n.probe = i == 2;
        n.front = matches!(i, 0 | 1);
        n.rear = matches!(i, 3 | 9);
    }
    // Triangulate: every pair closer than 0.62 m, like a node-beam vehicle's support beams.
    let mut beams = Vec::new();
    for a in 0..nodes.len() {
        for b in a + 1..nodes.len() {
            if let (Some(na), Some(nb)) = (nodes.get(a), nodes.get(b))
                && na.at.distance(nb.at) < 0.62
            {
                beams.push((a, b, 3.0e4));
            }
        }
    }
    // The top tube and down tube run the full length.
    beams.extend([(0, 2, 3.0e4), (0, 8, 3.0e4), (1, 5, 3.0e4), (1, 11, 3.0e4)]);
    beams.sort_unstable_by_key(|&(a, b, _)| (a, b));
    beams.dedup_by_key(|&mut (a, b, _)| (a, b));
    Design {
        name: "heavy nodes, 14 triangulated",
        nodes,
        beams,
    }
}

struct Built {
    sim: Sim,
    ids: Vec<BodyId>,
}

/// Builds the design; stiffness is the cap at `stiff_substeps`, the actual run at `substeps`.
fn build(
    d: &Design,
    rider: bool,
    pin: bool,
    stiff_substeps: u32,
    substeps: u32,
    speed: f64,
) -> Result<Built, Error> {
    let mut sim = Sim::new(Settings {
        substeps: stiff_substeps,
        ..Settings::default()
    });
    let mat = Material::new(0.6, 0.5, 0.0);
    let filter = Filter {
        group: 1,
        ..Filter::ALL
    };
    let mut ids = Vec::new();
    for n in &d.nodes {
        let m = n.mass + if rider { n.rider } else { 0.0 };
        let body = if pin && n.pinned {
            Body::fixed(n.at, DQuat::IDENTITY)
        } else {
            Body::particle(n.at, m)?
                .with_collider(
                    Collider::new(Shape::Sphere { radius: 0.03 }, mat).with_filter(filter),
                )
                .with_velocity(DVec3::X * speed)
        };
        ids.push(sim.add_body(body)?);
    }
    for &(a, b, yield_force) in &d.beams {
        let (Some(&ia), Some(&ib), Some(na), Some(nb)) =
            (ids.get(a), ids.get(b), d.nodes.get(a), d.nodes.get(b))
        else {
            continue;
        };
        // The cap the substep resolves for the frame's own masses, rider and pins left out, so
        // every test of a design uses the same springs.
        let h = DT / f64::from(stiff_substeps);
        let k = 1.0 / (2.0 * (1.0 / na.mass + 1.0 / nb.mass) * h * h);
        sim.add_beam(
            ia,
            ib,
            na.at,
            nb.at,
            BeamSpec {
                stiffness: k,
                damping: 200.0,
                yield_force,
                break_strain: 0.4,
            },
        )?;
    }
    sim.settings.substeps = substeps;
    Ok(Built { sim, ids })
}

fn probe(d: &Design, b: &Built) -> Option<f64> {
    let i = d.nodes.iter().position(|n| n.probe)?;
    Some(b.sim.body(*b.ids.get(i)?)?.position.y)
}

/// Sag of the seat probe under 1 g and 2 g, and the strongest ringing peak after a tap.
fn stiffness(d: &Design, substeps: u32) -> Result<(f64, f64, f64), Error> {
    let mut sag = [0.0; 2];
    let mut freq = 0.0;
    for (g, s) in [1.0, 2.0].into_iter().zip(sag.iter_mut()) {
        let mut b = build(d, true, true, 8, substeps, 0.0)?;
        b.sim.settings.gravity = DVec3::new(0.0, -9.81 * g, 0.0);
        let y0 = probe(d, &b).unwrap_or(0.0);
        // Settle, then average a second so ringing does not bias the sag.
        for _ in 0..300 {
            b.sim.step(DT, None)?;
        }
        let mut mean = 0.0;
        let mut trace = Vec::new();
        for _ in 0..300 {
            b.sim.step(DT, None)?;
            let y = probe(d, &b).unwrap_or(0.0);
            mean += y / 300.0;
            trace.push(y);
        }
        *s = y0 - mean;
        if g == 1.0 {
            // Tap the probe and find the strongest frequency in its ringing over half a second.
            if let Some(i) = d.nodes.iter().position(|n| n.probe)
                && let (Some(&id), Some(n)) = (b.ids.get(i), d.nodes.get(i))
            {
                b.sim.apply_impulse(id, DVec3::new(0.0, -20.0, 0.0), n.at)?;
            }
            // Sample at the substep rate (one substep per step), so modes up to the substep's
            // Nyquist rate show; the stiffness is fixed in N/m, so this is the same spring.
            b.sim.settings.substeps = 1;
            let h = DT / substeps as f64;
            let n = (0.5 / h) as usize;
            let mut ys = Vec::new();
            for _ in 0..n {
                b.sim.step(h, None)?;
                ys.push(probe(d, &b).unwrap_or(0.0));
            }
            let m = ys.iter().sum::<f64>() / ys.len() as f64;
            // The strongest frequency in the ringing, by a plain Fourier sum over 2-1000 Hz.
            let power = |f: f64| {
                let w = std::f64::consts::TAU * f * h;
                let (c, s) = ys.iter().enumerate().fold((0.0, 0.0), |(c, s), (k, y)| {
                    let a = w * k as f64;
                    (c + (y - m) * a.cos(), s + (y - m) * a.sin())
                });
                c * c + s * s
            };
            let peak = (2..=1000)
                .map(|f| (f as f64, power(f as f64)))
                .fold((0.0, 0.0), |best, x| if x.1 > best.1 { x } else { best });
            freq = peak.0;
        }
    }
    Ok((sag[0], sag[1], freq))
}

/// Length between the front and rear marker nodes' centroids.
fn length(d: &Design, b: &Built) -> f64 {
    let centroid = |pick: fn(&Node) -> bool| {
        let pts: Vec<DVec3> = d
            .nodes
            .iter()
            .zip(&b.ids)
            .filter(|(n, _)| pick(n))
            .filter_map(|(_, id)| Some(b.sim.body(*id)?.position))
            .collect();
        pts.iter().sum::<DVec3>() / pts.len().max(1) as f64
    };
    centroid(|n| n.front).distance(centroid(|n| n.rear))
}

/// A 10 m/s crash into a wall: shortening (m), absorbed at least and at most (J), kinetic energy
/// before (J), ms/step.
fn crash(d: &Design, substeps: u32) -> Result<(f64, (f64, f64), f64, f64), Error> {
    let mut b = build(d, false, false, 8, substeps, 10.0)?;
    b.sim.settings.gravity = DVec3::ZERO;
    let front = d.nodes.iter().map(|n| n.at.x).fold(f64::MIN, f64::max);
    b.sim.add_body(
        Body::fixed(DVec3::new(front + 0.04 + 0.5, 0.6, 0.0), DQuat::IDENTITY).with_collider(
            Collider::new(
                Shape::cuboid(DVec3::new(0.5, 2.0, 2.0))?,
                Material::new(0.6, 0.5, 0.0),
            ),
        ),
    )?;
    let ke: f64 = d.nodes.iter().map(|n| 0.5 * n.mass * 100.0).sum();
    let l0 = length(d, &b);
    let t = Instant::now();
    let steps = 120;
    // A beam that snaps leaves the sim, and its event does not carry its last step's work:
    // bound it, from below by its flow to the break strain, from above by the flow its ends'
    // final separation implies (they fly apart for the rest of the step once it has snapped).
    let mut lost = (0.0, 0.0);
    for _ in 0..steps {
        let before: Vec<(BeamId, Beam)> = b.sim.beams().map(|(id, x)| (id, x.clone())).collect();
        b.sim.step(DT, None)?;
        for broken in &b.sim.events().broken_beams {
            let Some((_, beam)) = before.iter().find(|(id, _)| *id == broken.id) else {
                continue;
            };
            let ((ia, ib), (la, lb)) = (beam.bodies(), beam.anchors());
            let (Some(pa), Some(pb)) = (b.sim.body(ia), b.sim.body(ib)) else {
                continue;
            };
            let len = pa.world_point(la).distance(pb.world_point(lb));
            let s = beam.spec();
            let elastic = s.yield_force / s.stiffness;
            let rest = beam.rest_length();
            let plastic = if len > rest {
                len - elastic
            } else {
                len + elastic
            };
            let to_break = (s.break_strain * beam.original_length()
                - (rest - beam.original_length()).abs())
            .max(0.0);
            lost.0 += beam.absorbed() + s.yield_force * to_break;
            lost.1 += beam.absorbed() + s.yield_force * (plastic - rest).abs().max(to_break);
        }
    }
    let ms = t.elapsed().as_secs_f64() * 1e3 / steps as f64;
    let wall = front + 0.04;
    let deepest = b
        .ids
        .iter()
        .filter_map(|id| Some(b.sim.body(*id)?.position.x - wall))
        .fold(f64::MIN, f64::max);
    let strain = b
        .sim
        .beams()
        .map(|(_, beam)| beam.plastic_strain().abs())
        .fold(0.0, f64::max);
    let vx: f64 = d
        .nodes
        .iter()
        .zip(&b.ids)
        .filter_map(|(n, id)| Some(n.mass * b.sim.body(*id)?.velocity.x))
        .sum::<f64>()
        / d.nodes.iter().map(|n| n.mass).sum::<f64>();
    println!(
        "    deepest node past wall face {:.1} mm, worst plastic strain {:.3}, beams left {}, mean vx {vx:.2} m/s",
        deepest * 1e3,
        strain,
        b.sim.beams().count()
    );
    let alive = b.sim.beams().map(|(_, beam)| beam.absorbed()).sum::<f64>();
    let absorbed = (alive + lost.0, alive + lost.1);
    // Let the ringing settle before measuring the permanent shortening.
    b.sim.settings.gravity = DVec3::ZERO;
    for _ in 0..150 {
        b.sim.step(DT, None)?;
    }
    Ok((l0 - length(d, &b), absorbed, ke, ms))
}

fn main() -> Result<(), Error> {
    for d in [lattice(), heavy(1.0)] {
        println!(
            "\n{}: {} nodes, {} beams, frame mass {:.0} kg",
            d.name,
            d.nodes.len(),
            d.beams.len(),
            d.nodes.iter().map(|n| n.mass).sum::<f64>()
        );
        for s in [8, 16] {
            let (s1, s2, f) = stiffness(&d, s)?;
            println!(
                "  {s:2} substeps: seat sag 1 g {:.1} µm, 2 g {:.1} µm, strongest peak {f:.0} Hz (from sag {:.0} Hz)",
                s1 * 1e6,
                s2 * 1e6,
                (9.81 / s1.max(1e-12)).sqrt() / std::f64::consts::TAU
            );
        }
        for s in [8, 16] {
            let (short, absorbed, ke, ms) = crash(&d, s)?;
            println!(
                "  crash 10 m/s, {s:2} substeps: shortened {:.1} mm, absorbed {:.0}-{:.0} J of {ke:.0} J, {ms:.3} ms/step",
                short * 1e3,
                absorbed.0,
                absorbed.1
            );
        }
    }
    Ok(())
}
