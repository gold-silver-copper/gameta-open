//! A person's health as the game's rules have it (`people.ron`): hit
//! points, wounds that bleed until treated, down and dead at thresholds.
//! A round that reaches a person is taken here: the zone it struck, what
//! armour stops of it, the damage, the wound it opens and the flinch.

use glam::{IVec3, Vec2, Vec3};
use voxphys::Owner;

use crate::{
    body::rig::Part,
    content::people::{Threat, ZoneRule},
    ids::{ItemId, PersonId},
    world::World,
};

/// A wound: where, how fast it bleeds (hp/s), and whether it was stopped.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wound {
    pub part: Part,
    pub bleed_hp_s: f32,
    pub stopped: bool,
}

/// What killed someone, as the death page says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Death {
    /// A hit took what was left.
    Hit,
    /// It bled out.
    Blood,
}

/// A person's health.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Health {
    pub hp: f32,
    #[serde(default)]
    pub injury: super::injury::Injury,
    pub wounds: Vec<Wound>,
    /// The damage each zone part has taken (hp, by `Part::index`), for the
    /// screen.
    pub taken: [f32; crate::body::rig::PARTS],
    /// How long its flinch still lasts (s), and how far it threw the aim
    /// (rad: across, up).
    pub flinch_s: f32,
    /// The last hit's part and its momentum (N·s): the push a body falls with.
    pub push: Option<(Part, glam::Vec3)>,
    pub flinch: Vec2,
    /// The step it was last hit in (a hit stops what the hands are at).
    pub hit_at: Option<u64>,
    pub down: bool,
    pub dead: Option<Death>,
    /// Whether its death has been told (`Event::Died`).
    pub told_dead: bool,
}

impl Health {
    pub fn new(hp: f32) -> Self {
        Self {
            hp,
            ..Self::default()
        }
    }

    pub fn alive(&self) -> bool {
        self.dead.is_none()
    }

    /// Still in control, but too weak to stand.
    pub fn crawling(&self, down_hp: f32) -> bool {
        self.alive() && !self.down && self.hp > 0.0 && self.hp <= down_hp
    }

    /// An impaired supporting leg cannot launch a sprint or vault.
    pub fn lame(&self) -> bool {
        self.legs().into_iter().any(|leg| leg >= 0.7)
    }

    /// How fast it bleeds, all open wounds together (hp/s).
    pub fn bleed_hp_s(&self) -> f32 {
        self.wounds
            .iter()
            .filter(|w| !w.stopped)
            .fold(0.0, |total, w| total + w.bleed_hp_s)
    }

    /// The worst wound still open, if any.
    pub fn worst(&self) -> Option<Wound> {
        self.wounds
            .iter()
            .filter(|w| !w.stopped)
            .copied()
            .max_by(|a, b| a.bleed_hp_s.total_cmp(&b.bleed_hp_s))
    }
}

/// A round's hit on a person, as the rounds stage reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub by: Option<PersonId>,
    pub part: Part,
    /// Its damage before the zone and armour (hp).
    pub damage: f32,
    pub threat: Threat,
    /// The side of the body it came from: the way it was going, as the
    /// person faces (its +x forward).
    pub local_way: Vec2,
}

/// The armour `person` has over `part` facing the hit, in the order it
/// meets it (a plate before a vest), each with the rule for its kind.
fn armour_over(world: &World, person: PersonId, hit: &Hit) -> Vec<ItemId> {
    use crate::{
        content::items::{ArmorKind, Facing},
        items::{Place, Wear},
    };
    let front = hit.local_way.x < 0.0;
    let faces = |facing: Facing| match facing {
        Facing::Front => front,
        Facing::Back => !front,
        Facing::Left | Facing::Right => true,
    };
    let torso = matches!(hit.part, Part::Torso | Part::Pelvis);
    let mut out: Vec<(u8, ItemId)> = Vec::new();
    for (id, item) in world.items.iter() {
        let Some(def) = world.content.item(item.def) else {
            continue;
        };
        let Some(a) = def.armor() else { continue };
        let dressed = item.place == Place::worn(person, Wear::Dressed);
        let head = hit.part == Part::Head;
        let facing = || a.faces.iter().any(|f| faces(*f));
        let order = match (a.kind, item.place) {
            (ArmorKind::Helmet, _) if dressed && head => 0,
            (ArmorKind::Mask, _) if dressed && head && facing() => 0,
            (ArmorKind::Soft, _) if dressed && torso && facing() => 2,
            (ArmorKind::Insert, Place::Mounted { parent, slot }) if hit.part == Part::Torso => {
                // A plate in a carrier worn, in a slot facing the hit.
                let carrier = world.items.get(parent);
                let on_person =
                    carrier.is_some_and(|c| c.place == Place::worn(person, Wear::Dressed));
                let facing = carrier
                    .and_then(|c| world.content.item(c.def))
                    .and_then(|d| d.armor())
                    .and_then(|c| c.insert_slots.get(usize::from(slot)))
                    .is_some_and(|s| faces(s.facing));
                if !(on_person && facing) {
                    continue;
                }
                1
            }
            _ => continue,
        };
        out.push((order, id));
    }
    out.sort_by_key(|(o, _)| *o);
    out.into_iter().map(|(_, id)| id).collect()
}

/// `hit` taken by `person`: armour first (each piece stops it or lets it
/// through reduced; a piece that met it is worn by it), then the zone's
/// damage, the wound, the flinch. The armour that stopped the round, if any.
pub fn take(world: &mut World, person: PersonId, hit: Hit, roll: Vec2) -> Option<ItemId> {
    let content = world.content.clone();
    let rules = &content.people;
    let mut damage = hit.damage;
    let mut stopped_by = None;
    for piece in armour_over(world, person, &hit) {
        let Some(item) = world.items.get_mut(piece) else {
            continue;
        };
        let Some(def) = content.item(item.def).and_then(|d| d.armor()) else {
            continue;
        };
        let Some(rule) = def.class.as_ref().and_then(|c| rules.armour.get(c)) else {
            continue;
        };
        let holds = item.wear < rule.hits;
        item.wear = item.wear.saturating_add(1);
        if holds && hit.threat <= rule.stops {
            damage *= rule.blunt;
            stopped_by = Some(piece);
            break;
        }
        damage *= rule.through;
    }
    let zone = rules
        .zones
        .get(&hit.part.zone())
        .copied()
        .unwrap_or(ZoneRule {
            damage: 1.0,
            bleed: 0.0,
        });
    let mercy = if world.player == Some(person) {
        rules.health.player_takes
    } else {
        1.0
    };
    let damage = damage * zone.damage * mercy;
    let Some(p) = world.people.get_mut(person) else {
        return stopped_by;
    };
    p.health.hp -= damage;
    p.health.injury.hit(hit.part, damage, stopped_by.is_none());
    if let Some(slot) = p.health.taken.get_mut(hit.part.index()) {
        *slot += damage;
    }
    if stopped_by.is_none() {
        let bleed = (damage * zone.bleed).min(rules.health.wound_most_hp_s);
        if bleed > 0.0 {
            p.health.wounds.push(Wound {
                part: hit.part,
                bleed_hp_s: bleed,
                stopped: false,
            });
        }
    }
    let f = &rules.flinch;
    let throw = roll * f.aim_rad;
    p.health.flinch_s = f.s;
    p.health.flinch = throw;
    p.health.hit_at = Some(world.steps);
    stopped_by
}

/// Cast a short exit cone and a falling fan. Each drop sticks to the first
/// surface it reaches, in the owner's local coordinates (including moving doors).
pub fn splatter_wound(world: &mut World, point: Vec3, way: Vec3, damage: f32) {
    let Some(blood) = world.content.materials.id("blood") else {
        return;
    };
    let flat = way.truncate().normalize_or(Vec2::X);
    let side = flat.perp();
    let salt = seed::mix(
        world.steps,
        (point.x.to_bits() as u64).wrapping_mul(0x9e37_79b1) ^ u64::from(point.y.to_bits()),
    );
    let drops = if damage >= 45.0 { 7u64 } else { 4u64 };
    let mut cast = |delta: Vec3| {
        let Some(dir) = delta.try_normalize() else { return };
        let hit = world.physics.scene().walk_lazy((point, dir, delta.length()), |_| true).next();
        if let Some(hit) = hit
            && let Some(object) = world.physics.object_mut(hit.owner)
        {
            object.lay_coat(hit.voxel, blood, 0.025);
        }
    };
    cast(way.normalize_or(Vec3::X) * 2.4);
    for k in 0..drops {
        let h1 = seed::mix(salt, k * 7919 + 1);
        let h2 = seed::mix(salt, k * 104_729 + 3);
        let along = if k == 0 { 0.08 } else { 0.18 + seed::unit(h1) * 1.15 };
        let across = (seed::unit(h2) - 0.5) * 0.55;
        cast((flat * along + side * across).extend(-point.z - 0.01));
        let rise = (seed::unit(h1) - 0.6) * 0.48;
        cast(way * 2.4 + (side * across).extend(rise));
    }
}

/// Everyone's bleeding and flinch, a step on; down and dead as their hit
/// points say.
pub fn tick(world: &mut World, step_s: f32) {
    let content = world.content.clone();
    let h = &content.people.health;
    let mut drags = Vec::new();
    let mut drips: Vec<(Vec2, u64)> = Vec::new();
    let mut pools: Vec<(Vec2, u64)> = Vec::new();
    for (slot, (id, p)) in world.people.iter_mut().enumerate() {
        if p.health.flinch_s > 0.0 {
            p.health.flinch_s = (p.health.flinch_s - step_s).max(0.0);
        }
        if p.health.dead.is_some() {
            continue;
        }
        let mut bleed = p.health.bleed_hp_s();
        if p.health.down {
            bleed = bleed.max(h.down_bleed_hp_s);
        }
        let lost = (bleed * step_s).min(p.health.hp.max(0.0));
        p.health.hp -= lost;
        if lost > 0.0 {
            p.health.injury.bleed(lost);
        } else if p.health.hp > 0.0 {
            p.health.injury.recover(step_s);
        }
        // A combatant can still drag themselves clear. In terminal shock
        // hostiles lose consciousness; the player retains the last word.
        if p.health.crawling(h.down_hp)
            && (world.player == Some(id)
                || (p.health.hp > h.down_hp * 0.1 && world.bots.mind(id).is_some()))
        {
            // Dressings stop blood loss, not damage. Once stable, regain
            // just enough strength to stand, never a full heal.
            if bleed == 0.0 {
                p.health.hp = (p.health.hp + 2.0 * step_s).min(h.down_hp + 1.0);
            }
        } else if p.health.hp <= h.down_hp {
            p.health.down = true;
        }
        if p.health.hp <= 0.0 {
            p.health.hp = 0.0;
            // A hit this very step took it; else it bled out.
            let hit = p.health.hit_at == Some(world.steps);
            p.health.dead = Some(if hit { Death::Hit } else { Death::Blood });
            pools.push((p.at.truncate(), slot as u64));
        } else if bleed > 0.0 {
            let moving = p.velocity.length_squared() > 0.04;
            let cadence = match (moving, bleed >= 2.5) {
                (true, true) => 4,
                (true, false) => 7,
                (false, true) => 10,
                (false, false) => 20,
            };
            if p.health.crawling(h.down_hp)
                && p.drop > content.people.rig.crouch_m && world.steps.is_multiple_of(3)
            {
                // Follow the posed body, including its roll and turns, not the cursor.
                drags.push([Part::Torso, Part::Pelvis, Part::ForearmL, Part::ForearmR]
                    .map(|part| p.rig.at(part).truncate()));
            }
            if (world.steps + (slot as u64).wrapping_mul(7)).is_multiple_of(cadence) {
                drips.push((p.at.truncate(), slot as u64));
            }
        }
    }
    if drags.is_empty() && drips.is_empty() && pools.is_empty() {
        return;
    }
    let Some(blood) = world.content.materials.id("blood") else {
        return;
    };
    let Some(still) = world.physics.object_mut(Owner::Still) else {
        return;
    };
    // A stationary bleed can last for minutes. Saturate each voxel rather
    // than recording the same edit and rebuilding the ground every drip.
    let paint = |still: &mut voxphys::matter::Object, v: IVec3, kg: f32| {
        let laid = still.coat(v).and_then(|c| c.laid)
            .filter(|(m, _)| *m == blood).map_or(0.0, |(_, mass)| mass);
        if laid < kg {
            still.lay_coat(v, blood, kg - laid);
        }
    };
    for [chest, hips, left, right] in drags {
        // The chest leaves a solid swath with torn edges, the arms thin streaks.
        // Don't recoat saturated pixels: each edit invalidates ground paint.
        for (at, radius) in [(chest, 4), (hips, 3), (left, 1), (right, 1)] {
            let centre = still.voxel_at(at.extend(-0.01));
            for y in -radius..=radius {
                for x in -radius..=radius {
                    let v = IVec3::new(centre.x + x, centre.y + y, -1);
                    let d2 = x * x + y * y;
                    if d2 > radius * radius {
                        continue;
                    }
                    let salt = (v.x as u64).rotate_left(32) ^ v.y as u64;
                    if d2 <= (radius - 1).pow(2) || seed::unit(seed::mix(salt, 17)) < 0.48 {
                        paint(still, v, 0.001);
                    }
                }
            }
        }
    }
    for (at, tag) in drips {
        let h1 = seed::mix(world.steps, tag ^ 0x6100_0001);
        let h2 = seed::mix(world.steps, tag ^ 0x6100_0002);
        let jitter = Vec2::new(seed::unit(h1) - 0.5, seed::unit(h2) - 0.5) * 0.22;
        let p = at + jitter;
        let v = still.voxel_at(Vec3::new(p.x, p.y, -0.01));
        let drop = IVec3::new(v.x, v.y, -1);
        paint(still, drop, 0.012);
        world.bots.mark_blood(p, world.steps);
        // A ragged bead rather than a single almost invisible floor pixel.
        let side = if h1 & 1 == 0 { IVec3::X } else { -IVec3::X };
        paint(still, drop + side, 0.002);
        if h2 & 1 == 0 {
            paint(still, drop + IVec3::Y, 0.001);
        }
    }
    for (at, tag) in pools {
        for k in 0..10u64 {
            let h1 = seed::mix(world.steps ^ tag, k * 7919 + 5);
            let h2 = seed::mix(world.steps ^ tag, k * 104_729 + 9);
            let ang = seed::unit(h1) * std::f32::consts::TAU;
            let r = seed::unit(h2).sqrt() * 0.28;
            let p = at + Vec2::new(ang.cos(), ang.sin()) * r;
            let v = still.voxel_at(Vec3::new(p.x, p.y, -0.01));
            still.lay_coat(IVec3::new(v.x, v.y, -1), blood, 0.03);
        }
    }
}

/// One piece of armour `person` wears, as the screen says it: its short name,
/// and how many more hits it stops (0: worn through).
pub fn armour_left(world: &World, person: PersonId) -> Vec<(String, u32)> {
    use crate::items::{Place, Wear};
    let content = &world.content;
    let mut out = Vec::new();
    for (_, item) in world.items.iter() {
        let Some(def) = content.item(item.def) else {
            continue;
        };
        let Some(a) = def.armor() else { continue };
        // Worn itself, or a plate in a carrier that is.
        let on = match item.place {
            Place::Mounted { parent, .. } => world.items.get(parent).map(|c| c.place),
            place => Some(place),
        };
        if on != Some(Place::worn(person, Wear::Dressed)) {
            continue;
        }
        let Some(rule) = a.class.as_ref().and_then(|c| content.people.armour.get(c)) else {
            continue;
        };
        out.push((def.short(), rule.hits.saturating_sub(item.wear)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use voxphys::Physics;
    use voxphys::matter::{Object, Voxel};

    fn slab() -> World {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let mut still = Object::new(crate::map::VOXEL_M);
        let concrete = content.materials.id("concrete").expect("concrete");
        // Floor slab at z = -1 covering x in -2..6 m, y in -2..2 m.
        for x in -32..=96 {
            for y in -32..=32 {
                still.set(IVec3::new(x, y, -1), Some(Voxel::new(concrete, 0)));
            }
        }
        // Wall at x = 24 (0.75 m east), z in 0..=64 (2.0 m tall).
        for y in -16..=16 {
            for z in 0..=64 {
                still.set(IVec3::new(24, y, z), Some(Voxel::new(concrete, 0)));
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        World::new(content, physics)
    }

    #[test]
    fn sustained_bleeding_does_not_accumulate_ground_updates_forever() {
        let mut world = slab();
        let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        world.people.get_mut(who).unwrap().health.wounds.push(Wound {
            part: Part::HandL, bleed_hp_s: 0.01, stopped: false,
        });
        for step in 0..60 * u64::from(crate::STEPS_PER_S) * 30 {
            world.steps = step;
            tick(&mut world, crate::STEP_S);
        }
        let still = world.physics.object(Owner::Still).unwrap();
        let stained = still.coats().len() as u64;
        assert!(stained > 0);
        // Each distinct pixel only gains material as larger beads reach it.
        assert!(still.coat_stamp() <= stained * 3);
        assert!(world.people.get(who).unwrap().health.worst().is_some());
    }

    #[test]
    fn a_crawl_drags_blood_in_a_continuous_swath_until_treated() {
        let mut world = slab();
        let who = crate::body::spawn(&mut world, Vec3::X * 1.6, 0.0);
        world.player = Some(who);
        let p = world.people.get_mut(who).unwrap();
        p.health.hp = world.content.people.health.down_hp * 0.7;
        p.health.wounds.push(Wound { part: Part::Torso, bleed_hp_s: 0.5, stopped: false });
        p.intent.walk = Vec2::X;
        p.intent.aim = Vec2::X * 5.0;
        let start = p.at.x;
        let mut stalled = false;
        let mut pulled = false;
        let mut path = Vec::new();
        for _ in 0..180 {
            world.step();
            let p = world.me().unwrap();
            if world.steps > 20 {
                stalled |= p.velocity.length() < 0.05;
                pulled |= p.velocity.x > 0.3;
                path.push(p.rig.at(Part::Torso));
            }
        }
        let distance = world.me().unwrap().at.x - start;
        assert!(stalled && pulled && (0.2..1.0).contains(&distance));
        let blood = world.content.materials.id("blood").unwrap();
        let floor = world.physics.object(Owner::Still).unwrap();
        for at in path {
            let v = floor.voxel_at(at.with_z(-0.01));
            for dy in -1..=1 {
                let coat = floor.coat(v + IVec3::Y * dy);
                assert!(coat.and_then(|c| c.laid).is_some_and(|(m, _)| m == blood));
            }
        }
        let before = floor.coat_stamp();
        for wound in &mut world.people.get_mut(who).unwrap().health.wounds {
            wound.stopped = true;
        }
        for _ in 0..60 {
            world.step();
        }
        assert_eq!(world.physics.object(Owner::Still).unwrap().coat_stamp(), before);
    }

    #[test]
    fn wound_splatter_and_bleed_trails_coat_floor_and_exit_wall() {
        let mut world = slab();
        let blood = world.content.materials.id("blood").expect("blood");
        splatter_wound(&mut world, Vec3::new(0.4, 0.0, 1.1), Vec3::X, 55.0);
        let coats = world.physics.object(Owner::Still).unwrap().coats();
        assert!(
            coats.iter().any(|(v, c)| v.z == -1 && c.laid.is_some_and(|(m, _)| m == blood)),
            "gunshot splatter coats ground slab"
        );
        assert!(
            coats.iter().any(|(v, c)| v.z >= 0 && c.laid.is_some_and(|(m, _)| m == blood)),
            "gunshot splatter coats exit-side wall"
        );

        // Bleeding person leaves ground trail drops while moving across steps.
        let before_count = coats.len();
        let who = crate::body::spawn(&mut world, Vec3::new(2.0, 0.0, 0.0), 0.0);
        if let Some(p) = world.people.get_mut(who) {
            p.velocity = Vec2::new(1.2, 0.0);
            p.health.wounds.push(Wound {
                part: Part::Torso,
                bleed_hp_s: 3.0,
                stopped: false,
            });
        }
        for step in 1..=40u64 {
            world.steps = step;
            if let Some(p) = world.people.get_mut(who) {
                p.at.x = 2.0 + step as f32 * 0.05;
            }
            tick(&mut world, crate::STEP_S);
        }
        let after_count = world.physics.object(Owner::Still).unwrap().coats().len();
        assert!(
            after_count > before_count,
            "bleeding moving person leaves blood trail drops on ground"
        );
    }
}
