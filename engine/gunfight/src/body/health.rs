//! A person's health as the game's rules have it (`people.ron`): hit
//! points, wounds that bleed until treated, down and dead at thresholds.
//! A round that reaches a person is taken here: the zone it struck, what
//! armour stops of it, the damage, the wound it opens and the flinch.

use glam::Vec2;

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

    /// How fast it bleeds, all open wounds together (hp/s).
    pub fn bleed_hp_s(&self) -> f32 {
        self.wounds
            .iter()
            .filter(|w| !w.stopped)
            .map(|w| w.bleed_hp_s)
            .sum()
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

/// Everyone's bleeding and flinch, a step on; down and dead as their hit
/// points say.
pub fn tick(world: &mut World, step_s: f32) {
    let content = world.content.clone();
    let h = &content.people.health;
    for (_, p) in world.people.iter_mut() {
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
        p.health.hp -= bleed * step_s;
        if p.health.hp <= h.down_hp {
            p.health.down = true;
        }
        if p.health.hp <= 0.0 {
            p.health.hp = 0.0;
            // A hit this very step took it; else it bled out.
            let hit = p.health.hit_at == Some(world.steps);
            p.health.dead = Some(if hit { Death::Hit } else { Death::Blood });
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
