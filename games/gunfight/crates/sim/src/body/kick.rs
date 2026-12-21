//! The kick (`Act::Kick`, B): a task of the body (`crate::tasks`), the
//! leg drawn back, driven out ahead and brought back over `time_s`, the
//! gun held but not fired meanwhile. At the share `contact` of it the foot
//! is furthest out, `reach_m` ahead at `height_m` (or at `high_m` where
//! what stands there gives more easily: boards over a sill), and meets
//! what is there first, with the momentum and the energy of the mass
//! behind it at its speed:
//!
//! - a person: on its feet, it staggers (off balance for `stagger_s`, its
//!   aim thrown, its hands stopped, shoved back at `shove_mps` fading over
//!   the stagger); fallen, its ragdoll is driven by the kick's momentum;
//! - matter: the kick is left in it as a round's strike is
//!   (`crate::matter::Deposit`), over the voxels under the sole: a body
//!   (a door's leaf, debris) is driven by its momentum, and weak matter
//!   (drywall, boards, glass) takes the energy, a voxel knocked out once
//!   it has taken what knocks it out. A blow that gives each voxel less
//!   than `springs` of what knocks it out leaves nothing (the matter springs
//!   back: a kick does not wear down a brick wall).
//!
//! Either way it is heard (`Event::Kicked`); a kick at the air is not.

use glam::{Vec2, Vec3};
use serde::Deserialize;
use voxphys::Owner;

use super::{Condition, Part};
use crate::{event::Event, ids::PersonId, matter::Deposit, world::World};

/// `people.ron`'s `kick`.
#[derive(Debug, Clone, Deserialize)]
pub struct KickRule {
    /// How long a kick takes, drawn back, out and back (s), and the share
    /// of it at which the foot is furthest out.
    pub time_s: f32,
    pub contact: f32,
    /// How far ahead of the body's middle the foot reaches (m), how high
    /// over the feet (m) and how high at most (over a sill), and the
    /// sole's half breadth (m).
    pub reach_m: f32,
    pub height_m: f32,
    pub high_m: f32,
    pub sole_m: f32,
    /// The mass behind the foot (kg) and its speed as it lands (m/s).
    pub mass_kg: f32,
    pub speed_mps: f32,
    /// A person on its feet kicked: how long it is off balance (s), how
    /// far its aim is thrown (rad), how fast it is shoved back (m/s).
    pub stagger_s: f32,
    pub stagger_rad: f32,
    pub shove_mps: f32,
    /// The share of what knocks a voxel out a voxel must be given for the
    /// kick to leave anything in it.
    pub springs: f32,
    /// The share of its pace a body keeps while it kicks.
    pub pace: f32,
    /// How loud a kick is at 1 m (dB): on matter, and on a body.
    pub bang_db: f32,
    pub thud_db: f32,
}

impl KickRule {
    pub(crate) fn problem(&self) -> Option<String> {
        let above = [
            self.time_s,
            self.reach_m,
            self.height_m,
            self.high_m,
            self.sole_m,
            self.mass_kg,
            self.speed_mps,
            self.stagger_s,
        ];
        let shares = [self.contact, self.springs, self.pace];
        if above.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
            return Some("kick: every time, size and mass above 0".into());
        }
        if self.sole_m > 0.5 {
            return Some("kick: sole_m at most 0.5".into());
        }
        if shares.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Some("kick: contact, springs and pace from 0 to 1".into());
        }
        None
    }

    /// The kick's momentum (N·s) and energy (J).
    fn blow(&self) -> (f32, f32) {
        (
            self.mass_kg * self.speed_mps,
            0.5 * self.mass_kg * self.speed_mps * self.speed_mps,
        )
    }
}

/// Where `person`'s kicking foot meets what it meets, and that: a person
/// (and its part) or matter, nearest first along the kick.
enum Met {
    Person(PersonId, Part, Vec3),
    Matter(Owner, Vec3, voxphys::matter::MaterialId),
}

/// The foot of `person`'s kick goes out now: what it meets first takes the
/// blow.
pub fn land(world: &mut World, person: PersonId) {
    let rule = world.content.people.kick.clone();
    let Some(p) = world.people.get(person) else {
        return;
    };
    let way = Vec2::from_angle(p.facing);
    let at = p.at.truncate();
    let Some(met) = first_met(world, person, (at, way), &rule) else {
        return;
    };
    let (momentum, energy) = rule.blow();
    let push = way.extend(0.0) * momentum;
    match met {
        Met::Person(other, part, point) => {
            let Some(o) = world.people.get_mut(other) else {
                return;
            };
            if o.condition() == Condition::Up {
                // Off balance, its aim thrown away from the side kicked.
                let side = (point.truncate() - o.at.truncate()).perp_dot(way).signum();
                o.health.flinch_s = rule.stagger_s;
                o.health.flinch = Vec2::new(side, 0.5) * rule.stagger_rad;
                o.health.push = Some((part, push));
                o.health.hit_at = Some(world.steps);
                o.shove = way * rule.shove_mps;
            } else if let Some(body) = o
                .ragdoll
                .as_ref()
                .and_then(|r| r.bodies.get(part.index()).copied())
            {
                world.physics.impulse(body, push, point);
            }
            world.events.push(Event::Kicked {
                by: person,
                at: point,
                on: Some(other),
                material: None,
            });
        }
        Met::Matter(owner, point, material) => {
            let voxels = crate::matter::within(&world.physics, owner, point, rule.sole_m);
            let voxel_m = world
                .physics
                .object(owner)
                .map_or(crate::map::VOXEL_M, |o| o.voxel_m());
            let need = world.physics.knocks_at(material, voxel_m);
            let each = energy / voxels.len().max(1) as f32;
            let left = if each >= need * rule.springs {
                energy
            } else {
                0.0
            };
            let crater_m = world
                .content
                .material(world.physics.materials(), material)
                .map_or(0.0, |m| m.crater_m);
            let share = 1.0 / voxels.len().max(1) as f32;
            world.strain.pending.push(Deposit {
                owner,
                voxels: voxels.into_iter().map(|v| (v, share)).collect(),
                energy_j: left,
                entry: point,
                exit: None,
                crater_m: if left > 0.0 { crater_m } else { 0.0 },
                spall_m: 0.0,
                momentum: push,
            });
            if let Owner::Body(body) = owner {
                crate::doors::kick_door(world, person, body, push.truncate());
            }
            world.events.push(Event::Kicked {
                by: person,
                at: point,
                on: None,
                material: Some(material),
            });
        }
    }
}

/// Where `person`'s kick would meet something now, if it meets anything
/// within its reach: what the kicking foot is driven at.
pub fn mark(world: &World, person: PersonId) -> Option<Vec3> {
    let rule = &world.content.people.kick;
    let p = world.people.get(person)?;
    match first_met(
        world,
        person,
        (p.at.truncate(), Vec2::from_angle(p.facing)),
        rule,
    )? {
        Met::Person(_, _, point) | Met::Matter(_, point, _) => Some(point),
    }
}

/// What `person`'s kick from `at` along `way` meets first within its
/// reach: someone's part near the foot's line (on its feet or lying), or
/// matter: at the kick's height, or at its highest where what stands
/// there gives more easily (boards or a pane's shards over a brick sill).
fn first_met(
    world: &World,
    person: PersonId,
    (at, way): (Vec2, Vec2),
    rule: &KickRule,
) -> Option<Met> {
    let p = world.people.get(person)?;
    let reach = rule.reach_m + rule.sole_m;
    let foot_z = p.at.z + rule.height_m;
    let rig = &world.content.people.rig;
    // A part within the sole's breadth (and its own) of the foot's line,
    // no higher than a kick reaches: how far along, whose and which.
    let person_met = world
        .people
        .iter()
        .filter(|(id, o)| *id != person && o.at.truncate().distance(at) < reach + 1.5)
        .flat_map(|(id, o)| {
            super::rig::Part::ALL.iter().filter_map(move |&part| {
                let c = o.rig.at(part);
                let off = c.truncate() - at;
                let along = off.dot(way);
                let across = off.perp_dot(way).abs();
                let r = part.capsule(rig).radius_m;
                (along > 0.0 && along < reach && across < r + rule.sole_m && c.z < foot_z + 0.3)
                    .then_some((along, id, part, c))
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let probe = |z: f32| {
        let from = at.extend(p.at.z + z);
        let h = world
            .physics
            .scene()
            .walk_lazy((from, way.extend(0.0), reach), |_| true)
            .next()?;
        let t = h.t_in.max(0.0);
        Some((t, h.owner, from + way.extend(0.0) * t, h.matter.material))
    };
    let gives = |m: voxphys::matter::MaterialId| world.physics.knocks_at(m, crate::map::VOXEL_M);
    let matter_met = match (probe(rule.height_m), probe(rule.high_m)) {
        (Some(low), Some(high)) if gives(high.3) < gives(low.3) => Some(high),
        (Some(low), _) => Some(low),
        (None, high) => high,
    };
    match (person_met, matter_met) {
        (Some((a, id, part, c)), Some((t, ..))) if a <= t => Some(Met::Person(id, part, c)),
        (Some((_, id, part, c)), None) => Some(Met::Person(id, part, c)),
        (_, Some((_, owner, point, material))) => Some(Met::Matter(owner, point, material)),
        (None, None) => None,
    }
}
