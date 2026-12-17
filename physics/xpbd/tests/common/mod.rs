//! Scenes and measures the tests share (and `examples/cost.rs`, which times two of them).
#![allow(dead_code)]

pub mod seq;

#[allow(unused_imports)]
pub use seq::Seq;
use xpbd::*;

/// A game's step: 300 a second, 8 substeps.
pub const DT: f64 = 1.0 / 300.0;
pub const G: f64 = 9.81;

/// A game's solver, with sleep off: what it promises, it promises of bodies it solves. Sleep's
/// own tests use [`sleepy`].
pub fn game() -> Sim {
    Sim::new(Settings {
        substeps: 8,
        sleep: false,
        ..Settings::default()
    })
}

/// The same, with nothing pulling down.
pub fn space() -> Sim {
    Sim::new(Settings {
        substeps: 8,
        gravity: DVec3::ZERO,
        sleep: false,
        ..Settings::default()
    })
}

/// A game's solver as it comes, sleep on.
pub fn sleepy() -> Sim {
    Sim::new(Settings {
        substeps: 8,
        ..Settings::default()
    })
}

pub fn rubber() -> Material {
    Material::new(0.9, 0.7, 0.0)
}

/// Level ground through the origin.
pub fn level(material: Material) -> Plane {
    Plane::tilted(DVec3::ZERO, 0.0, material)
}

/// Rolling ground: smooth hills half a metre high, some metres apart.
pub struct Hills;

impl Hills {
    fn slope(x: f64, z: f64) -> (f64, f64) {
        (
            0.25 * 0.5 * (0.5 * x).cos() * (0.4 * z).cos(),
            -0.25 * 0.4 * (0.5 * x).sin() * (0.4 * z).sin(),
        )
    }
}

impl Terrain for Hills {
    fn height(&self, at: DVec3) -> f64 {
        let (x, z) = (at.x, at.z);
        0.25 * (0.5 * x).sin() * (0.4 * z).cos()
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), {
            let (x, z) = (at.x, at.z);
            let (dx, dz) = Hills::slope(x, z);
            DVec3::new(-dx, 1.0, -dz).normalize()
        })
    }
    fn material(&self, _at: DVec3) -> Material {
        rubber()
    }
}

pub fn ball(at: DVec3, radius: f64, material: Material) -> Result<Body, Error> {
    Body::solid(
        at,
        DQuat::IDENTITY,
        Collider::new(Shape::Sphere { radius }, material),
        1000.0,
    )
}

pub fn capsule(
    at: DVec3,
    rotation: DQuat,
    half_height: f64,
    radius: f64,
    material: Material,
) -> Result<Body, Error> {
    let shape = Shape::Capsule {
        half_height,
        radius,
    };
    Body::solid(at, rotation, Collider::new(shape, material), 1000.0)
}

pub fn crate_of(
    at: DVec3,
    rotation: DQuat,
    half: DVec3,
    material: Material,
) -> Result<Body, Error> {
    Body::solid(
        at,
        rotation,
        Collider::new(Shape::cuboid(half)?, material),
        500.0,
    )
}

/// A block nothing moves.
pub fn block(at: DVec3, half: DVec3, material: Material) -> Result<Body, Error> {
    Ok(Body::fixed(at, DQuat::IDENTITY)
        .with_collider(Collider::new(Shape::cuboid(half)?, material)))
}

/// A jointed figure standing at `at` (its chest): chest, head, two arms and two legs of two
/// parts each, ball joints at neck, shoulders and hips, hinges at elbows and knees. With a
/// `muscle`, every joint is driven towards the pose it was built in.
pub struct Ragdoll {
    pub parts: Vec<BodyId>,
    pub joints: Vec<JointId>,
}

pub fn ragdoll(sim: &mut Sim, at: DVec3, muscle: Option<Drive>) -> Result<Ragdoll, Error> {
    // One figure's parts pass through each other; two figures collide.
    let filter = Filter {
        group: 1000 + sim.bodies().count() as u32,
        ..Filter::ALL
    };
    let mut doll = Ragdoll {
        parts: Vec::new(),
        joints: Vec::new(),
    };
    let part = |sim: &mut Sim, offset: DVec3, half_height: f64, radius: f64| {
        let shape = Shape::Capsule {
            half_height,
            radius,
        };
        let collider = Collider::new(shape, rubber()).with_filter(filter);
        sim.add_body(Body::solid(at + offset, DQuat::IDENTITY, collider, 1000.0)?)
    };
    let chest = part(sim, DVec3::ZERO, 0.2, 0.13)?;
    let head = part(sim, DVec3::new(0.0, 0.47, 0.0), 0.02, 0.1)?;
    doll.parts.extend([chest, head]);
    let ball = |swing: f64| JointKind::Ball {
        swing: Some(swing),
        twist: Some((-0.5, 0.5)),
        drive: muscle,
        target: DQuat::IDENTITY,
    };
    let hinge = |limits: (f64, f64)| JointKind::Hinge {
        limits: Some(limits),
        drive: muscle,
        target: 0.0,
        target_speed: 0.0,
    };
    let frame = DQuat::IDENTITY;
    let neck = at + DVec3::new(0.0, 0.34, 0.0);
    doll.joints
        .push(sim.add_joint(chest, head, neck, frame, ball(0.5))?);
    for side in [-1.0, 1.0] {
        let x = DVec3::X * side;
        let upper_arm = part(sim, x * 0.2 + DVec3::Y * 0.05, 0.12, 0.045)?;
        let forearm = part(sim, x * 0.2 - DVec3::Y * 0.3, 0.12, 0.04)?;
        let thigh = part(sim, x * 0.08 - DVec3::Y * 0.55, 0.17, 0.06)?;
        let shin = part(sim, x * 0.08 - DVec3::Y * 1.0, 0.17, 0.05)?;
        let joints = [
            (chest, upper_arm, x * 0.2 + DVec3::Y * 0.22, ball(1.2)),
            (
                upper_arm,
                forearm,
                x * 0.2 - DVec3::Y * 0.125,
                hinge((0.0, 2.4)),
            ),
            (chest, thigh, x * 0.08 - DVec3::Y * 0.32, ball(1.0)),
            (thigh, shin, x * 0.08 - DVec3::Y * 0.775, hinge((-2.4, 0.0))),
        ];
        for (a, b, anchor, kind) in joints {
            doll.joints
                .push(sim.add_joint(a, b, at + anchor, frame, kind)?);
        }
        doll.parts.extend([upper_arm, forearm, thigh, shin]);
    }
    Ok(doll)
}

/// Kinetic energy plus height in the settings' gravity, of every body that moves (J).
pub fn energy(sim: &Sim) -> f64 {
    let g = sim.settings.gravity;
    sim.bodies()
        .filter(|(_, b)| b.is_dynamic())
        .map(|(_, b)| b.kinetic_energy() - b.mass() * g.dot(b.position))
        .sum()
}

/// Every number of every body, exactly: two runs that moved the same have the same.
pub fn state(sim: &Sim) -> Vec<u64> {
    sim.bodies()
        .flat_map(|(_, b)| {
            let (p, q, v, w) = (b.position, b.rotation, b.velocity, b.angular_velocity);
            [
                p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, w.x, w.y, w.z,
            ]
        })
        .map(f64::to_bits)
        .collect()
}

/// Whether every body's numbers are finite and within the settings' speed limits.
pub fn sound(sim: &Sim) -> bool {
    sim.bodies().all(|(_, b)| {
        b.position.is_finite()
            && b.rotation.is_finite()
            && (b.rotation.length() - 1.0).abs() < 1e-6
            && b.velocity.length() <= sim.settings.max_speed * (1.0 + 1e-9)
            && b.angular_velocity.length() <= sim.settings.max_angular_speed * (1.0 + 1e-9)
    })
}

pub fn run(
    sim: &mut Sim,
    ground: Option<&dyn Terrain>,
    dt: f64,
    steps: usize,
) -> Result<(), Error> {
    for _ in 0..steps {
        sim.step(dt, ground)?;
    }
    Ok(())
}
