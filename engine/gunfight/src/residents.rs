//! The street's inhabitants. These are controllers of ordinary people, not
//! extra bodies. References use the same generational identities as lives,
//! carried items and the rest of the whole-arena checkpoint.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::{
    Event, Intent, ItemId, Owner, Pace, PersonId, STEPS_PER_S, World,
    body::{self, Team},
    calendar::day,
    content::items::Serving,
    hearing,
    items::{self, Item, Place, Wear},
    nav::Cell,
    needs, sight, tasks,
};

const HOUR: u64 = 3600;
const THINK: u64 = 6;
const TALK_M: f32 = 2.1;
const CONTACT_M: f32 = 0.86;
const SIGHT_M: f32 = 36.0;
const MEMORY: u64 = 15 * STEPS_PER_S as u64;
// A fresh sighting outranks a competing sound for one second.
const SIGHT_MEMORY: u64 = MEMORY + STEPS_PER_S as u64;

#[derive(Default, Serialize, Deserialize)]
pub struct Residents {
    former: Vec<Former>,
    neighbor: Option<Neighbor>,
    // Reused for one tick, in stable arena order. Not a second census.
    #[serde(skip)]
    living: Vec<PersonId>,
}

#[derive(Serialize, Deserialize)]
struct Former {
    who: PersonId,
    identity: Identity,
    home: Vec2,
    pavement: Vec2,
    gait: f32,
    route: Route,
    // A place, not a live link to whoever made the noise or was seen.
    trail: Option<Trace>,
    next_contact: u64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Trace {
    at: Vec2,
    until: u64,
}

#[derive(Serialize, Deserialize)]
struct Neighbor {
    who: PersonId,
    identity: Identity,
    home: Vec2,
    watch: Vec2,
    // Remember where supplies were put, not where an item is now.
    pantry: Vec<Vec2>,
    route: Route,
    retreat: Option<Trace>,
    talking: Option<Trace>,
    meetings: Vec<Meeting>,
}

#[derive(Serialize, Deserialize)]
struct Meeting {
    visitor: PersonId,
    first: u64,
    at: Vec2,
    due_day: Option<u64>,
    last_trade: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct Identity {
    name: String,
    background: String,
}

fn identity(seed: u32, lot: usize) -> Result<(Identity, &'static str), String> {
    let profile = crate::map::background(seed, lot).ok_or("Invalid address")?;
    let (family, role, shirt) = (profile.family, profile.role, profile.shirt);
    // Surnames are unique within each street, not across town. Draw
    // without replacement for a given family across the four streets.
    let names = [
        "Jo", "Kit", "Sam", "Lee", "Alex", "Ellis", "Ren", "Jules", "Robin", "Ash", "Fran", "Lou",
        "Charlie", "Pat", "Billie", "Quinn",
    ];
    let family_seed = family
        .bytes()
        .fold(u64::from(seed), |h, b| seed::mix(h, u64::from(b)));
    let start = (family_seed % names.len() as u64) as usize;
    let first = names
        .get((start + lot / 7) % names.len())
        .ok_or("Missing given name")?;
    Ok((
        Identity {
            name: format!("{first} {family}"),
            background: role.into(),
        },
        shirt,
    ))
}

fn roll(seed: u32, lot: usize) -> u64 {
    seed::mix(u64::from(seed), lot as u64)
}

// The first runner comes from the arrival pair. Spread the rest across
// streets before filling gaps. Keep the corner shops for scavenging bots.
fn lots(seed: u32, streets: usize) -> Vec<usize> {
    let first = if seed::mix(u64::from(seed), 2).is_multiple_of(2) {
        0
    } else {
        3
    };
    let mut selected = Vec::new();
    for street in 0..streets {
        let mut choices: Vec<_> = (0..6)
            .map(|i| street * 7 + i)
            .filter(|&lot| lot != first && lot != 2)
            .collect();
        choices.sort_by_key(|&lot| seed::mix(roll(seed, lot), 1));
        selected.extend(choices.into_iter().enumerate());
    }
    selected.sort_unstable();
    std::iter::once(first)
        .chain(selected.into_iter().map(|(_, lot)| lot))
        .take((4 + streets).min(7))
        .collect()
}

fn resident(world: &mut World, lot: usize) -> Result<(Identity, String), String> {
    let (_, record) = world
        .settlement
        .places
        .get_mut(lot)
        .ok_or("Missing household")?;
    let (id, shirt) = identity(world.seed, lot)?;
    record.push_str(&format!(
        " Before the outbreak: {}, {}.",
        id.name, id.background
    ));
    Ok((id, format!("clothing.{shirt}")))
}

/// Cell centres near a landmark. A furnished room's centre isn't necessarily
/// open, and even a free supply point can lie near the edge of a nav cell.
fn standing(world: &World, reached: &[bool], near: Vec2) -> Option<Vec2> {
    let still = world.physics.object(Owner::Still)?;
    let center = (near * 2.0).floor() * 0.5 + Vec2::splat(0.25);
    (0..=6i32).find_map(|r| {
        (-r..=r)
            .flat_map(|x| (-r..=r).map(move |y| (x, y)))
            .filter(|(x, y)| x.abs().max(y.abs()) == r)
            .map(|(x, y)| center + Vec2::new(x as f32, y as f32) * 0.5)
            .filter(|&at| world.nav.cell(at) == Cell::Open)
            .filter(|&at| reached.get(world.nav.index(at)) == Some(&true))
            .filter(|&at| body::walk::clear(still, at, 0.0))
            .filter(|&at| {
                world
                    .people
                    .iter()
                    .all(|(_, p)| at.distance(p.at.truncate()) > 1.0)
            })
            .min_by(|a, b| {
                a.distance_squared(near)
                    .total_cmp(&b.distance_squared(near))
            })
    })
}

// These are floor positions, not live links to loot. Taking the last
// item from a room must not change the AI's knowledge of the building.
fn landmarks(
    world: &mut World,
    reached: &[bool],
    lot: usize,
    floors: &[Vec3],
) -> Result<(Vec2, Vec2), String> {
    let (center, _) = world
        .settlement
        .places
        .get(lot)
        .ok_or("Missing street parcel")?;
    let street = world.settlement.street_y(lot);
    let kerb = Vec2::new(center.x, street + (center.y - street).signum() * 3.4);
    let pavement = standing(world, reached, kerb).ok_or("No clear pavement")?;
    for point in floors.iter().skip(lot * 3).take(3) {
        if let Some(room) = standing(world, reached, point.truncate())
            && room.distance(point.truncate()) < 1.0
            && world.nav.path(pavement, room).is_some()
        {
            return Ok((pavement, room));
        }
    }
    // The walking grid can miss a narrow doorway. Keep this patrol out
    // on the street rather than spawning a stranded controller indoors.
    let road = standing(world, reached, Vec2::new(center.x, street)).ok_or("No open road")?;
    Ok((pavement, road))
}

fn dress(world: &mut World, who: PersonId, clothes: &[&str]) -> Result<(), String> {
    for name in clothes {
        let def = world
            .content
            .item_id(name)
            .ok_or_else(|| format!("Missing {name}"))?;
        world
            .items
            .insert(Item::new(def, Place::worn(who, Wear::Dressed)));
    }
    Ok(())
}

// A few days of supplies packed before the outbreak. The first bottle
// has already been opened, so a visitor can top it up straight away.
#[cfg(test)]
fn provision_household(world: &mut World, who: PersonId) -> Result<(), String> {
    for _ in 0..6 {
        needs::stock(world, who)?;
    }
    let bottle = items::stowed(&world.items, who)
        .find_map(|(id, _)| (world.def(id)?.provision()?.kind == Serving::Water).then_some(id))
        .ok_or("No household bottle")?;
    world
        .items
        .get_mut(bottle)
        .ok_or("Missing bottle")?
        .consumed = 1;
    Ok(())
}

/// Only called during initial construction, before publishing the candidate
/// world. Even an entirely dead population is still an occupied street.
pub(crate) fn populate(world: &mut World, floors: &[Vec3]) -> Result<(), String> {
    let residents = &world.settlement.residents;
    if !residents.former.is_empty() || residents.neighbor.is_some() {
        return Err("Street already populated".into());
    }
    let origin = world.settlement.arrival;
    let streets = world.settlement.places.len() / 7;
    if !origin.is_finite() || streets == 0 || world.settlement.places.len() != streets * 7 {
        return Err("Expected six homes and a corner shop".into());
    }
    let reached = world.nav.reachable(origin);
    let faded = world
        .content
        .look_of("look.militia")
        .ok_or("Missing resident look")?;
    for (index, lot) in lots(world.seed, streets).into_iter().enumerate() {
        let (identity, shirt) = resident(world, lot)?;
        let address = roll(world.seed, lot);
        let gait = 0.72 + seed::unit(seed::mix(address, 3)) * 0.26;
        let (pavement, home) = landmarks(world, &reached, lot, floors)?;
        let at = if index == 0 {
            // Charge the sound of arrival, not a live fix on the player.
            standing(world, &reached, origin + Vec2::X * 9.5).ok_or("No clear road at arrival")?
        } else if crate::map::background(world.seed, lot).is_some_and(|b| b.leaving)
            || seed::mix(address, 4).is_multiple_of(2)
        {
            pavement
        } else {
            home
        };
        let who = body::spawn(world, at.extend(0.0), PI);
        let person = world.people.get_mut(who).ok_or("Missing former resident")?;
        person.team = Team::Hostile;
        person.look = faded;
        person.intent.aim = at - Vec2::X;
        dress(
            world,
            who,
            &[&shirt, "clothing.jeans_black", "clothing.work_boots"],
        )?;
        world.settlement.residents.former.push(Former {
            who,
            identity,
            home,
            pavement,
            gait,
            route: Route::default(),
            trail: (index == 0).then_some(Trace {
                at: origin,
                until: world.steps.saturating_add(MEMORY),
            }),
            next_contact: 0,
        });
    }
    // Each shop draws a scavenger. A second one works the first street's
    // houses. They use the same senses and camera limits as room bots.
    for lot in (0..streets).map(|i| i * 7 + 6).chain([2]) {
        let (at, looks) = landmarks(world, &reached, lot, floors)?;
        let seed = seed::mix(roll(world.seed, lot), 5);
        let name = if seed.is_multiple_of(2) {
            "enemy.worker"
        } else {
            "enemy.guard"
        };
        crate::bots::hostile(
            world,
            (name, crate::bots::Posture::Patrol { to: looks }),
            (crate::map::layout::Spot { at, looks }, origin),
            seed as u32,
        )?;
    }
    Ok(())
}

#[derive(Default, Serialize, Deserialize)]
struct Route {
    // Next corner last. Keep following a good route while the destination
    // drifts, and cool down failed searches, including physical stalls.
    corners: Vec<Vec2>,
    goal: Option<Vec2>,
    progress: Option<(Vec2, u64)>,
    search_after: u64,
    blocked_until: u64,
}

impl Route {
    fn blocked(&mut self, now: u64) {
        self.corners.clear();
        self.progress = None;
        self.blocked_until = now.saturating_add(300);
    }

    fn toward(&mut self, world: &mut World, from: Vec2, to: Vec2, speed: f32) -> Intent {
        let now = world.steps;
        let mut intent = Intent {
            aim: to,
            ..Intent::default()
        };
        if from.distance(to) <= 0.32 {
            *self = Self::default();
            return intent;
        }
        if now < self.blocked_until && self.goal.is_some_and(|g| g.distance(to) < 1.5) {
            return intent;
        }
        match self.progress {
            Some((at, since)) if at.distance(from) < 0.28 => {
                if now.saturating_sub(since) > 120 {
                    self.blocked(now);
                    return intent;
                }
            }
            _ => self.progress = Some((from, now)),
        }
        if world.nav.line_clear(from, to) {
            self.corners.clear();
            self.goal = Some(to);
            self.blocked_until = 0;
            intent.walk = (to - from).normalize_or_zero() * speed;
            return intent;
        }
        let moved = self.goal.is_none_or(|g| g.distance(to) > 0.8);
        if now >= self.search_after && (self.corners.is_empty() || moved) {
            self.goal = Some(to);
            self.search_after = now.saturating_add(36);
            self.blocked_until = 0;
            let Some(mut path) = world.nav.path(from, to) else {
                self.blocked(now);
                return intent;
            };
            path.reverse();
            self.corners = path;
        }
        while self.corners.last().is_some_and(|p| p.distance(from) < 0.22) {
            self.corners.pop();
        }
        if let Some(&corner) = self.corners.last() {
            intent.aim = corner;
            intent.walk = (corner - from).normalize_or_zero() * speed;
            intent.vault = world.nav.cell(corner) == Cell::Low;
        } else if !moved {
            // A path ending in the nearest free cell isn't necessarily a
            // path to the observation (for example, across a window).
            self.blocked(now);
        }
        intent
    }
}

fn visible(world: &World, observer: PersonId, other: PersonId, range: f32) -> Option<Vec2> {
    let from = world.people.get(observer)?.at;
    let at = world.people.get(other)?.at;
    if observer == other || !world.up(other) || from.distance_squared(at) > range * range {
        return None;
    }
    let eyes = sight::looker(world, observer)?;
    sight::seen(world, (&eyes, observer), other).map(|_| at.truncate())
}

/// Sight permits glass; conversation and physical contact don't. Test a
/// solid line independently, including the actual positions of door leaves.
fn unobstructed(world: &World, a: PersonId, b: PersonId, range: f32) -> bool {
    let Some((a, b)) = world.people.get(a).zip(world.people.get(b)) else {
        return false;
    };
    let delta = b.at - a.at;
    if delta.length_squared() > range * range {
        return false;
    }
    let Some(dir) = delta.try_normalize() else {
        return true;
    };
    world
        .physics
        .ray_among(a.at + Vec3::Z * 0.85, dir, delta.length(), |_| true)
        .is_none()
}

/// Hear the actual events at the end of the step. Don't let a running pack
/// call itself back, or hundreds of simultaneous impacts drown out a caller.
pub(crate) fn hear(world: &mut World, sounds: &[hearing::Sound]) {
    let residents = &world.settlement.residents;
    if residents.former.is_empty() {
        return;
    }
    // A quiet cue beside one listener can beat a whole burst across town.
    // Skip an occlusion walk once even the open-air level cannot win.
    let cues: Vec<_> = sounds
        .iter()
        .filter(|s| s.maker.is_none_or(|id| !former(residents, id)))
        .collect();
    if cues.is_empty() {
        return;
    }
    let mut residents = std::mem::take(&mut world.settlement.residents);
    let until = world.steps.saturating_add(MEMORY);
    let listen = |f: &mut Former| {
        if !world.up(f.who) || f.trail.is_some_and(|t| t.until > until) {
            return;
        }
        let Some(ear) = world.people.get(f.who).map(|p| p.head()) else {
            return;
        };
        let mut best = world.content.senses.hearing.noise_db;
        for sound in &cues {
            let level = hearing::level_over(world, sound, ear, best);
            if level > best {
                best = level;
                f.trail = Some(Trace {
                    at: sound.at.truncate().round(),
                    until,
                });
            }
        }
    };
    // Keep simultaneous impacts in event order at each ear. Ordinary
    // footsteps don't need to wake the worker pool.
    if cues.len() > 12 {
        use rayon::prelude::*;
        residents.former.par_iter_mut().for_each(listen);
    } else {
        residents.former.iter_mut().for_each(listen);
    }
    world.settlement.residents = residents;
}

impl Former {
    fn think(
        &mut self,
        world: &mut World,
        living: impl Iterator<Item = PersonId>,
        at: Vec2,
        index: u64,
    ) -> Intent {
        let now = world.steps;
        let living_ids: Vec<PersonId> = living.collect();
        let seen = living_ids
            .iter()
            .copied()
            .filter_map(|id| visible(world, self.who, id, SIGHT_M).map(|pos| (id, pos)))
            .min_by(|(_, a), (_, b)| at.distance_squared(*a).total_cmp(&at.distance_squared(*b)));
        if let Some((target, pos)) = seen {
            self.trail = Some(Trace {
                at: pos,
                until: now.saturating_add(SIGHT_MEMORY),
            });
            if unobstructed(world, self.who, target, CONTACT_M) {
                if now >= self.next_contact {
                    let away = (pos - at).normalize_or(Vec2::X);
                    if let Some(p) = world.people.get_mut(target) {
                        // Shared condition, interruption and end-of-step down rules.
                        p.health.hp = (p.health.hp - 12.0).max(0.0);
                        p.health.hit_at = Some(now);
                        p.health.flinch_s = p.health.flinch_s.max(0.14);
                        p.shove += away * 1.4;
                        let hit_at = p.at;
                        let point = p.at + Vec3::Z * (1.0 - p.drop);
                        world.events.push(Event::Wounded {
                            person: target,
                            by: Some(self.who),
                            at: hit_at,
                        });
                        world.events.push(Event::Kicked {
                            by: self.who,
                            at: point,
                            on: Some(target),
                            material: None,
                        });
                        crate::body::health::splatter_wound(world, point, away.extend(0.0), 14.0);
                    }
                    self.next_contact = now.saturating_add(84);
                }
                self.route = Route::default();
                return Intent {
                    aim: pos,
                    ..Intent::default()
                };
            }
        } else if crate::calendar::weather(world).daylight < 0.55
            && let Some(eye) = world.people.get(self.who).map(|p| p.head())
        {
            // In dim light, a sweeping flashlight splash landing in optical
            // view draws infected toward the illuminated patch.
            for id in living_ids {
                let Some(other) = world.people.get(id) else {
                    continue;
                };
                if !other.torch || !world.up(id) {
                    continue;
                }
                let dir = Vec2::from_angle(other.facing);
                let splash = other.at.truncate() + dir * 5.5;
                if splash.distance_squared(at) > 16.0 * 16.0 {
                    continue;
                }
                if sight::clear(world, (eye, splash.extend(0.45)), &sight::matter(world, id)) {
                    let until = now.saturating_add(MEMORY);
                    if self.trail.is_none_or(|t| t.until < until) {
                        self.trail = Some(Trace { at: splash, until });
                    }
                    break;
                }
            }
        }
        if let Some(trace) = self.trail.filter(|t| now < t.until) {
            // Once the empty patch is in plain view, fan out around it.
            // Each runner checks a different direction every two seconds.
            let searching = seen.is_none()
                && at.distance(trace.at) < 3.5
                && (at.distance(trace.at) < 0.4
                    || world
                        .people
                        .get(self.who)
                        .is_some_and(|p| Vec2::from_angle(p.facing).dot(trace.at - at) > 0.0))
                && world.nav.line_clear(at, trace.at);
            let goal = if searching {
                let turn = index * 3 + now / 120 * 3;
                (0..8)
                    .map(|i| trace.at + Vec2::from_angle(((turn + i) % 8) as f32 * PI / 4.0) * 3.0)
                    .find(|&p| world.nav.line_clear(trace.at, p))
                    .unwrap_or(trace.at)
            } else {
                trace.at
            };
            let mut intent = self.route.toward(world, at, goal, self.gait);
            if intent.walk != Vec2::ZERO {
                // Walk tight corners: six running steps can overshoot one.
                if !searching && intent.aim.distance(at) > 0.85 {
                    intent.pace = Pace::Run;
                }
                return intent;
            }
            // A physical stall or failed approach: sidestep during a short
            // cooldown instead of standing still for five seconds.
            if self.route.blocked_until > now {
                self.route.blocked_until = self.route.blocked_until.min(now.saturating_add(60));
                let side = (goal - at).normalize_or_zero().perp();
                if let Some(dir) = [side, -side]
                    .into_iter()
                    .find(|&d| world.nav.line_clear(at, at + d))
                {
                    intent.walk = dir * self.gait;
                }
            }
            return intent;
        }
        // Don't carry a stalled approach or stale search corners into patrol.
        if self.trail.take().is_some() {
            self.route = Route::default();
        }
        // Old habits: drift between the rooms and the pavement, lingering
        // at either end. No random draws tied to loaded time or the camera.
        let outside = ((now / (HOUR / 2)) + index).is_multiple_of(2);
        let goal = if outside { self.pavement } else { self.home };
        self.route.toward(world, at, goal, self.gait * 0.54)
    }
}

impl Neighbor {
    fn meeting(&self, who: PersonId) -> Option<&Meeting> {
        self.meetings.iter().find(|m| m.visitor == who)
    }

    fn think(&mut self, world: &mut World, former: &[Former], at: Vec2) -> Intent {
        let now = world.steps;
        if let Some(danger) = former
            .iter()
            .filter_map(|f| visible(world, self.who, f.who, 9.0))
            .min_by(|a, b| at.distance_squared(*a).total_cmp(&at.distance_squared(*b)))
        {
            self.talking = None;
            let away = (at - danger).normalize_or(Vec2::NEG_X);
            let escape = [away, away.perp(), -away.perp()]
                .into_iter()
                .map(|dir| at + dir * 4.0)
                .find(|&p| world.nav.line_clear(at, p))
                .unwrap_or(self.home);
            self.retreat = Some(Trace {
                at: escape,
                until: now.saturating_add(180),
            });
        }
        if let Some(t) = self.retreat.filter(|t| now < t.until) {
            let mut intent = self.route.toward(world, at, t.at, 0.85);
            intent.pace = Pace::Run;
            return intent;
        }
        if let Some(t) = self.talking.filter(|t| now < t.until) {
            return Intent {
                aim: t.at,
                ..Intent::default()
            };
        }
        // Two short watches per day. Leave a long uninterrupted stretch
        // indoors: needs::step can eat, drink and sleep while we're still.
        let hour = now / HOUR % 24;
        let watching = matches!(hour, 0..=1 | 8);
        if !watching && at.distance(self.home) < 0.4 && now.is_multiple_of(600) {
            self.check_pantry(world, at);
        }
        // Start each watch at the cooperative, then resume the usual route.
        if matches!(hour, 0 | 8)
            && now % HOUR < HOUR / 2
            && let Some(to) = crate::utilities::counter(world)
        {
            if at.distance(to) <= 0.35 {
                crate::utilities::visit(world, self.who);
            }
            let mut intent = self.route.toward(world, at, to, 0.58);
            if intent.walk == Vec2::ZERO {
                intent.aim = world.settlement.arrival;
            }
            return intent;
        }
        let goal = if watching { self.watch } else { self.home };
        let mut intent = self.route.toward(world, at, goal, 0.58);
        if watching && intent.walk == Vec2::ZERO {
            intent.aim = world.settlement.arrival;
        }
        intent
    }

    /// When a bottle runs out or goes missing, try another remembered room.
    /// Never follow a stolen bottle or look into another person's inventory.
    fn check_pantry(&mut self, world: &World, at: Vec2) {
        if self.pantry.len() < 2 {
            return;
        }
        let water = world.items.iter().any(|(id, item)| {
            let Some(pos) = items::ops::position(world, id) else {
                return false;
            };
            pos.truncate().distance(at) < 1.3
                && item.portions(&world.content).is_some_and(|left| left > 0)
                && world
                    .def(id)
                    .and_then(|d| d.provision())
                    .is_some_and(|p| p.kind == Serving::Water)
                && sight::clear(
                    world,
                    (at.extend(0.9), pos + Vec3::Z * 0.06),
                    item.body.as_slice(),
                )
        });
        if !water {
            self.pantry.retain(|&room| room != self.home);
            if let Some(&next) = self.pantry.first() {
                self.home = next;
            }
        }
    }
}

/// A resident or a past life must name exactly one body. Count the whole
/// ledger, so a lost controller cannot silently leave its body frozen.
pub(crate) fn valid(world: &World) -> bool {
    let town = &world.settlement;
    let r = &town.residents;
    let mut known = std::collections::BTreeSet::new();
    let bodies = town
        .lives
        .iter()
        .copied()
        .chain(r.former.iter().map(|f| f.who))
        .chain(r.neighbor.iter().map(|n| n.who))
        .chain(
            world
                .bots
                .minds
                .iter()
                .filter(|(_, m)| m.hostile)
                .map(|(id, _)| *id),
        );
    for id in bodies {
        if !world.people.contains(id) || !known.insert(id) {
            return false;
        }
    }
    known.len() == world.people.len()
        && r.neighbor.iter().all(|n| {
            n.meetings
                .iter()
                .all(|m| known.contains(&m.visitor) && m.at.is_finite() && m.first <= world.steps)
        })
}

#[cfg(test)]
pub(crate) fn arrival_is_heard(world: &World) -> bool {
    world.settlement.residents.former.iter().any(|z| {
        z.trail
            .is_some_and(|t| t.at == world.settlement.arrival && t.until > world.steps)
    })
}

/// Count only zombies still able to pursue, never downed bodies or looters.
pub fn remaining(world: &World) -> usize {
    world
        .settlement
        .residents
        .former
        .iter()
        .filter(|f| world.up(f.who))
        .count()
}

pub fn outbreak(world: &World) -> bool {
    let r = &world.settlement.residents;
    !r.former.is_empty() && r.neighbor.is_none()
}

/// Whether this person is one of the infected, even after falling.
pub fn former(world: &Residents, who: PersonId) -> bool {
    world.former.iter().any(|f| f.who == who)
}

/// On an open approach, step around the runner ahead instead of
/// converging on the same line. The observed goal and pace stay intact.
fn pass_crowd(world: &World, pack: &[Former], index: usize, at: Vec2, intent: &mut Intent) {
    if intent.vault || intent.aim.distance_squared(at) < 4.0 {
        return;
    }
    let Some(forward) = intent.walk.try_normalize() else {
        return;
    };
    let side = forward.perp();
    let mut balance = 0;
    let mut blocked = false;
    for other in pack {
        let Some(p) = world.people.get(other.who) else {
            continue;
        };
        let delta = p.at.truncate() - at;
        if !(0.05..1.65).contains(&forward.dot(delta)) || !world.up(other.who) {
            continue;
        }
        let across = side.dot(delta);
        blocked |= across.abs() < 0.55;
        if across.abs() < 1.4 {
            balance += if across > 0. { 1 } else { -1 };
        }
    }
    if !blocked {
        return;
    }
    let prefer = if balance > 0 || (balance == 0 && index.is_multiple_of(2)) {
        -1.
    } else {
        1.
    };
    for offset in [prefer, -prefer] {
        let step = forward + side * (0.85 * offset);
        if world.nav.line_clear(at, at + step) {
            intent.walk = step.normalize_or_zero() * intent.walk.length();
            return;
        }
    }
}

/// One call before Think. The empty population has no effect on intents,
/// needs, navigation budget or random streams.
pub fn step(world: &mut World) {
    let residents = &world.settlement.residents;
    if residents.neighbor.is_none() && residents.former.is_empty() {
        return;
    }
    let mut residents = std::mem::take(&mut world.settlement.residents);
    let now = world.steps;
    for (id, _) in world.people.iter() {
        if world.up(id) && !residents.former.iter().any(|f| f.who == id) {
            residents.living.push(id);
        }
    }
    for index in 0..residents.former.len() {
        let Some(f) = residents.former.get_mut(index) else {
            continue;
        };
        let who = f.who;
        if !world.up(who) || world.player == Some(who) {
            continue;
        }
        let Some(person) = world.people.get(who) else {
            continue;
        };
        let at = person.at.truncate();
        if now % THINK == index as u64 % THINK {
            let living = residents.living.iter().copied();
            let mut intent = f.think(world, living, at, index as u64);
            if f.trail.is_some() {
                pass_crowd(world, &residents.former, index, at, &mut intent);
            }
            if let Some(p) = world.people.get_mut(who) {
                p.intent = intent;
            }
        }
    }
    residents.living.clear();
    if let Some(n) = &mut residents.neighbor
        && world.player != Some(n.who)
        && world.up(n.who)
        && now.is_multiple_of(THINK)
        && let Some(at) = world.people.get(n.who).map(|p| p.at.truncate())
    {
        let intent = n.think(world, &residents.former, at);
        if let Some(p) = world.people.get_mut(n.who) {
            p.intent = intent;
        }
    }
    world.settlement.residents = residents;
}

fn can_talk(world: &World, who: PersonId, n: &Neighbor) -> bool {
    world.up(who)
        && !world
            .settlement
            .residents
            .former
            .iter()
            .any(|f| f.who == who)
        && visible(world, who, n.who, TALK_M).is_some()
        && unobstructed(world, who, n.who, TALK_M)
        && n.retreat.is_none_or(|t| t.until <= world.steps)
}

/// Only facts learned in conversation, never the host's current state.
pub(crate) fn recollections(world: &World) -> Option<Vec<String>> {
    let n = world.settlement.residents.neighbor.as_ref()?;
    let m = n.meeting(world.player?)?;
    let mut lines = vec![
        format!("Met {} on day {}", n.identity.name, day(m.first)),
        format!("{} from number one", n.identity.background),
    ];
    if let Some(last) = m.last_trade {
        lines.push(format!("Day {last}: traded 1 water for a food bag"));
    }
    if let Some(due) = m.due_day {
        if day(world.steps) > due {
            lines.push(format!("Missed the day {due} trade"));
        } else {
            lines.push(format!("Bring 1 water by day {due}"));
            lines.push("In return: a full bag of food".into());
        }
    }
    Some(lines)
}

/// Only report people the controlled person can actually see. Away from
/// the house, a promise is personal knowledge, not the neighbor's status.
pub fn nearby(world: &World) -> Option<String> {
    let who = world.player?;
    let at = world.me()?.at.truncate();
    if !world.up(who) {
        return None;
    }
    let residents = &world.settlement.residents;
    let closest = residents
        .former
        .iter()
        .filter_map(|f| visible(world, who, f.who, 11.0).map(|p| (f, p.distance(at))))
        .min_by(|(_, a), (_, b)| a.total_cmp(b));
    if let Some((f, distance)) = closest
        && distance < 3.0
    {
        return Some(format!(
            "Zombie close - {} ({})",
            f.identity.name, f.identity.background
        ));
    }
    if !world.settlement.places.is_empty()
        && world
            .bots
            .minds
            .iter()
            .any(|(id, mind)| mind.hostile && visible(world, who, *id, 18.0).is_some())
    {
        return Some("Hostile looter".into());
    }
    if let Some(n) = &residents.neighbor
        && visible(world, who, n.who, 10.0).is_some()
    {
        let Some(m) = n.meeting(who) else {
            return Some(if can_talk(world, who, n) {
                "Living neighbor - G greet".into()
            } else {
                "Living neighbor".into()
            });
        };
        let name = &n.identity.name;
        if can_talk(world, who, n) {
            let cue = match m.due_day {
                Some(due) if day(world.steps) > due => "G discuss missed trade".into(),
                Some(due) => format!("G give 1 water for a full food bag by day {due}"),
                None if m.last_trade == Some(day(world.steps)) => "Trade kept - G chat".into(),
                None if offer(world, n.who).is_err() => "G chat - no trade now".into(),
                None => "G agree: bring 1 water for a full food bag by tomorrow".into(),
            };
            return Some(format!("{name} - {cue}"));
        }
        if closest.is_none() {
            let state = if n.route.blocked_until > world.steps {
                " - path blocked"
            } else {
                ""
            };
            return Some(format!("{name}{state}"));
        }
    }
    if let Some((f, _)) = closest {
        return Some(format!("Zombie - {}", f.identity.background));
    }
    let n = residents.neighbor.as_ref()?;
    let due = n.meeting(who)?.due_day?;
    let name = &n.identity.name;
    Some(if day(world.steps) <= due {
        format!("Promised {name} 1 water by day {due} for a food bag")
    } else {
        format!("Missed day {due} trade with {name}")
    })
}

// Promises aren't reservations: anyone may still eat, drink or move a
// package. Check both halves again at handover, including moves of a pack.
fn free(world: &World, id: ItemId) -> bool {
    !needs::reserved(world, id) && !world.hands.of.values().any(|k| {
        k.doing.iter().map(|d| &d.task).chain(&k.next).any(|task| {
            matches!(task, tasks::Task::Move(m) if m.item == id || items::holds(&world.items, m.item, id))
        })
    })
}

fn offer(world: &World, who: PersonId) -> Result<(ItemId, ItemId), String> {
    let mut bottle = None;
    let mut food = None;
    let mut bags = 0;
    for (id, item) in items::stowed(&world.items, who) {
        let Some(p) = world.def(id).and_then(|d| d.provision()) else {
            continue;
        };
        if !free(world, id) {
            continue;
        }
        match p.kind {
            Serving::Water if item.consumed > 0 => bottle = Some(id),
            Serving::Food if item.consumed < p.portions.get() => {
                bags += 1;
                if item.consumed == 0 {
                    food = Some(id);
                }
            }
            _ => {}
        }
    }
    let bottle = bottle.ok_or("My bottles are full or busy.")?;
    let food = food
        .filter(|_| bags > 1)
        .ok_or("I have no spare full bag of food.")?;
    Ok((bottle, food))
}

struct Exchange {
    from: ItemId,
    into: ItemId,
    food: ItemId,
    place: Place,
}

fn exchange(world: &World, visitor: PersonId, neighbor: PersonId) -> Result<Exchange, String> {
    for who in [visitor, neighbor] {
        let p = world.people.get(who).ok_or("Missing trader")?;
        if tasks::busy(world, who)
            || p.vault.is_some()
            || p.intent.act.is_some()
            || p.intent.use_held
        {
            return Err("Hands busy - trade later".into());
        }
    }
    let (into, food) = offer(world, neighbor)?;
    let from = items::stowed(&world.items, visitor)
        .filter_map(|(id, item)| {
            let p = world.def(id)?.provision()?;
            let left = item.portions(&world.content)?;
            (p.kind == Serving::Water && left > 0 && free(world, id)).then_some((left, id))
        })
        .min()
        .map(|(_, id)| id)
        .ok_or("Bring 1 unreserved water in your pack")?;
    let holders: Vec<_> = items::worn(&world.items, visitor, Wear::Dressed).collect();
    let def = world.items.get(food).ok_or("Missing food")?.def;
    let place = items::room(&world.content, &world.items, def, Some(food), &holders)
        .ok_or("Make room for a bag of food first")?;
    Ok(Exchange {
        from,
        into,
        food,
        place,
    })
}

/// A first introduction is personal. A successor who visits the very same
/// place still has to introduce themselves.
pub fn greet(world: &mut World, who: PersonId) -> Result<String, String> {
    let at = world
        .people
        .get(who)
        .ok_or("Missing visitor")?
        .at
        .truncate();
    let residents = &world.settlement.residents;
    let n = residents
        .neighbor
        .as_ref()
        .filter(|n| can_talk(world, who, n))
        .ok_or("No neighbor close enough to talk")?;
    let today = day(world.steps);
    let meeting = n.meeting(who);
    let pending = meeting.and_then(|m| m.due_day);
    let trade = if pending.is_some_and(|due| today <= due) {
        // Don't spend anything while a higher priority cue hides the terms.
        if world.player != Some(who)
            || needs::sleeping(world)
            || residents
                .former
                .iter()
                .any(|f| visible(world, who, f.who, 11.0).is_some_and(|pos| pos.distance(at) < 3.0))
        {
            return Err("Can't trade now".into());
        }
        Some(exchange(world, who, n.who)?)
    } else {
        None
    };
    let refusal = if meeting.is_some_and(|m| m.last_trade != Some(today) && pending.is_none()) {
        offer(world, n.who).err()
    } else {
        None
    };
    let n = world
        .settlement
        .residents
        .neighbor
        .as_mut()
        .ok_or("Missing neighbor")?;
    let name = &n.identity.name;
    n.talking = Some(Trace {
        at,
        until: world.steps.saturating_add(180),
    });
    if let Some(m) = n.meetings.iter_mut().find(|m| m.visitor == who) {
        if let Some(swap) = trade {
            // Distinct carried IDs and fit proved above, with no intervening
            // inventory mutation. Keep the food's own freshness and both bottles.
            for (id, item) in world.items.iter_mut() {
                if id == swap.from {
                    item.consumed += 1;
                } else if id == swap.into {
                    item.consumed -= 1;
                } else if id == swap.food {
                    item.place = swap.place;
                }
            }
            m.due_day = None;
            m.last_trade = Some(today);
            return Ok(format!(
                "{name}: Promise kept. Took 1 water, gave you a full food bag."
            ));
        }
        if let Some(due) = m.due_day.take() {
            return Ok(format!("{name}: We missed day {due}. That deal is off."));
        }
        if m.last_trade == Some(today) {
            return Ok(format!(
                "{name}: Thanks for today's water. Try again tomorrow."
            ));
        }
        if let Some(why) = refusal {
            let place = if m.at.distance(at) < 3.0 {
                "here"
            } else {
                "nearby"
            };
            return Ok(format!(
                "{name}: We met {place} on day {}. {why}",
                day(m.first)
            ));
        }
        let due = today + 1;
        m.due_day = Some(due);
        let thanks = if m.last_trade.is_some() {
            "Thanks again! "
        } else {
            ""
        };
        return Ok(format!(
            "{name}: {thanks}Agreed. Bring 1 water by day {due} for a full food bag."
        ));
    }
    n.meetings.push(Meeting {
        visitor: who,
        first: world.steps,
        at,
        due_day: None,
        last_trade: None,
    });
    Ok(format!(
        "{name}, {} from number one. I keep watch twice a day.",
        n.identity.background
    ))
}

#[cfg(test)]
pub(crate) use tests::traders;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};

    fn scene(wall: bool) -> World {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).unwrap());
        let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        if wall {
            let concrete = content.materials.id("concrete").unwrap();
            for z in 0..72 {
                for y in -40..40 {
                    still.set(
                        glam::IVec3::new(0, y, z),
                        Some(voxphys_matter::Voxel::new(concrete, 0)),
                    );
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        World::new(content, physics)
    }

    fn neighbor(world: &mut World, at: Vec3) -> PersonId {
        let who = body::spawn(world, at, PI);
        world.settlement.residents.neighbor = Some(Neighbor {
            who,
            identity: Identity {
                name: "Test".into(),
                background: "joiner".into(),
            },
            home: at.truncate(),
            watch: at.truncate() + Vec2::Y * 4.0,
            pantry: Vec::new(),
            route: Route::default(),
            retreat: None,
            talking: None,
            meetings: Vec::new(),
        });
        who
    }

    fn former(world: &mut World, at: Vec3) -> PersonId {
        let who = body::spawn(world, at, PI);
        world.settlement.residents.former.push(Former {
            who,
            identity: Identity {
                name: "Test".into(),
                background: "joiner".into(),
            },
            home: at.truncate(),
            pavement: at.truncate(),
            gait: 0.5,
            route: Route::default(),
            trail: None,
            next_contact: 0,
        });
        who
    }

    #[test]
    fn households_match_the_street_and_each_district_has_life() {
        let mut names = std::collections::BTreeSet::new();
        for seed in 0..20 {
            for lot in 0..7 {
                let record = crate::map::household(seed, lot);
                let (id, _) = identity(seed, lot).unwrap();
                assert!(record.contains(id.name.split_once(' ').unwrap().1));
                assert_eq!(identity(seed, lot).unwrap().0.name, id.name);
                if lot == 0 {
                    names.insert(id.name);
                }
            }
            for streets in [1, 2, 4] {
                let selected = lots(seed, streets);
                assert!((5..=7).contains(&selected.len()));
                assert_eq!(selected, lots(seed, streets));
                assert_eq!(
                    selected
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    selected.len()
                );
                assert!(matches!(selected.first(), Some(0 | 3)));
                for street in 0..streets {
                    assert!(selected.iter().any(|&lot| lot / 7 == street));
                }
            }
        }
        assert!(names.len() > 1);
    }

    pub(crate) fn traders() -> (World, PersonId, PersonId) {
        let mut world = scene(false);
        let host = neighbor(&mut world, Vec3::X);
        let guest = body::spawn(&mut world, Vec3::ZERO, 0.0);
        world.player = Some(guest);
        for who in [host, guest] {
            dress(&mut world, who, &["pack.small"]).unwrap();
        }
        provision_household(&mut world, host).unwrap();
        greet(&mut world, guest).unwrap();
        greet(&mut world, guest).unwrap();
        (world, host, guest)
    }

    fn resume(world: &mut World) {
        let saved = bincode::serialize(&world.settlement.residents).unwrap();
        world.settlement.residents = bincode::deserialize(&saved).unwrap();
    }

    #[test]
    fn a_return_visit_exchanges_real_stock_once_and_only_for_that_visitor() {
        let (mut world, host, guest) = traders();
        let (into, food) = offer(&world, host).unwrap();
        let before = world.items.get(into).unwrap().consumed;
        assert!(greet(&mut world, guest).is_err());
        assert_eq!(world.items.get(into).unwrap().consumed, before);
        assert_eq!(offer(&world, host).unwrap(), (into, food));
        needs::stock(&mut world, guest).unwrap();
        let from = exchange(&world, guest, host).unwrap().from;
        let count = world.items.len();
        world.people.get_mut(guest).unwrap().at = Vec3::NEG_X * 15.0;
        world.steps += 24 * HOUR;
        resume(&mut world);
        assert!(nearby(&world).is_some());
        assert!(greet(&mut world, guest).is_err());
        world.people.get_mut(guest).unwrap().at = Vec3::ZERO;
        greet(&mut world, guest).unwrap();
        assert_eq!(world.items.get(into).unwrap().consumed, before - 1);
        assert_eq!(world.items.get(from).unwrap().consumed, 1);
        assert!(items::stowed(&world.items, guest).any(|(id, _)| id == food));
        resume(&mut world);
        greet(&mut world, guest).unwrap();
        assert_eq!(world.items.get(from).unwrap().consumed, 1);
        assert_eq!(world.items.len(), count);
        let next = body::spawn(&mut world, Vec3::Y, 0.0);
        world.player = Some(next);
        greet(&mut world, next).unwrap();
        let n = world.settlement.residents.neighbor.as_ref().unwrap();
        assert_eq!(n.meeting(guest).unwrap().last_trade, Some(day(world.steps)));
        assert!(n.meeting(next).unwrap().last_trade.is_none());
        assert!(n.meeting(next).unwrap().due_day.is_none());
    }

    #[test]
    fn expired_or_reserved_deliveries_do_not_spend_water() {
        let (mut world, host, guest) = traders();
        needs::stock(&mut world, guest).unwrap();
        let from = exchange(&world, guest, host).unwrap().from;
        needs::step(&mut world);
        needs::act(&mut world, guest, needs::Action::Drink).unwrap();
        assert!(greet(&mut world, guest).is_err());
        needs::act(&mut world, guest, needs::Action::Drink).unwrap();
        world.steps += 48 * HOUR;
        greet(&mut world, guest).unwrap();
        assert_eq!(world.items.get(from).unwrap().consumed, 0);
        let n = world.settlement.residents.neighbor.as_ref().unwrap();
        assert!(n.meeting(guest).unwrap().due_day.is_none());
        assert!(n.meeting(guest).unwrap().last_trade.is_none());
    }

    #[test]
    fn introductions_survive_a_round_trip_but_do_not_pass_to_a_successor() {
        let mut world = scene(false);
        neighbor(&mut world, Vec3::X);
        let first = body::spawn(&mut world, Vec3::ZERO, 0.0);
        world.player = Some(first);
        let introduction = greet(&mut world, first).unwrap();
        resume(&mut world);
        assert_ne!(greet(&mut world, first).unwrap(), introduction);
        let next = body::spawn(&mut world, Vec3::Y, 0.0);
        world.player = Some(next);
        assert_eq!(greet(&mut world, next).unwrap(), introduction);
        assert_ne!(greet(&mut world, first).unwrap(), introduction);
    }

    #[test]
    fn infected_run_after_a_distant_sighting_but_not_behind_them() {
        let mut world = scene(false);
        let z = former(&mut world, Vec3::ZERO);
        body::spawn(&mut world, Vec3::X * 18.0, PI);
        step(&mut world);
        assert_eq!(world.people.get(z).unwrap().intent.walk, Vec2::ZERO);
        body::spawn(&mut world, Vec3::NEG_X * 24.0, 0.0);
        world.steps += THINK;
        step(&mut world);
        let intent = &world.people.get(z).unwrap().intent;
        assert!(intent.walk.x < 0.0);
        assert_eq!(intent.pace, Pace::Run);
    }

    #[test]
    fn infected_hear_a_running_step_behind_them_and_remember_the_place() {
        let mut world = scene(false);
        let z = former(&mut world, Vec3::ZERO);
        let at = Vec3::X * 18.0;
        let by = body::spawn(&mut world, at, PI);
        world.events.push(Event::Footstep { by, at });
        for speed in [1.4, 6.0] {
            world.people.get_mut(by).unwrap().velocity = Vec2::X * speed;
            hearing::hearing(&mut world);
            assert_eq!(
                world.settlement.residents.former[0].trail.is_some(),
                speed > 5.0
            );
        }
        world.events.clear();
        world.people.get_mut(by).unwrap().at += Vec3::Y * 12.0;
        body::walk::pose_one(&mut world, by);
        resume(&mut world);
        world.steps += THINK;
        step(&mut world);
        let intent = &world.people.get(z).unwrap().intent;
        assert!(intent.walk.x > 0.0 && intent.aim.distance(at.truncate()) < 1.0);
    }

    #[test]
    fn infected_turn_and_move_on_a_real_running_stride_out_of_view() {
        let mut world = scene(false);
        let z = former(&mut world, Vec3::ZERO);
        let runner = body::spawn(&mut world, Vec3::X * 16.0, PI / 2.0);
        let intent = &mut world.people.get_mut(runner).unwrap().intent;
        intent.walk = Vec2::Y;
        intent.pace = Pace::Run;
        let mut stepped = false;
        for _ in 0..STEPS_PER_S {
            world.step();
            stepped |= world
                .events
                .iter()
                .any(|event| matches!(event, Event::Footstep { by, .. } if *by == runner));
            if !stepped {
                assert!(world.settlement.residents.former[0].trail.is_none());
            }
        }
        assert!(stepped);
        assert!(world.people.get(z).unwrap().at.x > 0.5);
    }

    #[test]
    fn infected_ignore_the_pack_and_follow_the_loudest_received_cue() {
        let mut world = scene(false);
        let listener = former(&mut world, Vec3::ZERO);
        let runner = former(&mut world, Vec3::Y * 2.0);
        let near = hearing::Sound {
            at: Vec3::X * 6.0,
            db: 70.0,
            maker: None,
            callout: None,
            breach: false,
            near_miss: false,
        };
        let far = hearing::Sound {
            at: Vec3::NEG_X * 30.0,
            db: 75.0,
            ..near
        };
        let pack = hearing::Sound {
            at: Vec3::Y * 2.0,
            db: 90.0,
            maker: Some(runner),
            ..near
        };
        hear(&mut world, &[pack]);
        assert!(
            world
                .settlement
                .residents
                .former
                .iter()
                .all(|f| f.trail.is_none())
        );
        for cues in [[near, far, pack], [pack, far, near]] {
            hear(&mut world, &cues);
            step(&mut world);
            assert!(world.people.get(listener).unwrap().intent.walk.x > 0.0);
            world.steps += THINK;
        }
    }

    #[test]
    fn fresh_noise_behind_an_infected_draws_it_before_it_searches() {
        let here = Vec3::X * 2.;
        let sound = hearing::Sound {
            at: here,
            db: 80.,
            maker: None,
            callout: None,
            breach: false,
            near_miss: false,
        };
        // Each phase is a first cue, not a listener held in place for
        // sixteen seconds (which would trigger stall recovery).
        for phase in 0..8 {
            let mut world = scene(false);
            let z = former(&mut world, Vec3::ZERO);
            world.steps = phase * 120;
            hear(&mut world, &[sound]);
            step(&mut world);
            let intent = &world.people.get(z).unwrap().intent;
            assert!(
                intent.walk.x > 0. && intent.aim.distance(here.truncate()) < 0.5,
                "first movement was toward {:?}",
                intent.aim
            );
        }
    }

    #[test]
    fn distant_noise_cannot_mask_a_nearby_sound_only_this_listener_hears() {
        let mut world = scene(false);
        former(&mut world, Vec3::ZERO);
        let near = hearing::Sound {
            at: Vec3::X * 6.,
            db: 70.,
            maker: None,
            callout: None,
            breach: false,
            near_miss: false,
        };
        let distant = hearing::Sound {
            at: Vec3::NEG_X * 500.,
            db: 71.,
            ..near
        };
        let mut sounds = [distant; 21];
        sounds[10] = near;
        hear(&mut world, &sounds);
        assert_eq!(
            world.settlement.residents.former[0].trail.map(|t| t.at),
            Some(near.at.truncate())
        );
    }

    #[test]
    fn infected_take_an_open_lane_past_a_crowded_approach() {
        let mut world = scene(false);
        crate::nav::build(&mut world, Vec2::splat(10.));
        let follower = former(&mut world, Vec3::X * 7.);
        let leader = former(&mut world, Vec3::X * 6.);
        let cue = hearing::Sound {
            at: Vec3::ZERO,
            db: 80.,
            maker: None,
            callout: None,
            breach: false,
            near_miss: false,
        };
        hear(&mut world, &[cue]);
        step(&mut world);
        let intent = &world.people.get(follower).unwrap().intent;
        assert!(
            intent.walk.x < 0. && intent.walk.y.abs() > 0.1,
            "running straight into another infected"
        );
        assert_eq!(intent.aim, cue.at.truncate());
        assert!(intent.walk.length() <= world.settlement.residents.former[0].gait + 1e-5);
        world.people.get_mut(leader).unwrap().health.down = true;
        world.steps += THINK;
        step(&mut world);
        let direct = &world.people.get(follower).unwrap().intent;
        assert!(direct.walk.x < 0. && direct.walk.y.abs() < 1e-5);
    }

    #[test]
    fn infected_search_past_a_lost_sighting_then_give_up() {
        let mut world = scene(false);
        let z = former(&mut world, Vec3::X * 6.0);
        let by = body::spawn(&mut world, Vec3::ZERO, 0.0);
        step(&mut world);
        world.people.get_mut(by).unwrap().at = Vec3::X * 80.0;
        body::walk::pose_one(&mut world, by);
        world.people.get_mut(z).unwrap().at = Vec3::ZERO;
        body::walk::pose_one(&mut world, z);
        world.steps += 120;
        step(&mut world);
        let intent = &world.people.get(z).unwrap().intent;
        assert!(intent.walk.length() > 0.0 && intent.aim.distance(Vec2::ZERO) < 8.0);
        world.steps += HOUR;
        step(&mut world);
        assert!(world.settlement.residents.former[0].trail.is_none());
        assert!(world.people.get(z).unwrap().intent.walk.x > 0.0);
    }

    #[test]
    fn infected_route_around_a_wall_toward_an_audible_disturbance() {
        let mut world = scene(true);
        crate::nav::build(&mut world, Vec2::splat(8.0));
        let z = former(&mut world, Vec3::X * 3.0);
        let sound = hearing::Sound {
            at: Vec3::new(-3.0, 0.0, 1.0),
            db: 110.0,
            maker: None,
            callout: None,
            breach: false,
            near_miss: false,
        };
        hear(&mut world, &[sound]);
        world.steps += 300;
        step(&mut world);
        let intent = &world.people.get(z).unwrap().intent;
        assert!(
            intent.walk.y.abs() > 0.1,
            "should detour, not freeze or push into the wall"
        );
    }

    #[test]
    fn solid_wall_prevents_conversation_contact_and_cues() {
        let mut world = scene(true);
        let who = body::spawn(&mut world, -Vec3::X * 0.4, 0.0);
        world.player = Some(who);
        neighbor(&mut world, Vec3::X + Vec3::Y);
        former(&mut world, Vec3::X * 0.4);
        let before = world.me().unwrap().health.hp;
        step(&mut world);
        assert_eq!(world.me().unwrap().health.hp, before);
        assert!(nearby(&world).is_none());
        assert!(greet(&mut world, who).is_err());
    }

    #[test]
    fn close_contact_costs_health_but_not_every_think_and_stops_when_down() {
        let mut world = scene(false);
        let who = body::spawn(&mut world, Vec3::ZERO, 0.0);
        let z = former(&mut world, Vec3::X * 0.7);
        let before = world.people.get(who).unwrap().health.hp;
        step(&mut world);
        let after = world.people.get(who).unwrap().health.hp;
        assert!(after < before);
        assert!(world.events.iter().any(|event| matches!(event,
            Event::Wounded {person,by:Some(by),..} if *person == who && *by == z
        )));
        assert!(world.events.iter().any(|event| matches!(event,
            Event::Kicked {by, on: Some(person), ..} if *by == z && *person == who
        )));
        assert!(world.people.get(who).unwrap().shove.length() > 0.1);
        world.events.clear();
        world.steps += THINK;
        step(&mut world);
        assert_eq!(world.people.get(who).unwrap().health.hp, after);
        world.people.get_mut(z).unwrap().health.down = true;
        world.steps += 600;
        step(&mut world);
        assert_eq!(world.people.get(who).unwrap().health.hp, after);
    }

    #[test]
    fn an_idle_neighbor_uses_real_portions_without_a_player() {
        let mut world = scene(false);
        let who = neighbor(&mut world, Vec3::ZERO);
        dress(&mut world, who, &["pack.small"]).unwrap();
        needs::stock(&mut world, who).unwrap();
        let water = world
            .items
            .iter()
            .find_map(|(id, item)| {
                let p = world.def(id)?.provision()?;
                (p.kind == Serving::Water && items::carrier(&world.items, item.place) == Some(who))
                    .then_some(id)
            })
            .unwrap();
        let count = world.items.len();
        let before = world
            .items
            .get(water)
            .unwrap()
            .portions(&world.content)
            .unwrap();
        // Start the clock after the last watch, with fresh needs. The
        // ordinary stage proposes and completes meals without our help.
        world.steps = 10 * HOUR;
        for _ in 0..9 * HOUR {
            step(&mut world);
            needs::step(&mut world);
            world.steps += 1;
        }
        let after = world
            .items
            .get(water)
            .unwrap()
            .portions(&world.content)
            .unwrap();
        assert!(after < before);
        assert_eq!(world.items.len(), count);
    }

    #[test]
    fn watch_and_return_home_need_no_player_and_no_new_supplies() {
        let mut world = scene(false);
        let who = neighbor(&mut world, Vec3::ZERO);
        let count = world.items.len();
        step(&mut world);
        assert!(world.people.get(who).unwrap().intent.walk.y > 0.0);
        world.people.get_mut(who).unwrap().at = Vec3::Y * 4.0;
        world.steps = 3 * HOUR;
        step(&mut world);
        assert!(world.people.get(who).unwrap().intent.walk.y < 0.0);
        assert_eq!(world.items.len(), count);
    }
}
