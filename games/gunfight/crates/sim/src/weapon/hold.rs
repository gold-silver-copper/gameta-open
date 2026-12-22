//! How a gun is held: where the hands, the aim and the recoil put it, and
//! the recoil spring. The gun is not a body while it is held: it is posed
//! each step, the butt in the shoulder (or a handgun out in the hands), its
//! bore on the aim, wandering with the sway, climbing and pushed back by
//! the spring, and drawn in along its line when its muzzle would be inside
//! matter: a gun never goes through a wall.

use glam::{Affine3A, Quat, Vec2, Vec3};
use voxphys::Owner;

use crate::{
    body::{Held, Part, Person, Recoil, rig},
    content::people::RecoilRule,
    ids::{ItemId, PersonId},
    items,
    world::{STEP_S, World},
};

/// How near an aimed point may come (m) before the gun no longer turns to
/// it.
const NEAREST_M: f32 = 0.25;
/// How far a handgun is held out from the eyes (m).
const HANDGUN_REACH_M: f32 = 0.55;
/// How far the eye is above the sights (m) and the bore's height off the
/// cheek's line for a long gun; the pocket of the shoulder off the body's
/// middle (m: forward, its left).
const CHEEK_M: f32 = 0.05;
const POCKET_M: (f32, f32) = (0.08, -0.07);
/// How far a gun is kept out of matter (m), and the share of its length it
/// is drawn in at most.
const CLEAR_M: f32 = 0.03;
const DRAWN_MOST: f32 = 0.35;
/// How far a muzzle swings down at a time to come out of a wall drawing
/// in cannot clear (rad), and how many times at most.
const SWING_RAD: f32 = 0.2;
const SWING_STEPS: usize = 7;
/// How far a lowered gun's bore drops (rad) and its middle comes in (m).
const LOWER_RAD: f32 = 0.9;
const LOWER_IN_M: f32 = 0.12;

/// A gun posed: what is drawn, and where the hands go on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Posed {
    pub held: Held,
    pub way: Vec3,
    pub left: Vec3,
    pub right: Vec3,
    /// Held at the shoulder (the chest turns behind it).
    pub shouldered: bool,
}

/// One step of the spring.
pub fn spring(r: &RecoilRule, x: &mut f32, v: &mut f32) {
    let a = -r.stiffness * *x - 2.0 * r.damping * r.stiffness.sqrt() * *v;
    *v += a * STEP_S;
    *x += *v * STEP_S;
}

/// Everyone's recoil spring, a step on.
pub fn settle(world: &mut World) {
    let content = world.content.clone();
    let r = &content.people.recoil;
    for (_, p) in world.people.iter_mut() {
        let Recoil {
            climb,
            climb_v,
            side,
            side_v,
            back,
            back_v,
        } = &mut p.recoil;
        spring(r, climb, climb_v);
        spring(r, side, side_v);
        spring(r, back, back_v);
    }
}

/// The kick `person` takes from a shot whose gun recoils at `speed` (m/s),
/// the side it goes to by `roll` (-1 to 1); a handgun held out kicks by
/// the handgun's share, braced crouching tightens recoil, and moving or
/// bleeding destabilizes the shot.
pub fn kick(world: &mut World, person: PersonId, speed: f32, handgun: bool, roll: f32) {
    let content = world.content.clone();
    let r = &content.people.recoil;
    let max_hp = content.people.health.hp.max(1.0);
    let asm = items::in_hands(&world.items, person).and_then(|g| crate::weapon::assembly(world, g));
    let Some(p) = world.people.get_mut(person) else {
        return;
    };
    let crouched = p.drop > 0.15;
    let crouch = if crouched { 0.76 } else { 1.0 };
    let vel = p.velocity.length();
    let move_factor = 1.0 + 0.12 * vel.min(3.5);
    let hp_loss = ((0.65 - p.health.hp / max_hp) / 0.65).clamp(0.0, 1.0);
    let open_wounds = p.health.wounds.iter().filter(|w| !w.stopped).count() as f32;
    let hurt = 1.0 + 0.16 * (hp_loss + open_wounds * 0.25).clamp(0.0, 1.0);
    let grip = asm.map_or(1.0, |a| a.grip_recoil);
    let bipod = if asm.is_some_and(|a| a.has_bipod) && crouched && vel < 0.2 {
        0.60
    } else {
        1.0
    };
    let control = crouch * move_factor * hurt * grip * bipod * (1.0 + 0.65 * p.health.arms());
    let scale = speed * control * if handgun { r.handgun } else { 1.0 };
    p.recoil.climb_v += r.climb_per_mps * scale;
    p.recoil.side_v += r.climb_per_mps * r.side_share * roll * scale;
    p.recoil.back_v += r.back_per_mps * speed * crouch * bipod;
}

/// The aim's direction from `from` at a person's intent: its yaw (rad) and
/// pitch (rad, up), the sway, recoil and flinch laid on.
fn aim_angles(p: &Person, from: Vec3) -> (f32, f32) {
    let to = p.intent.aim - from.truncate();
    let near = to.length();
    let yaw = if near > NEAREST_M {
        to.to_angle()
    } else {
        p.facing
    };
    let pitch = p
        .intent
        .aim_z
        .map_or(0.0, |z| (p.at.z + z - from.z).atan2(near.max(NEAREST_M)));
    let flinch = if p.health.flinch_s > 0.0 {
        p.health.flinch
    } else {
        Vec2::ZERO
    };
    (
        yaw + p.sway.x + p.recoil.side + flinch.x,
        pitch + p.sway.y + p.recoil.climb + flinch.y,
    )
}

/// What the player's crosshair shows of a gun held: where a round leaving
/// now goes at the aimed distance, on the map (a climb up shown as a
/// climb away, as it reads from above: the height off the aim laid along
/// the bore), and how wide the rounds spread there (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reticle {
    pub point: Vec2,
    pub spread_m: f32,
}

/// The old cursor gesture: the last two metres blend into a resting
/// posture. A click uses the active pose immediately, not the idle one.
fn drawn_in(world: &World, person: PersonId, p: &Person) -> f32 {
    if world.player != Some(person) || crate::tasks::busy(world, person) {
        return 0.;
    }
    1.0 - seed::num::smoothstep(0.75, 2.0, p.intent.aim.distance(p.at.truncate()))
}

/// `person`'s reticle, if it holds a gun.
pub fn reticle(world: &World, person: PersonId) -> Option<Reticle> {
    let p = world.people.get(person)?;
    if !p.intent.trigger && drawn_in(world, person, p) > 0.0 {
        return None; // Leave the crosshair at the cursor while at rest.
    }
    let held = p.held?;
    let def = world
        .content
        .item(world.items.get(held.item)?.def)?
        .weapon()?;
    let way = Vec3::from(held.at.matrix3 * glam::Vec3A::X).normalize_or(Vec3::X);
    let flat = way.truncate();
    let run = flat.length().max(0.2);
    let along = flat / run;
    let reach = (p.intent.aim - held.muzzle.truncate()).length().max(0.5);
    let bore = held.muzzle + way / run * reach;
    let aimed = p.intent.aim_z.map_or(held.muzzle.z, |z| p.at.z + z);
    // The climb read as at least `CLIMB_READS_M` off, so it shows up close too.
    let climb = (bore.z - aimed) * (CLIMB_READS_M / reach).max(1.0);
    let point = bore.truncate() + along * climb;
    let flinch = if p.health.flinch_s > 0.0 {
        p.health.flinch.length()
    } else {
        0.0
    };
    let recoil = (p.recoil.climb.abs() + p.recoil.side.abs()) * RECOIL_OPENS;
    let rad = 2.0 * crate::body::walk::sway_amp(world, person, p)
        + def.precision_moa * MOA_RAD
        + recoil
        + flinch;
    Some(Reticle {
        point,
        spread_m: reach * rad,
    })
}

/// How much of the recoil's angle the crosshair opens by, and how far off
/// a climb always reads (m).
const CLIMB_READS_M: f32 = 9.0;
const RECOIL_OPENS: f32 = 0.7;
/// A minute of angle (rad).
const MOA_RAD: f32 = 0.000_290_9;

/// How much of `dist` (m) along `way` from `from` is free of the still
/// matter and doors: how far it reaches before it meets one.
fn free(world: &World, from: Vec3, way: Vec3, dist: f32) -> f32 {
    let doors: Vec<_> = world.doors.iter().map(|d| d.body).collect();
    let keep = |o: Owner| match o {
        Owner::Still => true,
        Owner::Body(b) => doors.contains(&b),
    };
    world
        .physics
        .scene()
        .walk_lazy((from, way, dist), keep)
        .next()
        .map_or(dist, |h| h.t_in.clamp(0.0, dist))
}

/// `person`'s held item posed as it stands (`stand`), if it holds a gun or
/// anything else that has a model.
pub fn pose(world: &World, person: PersonId, stand: &rig::Stand) -> Option<Posed> {
    // What is being taken into the hands is in them from the task's start,
    // on its way from where it is carried.
    let taking = || match crate::tasks::doing(world, person)?.task {
        crate::tasks::Task::Take(item) => Some(item),
        _ => None,
    };
    let item = items::in_hands(&world.items, person).or_else(taking)?;
    if crate::weapon::is_gun(world, item) {
        gun(world, person, item, stand)
    } else {
        in_hand(world, person, item, stand)
    }
}

/// A gun, posed: see the module's words.
fn gun(world: &World, person: PersonId, item: ItemId, stand: &rig::Stand) -> Option<Posed> {
    let p = world.people.get(person)?;
    let content = &world.content;
    let r = &content.people.rig;
    let model = content.model_of(world.items.get(item)?.def)?;
    let hold = crate::weapon::assembly(world, item)?.hold;
    let long = hold.stock.is_some();
    let eye = rig::eyes(r, stand);
    let face = Quat::from_rotation_z(stand.chest);
    let hip = rig::hips(r, stand);
    let upright = if long {
        let pocket = Vec3::new(POCKET_M.0, POCKET_M.1, 0.0);
        stand.at.truncate().extend(eye.z - CHEEK_M - hold.sight_m) + face * pocket
    } else {
        stand.at.truncate().extend(eye.z - 0.1) + face * Vec3::X * 0.05
    };
    let lean = Quat::from_axis_angle(
        face * Vec3::X,
        (stand.lean / (r.shoulder_m - r.hip_m).max(0.1))
            .clamp(-0.9, 0.9)
            .asin(),
    );
    let base = hip + lean * (upright - hip);
    let (aim, mut pitch) = aim_angles(p, base);
    let close = drawn_in(world, person, p);
    let rest = if p.intent.trigger { 0.0 } else { close };
    let lowered = crate::tasks::lowered(world, person);
    // The short model comes back to the chest. The long one turns
    // across the body too. Both hands follow the same animated frame.
    let yaw = aim + rest * if long { 0.60 } else { 0.0 };
    pitch -= lowered * LOWER_RAD + rest * if long { 0.52 } else { 0.14 };
    // The butt in the shoulder, or the grip out in the hands.
    let ahead = if long {
        hold.length_m * 0.5
    } else {
        HANDGUN_REACH_M - hold.grip.x
    };
    let draw = close * if long { 0.12 } else { 0.26 };
    let ahead = ahead - p.recoil.back - lowered * LOWER_IN_M - draw;
    let tip = hold.length_m * 0.5 + hold.tip_m;
    let reach = ahead + tip;
    // Drawn in along its line where the muzzle would be inside matter; a
    // wall too close for that (the body facing it) swings the muzzle down
    // out of it, as far as it must.
    let most = hold.length_m * DRAWN_MOST;
    let mut posed = (Quat::IDENTITY, Vec3::X, 0.0);
    for k in 0..=SWING_STEPS {
        let down = pitch - k as f32 * SWING_RAD;
        let rot = Quat::from_rotation_z(yaw) * Quat::from_rotation_y(-down);
        let way = rot * Vec3::X;
        let drawn = (reach + CLEAR_M - free(world, base, way, reach + CLEAR_M)).max(0.0);
        posed = (rot, way, drawn.min(most));
        if drawn <= most {
            break;
        }
    }
    let (rot, way, drawn) = posed;
    let middle = base + way * (ahead - drawn);
    // Drawn from or put away to where it is carried: a handgun's holster
    // on the right hip, a long gun's sling across the back, muzzle down.
    let away = crate::tasks::pose::stowed_share(world, person);
    let (rot, middle) = if away > 0.0 {
        let (at, down) = if long {
            (
                rig::shoulders(r, stand).0 + face * Vec3::new(-0.2, 0.0, -0.15),
                1.25,
            )
        } else {
            (hip + face * Vec3::new(0.0, -0.24, -0.08), 1.4)
        };
        let carried = face * Quat::from_rotation_y(down);
        let rot = rot.slerp(carried, away);
        let grip = (middle + rot * hold.grip).lerp(at, away);
        (rot, grip - rot * hold.grip)
    } else {
        (rot, middle)
    };
    let way = rot * Vec3::X;
    let muzzle = middle + way * tip;
    let grip = middle + rot * hold.grip;
    let support = middle + rot * hold.support;
    let (right, left) = crate::tasks::hand_places(world, person, stand, grip, support);
    // The support hand lets go of a gun on its way to where it is carried.
    let left = left.lerp(hip + face * Vec3::new(0.05, 0.22, -0.3), away);
    let at = Affine3A::from_rotation_translation(rot, grip);
    Some(Posed {
        held: Held {
            item,
            model,
            at,
            muzzle,
        },
        way,
        left,
        right,
        shouldered: long,
    })
}
/// Something that is not a gun, held in the right hand before the belly;
/// at a treatment, both hands at the wound: the right holding the item to
/// it, the left wrapping round (an arm's wound brought before the belly,
/// the other hand working on it).
fn in_hand(world: &World, person: PersonId, item: ItemId, stand: &rig::Stand) -> Option<Posed> {
    let content = &world.content;
    let model = content.model_of(world.items.get(item)?.def)?;
    let r = &content.people.rig;
    let face = Quat::from_rotation_z(stand.chest);
    let belly = rig::hips(r, stand) + face * Vec3::new(0.32, -0.12, 0.28);
    let mut right = belly;
    let mut left = belly + face * Vec3::new(0.02, 0.14, 0.02);
    // Winding up to throw: the hand drawn back and up behind the shoulder,
    // the other arm out ahead toward the mark.
    if let Some(s) = crate::tasks::pose::winding(world, person) {
        let (_, [shoulder_l, shoulder_r], chest) = rig::shoulders(r, stand);
        right = belly.lerp(shoulder_r + chest * Vec3::new(-0.3, -0.12, 0.12), s);
        left = left.lerp(shoulder_l + chest * Vec3::new(0.45, 0.1, -0.05), s);
    }
    if let (Some(part), Some(p)) = (
        crate::tasks::treat::treating(world, person),
        world.people.get(person),
    ) {
        let t = world.steps as f32 * STEP_S * WRAP_RAD_S;
        let wrap = face * Vec3::new(0.0, t.cos(), t.sin()) * WRAP_M;
        match part.limb() {
            Some(Part::UpperArmL) => left = belly + face * Vec3::new(-0.04, 0.1, 0.0),
            Some(Part::UpperArmR) => {
                right = belly + face * Vec3::new(0.0, -0.06, -0.04);
                left = right + face * Vec3::new(0.05, 0.08, 0.0) + wrap;
            }
            _ => {
                let at = p.rig.at(part) + face * Vec3::X * 0.12;
                right = at + face * Vec3::new(0.0, -0.06, 0.0);
                left = at + face * Vec3::new(0.0, 0.06, 0.0) + wrap;
            }
        }
        if part.limb() == Some(Part::UpperArmL) {
            right = left + face * Vec3::new(0.04, -0.06, 0.0) + wrap;
        }
    }
    let at = Affine3A::from_rotation_translation(face, right);
    let muzzle = right + face * Vec3::X * 0.1;
    Some(Posed {
        held: Held {
            item,
            model,
            at,
            muzzle,
        },
        way: face * Vec3::X,
        left,
        right,
        shouldered: false,
    })
}

/// How fast a hand wraps a dressing round (rad/s) and how wide (m).
const WRAP_RAD_S: f32 = 7.0;
const WRAP_M: f32 = 0.05;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn stance_and_movement_modulate_recoil_kick() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::Content::load(&data).unwrap());
        let still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let p = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);

        // Crouched stationary
        world.people.get_mut(p).unwrap().drop = 0.35;
        kick(&mut world, p, 2.0, false, 0.5);
        let crouch_climb = world.people.get(p).unwrap().recoil.climb_v;

        // Standing stationary
        let person = world.people.get_mut(p).unwrap();
        person.drop = 0.0;
        person.recoil = Recoil::default();
        kick(&mut world, p, 2.0, false, 0.5);
        let stand_climb = world.people.get(p).unwrap().recoil.climb_v;

        // Moving briskly
        let person = world.people.get_mut(p).unwrap();
        person.velocity = Vec2::new(3.0, 0.0);
        person.recoil = Recoil::default();
        kick(&mut world, p, 2.0, false, 0.5);
        let move_climb = world.people.get(p).unwrap().recoil.climb_v;

        assert!(crouch_climb < stand_climb, "{crouch_climb} vs {stand_climb}");
        assert!(stand_climb < move_climb, "{stand_climb} vs {move_climb}");
    }
}
