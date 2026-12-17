//! One-way travel between outbreaks. Build the next settlement separately:
//! nothing in the departure world changes if generation or transfer fails.

use std::collections::BTreeMap;

use glam::Vec2;

use crate::{
    ItemId, PersonId, World,
    items::{self, Place},
    needs::Needs,
    residents, tasks,
};

pub(super) const REACH: f32 = 2.5;

pub struct Road {
    pub at: Vec2,
    pub near: bool,
    pub destination: &'static str,
    pub detour_hours: u32,
    pub arrival: u64,
    needs: Needs,
    districts: u32,
}

impl Road {
    pub fn feelings(&self) -> Vec<&'static str> {
        self.needs.feelings()
    }
}

fn onward(streets: usize) -> Option<(&'static str, u32)> {
    match streets {
        1 => Some(("block", 2)),
        2 | 3 => Some(("town", 4)),
        4 => Some(("new region", 1)),
        _ => None,
    }
}

/// Opposite this life's entrance (southeast on the first visit to a
/// two-row town). HUD and crossing use the same radius.
pub fn road(world: &World) -> Option<Road> {
    if !residents::outbreak(world) || world.run.ended.is_some() || !world.up(world.player?) {
        return None;
    }
    let (destination, districts) = onward(world.settlement.places.len() / 7)?;
    let life = world.settlement.lives.len().checked_sub(1)?;
    let at = -super::entrance(world.settlement.arrival, life);
    let traveller = world.me()?;
    // Leaving any pursuit behind means going the long way round. Each
    // pair still up adds another hour to the route around the settlement.
    let detour_hours = match residents::remaining(world) {
        0 => 0,
        left => 6 + (left as u32).div_ceil(2),
    };
    let (needs, elapsed) = traveller.needs.after_detour(detour_hours);
    let arrival = world.steps.checked_add(elapsed)?;
    Some(Road {
        at,
        near: traveller.at.truncate().distance(at) <= REACH,
        detour_hours,
        arrival,
        needs,
        destination,
        districts,
    })
}

/// Keep the campaign seed (the save's identity and weather), but draw the
/// next map from the instant of departure. Reloading at the crossing gives
/// the same route. Time spent and injuries are not reset by changing maps.
pub fn cross(world: &World) -> Result<World, String> {
    let route = road(world)
        .filter(|r| r.near)
        .ok_or("Not at an open road")?;
    let old = world.player.ok_or("Missing traveller")?;
    let traveller = world.me().ok_or("Missing traveller")?;
    if traveller.needs.busy() || traveller.vault.is_some() || tasks::busy(world, old) {
        return Err("Finish your action before leaving".into());
    }
    let draw = seed::mix(u64::from(world.seed), world.steps) as u32;
    let mut next = super::town_at(world.content.clone(), draw, route.districts, route.arrival)?;
    next.seed = world.seed;
    next.run.began = world.run.began;
    next.gear_tier = world.gear_tier;
    carry_over(world, &mut next)?;
    if let Some(p) = next.player.and_then(|new| next.people.get_mut(new)) {
        p.needs = route.needs;
    }
    super::finish(&mut next);
    Ok(next)
}

/// The player of `from` arrives as the player of `to`: the same health and
/// wounds, wind, look and everything carried, in place of whatever `to`'s
/// player had (its issued kit, or what it stood in when last left). Nothing
/// in `from` changes; nothing is added to what was carried.
pub fn carry_over(from: &World, to: &mut World) -> Result<(), String> {
    let old = from.player.ok_or("Missing traveller")?;
    let traveller = from.me().ok_or("Missing traveller")?;
    let new = to.player.ok_or("Missing arrival")?;
    let p = to.people.get_mut(new).ok_or("Missing arrival")?;
    p.health = traveller.health.clone();
    p.wind = traveller.wind;
    p.look = traveller.look;
    carry(from, old, to, new)
}

/// What `who` carries: in hand, worn, and everything inside those.
pub fn carried(world: &World, who: PersonId) -> impl Iterator<Item = ItemId> + '_ {
    world.items.iter().filter_map(move |(id, item)| {
        (items::carrier(&world.items, item.place) == Some(who)).then_some(id)
    })
}

/// Replace, don't supplement, the starting kit. Allocate the entire tree
/// before relinking it: a recently acquired bag can be younger than its contents.
fn carry(world: &World, old: PersonId, next: &mut World, new: PersonId) -> Result<(), String> {
    let issued: Vec<_> = carried(next, new).collect();
    for id in issued {
        let item = next.items.remove(id).ok_or("Missing starting item")?;
        for body in item.body.into_iter().chain(item.parked) {
            next.physics.remove(body);
        }
    }
    let mut moved = BTreeMap::new();
    for id in carried(world, old) {
        let mut item = world.items.get(id).ok_or("Missing carried item")?.clone();
        if item.lit.is_some() {
            return Err("Cannot leave with an active item".into());
        }
        item.body = None;
        item.parked = None;
        item.assembly = None;
        // The sheet now depicts a different settlement.
        item.marks.clear();
        moved.insert(id, next.items.insert(item));
    }
    for &id in moved.values() {
        let item = next.items.get_mut(id).ok_or("Missing transferred item")?;
        match &mut item.place {
            Place::Hands(who) | Place::Worn { person: who, .. } => *who = new,
            Place::Grid { owner, .. }
            | Place::Mounted { parent: owner, .. }
            | Place::Fed(owner) => {
                *owner = *moved.get(owner).ok_or("Missing carried container")?;
            }
            Place::Ground(_) | Place::Fixture { .. } => return Err("Cannot transfer ground items".into()),
        }
    }
    let mut keys = world.hands.get(old).cloned().unwrap_or_default();
    for slot in &mut keys.weapons {
        *slot = slot.and_then(|id| moved.get(&id).copied());
    }
    next.hands.of.insert(new, keys);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Content, checkpoint};
    use std::{path::Path, sync::Arc};

    #[test]
    fn the_road_loops_into_a_new_region() {
        let mut size = 1;
        for (place, count) in [("block", 2), ("town", 4), ("new region", 1)] {
            let next = onward(size).unwrap();
            assert_eq!(next, (place, count));
            size = next.1 as usize;
        }
        assert!(onward(0).is_none());
    }

    #[test]
    fn a_cleared_road_carries_the_survivor_through_a_checkpoint() {
        crossing_checkpoint(true);
    }

    #[test]
    fn a_detour_spends_the_quoted_time_and_carries_the_survivor_through_a_checkpoint() {
        crossing_checkpoint(false);
    }

    fn crossing_checkpoint(clear: bool) {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut w = super::super::neighborhood(content.clone(), 19).unwrap();
        w.step();
        let detour = road(&w).unwrap();
        assert!(detour.detour_hours > 0 && !detour.near && cross(&w).is_err());
        let who = w.player.unwrap();
        for (id, person) in w.people.iter_mut() {
            if clear && id != who {
                person.health.down = true;
            }
        }
        let exit = road(&w).unwrap();
        assert!(!exit.near && cross(&w).is_err());
        assert!(w.nav.reachable(w.settlement.arrival)[w.nav.index(exit.at)]);
        let p = w.people.get_mut(who).unwrap();
        p.at = exit.at.extend(0.0);
        p.health.hp *= 0.6;
        let item = carried(&w, who).next().unwrap();
        w.items.get_mut(item).unwrap().left = 25.0;
        let inventory = |world: &World| {
            let mut kit = Vec::new();
            for id in carried(world, world.player.unwrap()) {
                let i = world.items.get(id).unwrap();
                let parent = i.place.within().map(|up| world.items.get(up).unwrap().def);
                kit.push((i.def, parent, i.count, i.left.to_bits(), i.consumed));
            }
            kit.sort();
            kit
        };
        w.steps += 3600;
        let quote = road(&w).unwrap();
        assert_eq!(quote.detour_hours == 0, clear);
        let next = cross(&w).unwrap();
        assert!(
            residents::arrival_is_heard(&next),
            "next street starts with an expired arrival cue"
        );
        assert!(road(&w).unwrap().near);
        let mut bytes = Vec::new();
        checkpoint::write(&next, &mut bytes).unwrap();
        drop(next);
        let mut arrived = checkpoint::read(content, &bytes[..]).unwrap();
        assert_eq!(
            arrived.settlement.places.len(),
            w.settlement.places.len() * 2
        );
        assert_eq!(arrived.seed, w.seed);
        assert_eq!(
            arrived.steps,
            w.steps + 3600 * u64::from(quote.detour_hours)
        );
        assert_eq!(arrived.me().unwrap().health, w.me().unwrap().health);
        let needs = &arrived.me().unwrap().needs;
        assert_eq!(needs == &w.me().unwrap().needs, clear);
        assert_eq!(needs.feelings(), quote.feelings());
        if !clear {
            assert!(needs.feelings().contains(&"Hungry"));
        }
        assert_eq!(inventory(&arrived), inventory(&w));
        assert!(residents::remaining(&arrived) > 0 && !road(&arrived).unwrap().near);
        arrived.step();
        assert!(arrived.up(arrived.player.unwrap()));
    }
}
