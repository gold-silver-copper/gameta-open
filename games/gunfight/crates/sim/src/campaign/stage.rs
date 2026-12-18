//! A day's ground as the survivor finds it: one map (or one storey of the
//! block), the things its objective names, its ways out, and what was left
//! lying for whoever looks. Built whole before anyone steps on it, from the
//! day's own seed: the same day of the same journey is the same ground.
//! Every place it names (the way out, the stairs, the item, the caches) is
//! one the arrival can walk to, climbing over nothing, or the ground is
//! laid again.

use std::sync::Arc;

use glam::Vec2;

use super::{Day, Goal, Thing, Wake, block, furnishings};
use crate::{
    Content, DefId, PersonId, World,
    content::items::Treatment,
    items::{self, Item, Place},
    map::{
        self,
        dice::Rng,
        layout::{self, Laid},
    },
    nav::Cell,
};

/// How near a way out must be to take it (m).
pub const REACH_M: f32 = 2.5;
/// What one use of a medkit at rest gives (hp) and takes of its packing
/// (percent); what each wound still open costs by morning (hp).
pub const REST_HP: f32 = 30.0;
pub const REST_COST: f32 = 40.0;
pub const NIGHT_BLEED_HP: f32 = 4.0;

/// Where a way out leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum To {
    /// On, to the next day: open once the objective is met.
    Out,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Door {
    pub at: Vec2,
    pub to: To,
}

/// What changes a day's ground before the survivor sees it: the storey,
/// and how many fewer stand guard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Terms {
    pub floor: u8,
    pub fewer: u8,
    /// Whose road it is: how many people every count becomes.
    pub route: super::Route,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Stage {
    pub goal: Goal,
    /// Who is to be eliminated (this map's, if it is here).
    pub target: Option<PersonId>,
    /// What is to be recovered, and where it lay at first (if on this map).
    pub item: Option<DefId>,
    pub item_at: Option<Vec2>,
    /// Which stairs lead toward the item while it lies on another storey,
    /// and which back toward the street door.
    pub item_way: To,
    pub back: To,
    /// The item is paper (the landing pass): refused for want of room, it
    /// goes inside the survivor's jacket instead, in no grid, and cannot be
    /// put down (`pocket`). The cold box is a box and needs its room.
    pub paper: bool,
    pub pocketed: bool,
    pub doors: Vec<Door>,
    /// Where gear was left lying.
    pub caches: Vec<Vec2>,
    /// Everyone hostile here, and how many of them came after the
    /// survivor did (`respond`).
    pub hostiles: Vec<PersonId>,
    pub followers: usize,
    pub half: Vec2,
    /// The room the survivor wakes in, if the day begins in one: those on
    /// the ground come for it (`overrun`).
    pub home: Option<layout::Bounds>,
    /// The ground as a briefing draws it: each site's box and theme, and
    /// where the survivor arrives.
    pub plan: Vec<(layout::Bounds, String)>,
    pub arrival: Vec2,
}

/// What the pick-up key does with a thing: into the kit or the hands the
/// ordinary way, inside the jacket (the day's paper, with no room for it),
/// or nothing, for want of room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickUp {
    Take,
    Pocket,
    NoRoom,
}

impl Stage {
    /// The stairs away from the street door.
    pub fn deeper(&self) -> To {
        if self.back == To::Down { To::Up } else { To::Down }
    }

    /// Hostiles still in the fight here.
    pub fn left(&self, world: &World) -> usize {
        self.hostiles.iter().filter(|&&h| crate::bots::status(world, h) == crate::bots::Status::Active).count()
    }

    /// Whether the survivor has what is to be recovered.
    pub fn carrying(&self, world: &World) -> bool {
        let (Some(def), Some(player)) = (self.item, world.player) else {
            return false;
        };
        world
            .items
            .iter()
            .any(|(_, i)| i.def == def && items::carrier(&world.items, i.place) == Some(player))
    }

    /// Whether the objective is met as things stand.
    pub fn met(&self, world: &World) -> bool {
        match self.goal {
            Goal::Clear => self.left(world) == 0,
            Goal::Eliminate => self.target.is_none_or(|t| crate::bots::status(world, t) != crate::bots::Status::Active),
            Goal::Recover => self.pocketed || self.carrying(world),
            Goal::Reach => true,
        }
    }

    /// The paper to recover, lying under the survivor's hand with no room
    /// for it in the kit nor a free hand: a sheet of card is never left
    /// behind for want of a pocket, nor is anyone made to sort a pack for it.
    pub fn refused(&self, world: &World) -> Option<crate::ItemId> {
        match self.pick_up(world)? {
            (item, PickUp::Pocket) => Some(item),
            _ => None,
        }
    }

    /// What a press of the pick-up key would do with what lies under the
    /// survivor's hand: the one decision, for the prompt, the key and a
    /// script's reading alike.
    pub fn pick_up(&self, world: &World) -> Option<(crate::ItemId, PickUp)> {
        use items::{Move, To as Into, plan, under_hand};
        let player = world.player?;
        let item = under_hand(world, player)?;
        let ours = Some(world.items.get(item)?.def) == self.item;
        let can = |to| plan(world, player, Move { item, to }).is_ok();
        let what = if can(Into::Stow) || can(Into::Hands) {
            PickUp::Take
        } else if ours && self.paper {
            PickUp::Pocket
        } else {
            PickUp::NoRoom
        };
        Some((item, what))
    }

    /// Takes the refused item anyway, inside the jacket: it leaves the
    /// ground and the objective is met from now on. Whether it was taken.
    pub fn pocket(&mut self, world: &mut World) -> bool {
        let Some(item) = self.refused(world) else {
            return false;
        };
        if let Some(gone) = world.items.remove(item) {
            for body in gone.body.into_iter().chain(gone.parked) {
                world.physics.remove(body);
            }
        }
        self.pocketed = true;
        true
    }

    /// The whole site (or whole final storey), not a radius around the
    /// item. Neither briefing nor exported map needs the exact position.
    pub fn search_area(&self) -> Option<layout::Bounds> {
        self.item_at.and_then(|_| self.plan.last().map(|(bounds, _)| *bounds))
    }

    /// The objective is on this storey, even inside a bag or cupboard.
    pub fn item_here(&self, world: &World) -> bool {
        world.items.iter().any(|(_, i)| Some(i.def) == self.item)
    }

    /// Navigation knows only fixed ways through the map. The thing or
    /// person to find never becomes a destination, even when in sight.
    pub fn lead(&self, world: &World) -> Option<Door> {
        let door = |to: To| self.doors.iter().copied().find(|d| d.to == to);
        if self.met(world) {
            door(To::Out).or_else(|| door(self.back))
        } else if self.goal == Goal::Recover && !self.item_here(world) {
            door(self.item_way)
        } else {
            None
        }
    }

    /// The way out within reach, and whether it may be taken: stairs
    /// always, the way on once the objective is met.
    pub fn door(&self, world: &World) -> Option<(Door, bool)> {
        let me = world.me()?.at.truncate();
        let door = self
            .doors
            .iter()
            .copied()
            .filter(|d| d.at.distance(me) <= REACH_M)
            .min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)))?;
        Some((door, door.to != To::Out || self.met(world)))
    }
}

/// The ground of `day` under `terms`, the survivor standing at its arrival
/// with the day-one kit (`arrive` replaces it with what they carry).
pub fn build(content: &Arc<Content>, day: &Day, terms: Terms) -> Result<(World, Stage), String> {
    let mut dice = Rng::new(seed::mix(u64::from(day.seed), u64::from(terms.floor)));
    let mut why = String::new();
    for _ in 0..8 {
        match make(content, day, terms, &mut dice) {
            Ok(made) => return Ok(made),
            Err(e) => why = e,
        }
    }
    Err(format!("day {}: no ground after 8 tries: {why}", day.number))
}

fn make(
    content: &Arc<Content>,
    day: &Day,
    terms: Terms,
    dice: &mut Rng,
) -> Result<(World, Stage), String> {
    let mut plan = content.plan.map.clone();
    plan.most_length_m = 260.0;
    let top = terms.floor + 1 == day.floors;
    // A building is laid a storey at a time, any other ground as its sites;
    // either way round, then turned to the way the journey is heading.
    let building = day.building();
    let storeys = building.is_some();
    let (laid, far) = if let Some(b) = building {
        let s = block::storey(b, &content.fixtures, dice, terms.floor, top);
        (s.laid, s.east)
    } else {
        // Sample a small bounded pool of cheap 2D candidate plans before
        // voxelization and keep the highest-scoring layout deterministically.
        const CANDIDATES: usize = 4;
        let base_seed = seed::mix(u64::from(day.seed), u64::from(dice.below(u32::MAX as usize) as u32));
        let mut best: Option<(f32, Laid)> = None;
        for k in 0..CANDIDATES {
            let mut cand_dice = Rng::new(seed::mix(base_seed, 0x51A0 + k as u64));
            let Some(cand) =
                layout::lay_named(&plan, &content.fixtures, &mut cand_dice, (&day.sites, day.shape))
                    .filter(|l| l.sites.len() == day.sites.len())
            else {
                continue;
            };
            if day.scenario.wake == Wake::Room {
                let turned = day.frame.put_ground(cand.clone());
                if home_spot(&plan, &turned).is_none() {
                    continue;
                }
            }
            let s = layout::score_layout(&cand);
            if best.as_ref().is_none_or(|(bs, _)| s > *bs) {
                best = Some((s, cand));
            }
        }
        let laid = best.map(|(_, l)| l).ok_or("no layout")?;
        (laid, Vec2::ZERO)
    };
    let mut laid = day.frame.put_ground(laid);
    let far = day.frame.put(far);
    let near = laid.start;
    let mut home = None;
    // A room woken in is left from inside it; stairs alternate ends.
    if day.scenario.wake == Wake::Room {
        let (at, room) = home_spot(&plan, &laid).ok_or("no room to wake in")?;
        laid.start = at;
        home = Some(room);
    } else if storeys && !terms.floor.is_multiple_of(2) {
        laid.start = far;
    }
    // Independent of the garrison and the order in which cupboards are opened.
    let mut stock = Rng::new(seed::mix(u64::from(day.seed), 0xCAFE_0000 + u64::from(terms.floor)));
    if !storeys {
        furnishings::place(content, &mut laid, &mut stock);
    }
    let mut world = map::build_world_with(content.clone(), day.seed, &laid, (super::KIT, day.frame.heading.way()))?;
    // Hunger is the other game's: a long day here costs time and nothing else.
    world.metabolism = false;
    // Day 10 is always a pure 1v1 showdown; earlier days follow the route's
    // thinning rule and pass reduction, never under two.
    let route = terms.route;
    let is_final = usize::from(day.number) == super::DAYS;
    let most = if is_final {
        1
    } else {
        route
            .thin(usize::from(day.hostiles))
            .saturating_sub(route.thin(usize::from(terms.fewer)))
            .max(2)
    };
    crate::bots::place::place_most(&mut world, &laid, dice, (most, day.gear), (1, &|drawn| route.thin(drawn)))?;
    let start = laid.start;
    let reach = world.nav.on_foot(start);
    let walkable = |world: &World, p: Vec2| {
        world.nav.cell(p) == Cell::Open && reach.get(world.nav.index(p)).copied().unwrap_or(false)
    };
    if !walkable(&world, start) {
        return Err("the arrival stands in something".into());
    }
    let hostiles: Vec<PersonId> = world
        .bots
        .minds
        .iter()
        .filter(|(_, m)| m.hostile)
        .map(|(id, _)| *id)
        .collect();
    let mut doors = Vec::new();
    let (deeper, back) = if building.is_some_and(|b| b.down) { (To::Down, To::Up) } else { (To::Up, To::Down) };
    if storeys {
        let other = if start == far { near } else { far };
        for (at, to) in [(start, terms.floor > 0), (other, !top)] {
            if !walkable(&world, at) {
                return Err("a stair nobody can walk to".into());
            }
            match (terms.floor, to) {
                (0, false) => doors.push(Door { at, to: To::Out }),
                (_, false) => {}
                (_, true) if at == start => doors.push(Door { at, to: back }),
                (_, true) => doors.push(Door { at, to: deeper }),
            }
        }
    } else {
        let beside = laid.sites.last().filter(|_| day.shape == layout::Shape::Elbow);
        let line = beside.map_or(Vec2::ZERO, |s| s.bounds.centre());
        let at = edge(&world, laid.half, (day.leaves().way(), line), &walkable).ok_or("no way out")?;
        doors.push(Door { at, to: To::Out });
    }
    let last = laid.sites.last().ok_or("no site")?;
    let target = (day.goal == Goal::Eliminate)
        .then(|| {
            hostiles
                .iter()
                .copied()
                .filter_map(|h| Some((h, world.people.get(h)?.at.truncate())))
                .filter(|(_, at)| last.bounds.grown(4.0).contains(*at) && walkable(&world, *at))
                .max_by(|a, b| a.1.distance(start).total_cmp(&b.1.distance(start)))
                .map(|(h, _)| h)
                .ok_or("nobody to name")
        })
        .transpose()?;
    // Places nobody stands on, the farthest from the arrival first.
    let mut free: Vec<Vec2> = laid
        .sites
        .iter()
        .flat_map(|s| s.spots.iter().map(|s| s.at))
        .filter(|&p| walkable(&world, p) && p.distance(start) > 6.0)
        .filter(|&p| world.people.iter().all(|(_, q)| q.at.truncate().distance(p) > 1.0))
        .collect();
    free.sort_by(|a, b| b.distance(start).total_cmp(&a.distance(start)));
    free.dedup_by(|a, b| a.distance(*b) < 2.0);
    let item = day
        .item
        .map(|thing| content.item_id(thing.item()).ok_or_else(|| format!("no item {}", thing.item())))
        .transpose()?;
    let mut item_at = None;
    if let Some(def) = item.filter(|_| top) {
        // Deep in the last site: as far from the arrival as it gets.
        let at = free
            .iter()
            .copied()
            .find(|p| last.bounds.contains(*p))
            .ok_or("nowhere to leave the item")?;
        free.retain(|p| *p != at);
        lay(&mut world, def, at)?;
        item_at = Some(at);
    }
    let mut caches = Vec::new();
    dice.shuffle(&mut free);
    if day.number == 1 {
        // Day 1 military base armory: stock loaded military firearms with spare magazines
        // both near the starting barracks and across the compound.
        let mut armory: Vec<Vec2> = laid
            .sites
            .iter()
            .flat_map(|s| s.spots.iter().map(|p| p.at))
            .filter(|&p| walkable(&world, p) && p.distance(start) >= 1.6 && p.distance(start) <= 7.0)
            .filter(|&p| world.people.iter().all(|(_, q)| q.at.truncate().distance(p) > 0.8))
            .collect();
        armory.dedup_by(|a, b| a.distance(*b) < 1.6);
        dice.shuffle(&mut armory);
        armory.truncate(4);
        let extra = 14usize.saturating_sub(armory.len());
        let take = extra.min(free.len());
        armory.extend(free.drain(..take));
        stock_military_base(&mut world, content, &armory, dice)?;
        caches.extend(armory);
    }
    // The column stripped the supply posts but missed civilian supplies.
    // Stock only on generation, never when a floor is revisited.
    if route == super::Route::Garrison && day.number > 1 && !is_final {
        if let Some(at) = free.pop() {
            stock_military_base(&mut world, content, &[at], dice)?;
            caches.push(at);
        }
        if let Some(at) = free.pop() {
            lay(&mut world, content.item_id("med.medkit_large").ok_or("missing medical stock")?, at)?;
            caches.push(at);
        }
    }
    let finds = finds(day.number, dice);
    for (name, at) in finds.into_iter().zip(free) {
        let def = content.item_id(name).ok_or_else(|| format!("no item {name}"))?;
        lay(&mut world, def, at)?;
        caches.push(at);
    }
    furnishings::stock(content, &mut world.items, &laid, &mut stock)?;
    // Stage-aware lighting: red-amber beacons at exits/stairs, cool clinical
    // tubes in wards/offices/labs, and warm tungsten bulbs everywhere else.
    for d in &doors {
        world.lamps.push(crate::world::Lamp {
            at: d.at.extend(2.25),
            kind: crate::world::LampKind::Beacon,
            half_angle: 0.78,
            intensity: 0.85,
            alive: true,
        });
    }
    let site_boxes: Vec<(layout::Bounds, crate::world::LampKind)> = laid
        .sites
        .iter()
        .map(|s| {
            let kind = if matches!(
                s.theme.as_str(),
                "office" | "clinic" | "hospital" | "ward" | "lab" | "cells" | "bunker"
            ) {
                crate::world::LampKind::Cool
            } else {
                crate::world::LampKind::Warm
            };
            (s.bounds, kind)
        })
        .collect();
    let fallback_lamp = if building.is_some() {
        crate::world::LampKind::Cool
    } else {
        crate::world::LampKind::Warm
    };
    world.populate_lamps_by(|p| {
        site_boxes
            .iter()
            .find(|(b, _)| b.grown(1.5).contains(p))
            .map_or(fallback_lamp, |(_, k)| *k)
    });
    // Multi-storey block corridors run 30–40 m between stairwells; place a
    // rhythmic line of overhead fixtures down the corridor centerline.
    if let Some(b) = building {
        let corridor_kind = if b.fitted(top) == block::Fit::Flats {
            crate::world::LampKind::Warm
        } else {
            crate::world::LampKind::Cool
        };
        if let Some(site) = laid.sites.first()
            && let Some(&(from, to)) = site.beats.first()
        {
            let len = from.distance(to);
            let count = ((len / 7.5).round() as usize).clamp(2, 6);
            for idx in 0..count {
                let t = (idx as f32 + 0.5) / count as f32;
                let p = from.lerp(to, t);
                if !p.is_finite()
                    || world
                        .lamps
                        .iter()
                        .any(|l| l.at.truncate().distance_squared(p) < 3.5 * 3.5)
                {
                    continue;
                }
                let intensity = if idx % 2 == 0 { 0.98 } else { 0.78 };
                world.lamps.push(crate::world::Lamp {
                    at: glam::Vec3::new(p.x, p.y, 2.30),
                    kind: corridor_kind,
                    half_angle: 0.92,
                    intensity,
                    alive: true,
                });
            }
        }
    }
    // Open outdoor sites (causeways, yards, compounds, checkpoints) lack
    // interior rooms/doors; add spaced overhead work/checkpoint lamps so
    // dusk and night missions retain distinct pools of light and shadow.
    if !storeys {
        let clear_of_wall = |world: &World, p: Vec2| -> bool {
            let Some(still) = world.physics.scene().object(voxphys::Owner::Still) else {
                return false;
            };
            let v = still.voxel_at(glam::Vec3::new(p.x, p.y, 1.9));
            still.get(v).is_none()
        };
        for site in &laid.sites {
            let has_lamp = world
                .lamps
                .iter()
                .any(|l| site.bounds.grown(1.5).contains(l.at.truncate()));
            if has_lamp {
                continue;
            }
            let mut placed = 0usize;
            let kind = if matches!(site.theme.as_str(), "checkpoint" | "causeway" | "bridge") {
                crate::world::LampKind::Beacon
            } else {
                crate::world::LampKind::Warm
            };
            for spot in site
                .spots
                .iter()
                .map(|s| s.at)
                .chain(std::iter::once(site.bounds.centre()))
            {
                if placed >= 3 {
                    break;
                }
                if !spot.is_finite() || !clear_of_wall(&world, spot) {
                    continue;
                }
                if world
                    .lamps
                    .iter()
                    .any(|l| l.at.truncate().distance_squared(spot) < 8.0 * 8.0)
                {
                    continue;
                }
                world.lamps.push(crate::world::Lamp {
                    at: glam::Vec3::new(spot.x, spot.y, 2.65),
                    kind: if placed == 0 { kind } else { crate::world::LampKind::Warm },
                    half_angle: 0.96,
                    intensity: 0.92,
                    alive: true,
                });
                placed += 1;
            }
        }
    }
    // Enable tactical torches automatically on dusk/night days or inside
    // multi-storey blocks so beams sweep dark corners naturally.
    let dim_stage = day.sky(terms.floor).daylight < 0.62;
    if dim_stage {
        for (_, p) in world.people.iter_mut() {
            p.torch = true;
        }
    }
    map::finish(&mut world);
    let stage = Stage {
        goal: day.goal,
        target,
        item,
        item_at,
        item_way: deeper,
        back,
        paper: day.item == Some(Thing::Pass),
        pocketed: false,
        doors,
        caches,
        hostiles,
        followers: 0,
        half: laid.half,
        home,
        plan: laid.sites.iter().map(|s| (s.bounds, s.theme.clone())).collect(),
        arrival: start,
    };
    Ok((world, stage))
}

/// Stocks the Day 1 military base with diverse loaded military firearms and matching spare feeds.
fn stock_military_base(
    world: &mut World,
    content: &Content,
    spots: &[Vec2],
    dice: &mut Rng,
) -> Result<(), String> {
    use crate::content::items::GunClass;
    let mil_guns: Vec<(DefId, GunClass)> = content
        .items()
        .filter_map(|(id, d)| {
            let w = d.weapon()?;
            let mil = d.tags.iter().any(|t| t == "mil" || t == "police");
            mil.then_some((id, w.class))
        })
        .collect();
    if mil_guns.is_empty() {
        return Ok(());
    }
    // Guarantee a diverse spread across primary military weapon classes first.
    let classes = [
        GunClass::Carbine,
        GunClass::Rifle,
        GunClass::Battle,
        GunClass::Smg,
        GunClass::Shotgun,
        GunClass::Dmr,
        GunClass::Lmg,
        GunClass::Pistol,
    ];
    for (idx, &at) in spots.iter().enumerate() {
        let want = classes.get(idx % classes.len()).copied();
        let pool: Vec<DefId> = mil_guns
            .iter()
            .filter(|(_, c)| want.is_none_or(|w| *c == w))
            .map(|(id, _)| *id)
            .collect();
        let chosen = if !pool.is_empty() {
            pool.get(dice.below(pool.len())).copied()
        } else {
            mil_guns.get(dice.below(mil_guns.len())).map(|(id, _)| *id)
        };
        if let Some(def) = chosen {
            let _ = crate::loadout::lay_ground_gun(world, def, at, 3.2, dice);
        }
    }
    Ok(())
}

/// What is left lying on day `number`'s ground: day one's military base is
/// stocked with armour, packs, grenades, optics, and medical gear; later days
/// offer leaner scavenging.
fn finds(number: u8, dice: &mut Rng) -> Vec<&'static str> {
    const EARLY: [&str; 5] = ["helmet.light", "soft.vest", "pack.small", "rig.light", "carrier.light"];
    const LATE: [&str; 5] = ["helmet.heavy", "carrier.heavy", "pack.large", "rig.heavy", "carrier.light"];
    const MEDICAL: [&str; 4] = ["med.medkit", "med.bandage", "med.tourniquet", "med.medkit_large"];
    if number == 1 {
        return vec![
            "carrier.heavy",
            "helmet.heavy",
            "pack.large",
            "rig.heavy",
            "med.medkit_large",
            "med.tourniquet",
            "grenade.frag",
            "grenade.smoke",
            "utility.ear_pro",
            "attach.red_dot",
            "attach.suppressor_556",
            "attach.vertical_grip",
        ];
    }
    let gear = if number <= 4 { EARLY } else { LATE };
    let pick = |from: &[&'static str], dice: &mut Rng| {
        let i = (dice.unit() * from.len() as f32) as usize;
        from.get(i.min(from.len().saturating_sub(1))).copied()
    };
    let mut found: Vec<&'static str> = Vec::new();
    found.extend(pick(&gear, dice));
    found.extend(pick(&MEDICAL, dice));
    if number.is_multiple_of(3) {
        found.push("med.medkit");
    }
    if number >= 3 && number % 2 == 1 {
        const TACTICAL: [&str; 8] = [
            "grenade.smoke",
            "utility.ear_pro",
            "attach.suppressor_9",
            "attach.suppressor_45",
            "attach.red_dot",
            "attach.holo",
            "attach.vertical_grip",
            "attach.compensator_556",
        ];
        found.extend(pick(&TACTICAL, dice));
    }
    found
}

fn lay(world: &mut World, def: DefId, at: Vec2) -> Result<(), String> {
    let item = world.items.insert(Item::new(def, Place::Ground(at.extend(0.12))));
    items::ops::on_ground(world, item)
}

/// The rooms of the first site: the floors laid inside it that are one of
/// its theme's own (not its yard, nor a path across it).
pub fn rooms(plan: &crate::map::theme::MapPlan, laid: &Laid) -> Vec<layout::Bounds> {
    let Some(site) = laid.sites.first() else {
        return Vec::new();
    };
    let Some(theme) = plan.themes.get(&site.theme) else {
        return Vec::new();
    };
    laid.zones
        .iter()
        .filter(|(b, floor)| {
            *b != site.bounds
                && site.bounds.grown(0.1).contains(b.min)
                && site.bounds.grown(0.1).contains(b.max)
                && *floor != theme.ground
                && theme.floors.iter().any(|(name, _)| name == floor)
        })
        .map(|(b, _)| *b)
        .collect()
}

/// A standing place inside a room of the first site, well off its walls,
/// the nearest the site's middle; the room it is in.
fn home_spot(plan: &crate::map::theme::MapPlan, laid: &Laid) -> Option<(Vec2, layout::Bounds)> {
    let site = laid.sites.first()?;
    let middle = site.bounds.centre();
    let rooms = rooms(plan, laid);
    let inside = |p: Vec2| rooms.iter().copied().find(|r| r.grown(-0.6).contains(p));
    let spots = site.spots.iter().map(|s| s.at);
    let centres = rooms.iter().map(|r| r.centre());
    spots
        .chain(centres)
        .filter_map(|p| Some((p, inside(p)?)))
        .min_by(|a, b| a.0.distance(middle).total_cmp(&b.0.distance(middle)))
}

/// Walkable ground at the field's end toward `way`, the nearest the line
/// that runs that way through `through`.
fn edge(
    world: &World,
    half: Vec2,
    (way, through): (Vec2, Vec2),
    walkable: &impl Fn(&World, Vec2) -> bool,
) -> Option<Vec2> {
    for dx in 0..60 {
        let along = (half * way).length() - 2.5 - dx as f32 * 0.5;
        for dy in 0..(half.max_element() as u32 * 8) {
            let off = (dy as f32 + 1.0) * 0.125 * if dy.is_multiple_of(2) { 1.0 } else { -1.0 };
            let p = way * along + through * way.perp().abs() + way.perp() * off;
            let clear = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
                .iter()
                .all(|d| walkable(world, p + *d * 0.5));
            if walkable(world, p) && clear {
                return Some(p);
            }
        }
    }
    None
}

/// The survivor of `from` arrives on `to` at `at` (none: where `to`'s
/// player stands), facing `toward`: everything carried, every wound, in
/// place of what `to`'s player had.
pub fn arrive(from: &World, to: &mut World, at: Option<Vec2>, toward: Vec2) -> Result<(), String> {
    map::travel::carry_over(from, to)?;
    // One clock for the whole journey: what is carried keeps steps of its
    // own (when a gun may fire again, a fuse), and they are steps of the
    // ground it came from. A ground never begins before the one left.
    if to.steps < from.steps {
        if to.run.began == to.steps {
            to.run.began = from.steps;
        }
        to.steps = from.steps;
    }
    let player = to.player.ok_or("Missing arrival")?;
    let p = to.people.get_mut(player).ok_or("Missing arrival")?;
    if let Some(at) = at {
        p.at = at.extend(0.0);
    }
    let here = p.at.truncate();
    p.velocity = Vec2::ZERO;
    p.facing = (toward - here).to_angle();
    p.intent = crate::Intent {
        aim: toward,
        ..crate::Intent::default()
    };
    crate::body::walk::place(to);
    to.physics.make_wholes();
    Ok(())
}

/// How many come to the block's street door once the medicine is on its
/// way down: one answer to everything left undone, half of those still
/// standing in the block (rounded up) and all who were still coming after
/// the survivor from the day before, three at most. The one rule, for the
/// notice upstairs and for who is there.
pub fn answer(route: super::Route, standing: usize, coming: usize) -> usize {
    route.thin((standing.div_ceil(2) + coming).min(3))
}

/// How many of `left` standing at a day's end come after the survivor:
/// a third, three at most, as the route has them.
pub fn pursuit(route: super::Route, left: usize) -> usize {
    route.thin(left.div_ceil(3).min(3))
}

/// The house is overrun: everyone hostile here walks to `room`, where the
/// survivor woke, and back, whatever they were doing. How many set off.
pub fn overrun(world: &mut World, stage: &Stage, room: Vec2) -> usize {
    let mut coming = 0;
    for (who, mind) in world.bots.minds.iter_mut() {
        if mind.hostile && stage.hostiles.contains(who) {
            mind.posture = crate::bots::mind::Posture::Patrol { to: room };
            coming += 1;
        }
    }
    coming
}

/// Up to `count` more hostiles come onto this ground after the survivor,
/// out of sight and hunting. How many came.
pub fn respond(world: &mut World, stage: &mut Stage, count: usize, seed: u32) -> usize {
    let Some(start) = world.me().map(|p| p.at.truncate()) else {
        return 0;
    };
    let content = world.content.clone();
    let Some(archetype) = content
        .plan
        .map
        .themes
        .get("home")
        .and_then(|t| t.archetypes.iter().map(|(n, _)| n).next())
    else {
        return 0;
    };
    let mut dice = Rng::new(u64::from(seed));
    let who = crate::bots::place::followers(world, start, (count, archetype), &mut dice)
        .unwrap_or_default();
    world.physics.make_wholes();
    stage.followers += who.len();
    stage.hostiles.extend(&who);
    who.len()
}

/// Whether the survivor may leave this ground now: on their feet, hands
/// free, nothing burning in them.
pub fn may_leave(world: &World) -> Result<(), &'static str> {
    let player = world.player.ok_or("Nobody to leave")?;
    if !world.up(player) {
        return Err("Not on your feet");
    }
    if crate::tasks::busy(world, player) || world.me().is_some_and(|p| p.vault.is_some()) {
        return Err("Finish what your hands are doing");
    }
    let lit = map::travel::carried(world, player)
        .any(|id| world.items.get(id).is_some_and(|i| i.lit.is_some()));
    if lit {
        return Err("Not with that in your hand");
    }
    Ok(())
}

/// The medkits the survivor carries with packing enough for a rest.
fn kits(world: &World) -> Vec<crate::ItemId> {
    let Some(player) = world.player else {
        return Vec::new();
    };
    map::travel::carried(world, player)
        .filter(|&id| {
            let medkit = world
                .def(id)
                .and_then(|d| d.medical())
                .is_some_and(|m| m.treatment == Treatment::Medkit && m.pool.is_some());
            medkit && world.items.get(id).is_some_and(|i| i.left >= REST_COST)
        })
        .collect()
}

/// How many rests the carried medkits still hold.
pub fn rests(world: &World) -> usize {
    kits(world)
        .iter()
        .filter_map(|&id| world.items.get(id))
        .map(|i| (i.left / REST_COST) as usize)
        .sum()
}

/// The survivor's hit points, and the most they can have.
pub fn hp(world: &World) -> (f32, f32) {
    let most = world.content.people.health.hp;
    (world.me().map_or(0.0, |p| p.health.hp), most)
}

/// Hit points alone do not determine who still needs treatment.
pub fn needs_rest(world: &World) -> bool {
    let (now, most) = hp(world);
    now < most || world.me().is_some_and(|p| p.health.needs_care().is_some() || p.health.blood_loss() > 0.0)
}

/// One dose treats one injury and replenishes some blood and hit points.
pub fn rest(world: &mut World) -> bool {
    let (_, most) = hp(world);
    if !needs_rest(world) || !spend_packing(world) {
        return false;
    }
    if let Some(p) = world.player.and_then(|p| world.people.get_mut(p)) {
        p.health.hp = (p.health.hp + REST_HP).min(most);
        p.health.injury.rest();
    }
    true
}

/// A rest or a donation to a field post draws on the same real kit.
pub fn spend_packing(world: &mut World) -> bool {
    let Some(kit) = kits(world).first().copied() else { return false };
    let Some(item) = world.items.get_mut(kit) else { return false };
    item.left -= REST_COST;
    true
}

/// The night between days: every wound still open closes by itself and
/// costs blood, never the last of it. How many closed.
pub fn night(world: &mut World) -> usize {
    let (open, loss) = night_bill(world);
    let Some(p) = world.player.and_then(|p| world.people.get_mut(p)) else {
        return 0;
    };
    for wound in p.health.wounds.iter_mut().filter(|w| !w.stopped) {
        wound.stopped = true;
    }
    p.health.hp -= loss;
    p.health.injury.night(loss);
    open
}

/// What a night would take as things stand: the wounds still open, and
/// the hit points their closing would cost (`NIGHT_BLEED_HP` each, never
/// past one above going down). The one rule, for the bill and its notice.
pub fn night_bill(world: &World) -> (usize, f32) {
    let floor = world.content.people.health.down_hp + 1.0;
    let Some(p) = world.me() else {
        return (0, 0.0);
    };
    let open = p.health.wounds.iter().filter(|w| !w.stopped).count();
    let after = (p.health.hp - NIGHT_BLEED_HP * open as f32).max(floor.min(p.health.hp));
    (open, p.health.hp - after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{DAYS, journey, scenarios::{Ground, POOLS}};

    fn content() -> Arc<Content> {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        Arc::new(Content::load(&data).unwrap())
    }

    /// What the survivor carries, as kinds and states: no ids.
    fn kit(world: &World) -> Vec<(DefId, Option<DefId>, u32, usize, u32)> {
        let who = world.player.unwrap();
        let mut kit: Vec<_> = map::travel::carried(world, who)
            .map(|id| {
                let i = world.items.get(id).unwrap();
                let parent = i.place.within().map(|up| world.items.get(up).unwrap().def);
                (i.def, parent, i.count, i.rounds.len(), i.left.to_bits())
            })
            .collect();
        kit.sort();
        kit
    }

    /// The first day that is as `like` says, over as many journeys as it takes.
    fn day(like: impl Fn(&Day) -> bool) -> Day {
        (0..2000).flat_map(|s| journey(s).days).find(|d| like(d)).expect("some journey has such a day")
    }

    /// Carver Block, three storeys up.
    fn carver() -> Day {
        day(|d| d.scenario.place == "Carver Block")
    }

    fn walkable(world: &World, p: Vec2) -> bool {
        let reach = world.nav.on_foot(world.me().unwrap().at.truncate());
        world.nav.cell(p) == Cell::Open && reach[world.nav.index(p)]
    }

    /// Every day of several journeys: its way out, its stairs, its item,
    /// its named person and its caches are all where the arrival can walk,
    /// the objective is not met on arrival unless it is only to reach, and
    /// the same day is the same ground.
    #[test]
    fn every_day_can_be_finished_from_where_it_begins() {
        let content = content();
        // One of every scenario with every thing it may ask, then whole
        // journeys for the shapes and turns those did not come in.
        let mut asked = std::collections::BTreeSet::new();
        let every = (0..4000u32).flat_map(|s| journey(s).days.into_iter().map(move |d| (s, d)));
        let days: Vec<(u32, Day)> = every
            .filter(|(seed, d)| asked.insert((d.scenario.place, d.goal.name(), d.quarry)) || *seed < 3)
            .collect();
        let asks: usize = POOLS.iter().flat_map(|p| p.iter()).map(|s| s.asks.len()).sum();
        assert_eq!(asked.len(), asks, "some ask was never drawn");
        work::par_map(&days, &work::Budget::process(), |(seed, day)| {
            for floor in 0..day.floors {
                let terms = Terms { floor, ..Terms::default() };
                let (world, stage) = build(&content, day, terms).unwrap_or_else(|e| panic!("{}: {e}", day.scenario.place));
                let (again, twin) = build(&content, day, terms).unwrap();
                assert_eq!(stage.doors, twin.doors, "seed {seed} day {}", day.number);
                assert_eq!(stage.item_at, twin.item_at);
                assert_eq!(world.people.iter().count(), again.people.iter().count());
                let tag = format!("seed {seed} day {} {} floor {floor}", day.number, day.scenario.place);
                assert!(!stage.doors.is_empty(), "{tag}: no way out");
                for door in &stage.doors {
                    assert!(walkable(&world, door.at), "{tag}: {door:?} unreachable");
                }
                let top = floor + 1 == day.floors;
                let outs = stage.doors.iter().filter(|d| d.to == To::Out).count();
                assert_eq!(outs, usize::from(floor == 0), "{tag}: ways on");
                if day.floors > 1 {
                    let has = |to| stage.doors.iter().any(|d| d.to == to);
                    let (deeper, back) = if day.building().unwrap().down { (To::Down, To::Up) } else { (To::Up, To::Down) };
                    assert_eq!(has(deeper), !top, "{tag}: stairs on");
                    assert_eq!(has(back), floor > 0, "{tag}: stairs back");
                } else {
                    // Left by the side the next day is come to from, and come
                    // to from the other end of its own heading.
                    let out = stage.doors.iter().find(|d| d.to == To::Out).unwrap().at;
                    let (way, half) = (day.leaves().way(), stage.half);
                    let beyond = (half * way).length() - out.dot(way);
                    assert!((2.0..34.0).contains(&beyond), "{tag}: the way out is {beyond} m short of its side");
                    let come = stage.arrival.dot(day.frame.heading.way());
                    assert!(stage.home.is_some() || come < -(half * day.frame.heading.way()).length() + 4.0, "{tag}: begun in the middle");
                    assert!(out.distance(stage.arrival) > 30.0, "{tag}: begun at the way out");
                    assert_eq!(stage.plan.len(), day.sites.len());
                    for (i, (a, _)) in stage.plan.iter().enumerate() {
                        assert!(stage.plan.iter().skip(i + 1).all(|(b, _)| !a.overlaps(*b)), "{tag}: one site on another");
                    }
                }
                if usize::from(day.number) == DAYS {
                    assert_eq!(stage.left(&world), 1, "{tag}: day 10 must always be 1v1");
                } else {
                    assert!(stage.left(&world) >= 2, "{tag}: nobody home");
                    assert!(stage.left(&world) <= usize::from(day.hostiles), "{tag}: too many");
                }
                assert_eq!(stage.met(&world), day.goal == Goal::Reach, "{tag}: met at once");
                match day.goal {
                    Goal::Recover if top => {
                        let at = stage.item_at.expect("the item's place");
                        assert!(walkable(&world, at), "{tag}: item unreachable");
                        assert!(stage.lead(&world).is_none());
                        assert!(stage.search_area().unwrap().contains(at));
                    }
                    Goal::Recover => assert!(stage.item_at.is_none(), "{tag}: item below the top"),
                    Goal::Eliminate => {
                        let at = world.people.get(stage.target.unwrap()).unwrap().at.truncate();
                        assert!(walkable(&world, at), "{tag}: target unreachable");
                        assert!(stage.lead(&world).is_none());
                    }
                    _ => assert!(stage.target.is_none() && stage.item_at.is_none()),
                }
                assert_eq!(stage.home.is_some(), day.scenario.wake == Wake::Room);
                assert!(!stage.caches.is_empty(), "{tag}: nothing left lying");
                for at in &stage.caches {
                    assert!(walkable(&world, *at), "{tag}: cache unreachable");
                }
                assert!(world.run.rooms.is_empty(), "{tag}: the old run would end it");
            }
        });
    }

    /// After the Column is the same journey on the same ground: every day's
    /// sites, field, arrival and ways out are those of the garrison's day,
    /// its objective stands the same, and fewer people hold it, by the one
    /// rule: never more than half the garrison's most (rounded up), never
    /// fewer than two, strictly fewer wherever the garrison has four.
    #[test]
    fn after_the_column_is_the_same_ground_held_by_fewer() {
        use crate::campaign::Route;
        let content = content();
        assert_eq!(Terms::default().route, Route::Garrison, "the journey as it is, by default");
        assert_eq!((Route::Garrison.thin(7), Route::Column.thin(7), Route::Column.thin(0)), (7, 4, 0));
        let days: Vec<(u32, usize)> = (0..6u32).flat_map(|s| (0..DAYS).map(move |d| (s + 60, d))).collect();
        work::par_map(&days, &work::Budget::process(), |&(seed, d)| {
            let j = journey(seed);
            let day = &j.days[d];
            for floor in 0..day.floors {
                let tag = format!("seed {seed} day {} floor {floor}", day.number);
                let whole = Terms { floor, ..Terms::default() };
                let thin = Terms { route: Route::Column, ..whole };
                let (wa, a) = build(&content, day, whole).unwrap();
                let (wb, b) = build(&content, day, thin).unwrap();
                assert_eq!((&a.plan, a.half, a.arrival), (&b.plan, b.half, b.arrival), "{tag}: another ground");
                assert_eq!(a.doors, b.doors, "{tag}: other ways out");
                assert_eq!((a.goal, a.met(&wa)), (b.goal, b.met(&wb)), "{tag}: another objective");
                assert_eq!(a.target.is_some(), b.target.is_some(), "{tag}");
                assert_eq!(a.item_at.is_some(), b.item_at.is_some(), "{tag}");
                if d > 0 && d + 1 < DAYS {
                    let guns = |world: &World| {
                        world.items.iter().filter(|(id, item)| {
                            matches!(item.place, crate::items::Place::Ground(_))
                                && !item.rounds.is_empty() && world.def(*id).is_some_and(|d| d.weapon().is_some())
                        }).count()
                    };
                    assert!(guns(&wa) > guns(&wb), "{tag}: no loaded gun in the supply post");
                }
                let (n, m) = (a.left(&wa), b.left(&wb));
                if usize::from(day.number) == DAYS {
                    assert_eq!((n, m), (1, 1), "{tag}: day 10 must remain 1v1 on both routes");
                } else {
                    let most = Route::Column.thin(usize::from(day.hostiles)).max(2);
                    assert!(m >= 2, "{tag}: an empty road");
                    assert!(m <= n && m <= most, "{tag}: {m} of the garrison's {n}, most {most}");
                    assert!(n < 4 || m < n, "{tag}: no fewer than the garrison ({n})");
                }
            }
        });
    }

    /// Each objective is met by its own event and nothing else, and the
    /// way on opens with it whoever is left standing.
    #[test]
    fn each_objective_opens_the_way_on_by_its_own_rule() {
        let content = content();
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let j = journey(seed);
            for day in j.days.iter().filter(|d| d.floors == 1 && d.goal != Goal::Reach) {
                if !seen.insert(day.goal.name()) {
                    continue;
                }
                let (mut world, stage) = build(&content, day, Terms::default()).unwrap();
                let out = stage.doors.iter().find(|d| d.to == To::Out).copied().unwrap();
                let me = world.player.unwrap();
                world.people.get_mut(me).unwrap().at = out.at.extend(0.0);
                assert_eq!(stage.door(&world), Some((out, false)), "{:?} shut", day.goal);
                let all = stage.left(&world);
                match day.goal {
                    Goal::Clear => {
                        let (last, rest) = stage.hostiles.split_last().unwrap();
                        for h in rest {
                            world.people.get_mut(*h).unwrap().health.down = true;
                        }
                        assert!(!stage.met(&world), "one still stands");
                        world.people.get_mut(*last).unwrap().health.down = true;
                    }
                    Goal::Eliminate => {
                        let target = stage.target.unwrap();
                        let other = stage.hostiles.iter().find(|h| **h != target).unwrap();
                        world.people.get_mut(*other).unwrap().health.down = true;
                        assert!(!stage.met(&world), "the wrong man");
                        world.people.get_mut(target).unwrap().health.down = true;
                        assert_eq!(stage.left(&world), all - 2, "survivors remain");
                    }
                    Goal::Recover => {
                        let def = stage.item.unwrap();
                        let (id, _) = world.items.iter().find(|(_, i)| i.def == def).unwrap();
                        if !items::stow(&content, &mut world.items, me, id) {
                            items::put(&mut world.items, id, Place::Hands(me));
                        }
                        assert_eq!(stage.left(&world), all, "nobody had to die");
                    }
                    Goal::Reach => {}
                }
                assert_eq!(stage.door(&world), Some((out, true)), "{:?} open", day.goal);
                assert_eq!(stage.lead(&world), Some(out));
            }
        }
        assert_eq!(seen.len(), 3, "{seen:?}");
    }

    #[test]
    fn taking_from_a_cupboard_survives_reopening_and_returning_by_stairs() {
        let content = content();
        let day = carver();
        let (mut world, _) = build(&content, &day, Terms::default()).unwrap();
        let me = world.player.unwrap();
        let cupboards: Vec<_> = world.items.iter().filter_map(|(id, i)| match i.place {
            Place::Fixture { at, .. } => Some((id, at.truncate())),
            _ => None,
        }).collect();
        let reach = world.nav.on_foot(world.me().unwrap().at.truncate());
        let (owner, item) = cupboards.into_iter().find_map(|(owner, at)| {
            let item = world.items.iter().find_map(|(id, i)| (i.place.within() == Some(owner)).then_some(id))?;
            for way in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let p = at + way * 1.3;
                if world.nav.cell(p) != Cell::Open || !reach[world.nav.index(p)] { continue }
                world.people.get_mut(me).unwrap().at = p.extend(0.0);
                let take = items::Move { item, to: items::To::Stow };
                if items::reach(&world, me).fixtures.contains(&owner) && items::plan(&world, me, take).is_ok() {
                    return Some((owner, item));
                }
            }
            None
        }).expect("a reachable cupboard with something to take");
        assert!(items::plan(&world, me, items::Move { item: owner, to: items::To::Hands }).is_err());
        let count = |w: &World| w.items.iter().filter(|(_, i)| i.place.within() == Some(owner)).count();
        let before = count(&world);
        let take = items::Move { item, to: items::To::Stow };
        let here = world.me().unwrap().at;
        world.people.get_mut(me).unwrap().at += glam::Vec3::X * 8.0;
        assert_eq!(items::apply(&mut world, me, take).unwrap_err(), items::Refusal::OutOfReach);
        world.people.get_mut(me).unwrap().at = here;
        items::apply(&mut world, me, take).unwrap();
        let after = kit(&world);
        let (mut upstairs, _) = build(&content, &day, Terms { floor: 1, ..Terms::default() }).unwrap();
        arrive(&world, &mut upstairs, None, Vec2::ZERO).unwrap();
        arrive(&upstairs, &mut world, Some(here.truncate()), Vec2::ZERO).unwrap();
        assert_eq!(kit(&world), after);
        for _ in 0..2 {
            assert!(items::reach(&world, me).fixtures.contains(&owner));
            assert_eq!(count(&world), before - 1);
        }
    }

    /// Up the block and down again: the survivor's kit and wounds go with
    /// them and are never doubled, and each storey is as it was left.
    #[test]
    fn the_block_keeps_what_was_done_on_each_storey() {
        let content = content();
        let day = &carver();
        let mut floors: Vec<(World, Stage)> = (0..day.floors)
            .map(|floor| build(&content, day, Terms { floor, ..Terms::default() }).unwrap())
            .collect();
        let me = floors[0].0.player.unwrap();
        floors[0].0.people.get_mut(me).unwrap().health.hp = 61.0;
        // Time spent on the ground floor, and a gun that has just fired there.
        floors[0].0.steps = 5_000;
        let held = items::in_hands(&floors[0].0.items, me).unwrap();
        floors[0].0.items.get_mut(held).unwrap().ready_step = 4_990;
        let carried = kit(&floors[0].0);
        assert!(!carried.is_empty());
        // A man downed on the ground floor, and something dropped there.
        let downed = floors[0].1.hostiles[0];
        floors[0].0.people.get_mut(downed).unwrap().health.down = true;
        let left = floors[0].1.left(&floors[0].0);
        for (from, to) in [(0, 1), (1, 2), (2, 1), (1, 0)] {
            let (a, b) = if from < to {
                let (x, y) = floors.split_at_mut(to);
                (&x[from].0, &mut y[0].0)
            } else {
                let (x, y) = floors.split_at_mut(from);
                (&y[0].0, &mut x[to].0)
            };
            arrive(a, b, None, Vec2::ZERO).unwrap();
            assert!(b.steps >= a.steps, "{from} to {to}: the clock ran back");
            let me = b.player.unwrap();
            for id in map::travel::carried(b, me) {
                let ready = b.items.get(id).unwrap().ready_step;
                assert!(ready <= b.steps + 600, "{from} to {to}: a gun waits on another clock");
            }
            assert_eq!(kit(b), carried, "{from} to {to}: the kit changed");
            assert_eq!(b.me().unwrap().health.hp, 61.0);
        }
        let (ground, stage) = &floors[0];
        assert_eq!(stage.left(ground), left, "the ground floor forgot who fell");
        assert!(!ground.up(downed));
        assert!(!floors[2].1.met(&floors[2].0), "the medicine is still upstairs");
        assert!(floors[2].1.item_at.is_some() && floors[1].1.item_at.is_none());
    }

    /// Rest spends a medkit's packing for hit points and never more than a
    /// whole body's; the night closes wounds at a price, never the last of
    /// the blood; neither does anything twice for free.
    #[test]
    fn rest_and_night_trade_and_never_give() {
        let content = content();
        let j = journey(3);
        let (mut world, _) = build(&content, &j.days[0], Terms::default()).unwrap();
        let me = world.player.unwrap();
        let (full, most) = hp(&world);
        assert_eq!(full, most);
        assert!(!rest(&mut world), "unhurt: nothing to buy");
        let def = content.item_id("med.medkit").unwrap();
        let kit = world.items.insert(Item::new(def, Place::Ground(glam::Vec3::ZERO)));
        assert!(items::stow(&content, &mut world.items, me, kit), "room for a medkit");
        world.items.get_mut(kit).unwrap().left = 100.0;
        world.people.get_mut(me).unwrap().health.hp = 30.0;
        let before = rests(&world);
        assert!(before >= 2);
        assert!(rest(&mut world));
        assert_eq!(hp(&world).0, 30.0 + REST_HP);
        assert_eq!(rests(&world), before - 1);
        while rest(&mut world) {}
        assert!(hp(&world).0 <= most);
        assert!(world.items.get(kit).unwrap().left >= 0.0);
        let p = world.people.get_mut(me).unwrap();
        p.health.hp = 26.0;
        for _ in 0..5 {
            p.health.wounds.push(crate::body::health::Wound {
                part: crate::body::Part::Torso,
                bleed_hp_s: 0.2,
                stopped: false,
            });
        }
        // Low on blood the bill is capped, and what is quoted is what is taken.
        let (open, loss) = night_bill(&world);
        assert_eq!(open, 5);
        assert!(loss > 0.0 && loss < NIGHT_BLEED_HP * 5.0, "capped: {loss}");
        assert_eq!(night(&mut world), 5);
        let after = hp(&world).0;
        assert_eq!(26.0 - after, loss, "the quote was the bill");
        assert_eq!(night_bill(&world), (0, 0.0));
        assert!(after < 26.0 && after > content.people.health.down_hp);
        assert_eq!(night(&mut world), 0);
        assert_eq!(hp(&world).0, after, "a second night costs nothing more");
        assert!(world.up(me));
    }

    /// A day woken in begins in a room, whatever the place and the lot:
    /// inside one of its floors, off the walls, on ground that walks out to
    /// the way on, with somebody near enough to come.
    #[test]
    fn a_waking_day_begins_in_a_room() {
        let content = content();
        let mut times = std::collections::BTreeMap::new();
        let wakings: Vec<(u32, Day)> = (0..400u32)
            .filter_map(|s| Some((s, journey(s).days.into_iter().next()?)))
            .filter(|(_, d)| d.scenario.wake == Wake::Room)
            .filter(|(_, d)| {
                let n = times.entry(d.scenario.place).or_insert(0);
                *n += 1;
                *n <= 4
            })
            .collect();
        assert!(times.len() >= 6, "{times:?}");
        work::par_map(&wakings, &work::Budget::process(), |(seed, day)| {
            let (world, stage) = build(&content, day, Terms::default()).unwrap();
            let at = world.me().unwrap().at.truncate();
            let room = stage.home.expect("a room");
            assert!(room.grown(-0.5).contains(at), "seed {seed}: {at} outside {room:?}");
            let out = stage.doors.iter().find(|d| d.to == To::Out).unwrap();
            assert!(walkable(&world, out.at), "seed {seed}: shut in");
            assert!(stage.left(&world) >= 2, "seed {seed}: nobody came");
            let near = stage.hostiles.iter().filter_map(|h| world.people.get(*h));
            let near = near.filter(|p| p.at.truncate().distance(at) < 30.0).count();
            assert!(near >= 1, "seed {seed}: nobody near {}", day.scenario.place);
        });
    }

    /// With room in the kit the item is picked up the ordinary way; with
    /// none, and the hands full, it is still taken (inside the jacket), the
    /// objective is met and nothing of it is left on the ground to take twice.
    #[test]
    fn what_the_day_asks_for_is_taken_even_with_no_room() {
        let content = content();
        let day = day(|d| d.floors == 1 && d.item == Some(Thing::Pass));
        let (mut world, mut stage) = build(&content, &day, Terms::default()).unwrap();
        let me = world.player.unwrap();
        let at = stage.item_at.unwrap();
        world.people.get_mut(me).unwrap().at = at.extend(0.0);
        crate::body::walk::place(&mut world);
        assert!(items::under_hand(&world, me).is_some(), "it lies under the hand");
        assert!(stage.refused(&world).is_none(), "room for it: the ordinary pick-up");
        assert_eq!(stage.pick_up(&world).map(|p| p.1), Some(PickUp::Take));
        assert!(!stage.pocket(&mut world) && !stage.met(&world));
        // Nothing worn or carried but the gun in the hands: no room at all.
        let held = items::in_hands(&world.items, me).unwrap();
        let rest: Vec<_> = map::travel::carried(&world, me)
            .filter(|i| *i != held && !items::holds(&world.items, held, *i))
            .collect();
        for id in rest {
            world.items.remove(id);
        }
        assert!(stage.refused(&world).is_some(), "refused: no room, no free hand");
        assert_eq!(stage.pick_up(&world).map(|p| p.1), Some(PickUp::Pocket));
        assert!(stage.pocket(&mut world), "taken all the same");
        assert!(stage.met(&world) && stage.pocketed);
        let def = stage.item.unwrap();
        assert!(world.items.iter().all(|(_, i)| i.def != def), "none left lying");
        assert!(!stage.pocket(&mut world), "nothing to take twice");
        // The cold box is a box: no jacket takes it.
        let top = Terms { floor: 2, ..Terms::default() };
        let (mut block, mut clinic) = build(&content, &carver(), top).unwrap();
        let me = block.player.unwrap();
        block.people.get_mut(me).unwrap().at = clinic.item_at.unwrap().extend(0.0);
        crate::body::walk::place(&mut block);
        let held = items::in_hands(&block.items, me).unwrap();
        let rest: Vec<_> = map::travel::carried(&block, me)
            .filter(|i| *i != held && !items::holds(&block.items, held, *i))
            .collect();
        for id in rest {
            block.items.remove(id);
        }
        assert!(!clinic.paper && clinic.refused(&block).is_none());
        assert_eq!(clinic.pick_up(&block).map(|p| p.1), Some(PickUp::NoRoom));
        assert!(!clinic.pocket(&mut block) && !clinic.met(&block));
    }

    /// The clinic that could not be entered (journey 633): the cold box is
    /// on ground the arrival walks to, and no furniture stands in the way
    /// into any room of that storey.
    #[test]
    fn the_clinic_of_journey_633_can_be_entered() {
        let content = content();
        // The seed the clinic was drawn from then: journey 633's third day.
        let day = Day { seed: seed::mix(633, 3) as u32, frame: Default::default(), ..carver() };
        for floor in 0..day.floors {
            let (world, stage) = build(&content, &day, Terms { floor, ..Terms::default() }).unwrap();
            if let Some(at) = stage.item_at {
                assert!(walkable(&world, at), "floor {floor}: the cold box cannot be walked to");
            }
            for door in &stage.doors {
                assert!(walkable(&world, door.at));
            }
        }
    }

    /// The sling of the gun in the hands is empty to look at and still that
    /// gun's: the rule that refuses another gun there names the reason, a
    /// free sling takes it, and the kit screen reads the same holder.
    #[test]
    fn the_held_guns_sling_is_kept_and_says_so() {
        use items::{Move, Refusal, To as Into, Wear, ops::slot_holder, plan};
        let content = content();
        let j = journey(9);
        let (mut world, _) = build(&content, &j.days[0], Terms::default()).unwrap();
        let me = world.player.unwrap();
        let held = items::in_hands(&world.items, me).unwrap();
        let slots = world.hands.get(me).unwrap().weapons;
        let own = slots.iter().position(|s| *s == Some(held)).expect("the held gun has its slot") as u8;
        assert_eq!(slot_holder(&world, me, own), Some(held));
        assert!(items::worn(&world.items, me, Wear::Slung(own)).next().is_none(), "nothing hangs there");
        let def = world.items.get(held).unwrap().def;
        let other = crate::loadout::lay_armed(&mut world, me, def, 5).expect("a second gun at the feet");
        let to = |n| Move { item: other, to: Into::Worn(Wear::Slung(n)) };
        let refused = plan(&world, me, to(own)).err();
        assert_eq!(refused, Some(Refusal::Kept));
        assert!(Refusal::Kept.reason().contains("hands") && Refusal::Kept.reason() != Refusal::Taken.reason());
        let free = (0..crate::tasks::WEAPON_SLOTS as u8).find(|n| slot_holder(&world, me, *n).is_none());
        let free = free.expect("a free sling");
        assert!(plan(&world, me, to(free)).is_ok(), "a sling that is free takes it");
    }

    /// The block's answer counts both debts once and is never a crowd.
    #[test]
    fn the_blocks_answer_is_one_bounded_consequence() {
        use crate::campaign::Route::{Column, Garrison};
        let answer = |standing, coming| answer(Garrison, standing, coming);
        assert_eq!(answer(0, 0), 0, "nothing left undone, nobody comes");
        for standing in 0..14 {
            for coming in 0..4 {
                let n = answer(standing, coming);
                assert!(n <= 3);
                assert!(n >= coming.min(3) && n >= standing.div_ceil(2).min(3));
                assert!(answer(standing + 1, coming) >= n && answer(standing, coming + 1) >= n);
            }
        }
        assert_eq!((answer(1, 0), answer(2, 1), answer(4, 0), answer(0, 2)), (1, 2, 2, 2));
        // After the column the same debts bring half, rounded up, never
        // more than the garrison would send and never none for a debt.
        for standing in 0..14 {
            for coming in 0..4 {
                let (whole, thin) = (answer(standing, coming), super::answer(Column, standing, coming));
                assert_eq!(thin, whole.div_ceil(2));
                assert!(thin <= 2 && (thin > 0) == (whole > 0));
            }
            assert_eq!(pursuit(Column, standing), pursuit(Garrison, standing).div_ceil(2));
            assert!(pursuit(Garrison, standing) <= 3 && pursuit(Column, standing) <= 2);
        }
    }

    /// People who come after the survivor stand on ground that walks to
    /// them, 14 m off or more, and are counted with the rest; a pass thins
    /// the last picket.
    #[test]
    fn those_who_come_after_are_counted_and_stand_off() {
        let content = content();
        let j = journey(5);
        let open = day(|d| d.number == 4 && d.floors == 1);
        let (mut world, mut stage) = build(&content, &open, Terms::default()).unwrap();
        let before = stage.left(&world);
        let me = world.me().unwrap().at.truncate();
        let came = respond(&mut world, &mut stage, 2, 99);
        assert!((1..=2).contains(&came));
        assert_eq!((stage.followers, stage.left(&world)), (came, before + came));
        for h in stage.hostiles.iter().rev().take(came) {
            let at = world.people.get(*h).unwrap().at.truncate();
            assert!(at.distance(me) >= 14.0 && walkable(&world, at));
        }
        assert_eq!(respond(&mut world, &mut stage, 0, 99), 0);
        assert_eq!(overrun(&mut world, &stage, me), stage.hostiles.len());
        let walking = world.bots.minds.iter().filter(|(_, m)| {
            m.posture == crate::bots::mind::Posture::Patrol { to: me }
        });
        assert_eq!(walking.count(), stage.hostiles.len());
        let fewer = Terms { fewer: 4, ..Terms::default() };
        let (thin, thinned) = build(&content, &j.days[1], fewer).unwrap();
        let (full, whole) = build(&content, &j.days[1], Terms::default()).unwrap();
        let cap = usize::from(j.days[1].hostiles);
        assert!(thinned.left(&thin) <= cap - 4, "terms.fewer thins a multi-enemy picket");
        assert!(whole.left(&full) > thinned.left(&thin), "unthinned, more stand");
        // Day 10 is always a pure 1v1 even with Terms::fewer.
        let (d10_fewer, s10_fewer) = build(&content, &j.days[9], fewer).unwrap();
        let (d10_full, s10_full) = build(&content, &j.days[9], Terms::default()).unwrap();
        assert_eq!(s10_fewer.left(&d10_fewer), 1, "day 10 stays 1v1");
        assert_eq!(s10_full.left(&d10_full), 1, "day 10 stays 1v1");
    }

    /// A journey's heading turns the ground itself and not a picture of it
    /// (the picture is drawn from this same still matter): for several
    /// days' grounds put on the map all eight ways, a body that stands clear
    /// or is stopped at a point as laid stands clear or is stopped at that
    /// point turned, at thousands of points and no exception; the walking
    /// grid is the same grid turned; and every door's leaf hangs along its
    /// own turned wall with the way through it open.
    ///
    /// Two things keep it exact. The grid's cells are half open, so the
    /// field is made whole cells and read at their middles: a point on a
    /// line between two cells would be in the other one mirrored. And a wall
    /// stands on whole voxels, a thin one up to one and a half off the line
    /// it was drawn on: as laid and again as turned, so under four between
    /// the two. A point is asked about where its answer holds that far all
    /// round it. (A model has a left and a right:
    /// props are held to their footprints and backs by the box law below.)
    #[test]
    fn a_turned_ground_is_solid_where_it_is_drawn() {
        use crate::map::{frame::{Frame, Heading}, plot::turned};
        use crate::nav::CELL_M;
        use voxphys::Owner;
        let content = content();
        let plan = &content.plan.map;
        let raise = |laid: &Laid| {
            let mut world = map::build_world_with(content.clone(), 11, laid, (super::super::KIT, Vec2::X)).unwrap();
            crate::nav::build(&mut world, laid.half);
            world
        };
        let clear = |world: &World, at: Vec2| crate::body::walk::clear(world.physics.object(Owner::Still).unwrap(), at, 0.0);
        let solid_of = |p: &layout::Prop| {
            let def = content.fixtures.props.get(&p.kind).unwrap();
            let size = def.solid_m.map_or_else(|| Vec2::from(def.shape.size_m()), Vec2::from);
            layout::Bounds::around(p.at, turned(size, p.turn))
        };
        let grounds = [
            (vec!["cells"], layout::Shape::Row),
            (vec!["office", "ruin"], layout::Shape::Elbow),
            (vec!["compound", "bridge"], layout::Shape::Abreast),
        ];
        for (n, (sites, shape)) in grounds.into_iter().enumerate() {
            let mut laid = layout::lay_named(plan, &content.fixtures, &mut Rng::new(11 + n as u64), (&sites, shape)).unwrap();
            // Whole cells, the same number either side of the middle.
            laid.half = (laid.half / CELL_M).ceil() * CELL_M;
            let as_laid = raise(&laid);
            assert!(laid.doorways.len() >= 4 && as_laid.doors.len() >= 4, "{sites:?}");
            let beside_prop = |p: Vec2| laid.props.iter().any(|q| solid_of(q).grown(0.6).contains(p));
            let mut dice = Rng::new(97);
            let field = layout::Bounds { min: -laid.half, max: laid.half }.grown(-0.5);
            let off = 4.0 * map::VOXEL_M;
            let about: Vec<Vec2> = (0..9).map(|i| Vec2::new((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * off).collect();
            // Points all over the field, and as many within a body of a wall.
            let points: Vec<(Vec2, bool)> = (0..6000)
                .map(|i| {
                    let near = laid.pieces.get(i / 2 % laid.pieces.len()).filter(|_| i % 2 == 0);
                    near.map_or(field, |p| p.bounds.grown(0.6)).point(0.0, &mut dice)
                })
                .filter(|p| field.contains(*p) && !beside_prop(*p))
                .filter_map(|p| {
                    let here = clear(&as_laid, p);
                    about.iter().all(|d| clear(&as_laid, p + *d) == here).then_some((p, here))
                })
                .collect();
            let stopped = points.iter().filter(|(_, clear)| !clear).count();
            assert!(points.len() > 2500 && stopped > 250, "{sites:?}: {stopped} stopped of {}", points.len());
            for heading in Heading::ALL {
                for mirrored in [false, true] {
                    let frame = Frame { heading, mirrored };
                    let ground = frame.put_ground(laid.clone());
                    let world = raise(&ground);
                    for (p, here) in &points {
                        let near = || {
                            let gap = |b: layout::Bounds| (b.min - *p).max(*p - b.max).max(Vec2::ZERO).length();
                            laid.pieces.iter().min_by(|a, b| gap(a.bounds).total_cmp(&gap(b.bounds))).map(|b| (gap(b.bounds), b.clone()))
                        };
                        assert_eq!(clear(&world, frame.put(*p)), *here, "{sites:?} {frame:?}: a body at {p}, nearest {:?}", near());
                    }
                    // The grid: every cell whose neighbours agree with it.
                    let (cols, rows) = ((laid.half.x * 2.0 / CELL_M) as i32, (laid.half.y * 2.0 / CELL_M) as i32);
                    let middle = |c: i32, r: i32| (Vec2::new(c as f32, r as f32) + 0.5) * CELL_M - laid.half;
                    let (mut open, mut shut) = (0, 0);
                    for r in 2..rows - 2 {
                        for c in 2..cols - 2 {
                            let at = middle(c, r);
                            let was = as_laid.nav.cell(at) == Cell::Open;
                            let agreed = (-1..=1).all(|dr| {
                                (-1..=1).all(|dc| (as_laid.nav.cell(middle(c + dc, r + dr)) == Cell::Open) == was)
                            });
                            if !agreed || beside_prop(at) {
                                continue;
                            }
                            *(if was { &mut open } else { &mut shut }) += 1;
                            let is = world.nav.cell(frame.put(at)) == Cell::Open;
                            assert_eq!(is, was, "{sites:?} {frame:?}: the cell at {at}");
                        }
                    }
                    assert!(open > 2000 && shut > 0, "{sites:?}: {open} open, {shut} shut prove nothing");
                    assert_eq!(world.doors.len(), as_laid.doors.len(), "{frame:?}: doors lost");
                    assert_eq!(laid.doorways.len(), ground.doorways.len());
                    for (before, after) in laid.doorways.iter().zip(&ground.doorways) {
                        assert_eq!(frame.put(before.at), after.at);
                        assert_eq!(after.along.abs(), frame.put(before.along).abs(), "{frame:?}: a door across its wall");
                        // Open through, and shut a wall's breadth past
                        // either jamb if it was.
                        assert_eq!(clear(&world, after.at), clear(&as_laid, before.at), "{frame:?}: the way at {}", after.at);
                        for side in [-1.0, 1.0] {
                            let jamb = before.along * side * (before.width * 0.5 + 0.1);
                            let p = before.at + jamb;
                            if about.iter().any(|d| clear(&as_laid, p + *d) != clear(&as_laid, p)) {
                                continue;
                            }
                            let was = clear(&as_laid, before.at + jamb);
                            assert_eq!(clear(&world, frame.put(before.at + jamb)), was, "{frame:?}: the jamb at {}", after.at);
                        }
                    }
                    for (before, after) in laid.props.iter().zip(&ground.props) {
                        let (a, b) = (frame.put_box(solid_of(before)), solid_of(after));
                        assert!(a.min.distance(b.min) < 1e-3 && a.max.distance(b.max) < 1e-3, "{frame:?}: {} off its place", after.kind);
                    }
                }
            }
        }
    }

    /// Every building's storeys, up or down, are gone through to the last
    /// and back by stairs that meet: the far stairs of one storey stand
    /// where the near ones of the next do.
    #[test]
    fn the_stairs_of_every_building_meet() {
        let content = content();
        for place in POOLS.iter().flat_map(|p| p.iter()).filter(|s| matches!(s.ground, Ground::Storeys(_))) {
            let day = day(|d| d.scenario == place);
            let stages: Vec<Stage> = (0..day.floors)
                .map(|floor| build(&content, &day, Terms { floor, ..Terms::default() }).unwrap().1)
                .collect();
            let at = |s: &Stage, to: To| s.doors.iter().find(|d| d.to == to).map(|d| d.at);
            for w in stages.windows(2) {
                let (on, back) = (at(&w[0], w[0].item_way).unwrap(), at(&w[1], w[1].back).unwrap());
                assert_eq!(on, back, "{}: the stairs do not meet", place.place);
                assert_ne!(w[0].item_way, w[0].back);
            }
        }
    }

    #[test]
    fn outdoor_sites_always_receive_tactical_lamps() {
        let content = content();
        let day = day(|d| d.sites.iter().any(|s| matches!(*s, "causeway" | "bridge" | "yard")));
        let (world, stage) = build(&content, &day, Terms::default()).unwrap();
        assert!(
            world.lamps.len() > stage.doors.len(),
            "outdoor day ({:?}) should have tactical site lamps beyond exits: {}",
            day.sites,
            world.lamps.len()
        );
    }
}
