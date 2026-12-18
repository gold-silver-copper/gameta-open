//! Treatment, with the medical item in the hands while its key is held:
//! each `use_time_s` the item stops one wound, the worst still open
//! (gauze), or every wound of the limb that bleeds worst (a tourniquet,
//! which stays tied there). After bleeding stops, each further use of a
//! medkit treats one injury. Gauze is used up a share at a time; used up,
//! it is gone. Let go once it has worked, the item goes back to its pouch
//! and the gun comes back to the hands.

use super::{Doing, Task, WEAPON_SLOTS};
use crate::{
    body::Part,
    content::items::{MedicalDef, Treatment},
    ids::{ItemId, PersonId},
    items::{self, Place, Wear},
    world::World,
};

/// A bot treats itself when it bleeds faster than this (hp/s).
pub const WORTH_HP_S: f32 = 0.3;

/// The medical item in `person`'s hands and what it does.
fn in_hand(world: &World, person: PersonId) -> Option<(ItemId, MedicalDef)> {
    let item = items::in_hands(&world.items, person)?;
    let def = world
        .content
        .item(world.items.get(item).filter(|i| i.left > 0.0)?.def)?
        .medical()?
        .clone();
    Some((item, def))
}

/// The wound `treatment` would work on, if it has one: the worst open, of a
/// limb for a tourniquet.
fn needs(world: &World, person: PersonId, treatment: Treatment) -> Option<Part> {
    let p = world.people.get(person)?;
    p.health.wounds.iter()
        .filter(|w| !w.stopped && (treatment != Treatment::Tourniquet || w.part.limb().is_some()))
        .max_by(|a, b| a.bleed_hp_s.total_cmp(&b.bleed_hp_s))
        .map(|w| w.part)
        .or_else(|| match treatment {
            Treatment::Medkit => p.health.needs_care(),
            _ => None,
        })
}

pub(super) fn usable_in_hand(world: &World, person: PersonId) -> bool {
    in_hand(world, person).is_some_and(|(_, m)| needs(world, person, m.treatment).is_some())
}

/// The part `person` is treating now, if it is at a treatment.
pub fn treating(world: &World, person: PersonId) -> Option<Part> {
    super::doing(world, person).filter(|d| d.task == Task::Treat)?;
    let (_, medical) = in_hand(world, person)?;
    needs(world, person, medical.treatment)
}

/// With a medical item in hand and the hands free: its key held begins the
/// treatment; let go after it has worked, the item put away and the gun
/// taken back.
pub(super) fn follow(world: &mut World, person: PersonId, use_held: bool) {
    let Some((item, medical)) = in_hand(world, person) else {
        return;
    };
    if super::busy(world, person) {
        return;
    }
    let worked = world.items.get(item).is_some_and(|i| i.left < 100.0);
    let wanted = needs(world, person, medical.treatment).is_some();
    let k = world.hands.get_mut(person);
    if use_held && wanted {
        k.next.push(Task::Treat);
    } else if !use_held && worked {
        k.next.push(Task::PutAway);
        super::rearm(world, person);
    }
}

/// A step of the treatment, while the key is held. Whether it is over.
pub(super) fn work(world: &mut World, person: PersonId, use_held: bool, d: &mut Doing) -> bool {
    let Some((item, medical)) = in_hand(world, person).filter(|_| use_held) else {
        return true;
    };
    let Some(part) = needs(world, person, medical.treatment) else {
        return true;
    };
    let sound = if medical.treatment == Treatment::Tourniquet {
        crate::event::Handling::Tourniquet
    } else {
        crate::event::Handling::Bandage
    };
    if d.done == 0 {
        d.done = 1;
        super::handled(world, person, sound);
    }
    if d.elapsed_s < medical.use_time_s {
        return false;
    }
    d.elapsed_s = 0.0;
    d.done = 0;
    stop(world, person, part, medical.treatment);
    super::handled(world, person, sound);
    match (medical.treatment, medical.pool) {
        (Treatment::Tourniquet, _) => {
            items::put(
                &mut world.items,
                item,
                Place::worn(person, Wear::Tied(part.limb().unwrap_or(part))),
            );
            super::rearm(world, person);
            true
        }
        (_, pool) => {
            // Three seconds of gauze, or the whole single-use item.
            let used = pool.map_or(100.0, |p| p.percent_per_s * 3.0);
            let gone = world.items.get_mut(item).is_some_and(|i| {
                i.left -= used;
                i.left <= 0.0
            });
            if gone {
                world.items.remove(item);
                super::rearm(world, person);
                true
            } else {
                false
            }
        }
    }
}

/// The wound at `part` stopped (a tourniquet: every wound of its limb).
fn stop(world: &mut World, person: PersonId, part: Part, treatment: Treatment) {
    let Some(p) = world.people.get_mut(person) else {
        return;
    };
    let limb = part.limb();
    let wounds = p.health.wounds.iter_mut().filter(|w| !w.stopped);
    if treatment == Treatment::Tourniquet {
        for w in wounds.filter(|w| w.part.limb() == limb) {
            w.stopped = true;
            p.health.injury.stabilize(w.part);
        }
    } else if let Some(w) = wounds
        .filter(|w| w.part == part)
        .max_by(|a, b| a.bleed_hp_s.total_cmp(&b.bleed_hp_s))
    {
        w.stopped = true;
        if treatment == Treatment::Hemostatic {
            p.health.injury.stabilize(part);
        }
    } else if treatment == Treatment::Medkit {
        p.health.injury.treat(part);
    }
}

/// The quick key (4 to 10) of a medical kind `person` has stowed, if any.
pub fn key_for(world: &World, person: PersonId) -> Option<u8> {
    let kept = world.hands.get(person)?;
    let medical = |d| {
        world.content.item(d).and_then(|d| d.medical())
            .is_some_and(|m| needs(world, person, m.treatment).is_some())
    };
    let has = |d| items::first_stowed(&world.items, person, d).is_some();
    let n = kept
        .quick
        .iter()
        .position(|q| q.is_some_and(|d| medical(d) && has(d)))?;
    u8::try_from(n + WEAPON_SLOTS + 1).ok()
}
