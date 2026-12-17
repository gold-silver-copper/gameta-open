//! Grenades: one in the hands is thrown when the trigger is pulled, the
//! arm first drawn back (the hands' task, `crate::tasks::Task::Throw`, the
//! longer the harder the throw), then let go toward the aimed point (an
//! arc of 35°, no faster than an arm throws), its fuse lit; it flies, bounces and rolls as a body of its casing's matter until
//! the fuse burns down. A fragmentation grenade then breaks its casing
//! into fragments, each a round: as heavy as Mott's statistics say for its
//! wall and fill (Mott 1947: N(>m) = N exp(-sqrt(m/mu)), N = M / 2 mu,
//! sqrt(mu) = B t^5/6 d^1/3 (1 + t/d)), as fast as Gurney's relation drives
//! the casing (a sphere: V = sqrt(2E) (M/C + 3/5)^-1/2), out through the
//! whole sphere. A smoke grenade goes off with no smoke until the air
//! comes. The blast's push is not played yet.

use glam::Vec3;
use voxphys::{Filter, Kind};

use crate::{
    body::{LOOSE, STILL},
    content::{
        ballistics::{Jacket, Projectile, ShapeFamily},
        items::GrenadeKind,
    },
    event::Event,
    ids::{ItemId, PersonId},
    items::Place,
    rounds::Round,
    world::{G, STEP_S, World},
};

/// The arc it is thrown on (rad), and the fastest an arm throws it (m/s:
/// a grenade some 30 m at best).
const ARC_RAD: f32 = 0.61;
const ARM_MPS: f32 = 17.0;
/// Where it leaves the hand: ahead of the body and up (m).
const HAND_M: (f32, f32) = (0.4, 1.5);
/// Fragments thrown at most (the casing's share of them, drawn evenly over
/// its masses).
const FRAGMENTS: usize = 800;
/// How far a steel fragment's face spreads in matter (little: it is steel).
const FRAGMENT_DEFORMABILITY: f32 = 0.1;

/// Whether `item` is a grenade.
pub fn is_grenade(world: &World, item: ItemId) -> bool {
    world.def(item).is_some_and(|d| d.grenade().is_some())
}

/// Where a grenade thrown by a person standing at `at` (its feet), facing
/// `facing`, toward `aim` leaves the hand, and how fast: on the arc, as
/// fast as reaches `aim` and no faster than an arm throws. Also what a
/// mind reckons a throw's flight by (`bots`).
pub fn launch(at: Vec3, aim: glam::Vec2, facing: f32) -> (Vec3, Vec3) {
    let way = (aim - at.truncate()).normalize_or(glam::Vec2::from_angle(facing));
    let from = at + (way * HAND_M.0).extend(HAND_M.1);
    let reach = aim.distance(from.truncate()).max(1.0);
    let speed = (G * reach / (2.0 * ARC_RAD).sin()).sqrt().min(ARM_MPS);
    (from, (way * ARC_RAD.cos()).extend(ARC_RAD.sin()) * speed)
}

/// How hard `person` would throw toward its aim now: its launch speed's
/// share of the fastest an arm throws (0 to 1).
pub fn strength(world: &World, person: PersonId) -> f32 {
    world.people.get(person).map_or(1.0, |p| {
        (launch(p.at, p.intent.aim, p.facing).1.length() / ARM_MPS).clamp(0.0, 1.0)
    })
}

/// `person` throws grenade `item` from its hands toward its aim: lit, a
/// loose body of its casing flying.
pub fn throw(world: &mut World, person: PersonId, item: ItemId) {
    let content = world.content.clone();
    let Some(p) = world.people.get(person) else {
        return;
    };
    let (from, velocity) = launch(p.at, p.intent.aim, p.facing);
    let Some(def) = world.items.get(item).and_then(|i| content.item(i.def)) else {
        return;
    };
    let Some(g) = def.grenade() else { return };
    let material = content.materials.id(&def.look.material).and_then(|m| {
        world
            .physics
            .materials_mut()
            .share(m, def.look.fill.unwrap_or(1.0))
    });
    let Some(material) = material else { return };
    let size = def.size_m.0.max(g.blast.casing_m).max(crate::map::VOXEL_M);
    let object = crate::body::model::block(Vec3::splat(size), material);
    let pose = voxphys_matter::Pose::new(from, glam::Quat::IDENTITY);
    let body = world.physics.add(object, pose, Kind::Dynamic);
    world.physics.set_filter(
        body,
        Filter {
            category: LOOSE,
            mask: STILL | LOOSE,
            group: 0,
        },
    );
    world.physics.set_velocity(body, velocity, Vec3::ZERO);
    let fuse = (g.fuse_s / STEP_S).ceil() as u64;
    if let Some(i) = world.items.get_mut(item) {
        i.place = Place::Ground(from);
        i.body = Some(body);
        i.lit = Some((world.steps + fuse, person));
    }
    crate::tasks::rearm(world, person);
}

/// Every lit grenade whose fuse has burnt down goes off; one that went
/// off the step before is gone (kept that step for what heard it).
pub fn fuses(world: &mut World) {
    let spent: Vec<ItemId> = world
        .items
        .iter()
        .filter(|(_, i)| i.lit.is_some() && i.body.is_none())
        .map(|(id, _)| id)
        .collect();
    for item in spent {
        world.items.remove(item);
    }
    let due: Vec<(ItemId, PersonId)> = world
        .items
        .iter()
        .filter_map(|(id, i)| {
            i.lit
                .filter(|(step, _)| world.steps >= *step && i.body.is_some())
                .map(|(_, by)| (id, by))
        })
        .collect();
    for (item, by) in due {
        go_off(world, item, by);
    }
}

/// Grenade `item`, thrown by `by`, goes off where it lies.
fn go_off(world: &mut World, item: ItemId, by: PersonId) {
    let content = world.content.clone();
    let Some(gone) = world.items.get_mut(item) else {
        return;
    };
    let (def, body) = (gone.def, gone.body.take());
    let at = body.and_then(|b| world.physics.body(b)).map(|b| b.middle());
    if let Some(body) = body {
        world.physics.remove(body);
    }
    let Some(at) = at else { return };
    let Some(g) = content.item(def).and_then(|d| d.grenade()) else {
        return;
    };
    world.events.push(Event::Blast { by, item, at });
    if g.kind != GrenadeKind::Frag {
        return;
    }
    let b = &g.blast;
    let Some(id) = content.materials.id(&b.casing_material) else {
        return;
    };
    let (Some(steel), Some(game)) = (
        content.materials.get(id),
        content.material(&content.materials, id),
    ) else {
        return;
    };
    let (density, hardness) = (steel.density_kg_m3, game.hardness);
    let r = b.casing_m * 0.5;
    let wall = b.casing_kg / (density * 4.0 * std::f32::consts::PI * r * r);
    let inside = (b.casing_m - 2.0 * wall).max(wall);
    let mu = (b.mott_b * wall.powf(5.0 / 6.0) * inside.cbrt() * (1.0 + wall / inside)).powi(2);
    let all = (b.casing_kg / (2.0 * mu)).round().max(1.0) as usize;
    let n = all.min(FRAGMENTS);
    let speed = b.gurney_mps / (b.casing_kg / b.fill_kg.max(1e-6) + 0.6).sqrt();
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    for k in 0..n {
        // The k-th of n by mass (Mott's quantile), out on a spiral that
        // covers the sphere evenly, the masses in its order mixed.
        let place = (k as f32 + 0.5) / n as f32;
        let share = ((k * 7919) % n) as f32 / n as f32 + 0.5 / n as f32;
        let mass_kg = mu * share.recip().ln().powi(2);
        let z = 1.0 - 2.0 * place;
        let ring = (1.0 - z * z).max(0.0).sqrt();
        let turn = golden * k as f32;
        let way = Vec3::new(ring * turn.cos(), ring * turn.sin(), z);
        world.rounds.push(Round {
            at: at + way * r,
            velocity: way * speed,
            projectile: Projectile {
                mass_kg,
                calibre_m: (mass_kg / density).cbrt(),
                shape: ShapeFamily::Fragment,
                jacket: Jacket {
                    hardness,
                    deformability: FRAGMENT_DEFORMABILITY,
                },
            },
            by,
            age_s: 0.0,
            seed: seed::mix(k as u64, world.steps) as u32,
            tracer: false,
            hurt: crate::rounds::Hurt::fragment(&content, mass_kg, speed),
            passed: Vec::new(),
        });
    }
}
