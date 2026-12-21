//! A body falling: the rig handed to the engine as a ragdoll of voxel
//! capsules, joined at its joints, pushed by the round that felled it, the
//! rig read back from it every step. Dead or down, a person never gets up
//! again in this round of the game.

use glam::{Affine3A, Quat, Vec3};
use voxphys::{BodyId, Filter, Frame, Joining, JointId, Kind, Owner};
use voxphys::matter::Pose;

use crate::{
    body::{Condition, LOOSE, Part, Ragdoll, STILL, health, model},
    event::Event,
    ids::PersonId,
    items,
    map::VOXEL_M,
    world::{STEP_S, World},
};

/// How coarse a ragdoll's matter is (m): it only has to rest and tumble.
const CAPSULE_VOXEL_M: f32 = VOXEL_M * 2.0;

/// The joints of a body, its near part first.
const JOINTS: [(Part, Part); 14] = [
    (Part::Torso, Part::Head),
    (Part::Torso, Part::Pelvis),
    (Part::Torso, Part::UpperArmL),
    (Part::UpperArmL, Part::ForearmL),
    (Part::ForearmL, Part::HandL),
    (Part::Torso, Part::UpperArmR),
    (Part::UpperArmR, Part::ForearmR),
    (Part::ForearmR, Part::HandR),
    (Part::Pelvis, Part::ThighL),
    (Part::ThighL, Part::ShinL),
    (Part::ShinL, Part::FootL),
    (Part::Pelvis, Part::ThighR),
    (Part::ThighR, Part::ShinR),
    (Part::ShinR, Part::FootR),
];

/// The ragdoll stage: health goes on a step, whoever fell falls, and the
/// fallen's rigs are read from their bodies.
pub fn ragdoll(world: &mut World) {
    health::tick(world, STEP_S);
    let ids: Vec<PersonId> = world.people.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(p) = world.people.get(id) else {
            continue;
        };
        let condition = p.condition();
        let (fallen, told) = (p.ragdoll.is_some(), p.health.told_dead);
        if condition != Condition::Up && !fallen {
            fall(world, id);
        }
        if condition == Condition::Dead && !told {
            let at = world
                .people
                .get(id)
                .map_or(Vec3::ZERO, |p| p.rig.at(Part::Torso));
            world.events.push(Event::Died { person: id, at });
            if let Some(p) = world.people.get_mut(id) {
                p.health.told_dead = true;
            }
        }
    }
    read(world);
    cap(world);
    warm_ground(world);
}

/// The far end of `part` nearest its parent: the point it is joined at.
fn joint_of(part: Part, rig: &crate::content::people::RigDef) -> Vec3 {
    let c = part.capsule(rig);
    match part {
        Part::Head => Vec3::NEG_Z * (c.length_m * 0.5 + c.radius_m),
        Part::FootL | Part::FootR => Vec3::NEG_X * c.length_m * 0.5,
        _ => Vec3::Z * (c.length_m * 0.5 + c.radius_m),
    }
}

/// The share of solid flesh a part's matter is, so the whole body weighs
/// its mass (kg): the material's density times the capsules' volume.
fn fill(world: &World, material: voxphys::matter::MaterialId) -> f32 {
    let r = &world.content.people;
    let volume: f32 = Part::ALL
        .iter()
        .map(|p| {
            let c = p.capsule(&r.rig);
            std::f32::consts::PI * c.radius_m.powi(2) * (c.length_m + 4.0 / 3.0 * c.radius_m)
        })
        .sum();
    let density = world
        .physics
        .materials()
        .get(material)
        .map_or(1000.0, |m| m.density_kg_m3);
    (r.ragdoll.body_kg / (volume * density).max(1e-6)).min(1.0)
}

/// Where a person's ragdoll waits, out of the world's way, until it falls.
const PARKED: Vec3 = Vec3::new(0.0, 0.0, -50.0);

/// The filter of a ragdoll waiting: it meets nothing.
fn parked_filter(group: i32) -> Filter {
    Filter {
        category: LOOSE,
        mask: 0,
        group,
    }
}

/// The bodies `person` will fall as, made and parked under the world: their
/// matter's fields made before the next step (some 5 ms a part, every
/// body asked for made at once: `Physics::make_whole`), not in the step it
/// falls.
pub fn prepare(world: &mut World, person: PersonId) {
    let content = world.content.clone();
    let rules = &content.people;
    let Some(flesh) = content.materials.id(&rules.flesh) else {
        return;
    };
    let share = fill(world, flesh);
    let Some(material) = world.physics.materials_mut().share(flesh, share) else {
        return;
    };
    let group = -i32::try_from(world.people.len()).unwrap_or(i32::MAX) - person_key(person);
    let mut bodies = Vec::with_capacity(crate::body::PARTS);
    for part in Part::ALL {
        let object = capsule_of(part.capsule(&rules.rig), part.axis(), material);
        let body = world
            .physics
            .add(object, Pose::new(PARKED, Quat::IDENTITY), Kind::Kinematic);
        world.physics.set_filter(body, parked_filter(group));
        world.physics.make_whole(body);
        bodies.push(body);
    }
    if let (Ok(bodies), Some(p)) = (
        <[BodyId; crate::body::PARTS]>::try_from(bodies),
        world.people.get_mut(person),
    ) {
        p.pool = Some(bodies);
    }
}

/// `person` falls: what it holds is let go, and its rig becomes bodies of
/// the engine, joined, going as it went and pushed by what felled it.
fn fall(world: &mut World, person: PersonId) {
    let content = world.content.clone();
    let rules = &content.people;
    let Some(p) = world.people.get(person).cloned() else {
        return;
    };
    if let Some(item) = items::in_hands(&world.items, person) {
        items::ops::lay_loose(world, person, item);
    }
    let Some(bodies) = p.pool else { return };
    let group = bodies.first().map_or(0, |b| world.physics.filter(*b).group);
    let filter = Filter {
        category: LOOSE,
        mask: STILL | LOOSE,
        group,
    };
    let going = p.velocity.extend(0.0);
    for (part, body) in Part::ALL.iter().zip(bodies) {
        let (_, rot, at) = p.rig.part(*part).to_scale_rotation_translation();
        world.physics.set_pose(body, Pose::new(at, rot));
        world.physics.set_kind(body, Kind::Dynamic);
        world.physics.set_filter(body, filter);
        world.physics.set_velocity(body, going, Vec3::ZERO);
    }
    let body_of = |part: Part| bodies.get(part.index()).copied();
    let mut joints: Vec<JointId> = Vec::new();
    for (near, far) in JOINTS {
        let (Some(a), Some(b)) = (body_of(near), body_of(far)) else {
            continue;
        };
        let (Some(pa), Some(pb)) = (world.physics.body(a), world.physics.body(b)) else {
            continue;
        };
        let (pa, pb, kg, reach) = (pa.pose(), pb.pose(), pb.mass().kg, pb.reach());
        let joint = pb.to_world(joint_of(far, &rules.rig));
        let way = (pb.at - joint).normalize_or(pb.rot * Vec3::NEG_Z);
        let bone = Quat::from_rotation_arc(Vec3::X, way);
        let frames = [
            Frame {
                at: pa.to_local(joint),
                turn: pa.rot.inverse() * bone,
            },
            Frame {
                at: pb.to_local(joint),
                turn: pb.rot.inverse() * bone,
            },
        ];
        let r = &rules.ragdoll;
        let joining = Joining::Ball {
            swing: r.swing_rad,
            twist: (-r.twist_rad, r.twist_rad),
        };
        if let Some(j) = world.physics.join(a, Owner::Body(b), frames, joining) {
            world
                .physics
                .damp(j, r.damping_per_s * kg * reach * reach / 3.0);
            joints.push(j);
        }
    }
    if let Some((part, momentum)) = p.health.push
        && let Some(body) = body_of(part)
        && let Some(at) = world.physics.body(body).map(|b| b.middle())
    {
        world
            .physics
            .impulse(body, momentum * rules.ragdoll.push, at);
    }
    let since = world.steps;
    if let Some(p) = world.people.get_mut(person) {
        p.velocity = glam::Vec2::ZERO;
        p.held = None;
        p.ragdoll = Some(Ragdoll {
            bodies,
            joints,
            since,
            frozen: false,
        });
    }
}

/// `person`'s collision group's own number (the people's slots are few).
fn person_key(person: PersonId) -> i32 {
    (person.stirred() % 1_000_000) as i32
}

/// Part capsule `c` as matter, at the ragdoll's voxel size (at least one
/// voxel, however small the part).
fn capsule_of(
    c: crate::content::people::Capsule,
    axis: Vec3,
    material: voxphys::matter::MaterialId,
) -> voxphys::matter::Object {
    let mut object = model::capsule(c, axis, material, CAPSULE_VOXEL_M);
    if object.is_empty() {
        object.set(
            glam::IVec3::ZERO,
            Some(voxphys::matter::Voxel::new(material, 0)),
        );
    }
    object
}

/// Every fallen person's rig, read from its bodies; where it stands, under
/// its torso.
fn read(world: &mut World) {
    let World {
        people, physics, ..
    } = world;
    for (_, p) in people.iter_mut() {
        let Some(r) = &p.ragdoll else { continue };
        for part in Part::ALL {
            let Some(pose) = r
                .bodies
                .get(part.index())
                .and_then(|b| physics.body(*b))
                .map(|b| b.pose())
            else {
                continue;
            };
            p.rig
                .put(part, Affine3A::from_rotation_translation(pose.rot, pose.at));
        }
        let torso = p.rig.at(Part::Torso);
        p.at = torso.truncate().extend(p.at.z);
    }
}

/// At most the live ragdolls the rules allow are simulated: the oldest
/// past that are frozen where they lie.
fn cap(world: &mut World) {
    let live = world.content.people.ragdoll.live;
    let mut moving: Vec<(u64, PersonId)> = world
        .people
        .iter()
        .filter_map(|(id, p)| {
            let r = p.ragdoll.as_ref()?;
            let awake = r.bodies.iter().any(|b| {
                world
                    .physics
                    .body(*b)
                    .is_some_and(|b| b.kind() == Kind::Dynamic && !b.asleep())
            });
            (!r.frozen && awake).then_some((r.since, id))
        })
        .collect();
    if moving.len() <= live {
        return;
    }
    moving.sort_unstable_by_key(|(since, _)| *since);
    let over = moving.len() - live;
    for (_, id) in moving.into_iter().take(over) {
        let Some(r) = world.people.get_mut(id).and_then(|p| p.ragdoll.as_mut()) else {
            continue;
        };
        r.frozen = true;
        let joints = std::mem::take(&mut r.joints);
        let bodies = r.bodies;
        for j in joints {
            world.physics.sever(j);
        }
        for body in bodies {
            world.physics.set_kind(body, Kind::Kinematic);
            world.physics.set_velocity(body, Vec3::ZERO, Vec3::ZERO);
        }
    }
}

/// How many of the still matter's fields are asked for ahead in a step
/// (`Physics::make_still_ahead`: made off the step), and how far around a
/// person's feet (m: what a body falling there lies on).
const WARM_FIELDS: usize = 24;
const WARM_DOWN_M: Vec3 = Vec3::new(1.25, 1.25, 0.35);
const WARM_UP_M: Vec3 = Vec3::new(1.25, 1.25, 2.0);

/// The ground's fields under one person on its feet asked for ahead, each
/// in turn: the body that falls there later meets them made, and the step
/// it lands is no longer the step they are all made in.
fn warm_ground(world: &mut World) {
    let standing: Vec<Vec3> = world
        .people
        .iter()
        .filter(|(_, p)| p.condition() == Condition::Up)
        .map(|(_, p)| p.at)
        .collect();
    let Some(at) = standing.get((world.steps % standing.len().max(1) as u64) as usize) else {
        return;
    };
    world
        .physics
        .make_still_ahead((*at - WARM_DOWN_M, *at + WARM_UP_M), *at, WARM_FIELDS);
}
