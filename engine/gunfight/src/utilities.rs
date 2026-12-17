//! Street fixtures. A point is the usable side, not a new obstacle. T makes
//! one immediate exchange; longer changes share a ten-calendar-minute pulse.
//! Only the packages in `world.items` contain portable food and water.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::{
    ItemId, PersonId, World, calendar,
    content::items::Serving,
    items::{self, Place, ops},
    nav, needs, sight, tasks,
};

mod orchard;
pub use orchard::{OrchardView, at_stand, orchard};
pub(crate) use orchard::{counter, visit};

const PERIOD: u64 = 10 * 60;
const HOUR: u16 = 6; // pulses per calendar hour
const TANK: u16 = 16;
const UNIT: u16 = 100; // hundredths of a water serving
const GROWTH: u16 = 8 * HOUR;
const SOAK: u16 = 5 * HOUR;
const BATTERY: u16 = 10 * HOUR;
const SHELF_M: f32 = 1.15;
// A warm pulse spends four units of shelf life, a refrigerated one spends one.
const PANTRY: u16 = 5 * 24 * HOUR * 4;
const FRESH: u16 = 36 * HOUR * 4;

#[derive(Default, Serialize, Deserialize)]
pub struct Utilities {
    stations: Vec<Station>,
    // Shelf life travels with the original package. No placement or portion
    // count here; emptied packages leave the table until the next harvest.
    life: BTreeMap<ItemId, u16>,
    #[serde(skip)]
    notice: Option<(PersonId, u64, &'static str)>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Station {
    at: Vec2,
    fixture: Fixture,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Fixture {
    Tap { stored: u16 },
    Bed(Crop),
    Fridge(Solar),
    // Append only: old checkpoints still decode with their original fixtures.
    Orchard(orchard::Orchard),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Crop {
    // One saved seed per bed. A mature plant sets the next seed even if
    // the crop goes unpicked; the edible part doesn't keep on the vine.
    Seed,
    Growing { light: u16, wet: u16 },
    Ripe { left: u16 },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Solar {
    enabled: bool,
    charge: u16,
}

fn winter(steps: u64) -> bool {
    // Same twelve-day seasons as calendar::day, including local midnight.
    (calendar::day(steps) - 1) % 48 >= 36
}

impl Crop {
    fn advance(self, dormant: bool, sun: bool, rain: u16) -> Self {
        match self {
            Self::Ripe { left } if left <= 1 => Self::Seed,
            Self::Ripe { left } => Self::Ripe {
                left: left.saturating_sub(1),
            },
            Self::Growing { mut light, mut wet } if !dormant => {
                wet = wet.saturating_add(rain).min(SOAK);
                if sun && wet > 0 {
                    light = light.saturating_add(1);
                    wet -= 1;
                }
                if light >= GROWTH {
                    Self::Ripe { left: 24 * HOUR }
                } else {
                    Self::Growing { light, wet }
                }
            }
            _ => self,
        }
    }
}

impl Solar {
    fn running(self) -> bool {
        self.enabled && self.charge > 0
    }

    fn percent(self) -> u16 {
        100 * self.charge.min(BATTERY) / BATTERY
    }

    fn status(self) -> &'static str {
        if !self.enabled {
            "off"
        } else if self.running() {
            "cold"
        } else {
            "no power"
        }
    }

    fn advance(&mut self, generation: u16) -> bool {
        self.charge = self.charge.saturating_add(generation);
        let cold = self.running();
        if cold {
            self.charge -= 1;
        }
        self.charge = self.charge.min(BATTERY);
        cold
    }
}

impl Fixture {
    fn label(self) -> String {
        match self {
            Self::Tap { stored } => format!("Rain tap {}/{TANK}", stored / UNIT),
            Self::Bed(Crop::Seed) => "Seed bed".into(),
            Self::Bed(Crop::Growing { wet: 0, .. }) => "Dry bed".into(),
            Self::Bed(Crop::Growing { light, .. }) => {
                format!("Growing {}%", 100 * light.min(GROWTH) / GROWTH)
            }
            Self::Bed(Crop::Ripe { .. }) => "Harvest".into(),
            Self::Orchard(o) => o.label(),
            Self::Fridge(s) => format!("Solar fridge: {}", s.status()),
        }
    }

    fn prompt(self, dormant: bool) -> String {
        match self {
            Self::Tap { stored } if stored < UNIT => "Tank dry - waiting for rain".into(),
            Self::Tap { stored } => {
                format!("T Refill bottle - {} servings in tank", stored / UNIT)
            }
            Self::Bed(Crop::Ripe { left }) => {
                format!(
                    "T Harvest into empty food bag - {}h until rot",
                    left.div_ceil(HOUR)
                )
            }
            Self::Bed(_) if dormant => "Garden dormant until spring".into(),
            Self::Bed(Crop::Seed) => "T Plant saved seed - costs 1 water".into(),
            Self::Bed(Crop::Growing { wet: 0, .. }) => {
                "T Water dry bed - costs 1 water, or wait for rain".into()
            }
            Self::Bed(Crop::Growing { wet, .. }) => {
                format!(
                    "{} - moist for {}h of daylight",
                    self.label(),
                    wet.div_ceil(HOUR)
                )
            }
            Self::Orchard(o) => o.prompt().into(),
            Self::Fridge(s) => {
                let action = if s.enabled { "off" } else { "on" };
                format!(
                    "T Switch {action} - {} ({}%) - drop food within 1 m to slow spoilage",
                    s.status(),
                    s.percent()
                )
            }
        }
    }
}

/// Find the closest connected standing cell on this parcel. Street lots
/// have a clear front strip between the gate and the house (|y| 5..8 m).
/// Prefer this for outdoor beds and the stocked rooms for other fixtures.
fn standing(
    world: &World,
    seen: &[bool],
    centre: Vec2,
    target: Vec2,
    garden: bool,
) -> Option<Vec2> {
    let mut best = None;
    let mut distance = f32::INFINITY;
    let origin = (centre / nav::CELL_M).floor() * nav::CELL_M;
    for y in -19..19 {
        for x in -19..19 {
            let p = origin + (Vec2::new(x as f32, y as f32) + 0.5) * nav::CELL_M;
            let d = p.distance_squared(target);
            if d >= distance || (garden && (p.y - target.y).abs() > 1.25) {
                continue;
            }
            if world.nav.cell(p) == nav::Cell::Open
                && seen.get(world.nav.index(p)) == Some(&true)
                && world.nav.top_m(p) < 0.15
            {
                distance = d;
                best = Some(p);
            }
        }
    }
    best
}

/// Called once after placement. Validate the whole set before publishing it;
/// a second visit (or an accidental second call) cannot reset a tank or bag.
pub fn install(world: &mut World) -> Result<(), String> {
    if !world.settlement.utilities.stations.is_empty() {
        return Err("Street utilities already installed".into());
    }
    if world.settlement.places.is_empty()
        || !world.settlement.places.len().is_multiple_of(7)
        || !world.settlement.arrival.is_finite()
    {
        return Err("Utilities require the six homes and corner shop".into());
    }
    // An unbuilt Nav treats even off-map points as open. Flood filling
    // requires a bounded grid with addressable cells.
    if world.nav.open(Vec2::splat(f32::MAX)) {
        return Err("Build street navigation before installing utilities".into());
    }
    let seen = world.nav.reachable(world.settlement.arrival);
    let mut utilities = Utilities::default();
    let mut supplies = Vec::new();
    for (id, item) in world.items.iter() {
        let Some(p) = world.def(id).and_then(|d| d.provision()) else {
            continue;
        };
        let Place::Ground(at) = item.place else {
            continue;
        };
        if !at.is_finite() || item.consumed >= p.portions.get() {
            continue;
        }
        supplies.push((at.truncate(), p.kind));
    }
    for (index, (centre, _)) in world.settlement.places.iter().enumerate() {
        if !centre.is_finite() {
            return Err(format!("Invalid utility site {index}"));
        }
        let fixture = match index % 7 {
            0 | 4 => Fixture::Tap { stored: 12 * UNIT },
            1 | 3 | 5 => Fixture::Bed(Crop::Seed),
            _ => Fixture::Fridge(Solar {
                enabled: true,
                charge: BATTERY,
            }),
        };
        let garden = matches!(fixture, Fixture::Bed(_));
        let target = if garden {
            let street = world.settlement.street_y(index);
            Vec2::new(centre.x, street + (centre.y - street).signum() * 6.5)
        } else {
            let kind = if matches!(fixture, Fixture::Tap { .. }) {
                Serving::Water
            } else {
                Serving::Food
            };
            let d = |p: Vec2| p.distance_squared(*centre);
            supplies
                .iter()
                .filter(|(_, k)| *k == kind)
                .map(|(at, _)| *at)
                .filter(|at| d(*at) < 81.0)
                .min_by(|a, b| d(*a).total_cmp(&d(*b)))
                .unwrap_or(*centre)
        };
        let at = standing(world, &seen, *centre, target, garden)
            .ok_or_else(|| format!("No reachable {} at site {index}", fixture.label()))?;
        utilities.stations.push(Station { at, fixture });
    }
    orchard::install(world, &mut utilities)?;
    world.settlement.utilities = utilities;
    Ok(())
}

/// Use the package's current ground root, never the place it was spawned.
/// A bag dropped on the cold floor can be taken normally, even during an outage.
fn chilled(world: &World, id: ItemId, cold: &[Vec2]) -> bool {
    let root = items::root(&world.items, id);
    let Some(at) = ops::position(world, root) else {
        return false;
    };
    let Some(item) = world.items.get(root) else {
        return false;
    };
    cold.iter().any(|p| {
        at.distance_squared(p.extend(0.1)) <= SHELF_M * SHELF_M
            && sight::clear(world, (p.extend(0.7), at), item.body.as_slice())
    })
}

fn age(world: &mut World, id: ItemId, left: &mut u16, cold: &[Vec2], hot: bool) -> bool {
    let Some(p) = world.def(id).and_then(|d| d.provision()) else {
        return false;
    };
    let Some(item) = world.items.get(id) else {
        return false;
    };
    let full = p.portions.get();
    if p.kind != Serving::Food || item.consumed >= full {
        return false;
    }
    let loss = if chilled(world, id, cold) {
        1
    } else if hot {
        6
    } else {
        4
    };
    let before = *left;
    *left = left.saturating_sub(loss);
    // Defer disposal during a meal or a move, without restoring any life.
    let spoiled = *left == 0 && !reserved(world, id);
    let warning = 6 * HOUR * 4;
    if (spoiled || (before > warning && *left <= warning))
        && let Some(who) = items::carrier(&world.items, item.place)
        && world.player == Some(who)
    {
        let text = if spoiled {
            "Food spoiled - package empty"
        } else {
            "Food spoiling soon"
        };
        world.settlement.utilities.notice = Some((who, world.steps.saturating_add(240), text));
    }
    if spoiled && let Some(item) = world.items.get_mut(id) {
        item.consumed = full;
    }
    !spoiled
}

/// Called before needs, with `steps` still naming the start of this tick.
/// Weather and package positions are sampled at each interval's end. No
/// catch-up clock, inventory walk or weather query on ordinary idle ticks.
pub fn step(world: &mut World) {
    if world.steps % PERIOD != PERIOD - 1 {
        return;
    }
    let weather = calendar::weather(world);
    let dormant = winter(world.steps);
    let rain = (weather.rain * 20.0).round() as u16;
    let solar = (3.0 * weather.daylight * (1.0 - 0.8 * weather.cloud)).round() as u16;
    let mut cold = Vec::new();
    for station in &mut world.settlement.utilities.stations {
        match &mut station.fixture {
            Fixture::Tap { stored } => *stored = stored.saturating_add(rain).min(TANK * UNIT),
            Fixture::Bed(crop) => {
                *crop = crop.advance(dormant, weather.daylight >= 0.5, rain / 4);
            }
            Fixture::Orchard(o) => {
                if o.advance(weather, dormant, solar, rain) {
                    cold.push(station.at);
                }
            }
            Fixture::Fridge(source) => {
                if source.advance(solar) {
                    cold.push(station.at);
                }
            }
        }
    }
    let mut life = std::mem::take(&mut world.settlement.utilities.life);
    // Track food by identity when first encountered, including carried food
    // and supplies issued to people arriving after the world was made.
    for (id, item) in world.items.iter() {
        // A sealed can keeps indefinitely. Once opened, the remaining
        // portions age by item identity just like any other package.
        if let Some(def) = world.def(id)
            && (def.id != needs::CANNED || item.consumed > 0)
            && def
                .provision()
                .is_some_and(|p| p.kind == Serving::Food && item.consumed < p.portions.get())
        {
            life.entry(id).or_insert(PANTRY);
        }
    }
    let mut rot = 0u16;
    life.retain(|id, left| {
        let keep = age(world, *id, left, &cold, weather.outside_c > 25.0);
        if !keep && *left == 0 && at_stand(world, *id) {
            rot = rot.saturating_add(1);
        }
        keep
    });
    world.settlement.utilities.life = life;
    orchard::harvest(world, rot);
}

/// Standing point, label anchor and caption. Leave the bins uncovered.
pub fn points(world: &World) -> Vec<(Vec2, Vec2, String)> {
    world
        .settlement
        .utilities
        .stations
        .iter()
        .map(|s| {
            let anchor = if matches!(s.fixture, Fixture::Orchard(_)) {
                s.at + Vec2::Y
            } else {
                s.at
            };
            (s.at, anchor, s.fixture.label())
        })
        .collect()
}

fn nearby(world: &World, who: PersonId) -> Option<(usize, Station)> {
    let feet = world.people.get(who)?.at;
    let d = |s: &Station| feet.distance_squared(s.at.extend(0.0));
    world
        .settlement
        .utilities
        .stations
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, s)| {
            d(s) <= ops::REACH_M * ops::REACH_M
                && sight::clear(world, (feet + Vec3::Z * 0.9, s.at.extend(0.65)), &[])
        })
        .min_by(|(_, a), (_, b)| d(a).total_cmp(&d(b)))
}

pub fn hint(world: &World) -> Option<String> {
    let who = world.player?;
    if !world.up(who) {
        return None;
    }
    if let Some((person, until, text)) = world.settlement.utilities.notice
        && who == person
        && world.steps < until
    {
        return Some(text.into());
    }
    let (_, station) = nearby(world, who)?;
    if matches!(station.fixture, Fixture::Orchard(_)) {
        return orchard(world).map(|view| {
            format!(
                "{} | {}",
                station.fixture.prompt(false),
                view.hint(world, who)
            )
        });
    }
    Some(station.fixture.prompt(winter(world.steps)))
}

fn reserved(world: &World, item: ItemId) -> bool {
    needs::reserved(world, item) || world.hands.of.values().any(|k| {
        k.doing.iter().map(|d| &d.task).chain(&k.next).any(|task| {
            matches!(task, tasks::Task::Move(m) if m.item == item || items::holds(&world.items, m.item, item))
        })
    })
}

/// A loose provision or a package in a pack on the ground must be just as
/// reachable as for eating. Never draw from someone else's worn kit.
fn accessible(world: &World, who: PersonId, item: ItemId) -> Option<bool> {
    let root = items::root(&world.items, item);
    let base = world.items.get(root)?;
    match base.place {
        Place::Hands(p) | Place::Worn { person: p, .. } => (who == p).then_some(true),
        Place::Ground(_) => {
            let at = ops::position(world, root)?;
            let feet = world.people.get(who)?.at;
            (feet.distance(at) <= ops::REACH_M
                && sight::clear(
                    world,
                    (feet + Vec3::Z * 0.9, at + Vec3::Z * 0.06),
                    base.body.as_slice(),
                ))
            .then_some(false)
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Package {
    id: ItemId,
    full: u8,
    used: u8,
}

fn package(world: &World, who: PersonId, kind: Serving, filling: bool) -> Result<Package, String> {
    let reason = match kind {
        Serving::Water if filling => "Bring a bottle with room",
        Serving::Water => "Need 1 serving of water",
        Serving::Food => "Bring an empty food bag",
    };
    world
        .items
        .iter()
        .filter_map(|(id, item)| {
            let p = world.def(id)?.provision()?;
            let full = p.portions.get();
            let used = item.consumed;
            let suitable = match (kind, filling) {
                (Serving::Water, true) => used > 0,
                (Serving::Food, true) => used == full,
                (_, false) => used < full,
            };
            if p.kind != kind || used > full || !suitable {
                return None;
            }
            let carried = accessible(world, who, id)?;
            if reserved(world, id) {
                return None;
            }
            Some(((!carried, full - used, id), Package { id, full, used }))
        })
        .min_by_key(|(priority, _)| *priority)
        .map(|(_, p)| p)
        .ok_or_else(|| reason.into())
}

/// Every fallible lookup precedes the exchange. No time elapses between
/// validating the fixture and package and committing their new quantities.
pub fn use_near(world: &mut World, who: PersonId) -> Result<String, String> {
    let actor = world.people.get(who).ok_or("Missing person")?;
    if !world.up(who)
        || actor.vault.is_some()
        || (world.player == Some(who) && needs::sleeping(world))
    {
        return Err("Unable to use utilities now".into());
    }
    if tasks::busy(world, who) || actor.intent.act.is_some() || actor.intent.use_held {
        return Err("Hands busy".into());
    }
    let (index, station) = nearby(world, who).ok_or("No utility within reach")?;
    let mut next = station.fixture;
    let mut change = None;
    let message = match &mut next {
        Fixture::Tap { stored } => {
            if *stored < UNIT {
                return Err("Tank dry - waiting for rain".into());
            }
            let bottle = package(world, who, Serving::Water, true)?;
            let taken = u16::from(bottle.used).min(*stored / UNIT) as u8;
            *stored -= u16::from(taken) * UNIT;
            change = Some((bottle.id, bottle.used - taken, false));
            format!(
                "Bottle {}/{} - {} left in tank",
                bottle.full - bottle.used + taken,
                bottle.full,
                *stored / UNIT
            )
        }
        Fixture::Bed(crop) if matches!(crop, Crop::Ripe { .. }) => {
            let bag = package(world, who, Serving::Food, true)?;
            change = Some((bag.id, 0, true));
            *crop = Crop::Seed;
            format!(
                "Harvested {} servings - lasts 36h in mild weather; seed saved",
                bag.full
            )
        }
        Fixture::Bed(crop) => {
            if winter(world.steps) {
                return Err("Garden dormant until spring".into());
            }
            let (light, action) = match *crop {
                Crop::Seed => (0, "Planted"),
                Crop::Growing { light, wet: 0 } => (light, "Watered"),
                _ => return Err("Soil still moist - needs daylight".into()),
            };
            let water = package(world, who, Serving::Water, false)?;
            change = Some((water.id, water.used + 1, false));
            *crop = Crop::Growing { light, wet: SOAK };
            let hours = GROWTH.saturating_sub(light).min(SOAK).div_ceil(HOUR);
            format!("{action} - spent 1 water; check after {hours} daylight hours")
        }
        Fixture::Orchard(o) => o.switch(),
        Fixture::Fridge(s) => {
            s.enabled = !s.enabled;
            format!("Solar fridge: {} - {}% charge", s.status(), s.percent())
        }
    };
    let utilities = &mut world.settlement.utilities;
    let target = utilities.stations.get_mut(index).ok_or("Missing utility")?;
    if let Some((id, used, fresh)) = change {
        let item = world.items.get_mut(id).ok_or("Missing package")?;
        item.consumed = used;
        if fresh {
            utilities.life.insert(id, FRESH);
        }
    }
    target.fixture = next;
    Ok(message)
}

#[cfg(test)]
mod tests;
