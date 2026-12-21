//! A measurement, not a test: the cost of awake jointed bodies standing
//! in an empty flat world, as the slope over how many there are.
//!
//! Each is a person of twelve voxel parts (1/32 m voxels of soft flesh, a
//! 50th-percentile man's segments: trunk, head, upper arms, forearms held
//! forward, thighs, shins, feet), its eleven joints touchless and held by
//! muscles at its pose, its trunk held upright by a drive from the ground
//! that sways it 2 cm at 1 Hz, so it never sleeps. It prints each step's
//! counters (`Work`) averaged over two seconds after half a second's
//! settling, for each count of people, and the slope per person.
//!
//!   cargo run --example people              # 1, 8 and 16 people
//!   cargo run --example people -- 1 4       # the counts given
//!
//! `RAYON_NUM_THREADS=1` gives each step's times as one core's.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Frame, Joining, Kind, Muscle, Owner, Surface, Surfaces, Work, universal_turn};
use voxphys::matter::{Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys::Physics<Owner>;

const S: f32 = 1.0 / 32.0;
const STEP: f32 = 1.0 / 120.0;
const SETTLE: usize = 60;
const MEASURE: usize = 240;

/// An elliptic cylinder along z, `half` (m) across x and y, `long` (m),
/// of `m`: its object, its voxels from nought.
fn limb(half: (f32, f32), long: f32, m: MaterialId) -> Object {
    let (a, b) = (half.0 / S, half.1 / S);
    let (nx, ny, nz) = (
        (2.0 * a).ceil() as i32,
        (2.0 * b).ceil() as i32,
        (long / S).round() as i32,
    );
    let mut o = Object::new(S);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let (u, v) = (
                    (x as f32 + 0.5) - nx as f32 * 0.5,
                    (y as f32 + 0.5) - ny as f32 * 0.5,
                );
                if (u / a).powi(2) + (v / b).powi(2) <= 1.0 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(m, 0)));
                }
            }
        }
    }
    o
}

/// A part: its object's size across (m) and the world point its local
/// (nought, nought, nought) corner's middle line starts from, turned.
struct Part {
    half: (f32, f32),
    long: f32,
    /// The middle of its near end (the world), and its turn (its z along
    /// its length).
    from: Vec3,
    turn: Quat,
}

/// A person standing at `at` (its feet's middle on the ground): its parts
/// and joints, its trunk's drive, and the drive's rest frame.
fn person(p: &mut Physics, flesh: MaterialId, at: Vec3) -> Option<(voxphys::JointId, Vec3)> {
    let up = Quat::IDENTITY;
    let forward = Quat::from_rotation_y(FRAC_PI_2);
    let v = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z);
    // (name, part); the trunk first.
    let parts = [
        Part {
            half: (0.15, 0.12),
            long: 0.57,
            from: v(0.0, 0.0, 0.87),
            turn: up,
        },
        Part {
            half: (0.1, 0.08),
            long: 0.22,
            from: v(0.02, 0.0, 1.44),
            turn: up,
        },
        Part {
            half: (0.05, 0.05),
            long: 0.33,
            from: v(0.0, 0.22, 1.11),
            turn: up,
        },
        Part {
            half: (0.05, 0.05),
            long: 0.33,
            from: v(0.0, -0.22, 1.11),
            turn: up,
        },
        Part {
            half: (0.04, 0.04),
            long: 0.34,
            from: v(0.04, 0.22, 1.11),
            turn: forward,
        },
        Part {
            half: (0.04, 0.04),
            long: 0.34,
            from: v(0.04, -0.22, 1.11),
            turn: forward,
        },
        Part {
            half: (0.085, 0.085),
            long: 0.42,
            from: v(0.0, 0.09, 0.45),
            turn: up,
        },
        Part {
            half: (0.085, 0.085),
            long: 0.42,
            from: v(0.0, -0.09, 0.45),
            turn: up,
        },
        Part {
            half: (0.055, 0.055),
            long: 0.38,
            from: v(0.0, 0.09, 0.07),
            turn: up,
        },
        Part {
            half: (0.055, 0.055),
            long: 0.38,
            from: v(0.0, -0.09, 0.07),
            turn: up,
        },
        Part {
            half: (0.12, 0.045),
            long: 0.0625,
            from: v(0.06, 0.09, 0.0),
            turn: up,
        },
        Part {
            half: (0.12, 0.045),
            long: 0.0625,
            from: v(0.06, -0.09, 0.0),
            turn: up,
        },
    ];
    let ids = parts
        .iter()
        .map(|part| {
            let o = limb(part.half, part.long, flesh);
            let (lo, hi) = o.bounds()?;
            let middle = (lo + hi).as_vec3() * 0.5 * S;
            // Its near end's middle at `from`.
            let corner = Vec3::new(middle.x, middle.y, 0.0);
            Some(p.add(
                o,
                Pose::new(part.from - part.turn * corner, part.turn),
                Kind::Dynamic,
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    let ball = Joining::Ball {
        swing: 1.5,
        twist: (-1.0, 1.0),
    };
    let lateral = Quat::from_rotation_x(-FRAC_PI_2);
    let between = FRAC_PI_2;
    let ankle = Joining::Universal {
        between,
        first: (-0.8, 0.8),
        second: (-0.5, 0.5),
    };
    // (child, parent, joint's world point, its first frame's world turn,
    // what it is, its muscle's most).
    let joints = [
        (1, 0, v(0.0, 0.0, 1.44), up, ball, 50.0),
        (2, 0, v(0.0, 0.22, 1.44), up, ball, 90.0),
        (3, 0, v(0.0, -0.22, 1.44), up, ball, 90.0),
        (
            4,
            2,
            v(0.0, 0.22, 1.11),
            lateral,
            Joining::Hinge { range: (-2.5, 0.2) },
            70.0,
        ),
        (
            5,
            3,
            v(0.0, -0.22, 1.11),
            lateral,
            Joining::Hinge { range: (-2.5, 0.2) },
            70.0,
        ),
        (6, 0, v(0.0, 0.09, 0.87), up, ball, 250.0),
        (7, 0, v(0.0, -0.09, 0.87), up, ball, 250.0),
        (
            8,
            6,
            v(0.0, 0.09, 0.45),
            lateral,
            Joining::Hinge { range: (-0.1, 2.5) },
            250.0,
        ),
        (
            9,
            7,
            v(0.0, -0.09, 0.45),
            lateral,
            Joining::Hinge { range: (-0.1, 2.5) },
            250.0,
        ),
        (10, 8, v(0.0, 0.09, 0.0625), lateral, ankle, 150.0),
        (11, 9, v(0.0, -0.09, 0.0625), lateral, ankle, 150.0),
    ];
    for (child, parent, point, turn, joining, most) in joints {
        let (a, b) = (*ids.get(child)?, *ids.get(parent)?);
        let (pa, pb) = (p.body(a)?.pose(), p.body(b)?.pose());
        // The child's frame as the parent's, a universal's second axis
        // turned `between` from its first.
        let second = match joining {
            Joining::Universal { between, .. } => turn * universal_turn(between, (0.0, 0.0)),
            _ => turn,
        };
        let frames = [
            Frame {
                at: pa.to_local(point),
                turn: pa.rot.inverse() * second,
            },
            Frame {
                at: pb.to_local(point),
                turn: pb.rot.inverse() * turn,
            },
        ];
        // (The child first: its frame turned against the parent's.)
        let joint = p.join(b, Owner::Body(a), [frames[1], frames[0]], joining)?;
        p.set_collide(joint, false);
        let target = p.turn_of(joint)?;
        let (hertz, ratio, speed, bias) = (20.0, 1.0, Vec3::ZERO, Vec3::ZERO);
        let second = if matches!(joining, Joining::Universal { .. }) {
            45.0
        } else {
            most
        };
        let muscle = Muscle {
            hertz,
            ratio,
            most,
            most_second: second,
            target: Some(target),
            speed,
            bias,
        };
        p.drive(joint, Some(muscle));
    }
    // The trunk held upright, and where it stands, by a drive from the
    // ground: across no harder than friction would bear its weight,
    // bearing none of it.
    let trunk = *ids.first()?;
    let kg: f32 = ids
        .iter()
        .map(|id| Some(p.body(*id)?.mass().kg))
        .sum::<Option<f32>>()?;
    let middle = p.body(trunk)?.middle();
    let pose = p.body(trunk)?.pose();
    let frames = [
        Frame {
            at: pose.to_local(middle),
            turn: pose.rot.inverse(),
        },
        Frame {
            at: middle,
            turn: Quat::IDENTITY,
        },
    ];
    let drive = Joining::Drive {
        push: 0.6 * kg * 9.81,
        bear: 0.0,
    };
    let joint = p.join(trunk, Owner::Still, frames, drive)?;
    let muscle = Muscle {
        hertz: 10.0,
        ratio: 1.0,
        most: 600.0,
        most_second: 100.0,
        target: Some(Quat::IDENTITY),
        speed: Vec3::ZERO,
        bias: Vec3::ZERO,
    };
    p.drive(joint, Some(muscle));
    Some((joint, middle))
}

/// A flat concrete ground 50 m round, its top at nought.
fn world() -> Option<(Physics, MaterialId)> {
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    };
    let ground = Object::from_columns(S, (IVec2::splat(-800), IVec2::splat(800)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let flesh = Material {
        modulus_mpa: 0.085,
        poisson: 0.45,
        hysteresis: 0.28,
        ..Material::solid("flesh", 1100.0)
    };
    let flesh = p.materials_mut().add(flesh)?;
    Some((p, flesh))
}

/// The counters one step reports, as numbers to average: awake, then
/// `Work`'s in `NAMES`' order.
fn counters(w: &Work) -> Vec<f64> {
    let mut row = vec![w.awake as f64];
    row.extend(w.counts().into_iter().map(|(_, x)| x));
    row
}

/// `n` people standing: each counter's mean over the measured steps.
fn measure(n: usize) -> Option<(Vec<String>, Vec<f64>)> {
    let (mut p, flesh) = world()?;
    let people = (0..n)
        .map(|i| person(&mut p, flesh, Vec3::new(0.0, 1.5 * i as f32 - 12.0, 0.0)))
        .collect::<Option<Vec<_>>>()?;
    let mut names = vec!["awake".to_owned()];
    names.extend(
        Work::default()
            .counts()
            .into_iter()
            .map(|(name, _)| name.to_owned()),
    );
    let mut sum = vec![0.0; names.len()];
    for step in 0..SETTLE + MEASURE {
        let t = step as f32 * STEP;
        let (sway, going) = (0.02 * (TAU * t).sin(), 0.02 * TAU * (TAU * t).cos());
        for (joint, rest) in &people {
            let frame = Frame {
                at: *rest + Vec3::X * sway,
                turn: Quat::IDENTITY,
            };
            p.reframe(*joint, Owner::Still, frame, Vec3::X * going);
        }
        p.step(STEP);
        if step >= SETTLE {
            for (s, x) in sum.iter_mut().zip(counters(&p.work())) {
                *s += x;
            }
        }
    }
    Some((names, sum.into_iter().map(|s| s / MEASURE as f64).collect()))
}

fn main() -> Result<(), String> {
    let counts: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let counts = if counts.is_empty() {
        vec![1, 8, 16]
    } else {
        counts
    };
    let mut rows = Vec::new();
    let mut names = Vec::new();
    for n in &counts {
        let (nm, row) = measure(*n).ok_or("a person could not be built")?;
        names = nm;
        rows.push((*n, row));
    }
    print!("{:>24}", "people");
    for (n, _) in &rows {
        print!("{n:>12}");
    }
    println!("{:>14}", "per person");
    for (i, name) in names.iter().enumerate() {
        let at = |row: &[f64]| row.get(i).copied().ok_or("a row lacks a counter");
        print!("{name:>24}");
        for (_, row) in &rows {
            print!("{:>12.2}", at(row)?);
        }
        // The slope from the fewest to the most.
        let (first, last) = (
            rows.first().ok_or("no counts")?,
            rows.last().ok_or("no counts")?,
        );
        let span = (last.0 as f64 - first.0 as f64).max(1.0);
        println!("{:>14.2}", (at(&last.1)? - at(&first.1)?) / span);
    }
    Ok(())
}
