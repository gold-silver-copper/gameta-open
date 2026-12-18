//! The gunfight's map from a seed (`gunfight.ron`'s `map`): laid as boxes
//! site by site, by its theme's generator (`layout`, `sites`), built as the
//! still matter (`build`), and the world made over it with the player
//! standing at the start, the rifle in hand.

pub mod build;
pub mod dice;
pub mod frame;
pub mod lay;
pub mod layout;
mod messages;
pub mod plot;
pub mod sandbox;
pub mod sites;
mod street;
pub(crate) use street::background;
pub use street::{Corner, household};
pub mod theme;
pub mod travel;

use std::sync::Arc;

use voxphys::{Owner, Physics};

use crate::{content::Content, world::World};

/// The still matter's voxel (m): 32 a metre, the density the materials'
/// `knock_j` is counted at.
pub const VOXEL_M: f32 = 1.0 / 32.0;

/// How many maps are tried before giving up.
const WORLDS: u32 = 6;

/// The world of seed `seed`: its map built as the still matter, the player
/// standing at its start facing the field with its loadout, and the run of
/// its sites; all its themes `theme`'s if one is named (`--theme`). A
/// layout the walking grid says cannot be played is made again.
pub fn world(content: Arc<Content>, seed: u32, theme: Option<&str>) -> Result<World, String> {
    generate(content, seed, theme, true)
}

/// Same seeded layout and player, without other occupants or room objectives.
pub fn explore(content: Arc<Content>, seed: u32) -> Result<World, String> {
    generate(content, seed, None, false)
}

fn generate(
    content: Arc<Content>,
    seed: u32,
    theme: Option<&str>,
    occupied: bool,
) -> Result<World, String> {
    if let Some(name) = theme
        && !content.plan.map.themes.contains_key(name)
    {
        let names: Vec<&str> = content.plan.map.themes.keys().map(String::as_str).collect();
        return Err(format!(
            "--theme {name}: the themes are {}",
            names.join(", ")
        ));
    }
    let mut dice = dice::Rng::new(u64::from(seed));
    let mut why = String::new();
    for _ in 0..WORLDS {
        match make(content.clone(), seed, theme, &mut dice, occupied) {
            Ok(world) => return Ok(world),
            Err(e) => why = e,
        }
    }
    Err(format!("seed {seed}: no map after {WORLDS} tries: {why}"))
}

fn make(
    content: Arc<Content>,
    seed: u32,
    theme: Option<&str>,
    dice: &mut dice::Rng,
    occupied: bool,
) -> Result<World, String> {
    let laid = layout::lay(&content.plan.map, &content.fixtures, dice, theme)
        .ok_or("no layout with its places reached")?;
    let mut world = build_world(content, seed, &laid)?;
    let player = world.player.ok_or("Missing arrival")?;
    crate::needs::stock(&mut world, player)?;
    if occupied {
        crate::bots::place(&mut world, &laid, dice)?;
        crate::run::plan(&mut world, &laid)?;
    } else {
        crate::nav::build(&mut world, laid.half);
    }
    finish(&mut world);
    Ok(world)
}

/// Lasting facts about the place, independent of the current inhabitant.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Settlement {
    pub arrival: glam::Vec2,
    pub places: Vec<(glam::Vec2, String)>,
    pub lives: Vec<crate::PersonId>,
    pub residents: crate::residents::Residents,
    pub utilities: crate::utilities::Utilities,
}

/// One resident street. The caller, not the map, chooses whether to keep it.
pub fn neighborhood(content: Arc<Content>, seed: u32) -> Result<World, String> {
    town(content, seed, 1)
}

impl Settlement {
    /// Western approach and known corner of each street. After travel the
    /// settlement's addresses, not the journey seed, identify its businesses.
    pub fn approaches(&self) -> impl Iterator<Item = (glam::Vec2, Option<Corner>)> + '_ {
        let (streets, _) = self.places.as_chunks::<{ street::HOMES + 1 }>();
        let count = streets.len();
        streets.iter().enumerate().map(move |(d, places)| {
            let at = self.arrival + street::origin(count, d) - street::origin(count, 0);
            let corner = places
                .last()
                .and_then(|(_, name)| Corner::from_address(name));
            (at, corner)
        })
    }

    /// Street centreline for one of the ordered parcels, in world metres.
    pub(crate) fn street_y(&self, parcel: usize) -> f32 {
        street::origin(self.places.len() / 7, parcel / 7).y
    }
}

/// The same connected district generator; no crossing loads another level.
pub fn town(content: Arc<Content>, seed: u32, count: u32) -> Result<World, String> {
    town_at(content, seed, count, 0)
}

fn town_at(content: Arc<Content>, seed: u32, count: u32, steps: u64) -> Result<World, String> {
    let (laid, supplies, names) = street::district(&content, seed, count)?;
    let mut world = build_world(content, seed, &laid)?;
    world.steps = steps;
    crate::nav::build(&mut world, laid.half);
    for (site, name) in laid.sites.iter().zip(names) {
        world.settlement.places.push((site.bounds.centre(), name));
    }
    scatter(&mut world, &supplies)?;
    crate::residents::populate(&mut world, &supplies)?;
    finish(&mut world);
    Ok(world)
}

// Deal without replacement over the street's validated floor points. Every
// street has essentials but some rooms have been picked clean. Each roll
// belongs to the district, independent of AI, layout and player kit draws.
fn finds(
    seed: u32,
    street: usize,
    rooms: &[glam::Vec3],
) -> impl Iterator<Item = (&'static str, glam::Vec3)> {
    use crate::needs::{CANNED, WATER};
    let mut rng = dice::Rng::new(seed::mix(u64::from(seed), 0x1000 + street as u64));
    let corner = Corner::draw(seed, street);
    // Reserve the front and innermost points, leaving the third in the
    // ordinary deal. Move stock, don't add to the street's budget.
    let mut positions = rooms.to_vec();
    let rear = positions.pop();
    let middle = positions.pop();
    let front = positions.pop();
    positions.extend(middle);
    rng.shuffle(&mut positions);
    let full = "salvage.phone.full";
    let mut phones = ["salvage.phone.low", "salvage.phone.half", full];
    rng.shuffle(&mut phones);
    let [phone, other, spare] = phones;
    let battery = "salvage.battery";
    let bandage = "med.bandage";
    let gear = match rng.below(3) {
        0 => "pack.large",
        1 => "med.medkit_large",
        _ => "helmet.light",
    };
    // Two signature items first, then the balance of the same supplies.
    let mut finds = match corner {
        Corner::Grocer => vec![WATER, CANNED, battery, bandage, phone, gear],
        Corner::Clinic => vec![bandage, "med.medkit_large", WATER, CANNED, battery, phone],
        Corner::Depot => vec![battery, "pack.large", WATER, CANNED, bandage, phone],
        Corner::Exchange => vec![battery, full, WATER, CANNED, bandage, gear],
    };
    let second = if corner == Corner::Exchange && other == full {
        spare
    } else {
        other
    };
    finds.extend([second, battery, battery, bandage]);
    for _ in 0..4 {
        finds.extend([WATER, CANNED]);
    }
    finds.push(if rng.below(2) == 0 {
        "salvage.bat"
    } else {
        "salvage.iron"
    });
    // A phone left on charge in one of the western kitchens. Its peer
    // was out east, in a bedroom or in the Exchange. Reserve their points
    // before dealing the other rooms so neither signature stock nor the
    // street budget changes.
    let west = rooms.get(if rng.below(2) == 0 { 0 } else { 9 }).copied();
    let east = if corner == Corner::Exchange {
        None
    } else {
        rooms.get(if rng.below(2) == 0 { 7 } else { 16 }).copied()
    };
    positions.retain(|p| Some(*p) != west && Some(*p) != east);
    let mut ordinary = positions.into_iter();
    finds.into_iter().enumerate().filter_map(move |(i, name)| {
        let at = match i {
            0 => front,
            1 => rear,
            _ if name == second => west,
            _ if name == phone => east,
            _ => ordinary.next(),
        }?;
        Some((name, at))
    })
}

fn scatter(world: &mut World, supplies: &[glam::Vec3]) -> Result<(), String> {
    use crate::items::{Item, Place, ops};
    let mut unclaimed = Vec::new();
    let mut network = messages::Network::default();
    for (street, rooms) in supplies.chunks(7 * 3).enumerate() {
        let drops: Vec<_> = finds(world.seed, street, rooms).collect();
        unclaimed.extend(
            rooms
                .iter()
                .copied()
                .filter(|p| !drops.iter().any(|(_, at)| at == p)),
        );
        for (name, at) in drops {
            let def = world
                .content
                .item_id(name)
                .ok_or_else(|| format!("Missing street loot: {name}"))?;
            let item = world.items.insert(Item::new(def, Place::Ground(at)));
            ops::on_ground(world, item).map_err(|e| format!("{name}: {e}"))?;
            network.record(item, name, at, supplies)?;
        }
    }
    network.deliver(world)?;
    // Redistribute the starting surplus instead of duplicating the kit.
    // A secondary and a spare, if issued, are now rare room finds. Their
    // complete inventory trees move with them and leave room to scavenge.
    let who = world.player.ok_or("Missing survivor")?;
    let reserve = world
        .hands
        .get(who)
        .and_then(|h| h.weapons.iter().skip(1).flatten().next().copied());
    let spare = crate::items::stowed(&world.items, who).find_map(|(id, _)| {
        let def = world.def(id)?;
        (def.magazine().is_some() || def.ammo().is_some()).then_some(id)
    });
    dice::Rng::new(seed::mix(u64::from(world.seed), 0xB4C)).shuffle(&mut unclaimed);
    for (id, at) in [reserve, spare].into_iter().flatten().zip(unclaimed) {
        ops::lay_at(world, who, id, at + glam::Vec3::Z * 0.12);
    }
    Ok(())
}

fn build_world(content: Arc<Content>, seed: u32, laid: &layout::Laid) -> Result<World, String> {
    let kit = content.plan.loadout.player_kit.clone();
    build_world_with(content, seed, laid, (&kit, glam::Vec2::X))
}

/// The world over `laid`, its arrival issued `kit` and facing `inward`.
pub(crate) fn build_world_with(
    content: Arc<Content>,
    seed: u32,
    laid: &layout::Laid,
    (kit, inward): (&str, glam::Vec2),
) -> Result<World, String> {
    let mut materials = content.materials.clone();
    let still = build::still(laid, &mut materials, &content)?;
    let physics = Physics::new(materials, content.surfaces.clone(), (Owner::Still, still));
    let mut world = World::new(content, physics);
    world.seed = seed;
    world.settlement.arrival = laid.start;
    crate::doors::hang(&mut world, &laid.doorways)?;
    arrive_with(&mut world, laid.start, inward, kit)?;
    Ok(world)
}

fn arrive(world: &mut World, at: glam::Vec2, inward: glam::Vec2) -> Result<(), String> {
    let kit = world.content.plan.loadout.player_kit.clone();
    arrive_with(world, at, inward, &kit)
}

fn arrive_with(
    world: &mut World,
    at: glam::Vec2,
    inward: glam::Vec2,
    kit: &str,
) -> Result<(), String> {
    let player = crate::body::spawn(world, at.extend(0.0), inward.to_angle());
    world.player = Some(player);
    if let Some(p) = world.people.get_mut(player) {
        p.intent.aim = at + inward * 10.0;
    }
    let seed = world.seed ^ 0x9e37_79b9 ^ world.settlement.lives.len() as u32;
    crate::loadout::issue(world, player, kit, seed)?;
    crate::atlas::issue(world, player)?;
    world.settlement.lives.push(player);
    Ok(())
}

/// Alternate ends, then rows. The exit is fixed for this life even if
/// clutter forces the arrival to use a different entrance.
fn entrance(origin: glam::Vec2, life: usize) -> glam::Vec2 {
    glam::Vec2::new(
        if life.is_multiple_of(2) {
            origin.x
        } else {
            -origin.x
        },
        if life % 4 < 2 { origin.y } else { -origin.y },
    )
}

/// A new life enters along a road, not on the previous body's belongings.
/// Try opposite ends in succession, including both rows in the four-street
/// layout. Visit only connected, level road cells with a clear way onward.
fn arrival(world: &World) -> Option<(glam::Vec2, glam::Vec2)> {
    use crate::nav::Cell;
    use glam::Vec2;
    let origin = world.settlement.arrival;
    let still = world.physics.object(Owner::Still)?;
    let connected = world.nav.reachable(origin);
    // The generator starts at the west end of the first road. Its other
    // ends are mirrored across X=0; two-row towns mirror across Y=0 too.
    let count = if origin.y == 0.0 { 2 } else { 4 };
    let first = world.settlement.lives.len() % count;
    let exit = -entrance(origin, first);
    for n in 0..count {
        let start = entrance(origin, first + n);
        let inward = -start.x.signum() * Vec2::X;
        // On a crowded street the other end may be the only clear road.
        // Prefer its innermost cells, never the crossing itself.
        for step in 0..=8 {
            let distance = if start == exit { 8 - step } else { step };
            for y in [0., 1., -1., 2., -2.] {
                let at = start + inward * distance as f32 + Vec2::Y * y;
                if at.distance(exit) > travel::REACH
                    && world.nav.cell(at) == Cell::Open
                    && connected.get(world.nav.index(at)) == Some(&true)
                    && world.nav.line_clear(at, at + inward * 2.)
                    && crate::body::walk::clear(still, at, 0.)
                    && world.items.iter().all(|(id, _)| {
                        crate::items::ops::position(world, id).is_none_or(|pos| {
                            let extent = world
                                .def(id)
                                .map_or(0., |d| d.size_m.0.hypot(d.size_m.1) * 0.5);
                            pos.truncate().distance(at) > extent + 0.5
                        })
                    })
                    && world
                        .people
                        .iter()
                        .all(|(_, p)| p.at.truncate().distance(at) > 1.5)
                {
                    return Some((at, inward));
                }
            }
        }
    }
    None
}

/// Called on a loaded, not-yet-published world; failure discards that candidate.
pub fn successor(world: &mut World) -> Result<(), String> {
    if world.player.is_some() || !matches!(world.run.ended, Some(crate::run::Ending::Lost { .. })) {
        return Err("this world has no vacant life".into());
    }
    let (at, inward) =
        arrival(world).ok_or_else(|| "no clear arrival near the street".to_owned())?;
    arrive(world, at, inward)?;
    world.run.ended = None;
    world.run.began = world.steps;
    world.run.last_hit = None;
    finish(world);
    Ok(())
}

pub(crate) fn finish(world: &mut World) {
    if world.lamps.is_empty() {
        world.populate_lamps(crate::world::LampKind::Warm);
    }
    // The bodies placed where they stand, before the first step.
    crate::body::walk::place(world);
    // Every body's fields asked for (people's parts, doors, guns parked)
    // made now, all at once.
    world.physics.make_wholes();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_continues_away_from_the_exit_when_the_preferred_road_is_blocked() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let mut w = neighborhood(Arc::new(Content::load(&data).unwrap()), 19).unwrap();
        let start = entrance(w.settlement.arrival, w.settlement.lives.len());
        for d in (0..=8).step_by(2) {
            for y in [-1., 1.] {
                let p = start + glam::Vec2::new(-start.x.signum() * d as f32, y);
                crate::body::spawn(&mut w, p.extend(0.), 0.);
            }
        }
        let (at, _) = arrival(&w).expect("other side has clear road");
        assert!(at.x * start.x < 0. && at.distance(-start) > travel::REACH);
    }

    #[test]
    fn every_street_has_different_charges_and_distinct_loot_positions() {
        let rooms: Vec<_> = (0..21).map(|i| glam::Vec3::X * i as f32).collect();
        let mut phones = std::collections::BTreeSet::new();
        for seed in 0..16 {
            for street in 0..4 {
                let drops: Vec<_> = finds(seed, street, &rooms).collect();
                assert_eq!(drops, finds(seed, street, &rooms).collect::<Vec<_>>());
                let mut positions = Vec::new();
                let mut charges = std::collections::BTreeSet::new();
                for &(name, at) in &drops {
                    assert!(rooms.contains(&at) && !positions.contains(&at));
                    positions.push(at);
                    if name.starts_with("salvage.phone.") {
                        charges.insert(name);
                    }
                }
                assert!(charges.len() >= 2);
                let phones_here: Vec<_> = drops
                    .iter()
                    .filter(|(name, _)| crate::atlas::capacity(name).is_some())
                    .map(|(_, at)| *at)
                    .collect();
                assert_eq!(phones_here.len(), 2);
                assert!(phones_here.iter().any(|p| [rooms[0], rooms[9]].contains(p)));
                assert!(
                    phones_here
                        .iter()
                        .any(|p| [rooms[7], rooms[16], rooms[20]].contains(p))
                );
                assert_eq!(drops.len(), 19);
                for provision in [crate::needs::WATER, crate::needs::CANNED] {
                    assert_eq!(
                        drops.iter().filter(|(name, _)| *name == provision).count(),
                        5
                    );
                    assert!(
                        drops
                            .iter()
                            .any(|(name, at)| *name == provision && rooms[..18].contains(at))
                    );
                }
                phones.extend(charges);
                for required in [crate::needs::WATER, crate::needs::CANNED, "salvage.battery"] {
                    assert!(drops.iter().any(|&(name, _)| name == required));
                }
            }
        }
        assert_eq!(phones.len(), 3);
    }
}
