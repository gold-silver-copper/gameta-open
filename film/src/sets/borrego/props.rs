//! Test objects to drop into the desert: a crate, a wheel pair on an axle, a small beam truss, a
//! ragdoll and a fixed block to crash them into. They exercise everything a vehicle will need
//! (rigid parts, joints, a soft body that crumples, ragdolls, contacts that leave trails and
//! throw dust) before there are vehicles.

use crate::sets::borrego::look::{Mesh, Part, Pose, Skin};
use glam::{DQuat, DVec3};
use vehicles::body::{BONES, Bone, Frame, Person, Skeleton, Strength};
use xpbd::{BeamSpec, Body, BodyId, Collider, Error, Filter, JointKind, Material, Shape, Sim};

/// Something spawned: its bodies, how it looks, and the body a camera follows.
#[derive(Debug)]
pub struct Prop {
    pub bodies: Vec<BodyId>,
    pub parts: Vec<Part>,
    pub focus: BodyId,
}

/// The kinds of test object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crate,
    Axle,
    Truss,
    Ragdoll,
    Block,
}

fn grippy() -> Material {
    Material::new(0.8, 0.6, 0.1)
}

fn srgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

/// Spawns `kind` with its centre at `at`, turned `heading` about the vertical, moving at
/// `velocity`. A thing of several bodies (axle, truss, ragdoll) gives them all the collision
/// `group`, nonzero and its own, so its parts never collide with each other while two things of
/// the same kind still do; a single body (crate, block) needs none. On an error nothing of it is
/// left in `sim`.
pub fn spawn(
    sim: &mut Sim,
    kind: Kind,
    group: u32,
    at: DVec3,
    heading: f64,
    velocity: DVec3,
) -> Result<Prop, Error> {
    let turn = DQuat::from_rotation_y(heading);
    let before: std::collections::HashSet<BodyId> = sim.bodies().map(|(id, _)| id).collect();
    let filter = Filter {
        group,
        ..Filter::ALL
    };
    let made = match kind {
        Kind::Crate => crate_box(sim, at, turn),
        Kind::Axle => axle(sim, at, turn, filter),
        Kind::Truss => truss(sim, at, turn, filter),
        Kind::Ragdoll => ragdoll(sim, at, turn, filter),
        Kind::Block => block(sim, at, turn),
    };
    let mut prop = match made {
        Ok(prop) => prop,
        Err(e) => {
            let added: Vec<BodyId> = sim
                .bodies()
                .map(|(id, _)| id)
                .filter(|id| !before.contains(id))
                .collect();
            for id in added {
                sim.remove_body(id);
            }
            return Err(e);
        }
    };
    for id in &prop.bodies {
        if let Some(b) = sim.body_mut(*id)
            && b.is_dynamic()
        {
            b.velocity = velocity;
        }
    }
    prop.parts.shrink_to_fit();
    Ok(prop)
}

fn missing() -> Error {
    Error::UnknownId
}

fn crate_box(sim: &mut Sim, at: DVec3, turn: DQuat) -> Result<Prop, Error> {
    let half = DVec3::splat(0.3);
    let c = Collider::new(Shape::cuboid(half)?, grippy());
    let body = sim.add_body(Body::solid(at, turn, c, 400.0)?)?;
    let mesh = Mesh::cuboid(half.as_vec3(), srgb(150, 105, 60));
    let part = Part::rigid(sim, body, mesh, Pose { pos: at, rot: turn }).ok_or_else(missing)?;
    Ok(Prop {
        bodies: vec![body],
        parts: vec![part],
        focus: body,
    })
}

/// A heavy fixed block, a rock to hit.
fn block(sim: &mut Sim, at: DVec3, turn: DQuat) -> Result<Prop, Error> {
    let half = DVec3::new(1.2, 0.8, 0.6);
    let c = Collider::new(Shape::cuboid(half)?, Material::new(0.7, 0.5, 0.05));
    let body = sim.add_body(Body::fixed(at, turn).with_collider(c))?;
    let mesh = Mesh::cuboid(half.as_vec3(), srgb(105, 92, 84));
    let part = Part::rigid(sim, body, mesh, Pose { pos: at, rot: turn }).ok_or_else(missing)?;
    Ok(Prop {
        bodies: vec![body],
        parts: vec![part],
        focus: body,
    })
}

/// Two wheels on hinges at the ends of an axle along the local X axis.
fn axle(sim: &mut Sim, at: DVec3, turn: DQuat, filter: Filter) -> Result<Prop, Error> {
    let (radius, half_width, half_track) = (0.33, 0.1, 0.55);
    // A capsule runs along its Y; turn it onto X.
    let along_x = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let shaft = Collider::new(
        Shape::Capsule {
            half_height: half_track - half_width,
            radius: 0.05,
        },
        grippy(),
    )
    .with_filter(filter);
    let axle = sim.add_body(Body::solid(at, turn * along_x, shaft, 7800.0)?)?;
    let sides = 18;
    // The same ring the wheel's mesh is drawn round.
    let rim: Vec<DVec3> = ::mesh::ring(glam::Vec3::ZERO, glam::Vec3::X, 1.0, sides)
        .flat_map(|c| {
            let r = c.p.as_dvec3() * radius;
            [r - DVec3::X * half_width, r + DVec3::X * half_width]
        })
        .collect();
    let tyre = Material::new(1.0, 0.85, 0.05);
    let mut bodies = vec![axle];
    let mut parts = vec![
        Part::rigid(
            sim,
            axle,
            Mesh::capsule((half_track - half_width) as f32, 0.05, srgb(80, 80, 85)),
            Pose {
                pos: at,
                rot: turn * along_x,
            },
        )
        .ok_or_else(missing)?,
    ];
    for side in [-1.0, 1.0] {
        let centre = at + turn * DVec3::X * (side * half_track);
        let c = Collider::new(Shape::hull(&rim)?, tyre).with_filter(filter);
        let wheel = sim.add_body(Body::solid(centre, turn, c, 500.0)?)?;
        sim.add_joint(axle, wheel, centre, turn, JointKind::hinge())?;
        let mesh = Mesh::wheel(
            radius as f32,
            half_width as f32,
            sides,
            srgb(38, 36, 34),
            srgb(18, 17, 16),
        );
        parts.push(
            Part::rigid(
                sim,
                wheel,
                mesh,
                Pose {
                    pos: centre,
                    rot: turn,
                },
            )
            .ok_or_else(missing)?,
        );
        bodies.push(wheel);
    }
    Ok(Prop {
        bodies,
        parts,
        focus: axle,
    })
}

/// A square box truss along the local X axis, both diagonals on every face, skinned with a tube
/// so its dents show.
fn truss(sim: &mut Sim, at: DVec3, turn: DQuat, filter: Filter) -> Result<Prop, Error> {
    let (bays, bay, half) = (8usize, 0.25, 0.15);
    let length = bays as f64 * bay;
    let corners = [
        DVec3::new(0.0, -half, -half),
        DVec3::new(0.0, half, -half),
        DVec3::new(0.0, half, half),
        DVec3::new(0.0, -half, half),
    ];
    let mut stations: Vec<[BodyId; 4]> = Vec::new();
    for i in 0..=bays {
        let mut ids = Vec::with_capacity(4);
        for c in corners {
            let local = c + DVec3::X * (i as f64 * bay - length / 2.0);
            let node = Body::particle(at + turn * local, 0.6)?.with_collider(
                Collider::new(Shape::Sphere { radius: 0.03 }, grippy()).with_filter(filter),
            );
            ids.push(sim.add_body(node)?);
        }
        let ids: [BodyId; 4] = ids.try_into().map_err(|_| missing())?;
        stations.push(ids);
    }
    let [a, b, ..] = stations.first().copied().ok_or_else(missing)?;
    // As stiff as the game's own step resolves; stiffer would only act as this.
    let stiffness = sim.beam_stiffness_limit(a, b, crate::sets::borrego::sim::DT)?;
    let spec = BeamSpec {
        stiffness,
        damping: 15.0,
        yield_force: 220.0,
        break_strain: 0.35,
    };
    let mut beams = Vec::new();
    let mut beam = |sim: &mut Sim, a: BodyId, b: BodyId| -> Result<(), Error> {
        let pa = sim.body(a).ok_or_else(missing)?.position;
        let pb = sim.body(b).ok_or_else(missing)?.position;
        beams.push(sim.add_beam(a, b, pa, pb, spec)?);
        Ok(())
    };
    let mut previous: Option<[BodyId; 4]> = None;
    // Each corner with the next one round.
    let round = |s: [BodyId; 4]| [(s[0], s[1]), (s[1], s[2]), (s[2], s[3]), (s[3], s[0])];
    for &s in &stations {
        for (a, b) in round(s) {
            beam(sim, a, b)?;
        }
        beam(sim, s[0], s[2])?;
        if let Some(p) = previous {
            for ((pa, pb), (sa, sb)) in round(p).into_iter().zip(round(s)) {
                beam(sim, pa, sa)?;
                beam(sim, pa, sb)?;
                beam(sim, pb, sa)?;
            }
        }
        previous = Some(s);
    }
    let nodes: Vec<BodyId> = stations.iter().flatten().copied().collect();
    let tube = Mesh::tube(
        -(length / 2.0) as f32,
        (length / 2.0) as f32,
        // Round the corner nodes, so the rods inside stay hidden until it tears.
        (half * 1.55) as f32,
        16,
        (bays * 4) as u32,
        srgb(190, 50, 30),
    );
    let skin =
        Skin::new(sim, nodes.clone(), &tube, Pose { pos: at, rot: turn }).ok_or_else(missing)?;
    let focus = stations.get(bays / 2).map(|s| s[0]).ok_or_else(missing)?;
    Ok(Prop {
        bodies: nodes,
        parts: vec![
            Part::Skinned(skin),
            Part::rods(sim, &beams, 0.012, srgb(60, 60, 62)),
        ],
        focus,
    })
}

/// A limp person (`vehicles::body`) standing with its pelvis at `at`, its parts colliding by
/// `filter`.
pub fn ragdoll(sim: &mut Sim, at: DVec3, turn: DQuat, filter: Filter) -> Result<Prop, Error> {
    let skin = srgb(196, 150, 118);
    let shirt = srgb(40, 70, 130);
    let trousers = srgb(60, 55, 50);
    let sk = Skeleton::rest();
    let frame = Frame {
        at: at - turn * sk.pelvis,
        turn,
    };
    let person = Person::build(
        sim,
        frame,
        &sk,
        |_, shape| Collider::new(shape, grippy()).with_filter(filter),
        |_| Strength {
            stiffness: 0.0,
            most: 0.0,
            damping: 0.0,
        },
    )?;
    let mut parts = Vec::with_capacity(BONES);
    for (bone, id) in Bone::ALL.into_iter().zip(person.bones) {
        let colour = match bone {
            Bone::Head | Bone::ForearmL | Bone::ForearmR => skin,
            Bone::Torso | Bone::UpperArmL | Bone::UpperArmR => shirt,
            _ => trousers,
        };
        let b = sim.body(id).ok_or_else(missing)?;
        let mesh = match b.collider.as_ref().map(|c| &c.shape) {
            Some(Shape::Capsule {
                half_height,
                radius,
            }) => Mesh::capsule(*half_height as f32, *radius as f32, colour),
            _ => Mesh::capsule(0.0, bone.segment().radius as f32, colour),
        };
        let placed = Pose {
            pos: b.position,
            rot: b.rotation,
        };
        parts.push(Part::rigid(sim, id, mesh, placed).ok_or_else(missing)?);
    }
    let [_, torso, ..] = person.bones;
    Ok(Prop {
        bodies: person.bones.to_vec(),
        parts,
        focus: torso,
    })
}

/// How far below its centre each kind reaches, so a spawn can stand it on the ground.
pub fn reach_below(kind: Kind) -> f64 {
    match kind {
        Kind::Crate => 0.3,
        Kind::Axle => 0.33,
        Kind::Truss => 0.15,
        Kind::Ragdoll => 1.0,
        Kind::Block => 0.8,
    }
}
