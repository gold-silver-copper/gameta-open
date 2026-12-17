//! The hands while a task goes on, a designed pose by how far along it is:
//! the support hand from the gun to the pouch and back, the gun lowered a
//! little for a reload and all the way for a treatment. The tasks' clocks
//! are in `super`; this says only where the hands are meanwhile.

use glam::{Quat, Vec3};
use seed::num::smoothstep;

use super::{Doing, Task};
use crate::{
    body::{Part, rig},
    content::items::Action,
    ids::{ItemId, PersonId},
    items::{self, Place},
    world::World,
};

/// How far along `from` to `to` a hand is at share `s` of its way (eased).
fn eased(from: Vec3, to: Vec3, s: f32) -> Vec3 {
    from.lerp(to, smoothstep(0.0, 1.0, s))
}

/// The point on a path of `points` at share `s` of it.
fn along(points: &[Vec3], s: f32) -> Vec3 {
    let spans = points.len().saturating_sub(1).max(1);
    let at = (s.clamp(0.0, 1.0) * spans as f32).min(spans as f32 - 1e-3);
    let i = at.floor() as usize;
    match (points.get(i), points.get(i + 1)) {
        (Some(a), Some(b)) => eased(*a, *b, at - i as f32),
        (Some(a), None) => *a,
        _ => Vec3::ZERO,
    }
}

/// A bell from 0 to 1 and back to 0 over `s` from 0 to 1.
fn bell(s: f32) -> f32 {
    (s.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
}

/// How the gun in `person`'s hands works, if it holds one.
fn action(world: &World, person: PersonId) -> Option<Action> {
    let item = items::in_hands(&world.items, person)?;
    Some(
        world
            .content
            .item(world.items.get(item)?.def)?
            .weapon()?
            .action,
    )
}

/// How far `person`'s gun is lowered off its aim (0: aimed; 1: all the
/// way), by what its hands are doing: a revolver brought down and in to
/// load its cylinder, a gun broken open lowered to load its barrels.
pub fn lowered(world: &World, person: PersonId) -> f32 {
    // Going over low matter, the gun comes down out of the way and back.
    let vault = world
        .people
        .get(person)
        .and_then(|p| p.vault)
        .map_or(0.0, |v| bell(v.share()));
    let Some(d) = super::doing(world, person) else {
        return vault;
    };
    let s = d.progress();
    vault.max(match d.task {
        Task::Reload { .. } => 0.3 * bell(s).min(0.5) * 2.0,
        Task::LoadRound => match action(world, person) {
            Some(Action::Revolver) => 0.9,
            Some(Action::Break) => 0.7,
            _ => 0.25,
        },
        Task::Rack => 0.15 * bell(s),
        Task::FireMode => 0.0,
        Task::Take(_) => 1.0 - s,
        Task::PutAway => s,
        Task::Treat | Task::Move(_) => 1.0,
        // A kick is made with the gun kept up.
        Task::Kick | Task::Throw(_) | Task::Toss(_) | Task::Melee => 0.0,
    })
}

/// Where what `item` lies in or on is, when it is not `person`'s own: on
/// the floor, or on another person (a body looted).
fn lying_at(world: &World, person: PersonId, item: ItemId) -> Option<Vec3> {
    let root = items::root(&world.items, item);
    match world.items.get(root)?.place {
        Place::Ground(_) => items::ops::position(world, root),
        Place::Fixture { at, .. } => Some(at),
        Place::Worn { person: p, .. } | Place::Hands(p) if p != person => {
            world.people.get(p).map(|o| o.rig.at(Part::Torso))
        }
        _ => None,
    }
}

/// Where `person`'s support hand reaches while its task takes something
/// off the floor or a body, and how far into its reach it is (a bell over
/// the task: out, take, back).
pub fn reaching(world: &World, person: PersonId) -> Option<(Vec3, f32)> {
    let d = super::doing(world, person)?;
    let Task::Move(m) = d.task else { return None };
    Some((lying_at(world, person, m.item)?, bell(d.progress())))
}

/// How near ahead a swinging leaf is under the hand (m), and how fast it
/// must swing to be one a hand is on (rad/s).
const DOOR_HAND_M: f32 = 0.8;
const DOOR_SWING_RAD_S: f32 = 0.4;

/// Where `person`'s support hand is on a door leaf swinging close ahead of
/// it (one it worked or walks into), if there is one: the nearest point of
/// the leaf, at the hand's height.
pub fn door_hand(world: &World, person: PersonId) -> Option<Vec3> {
    let p = world.people.get(person)?;
    let at = p.at.truncate();
    let ahead = glam::Vec2::from_angle(p.facing);
    let leaves = world.doors.iter().filter_map(|d| {
        let b = world.physics.body(d.body)?;
        if b.angular().z.abs() < DOOR_SWING_RAD_S {
            return None;
        }
        let way = (b.pose().rot * Vec3::X).truncate().normalize_or(d.shut);
        let point = d.hinge + way * (at - d.hinge).dot(way).clamp(0.2, d.length);
        let off = point - at;
        let near = off.length();
        (near < DOOR_HAND_M && off.dot(ahead) > 0.0).then_some((near, point))
    });
    let (_, point) = leaves.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(point.extend(p.at.z + world.content.people.rig.hip_m + 0.1))
}

/// How long a throw's arm follows through after the item leaves the
/// hand (s).
const FOLLOW_S: f32 = 0.4;

/// How far through its throw's follow-through `person` is (0 to 1), if it
/// let an item go within `FOLLOW_S`.
pub fn thrown(world: &World, person: PersonId) -> Option<f32> {
    if let Some(d) = super::doing(world, person)
        && matches!(d.task, Task::Toss(_))
        && d.done > 0
    {
        let s = (d.elapsed_s - crate::brawl::RELEASE_S) / FOLLOW_S;
        return (s < 1.0).then_some(s);
    }
    world.items.iter().find_map(|(_, i)| {
        let (due, _) = i.lit.filter(|(_, by)| *by == person)?;
        let fuse_s = world.content.item(i.def)?.grenade()?.fuse_s;
        let left_s = due.saturating_sub(world.steps) as f32 * crate::world::STEP_S;
        let since = fuse_s - left_s;
        (since < FOLLOW_S).then_some((since / FOLLOW_S).clamp(0.0, 1.0))
    })
}

/// How far `person`'s throwing arm is drawn back (0 to 1, eased), while
/// it winds up to throw an item.
pub fn winding(world: &World, person: PersonId) -> Option<f32> {
    let d = super::doing(world, person)?;
    match d.task {
        Task::Throw(_) => Some(smoothstep(0.0, 1.0, d.progress())),
        Task::Toss(_) if d.done == 0 => Some(smoothstep(0.0, crate::brawl::RELEASE_S, d.elapsed_s)),
        _ => None,
    }
}

/// The kicking ankle's place for `person`'s kick under way, where its
/// clock is (`body::kick`): drawn up under the hip, driven out to the
/// foot's reach by the contact, brought back down; none when it is not
/// kicking. `stand` is how the rest of it stands.
pub fn kicking(world: &World, person: PersonId, stand: &rig::Stand) -> Option<Vec3> {
    let d = super::doing(world, person)?;
    if d.task != Task::Kick {
        return None;
    }
    let k = &world.content.people.kick;
    let r = &world.content.people.rig;
    let face = Quat::from_rotation_z(stand.chest);
    let side = Vec3::new(0.0, -r.hip_lateral_m, 0.0);
    let ground = stand.at + face * side + Vec3::Z * (r.foot.radius_m + 0.02);
    let chambered = stand.at + face * (side + Vec3::new(0.12, 0.0, k.height_m + 0.1));
    // Out to what it meets (the ankle a foot's length short of it), else
    // to its full reach.
    let ahead = face * Vec3::X;
    let out = crate::body::kick::mark(world, person).map_or_else(
        || stand.at + face * (side * 0.3 + Vec3::new(k.reach_m - 0.1, 0.0, k.height_m)),
        |at| at - ahead * 0.12,
    );
    let s = d.progress();
    let c = k.contact.clamp(0.05, 0.95);
    // Up to the chamber in 2/3 of the way to the contact, out in the rest,
    // back to the chamber in as long again and down.
    let chamber_s = c * 2.0 / 3.0;
    Some(if s < chamber_s {
        eased(ground, chambered, s / chamber_s)
    } else if s < c {
        eased(chambered, out, (s - chamber_s) / (c - chamber_s))
    } else if s < c + (c - chamber_s) * 1.5 {
        eased(out, chambered, (s - c) / ((c - chamber_s) * 1.5))
    } else {
        let from = c + (c - chamber_s) * 1.5;
        eased(chambered, ground, (s - from) / (1.0 - from).max(1e-3))
    })
}

/// How far `person`'s gun is on its way to where it is carried (0: in the
/// hands; 1: there): put away in the second half of its task, drawn in the
/// first.
pub fn stowed_share(world: &World, person: PersonId) -> f32 {
    let Some(d) = super::doing(world, person) else {
        return 0.0;
    };
    let s = match d.task {
        Task::Take(_) => 1.0 - d.progress() * 2.0,
        Task::PutAway => d.progress() * 2.0 - 1.0,
        _ => return 0.0,
    };
    smoothstep(0.0, 1.0, s)
}

/// Where a hand reaches for what is kept: the left side of the belt.
fn pouch(world: &World, stand: &rig::Stand) -> Vec3 {
    let r = &world.content.people.rig;
    rig::hips(r, stand) + Quat::from_rotation_z(stand.facing) * Vec3::new(0.12, 0.18, 0.1)
}

/// The support hand's place at `d`, the gun's `grip` and `support` where
/// the aim puts them, by how the gun feeds: a magazine out of its well, to
/// the pouch and a fresh one home; a belt's cover lifted, the belt laid
/// from the box at the pouch and the cover shut; a round at a time from
/// the pouch to the loading port (a tube, a bolt gun's own magazine), the
/// cylinder or the open breech; a pump's fore-end worked back and forward.
fn support_hand(
    world: &World,
    person: PersonId,
    stand: &rig::Stand,
    d: Doing,
    (grip, support): (Vec3, Vec3),
) -> Vec3 {
    let s = d.progress();
    let r = &world.content.people.rig;
    let well = grip.lerp(support, 0.3) + Vec3::Z * -0.06;
    let pouch = pouch(world, stand);
    let action = action(world, person);
    match (d.task, action) {
        (Task::Reload { .. }, Some(Action::OpenBoltBelt)) => {
            let cover = grip.lerp(support, 0.35) + Vec3::Z * 0.1;
            along(&[support, cover, pouch, well, cover, support], s)
        }
        (Task::Reload { .. }, _) => along(&[support, well, pouch, well, support], s),
        (Task::LoadRound, Some(Action::Revolver | Action::Break)) => {
            let breech = grip.lerp(support, 0.2) + Vec3::Z * 0.04;
            along(&[support, pouch, breech, support], s)
        }
        (Task::LoadRound, _) => along(&[support, pouch, well, support], s),
        (Task::Rack, Some(Action::PumpTube)) => {
            along(&[support, support.lerp(grip, 0.3), support], s)
        }
        (Task::Rack, Some(Action::BoltInternal)) => support,
        (Task::Rack, _) => along(&[support, grip + Vec3::Z * 0.06, support], s),
        (Task::Treat | Task::Move(_), _) => {
            rig::hips(r, stand) + Quat::from_rotation_z(stand.facing) * Vec3::new(0.25, 0.08, 0.25)
        }
        _ => support,
    }
}

/// `person`'s hands, standing as `stand` says: the right on the gun's
/// `grip` (off it to work a bolt), the left where its task puts it, else
/// on `support`.
pub fn hands(
    world: &World,
    person: PersonId,
    stand: &rig::Stand,
    grip: Vec3,
    support: Vec3,
) -> (Vec3, Vec3) {
    let Some(d) = super::doing(world, person) else {
        return (grip, support);
    };
    let left = support_hand(world, person, stand, d, (grip, support));
    let right = if d.task == Task::Rack && action(world, person) == Some(Action::BoltInternal) {
        // The bolt's handle up, back, forward and down.
        let bolt = grip + Quat::from_rotation_z(stand.chest) * Vec3::new(0.02, -0.07, 0.07);
        along(
            &[
                grip,
                bolt,
                bolt + Quat::from_rotation_z(stand.chest) * Vec3::X * -0.1,
                bolt,
                grip,
            ],
            d.progress(),
        )
    } else {
        grip
    };
    (right, left)
}
