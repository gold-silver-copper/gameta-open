//! Each bot, at 15 Hz (staggered: a quarter of them each step), perceives
//! (the one sight rule; what it heard came in at the hearing stage),
//! plans, and writes the same `Intent` the player's input writes: where
//! to walk and at what pace, where to look and aim, whether the trigger is
//! pulled.

use std::collections::HashSet;

use glam::{Vec2, Vec3};

use super::{
    data::{Minds, Tactics},
    mind::{Contact, Mind, Plan, Posture, Reaction},
};
use crate::{
    body::Condition,
    content::Content,
    event::{CalloutKind, Event},
    ids::{ItemId, PersonId},
    intent::{Act, Intent, Pace, Stance},
    items,
    nav::{Cell, CoverKind, CoverSpot, Nav, Routed},
    sight,
    world::{STEP_S, World},
};

/// A bot thinks every this many steps: 15 Hz.
pub const THINK_EVERY: u64 = 4;
/// The time between a bot's thoughts (s).
const DT: f32 = THINK_EVERY as f32 * STEP_S;

/// A person's middle sounds are made within (m): its feet, its muzzle out
/// at arm's and a gun's length.
const MAKER_M: f32 = 1.0;

/// How far from a contact news of it may seem to come, for a bot at `at`
/// facing `facing`: how far off the ears place it there, where on the
/// body it was made, and how far it could have walked since.
pub(super) fn spread(content: &Content, at: Vec2, facing: Vec2) -> impl Fn(&Contact) -> f32 {
    let error = content.minds.heard_error_rad;
    let (walk_mps, forget) = (content.senses.hearing.walk_mps, content.minds.forget_s);
    move |c: &Contact| {
        let to = c.at - at;
        let off = facing.angle_to(to.normalize_or(facing)).abs();
        2.0 * error.at(off) * to.length() + MAKER_M + c.age_s().min(forget) * walk_mps
    }
}

/// What the plan asks of the legs and eyes.
struct Steer {
    walk: Vec2,
    pace: Pace,
    aim: Vec2,
}

/// The way to `goal`: straight when the ground between is open, else along
/// a route planned over the grid (again when it is stale).
fn toward(mind: &mut Mind, (nav, minds): (&mut Nav, &Minds), at: Vec2, goal: Vec2) -> Vec2 {
    if nav.line_clear(at, goal) {
        mind.route.waypoints.clear();
        mind.route.failed = false;
        return (goal - at).normalize_or_zero();
    }
    mind.route.age_s += DT;
    let topo = nav.topology_rev();
    let stale = mind.route.nav_rev != topo
        || (mind.route.waypoints.is_empty() && !mind.route.failed)
        || mind.route.age_s > minds.replan_s
        || mind.route.goal.distance(goal) > minds.tactics.replan_far_m;
    if stale {
        // No time left this step: the old way kept, searched again at the
        // next thought.
        let found = match nav.route(at, goal) {
            Routed::Way(way) => Some(way),
            Routed::NoWay => None,
            Routed::Later => return next(mind, (minds, at)),
        };
        mind.route.failed = found.is_none();
        mind.route.waypoints = found.unwrap_or_default().into();
        mind.route.goal = goal;
        mind.route.age_s = 0.0;
        mind.route.nav_rev = topo;
    }
    next(mind, (minds, at))
}

/// The way to the route's next waypoint, those reached let go.
fn next(mind: &mut Mind, (minds, at): (&Minds, Vec2)) -> Vec2 {
    while mind
        .route
        .waypoints
        .front()
        .is_some_and(|w| w.distance(at) < minds.tactics.waypoint_m)
    {
        mind.route.waypoints.pop_front();
    }
    mind.route
        .waypoints
        .front()
        .map_or(Vec2::ZERO, |w| (*w - at).normalize_or_zero())
}

/// Like `toward`, but routes around cells exposed to `threat` using
/// threat-weighted A* (`nav.route_flank`).
fn toward_flank(
    mind: &mut Mind,
    (nav, minds): (&mut Nav, &Minds),
    at: Vec2,
    goal: Vec2,
    threat: Vec2,
) -> Vec2 {
    if at.distance(goal) <= 3.5
        || (nav.line_clear(at, goal) && !nav.grid_los(at.lerp(goal, 0.5), threat))
    {
        mind.route.waypoints.clear();
        mind.route.failed = false;
        return (goal - at).normalize_or_zero();
    }
    mind.route.age_s += DT;
    let topo = nav.topology_rev();
    let stale = mind.route.nav_rev != topo
        || (mind.route.waypoints.is_empty() && !mind.route.failed)
        || mind.route.age_s > minds.replan_s
        || mind.route.goal.distance(goal) > minds.tactics.replan_far_m;
    if stale {
        let found = match nav.route_flank(at, goal, threat, minds.tactics.flank_penalty) {
            Routed::Way(way) => Some(way),
            Routed::NoWay => None,
            Routed::Later => return next(mind, (minds, at)),
        };
        mind.route.failed = found.is_none();
        mind.route.waypoints = found.unwrap_or_default().into();
        mind.route.goal = goal;
        mind.route.age_s = 0.0;
        mind.route.nav_rev = topo;
    }
    next(mind, (minds, at))
}

/// Validates existing cover against `threat` (clearing it automatically if
/// cover voxels were destroyed or the threat flanked around it) and, when
/// needed, acquires a nearby unclaimed cover spot.
fn refresh_cover(
    mind: &mut Mind,
    (nav, minds): (&mut Nav, &Minds),
    (at, threat): (Vec2, Vec2),
    retreat: bool,
    claimed: &[Vec2],
) {
    if let Some(spot) = mind.cover {
        let too_far = spot.at.distance(at) > minds.tactics.cover_radius_m + 3.5;
        let updated = (!too_far).then(|| nav.cover_at(spot.at, threat)).flatten();
        let bad_shelter = !retreat
            && matches!(
                updated,
                Some(CoverSpot {
                    kind: CoverKind::Shelter,
                    ..
                })
            )
            && mind.blocked_s > 0.6;
        if bad_shelter {
            mind.cover = None;
        } else {
            mind.cover = updated;
            if mind.cover.is_some() {
                mind.cover_threat = threat;
            }
        }
    }
    // Marksmen relocate to deeper cover if pushed well inside their ideal range.
    if !retreat && mind.cover_bias >= 0.85 && at.distance(threat) < mind.ideal_m * 0.55 {
        mind.cover = None;
    }
    if mind.cover.is_some() || mind.holds {
        return;
    }
    if !retreat && mind.cover_bias <= 0.15 {
        return;
    }
    let radius = if retreat {
        minds.tactics.cover_radius_m * 1.25
    } else {
        minds.tactics.cover_radius_m * (0.55 + 0.55 * mind.cover_bias)
    };
    if let Some(spot) = nav.cover_near(at, threat, (radius, mind.ideal_m, retreat), claimed) {
        mind.cover = Some(spot);
        mind.cover_threat = threat;
    }
}

/// Emits a throttled vocal callout for a hostile squad member.
fn emit_callout(
    world: &mut World,
    (me, mind): (PersonId, &mut Mind),
    kind: CalloutKind,
    toward: Vec2,
    urgent: bool,
) {
    if !mind.hostile {
        return;
    }
    let allow = if urgent {
        mind.callout_s <= 2.0
    } else {
        mind.callout_s <= 0.0
    };
    if !allow {
        return;
    }
    let Some(at) = world.people.get(me).map(|p| p.at + Vec3::Z * 1.4) else {
        return;
    };
    world.events.push(Event::Callout {
        by: me,
        at,
        kind,
        toward: toward.normalize_or(mind.look),
    });
    mind.callout_s = world.content.minds.tactics.callout_cooldown_s;
}

/// How long a foe seen but not clear to shoot is fought from where it is
/// before closing on it by the walking grid (s): the way round to it
/// (a door) rather than the glass or post between.
const BLOCKED_S: f32 = 1.5;

/// Fighting what it sees of a foe (`target`: where what it sees of them
/// is, never more): closing to its engaging range (or flanking around
/// while blocked), seeking tactical cover when available, or keeping its
/// ideal range by side-stepping.
fn fight(
    mind: &mut Mind,
    ways: (&mut Nav, &Minds),
    at: Vec2,
    target: Vec2,
    claimed: &[Vec2],
) -> Steer {
    let to = target - at;
    let distance = to.length();
    let dir = to.normalize_or_zero();
    let (nav, minds) = ways;
    let t = &minds.tactics;
    let (retreat_share, retreat_side, close_in) = (t.retreat_share, t.retreat_side, t.close_in);
    let mut pace = closing(mind, distance);
    let walk = if mind.holds {
        Vec2::ZERO
    } else if distance > mind.engage_m || mind.blocked_s > BLOCKED_S {
        mind.cover = None;
        if mind.role_flank {
            toward_flank(mind, (&mut *nav, minds), at, target, target)
        } else {
            toward(mind, (&mut *nav, minds), at, target)
        }
    } else {
        refresh_cover(mind, (&mut *nav, minds), (at, target), false, claimed);
        if let Some(spot) = mind.cover {
            let d = at.distance(spot.at);
            if d > 0.45 {
                if d > 1.5 && distance > 4.0 {
                    pace = Pace::Run;
                }
                toward(mind, (&mut *nav, minds), at, spot.at)
            } else {
                Vec2::ZERO
            }
        } else if distance < mind.ideal_m * retreat_share {
            (-dir + dir.perp() * mind.side * retreat_side).normalize_or_zero()
        } else {
            let close = if distance > mind.ideal_m {
                close_in
            } else {
                0.0
            };
            (dir.perp() * mind.side + dir * close).normalize_or_zero()
        }
    };
    // A side-step that would go into a wall goes round it instead, by the
    // route to the foe, and tries the other side next.
    let walk = if walk != Vec2::ZERO && mind.cover.is_none() && !nav_open(nav, at, walk) {
        mind.side = -mind.side;
        toward(mind, (nav, minds), at, target)
    } else {
        walk
    };
    Steer {
        walk,
        pace,
        aim: target,
    }
}

/// The pace it goes at a foe `distance` off (m): beyond its range it walks
/// at least (creeping across a market at someone seventy metres off is no
/// fight).
fn closing(mind: &Mind, distance: f32) -> Pace {
    if distance > mind.engage_m && mind.pace == Pace::Creep {
        Pace::Walk
    } else {
        mind.pace
    }
}

/// The way to a shut leaf of a door within a hand's reach of `at` along
/// `walk` (walked into while the body gets nowhere: its push has no speed
/// to carry it, so the hand swings it, `Act::Interact`), if there is one.
fn shut_door_ahead(world: &World, at: Vec2, walk: Vec2, shut_rad: f32) -> Option<Vec2> {
    const REACH_M: f32 = 1.1;
    let way = walk.normalize_or_zero();
    if way == Vec2::ZERO {
        return None;
    }
    let ahead = at + way * 0.6;
    world
        .doors
        .iter()
        .filter_map(|d| {
            let b = world.physics.body(d.body)?;
            let leaf = (b.pose().rot * Vec3::X).truncate().normalize_or(d.shut);
            let mid = b.middle().truncate();
            let dist = mid.distance(ahead);
            (dist < REACH_M && d.shut.angle_to(leaf).abs() < shut_rad).then_some((dist, mid))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, mid)| (mid - at).normalize_or(way))
}

/// The shut door bot `mind` at `at` works, if any: one it presses on
/// along `walk` getting nowhere (slower than `speed` says is stuck), or,
/// clearing (after a foe), one ahead of it (kicked open: `kicking`).
fn door_to_work(world: &World, mind: &Mind, (at, walk, speed): (Vec2, Vec2, f32)) -> Option<Vec2> {
    let clearing = matches!(mind.plan, Plan::Fight | Plan::Search);
    let stuck = speed < world.content.minds.tactics.stuck_mps;
    // Strictly below `doors::OPEN_RAD` (0.30) when stuck on a slightly-ajar leaf;
    // tight (0.12) while actively moving/clearing so open firefights aren't interrupted.
    let shut_rad = if stuck { 0.27 } else { 0.12 };
    (walk != Vec2::ZERO && (clearing || stuck))
        .then(|| shut_door_ahead(world, at, walk, shut_rad))
        .flatten()
}

/// Whether a body at `at` can take a step or two along `walk`.
fn nav_open(nav: &Nav, at: Vec2, walk: Vec2) -> bool {
    nav.line_clear(at, at + walk.normalize_or_zero() * 0.9)
}

/// Going to where it believes a foe is; flankers route around threat sightlines.
fn search(mind: &mut Mind, (nav, minds): (&mut Nav, &Minds), at: Vec2) -> Steer {
    let Some(belief) = mind.belief().copied() else {
        return idle(mind, (nav, minds), at);
    };
    let to = belief.at - at;
    let distance = to.length();
    let t = &minds.tactics;
    if distance < t.search_near_m || mind.holds {
        if !mind.holds {
            mind.plan = Plan::LookAround {
                left_s: minds.look_around_s,
            };
        }
        return Steer {
            walk: Vec2::ZERO,
            pace: mind.pace,
            aim: belief.at,
        };
    }
    let flank = if distance > t.flank_from_m && mind.blocked_s <= BLOCKED_S {
        to.perp().normalize_or_zero() * mind.side * (distance * t.flank_share).min(t.flank_most_m)
    } else {
        Vec2::ZERO
    };
    let goal = belief.at + flank;
    let goal = if nav.open(goal) { goal } else { belief.at };
    let walk = if mind.role_flank && distance > 4.0 {
        toward_flank(mind, (nav, minds), at, goal, belief.at)
    } else {
        toward(mind, (nav, minds), at, goal)
    };
    Steer {
        walk,
        pace: closing(mind, distance),
        aim: belief.at,
    }
}

fn look_around(mind: &Mind, minds: &Minds, at: Vec2, left_s: f32) -> Steer {
    let t = &minds.tactics;
    let sweep = (minds.look_around_s - left_s) * t.sweep_rate;
    let aim =
        at + Vec2::from_angle(mind.look.to_angle() + sweep.sin() * t.sweep_rad) * t.sweep_look_m;
    Steer {
        walk: Vec2::ZERO,
        pace: Pace::Walk,
        aim,
    }
}

fn fall_back(
    mind: &mut Mind,
    (nav, minds): (&mut Nav, &Minds),
    at: Vec2,
    claimed: &[Vec2],
) -> Steer {
    let threat = mind.belief().map_or(at + mind.look, |b| b.at);
    if !mind.holds {
        refresh_cover(mind, (&mut *nav, minds), (at, threat), true, claimed);
        if let Some(spot) = mind.cover {
            let walk = if at.distance(spot.at) > 0.45 {
                toward(mind, (nav, minds), at, spot.at)
            } else {
                Vec2::ZERO
            };
            return Steer {
                walk,
                pace: Pace::Run,
                aim: threat,
            };
        }
    }
    let away = (at - threat).normalize_or(mind.look);
    let goal = at + away * minds.tactics.fall_back_m;
    let walk = if mind.holds {
        Vec2::ZERO
    } else {
        toward(mind, (nav, minds), at, goal)
    };
    Steer {
        walk,
        pace: Pace::Run,
        aim: threat,
    }
}

/// Crawlers cannot vault. Sample only unbroken, level approaches; keeping
/// a weapon trained on the breach is independent of which way they crawl.
fn shelter(mind: &mut Mind, world: &World, at: Vec2, claimed: &[Vec2]) -> Steer {
    let nav = &world.nav;
    // Protect against the shot line, not every subsequent footstep.
    let threat = if mind.cover_threat != Vec2::ZERO {
        mind.cover_threat
    } else {
        mind.belief().map_or(at + mind.look * 6.0, |c| c.at)
    };
    // Cells already carry a body's radius of padding. Doubling it here
    // rejects crawling parallel to the very wall we want to shelter behind.
    let viable = |to: Vec2| {
        let n = (at.distance(to) * 8.0).ceil().max(1.0) as u32;
        (1..=n).all(|i| nav.cell(at.lerp(to, i as f32 / n as f32)) == Cell::Open)
            && !sight::clear(world, (to.extend(0.45), threat.extend(1.35)), &[])
    };
    let mut spot = mind.cover.and_then(|s| nav.cover_at(s.at, threat)).filter(|s| viable(s.at));
    if spot.is_none() {
        spot = nav.cover_at(at, threat).filter(|s| viable(s.at)).or_else(|| {
            (1..=8).flat_map(|r| (0..16).map(move |k| {
                at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (0.5 * r as f32)
            })).filter_map(|to| nav.cover_at(to, threat))
                .find(|s| viable(s.at) && claimed.iter().all(|p| p.distance(s.at) > 0.8))
        });
    }
    mind.cover = spot;
    mind.cover_threat = threat;
    let walk = spot.filter(|s| at.distance(s.at) >= 0.32)
        .map_or(Vec2::ZERO, |s| (s.at - at).normalize_or_zero());
    Steer { walk, pace: Pace::Creep, aim: mind.belief().map_or(threat, |c| c.at) }
}

/// Sprinting to cover or away from a live grenade.
fn flee_grenade(
    mind: &mut Mind,
    (nav, minds): (&mut Nav, &Minds),
    at: Vec2,
    claimed: &[Vec2],
) -> Steer {
    let threat = mind.flee_from;
    let dist = at.distance(threat);
    // Already safely behind solid cover outside lethal core: duck and hold.
    if dist > 4.0 && !nav.grid_los(at, threat) && nav.cover_at(at, threat).is_some() {
        return Steer {
            walk: Vec2::ZERO,
            pace: Pace::Run,
            aim: threat,
        };
    }
    if let Some(spot) = nav.cover_near(
        at,
        threat,
        (minds.tactics.grenade_flee_m + 3.0, 12.0, true),
        claimed,
    ) && spot.at.distance(threat) > dist.max(3.5)
    {
        let walk = if at.distance(spot.at) > 0.45 {
            toward(mind, (nav, minds), at, spot.at)
        } else {
            Vec2::ZERO
        };
        return Steer {
            walk,
            pace: Pace::Run,
            aim: threat,
        };
    }
    let away = (at - threat).normalize_or(mind.look);
    let goal = at + away * (minds.tactics.grenade_flee_m + 4.0);
    Steer {
        walk: toward(mind, (nav, minds), at, goal),
        pace: Pace::Run,
        aim: threat,
    }
}

fn idle(mind: &mut Mind, (nav, minds): (&mut Nav, &Minds), at: Vec2) -> Steer {
    let still = |aim: Vec2| Steer {
        walk: Vec2::ZERO,
        pace: Pace::Creep,
        aim,
    };
    let look = &minds.idle_look_m;
    let t = &minds.tactics;
    match mind.posture {
        Posture::Guard { face } => still(at + (face - at).normalize_or(mind.look) * look.guard),
        Posture::Ambush => still(mind.home + mind.look * look.ambush),
        Posture::Patrol { to } => {
            let leg = if mind.outbound { to } else { mind.home };
            if leg.distance(at) < t.arrive_m {
                mind.outbound = !mind.outbound;
            }
            let walk = toward(mind, (nav, minds), at, leg);
            let ahead = (walk + mind.look * 0.01).normalize_or(mind.look);
            // The mind playing the player walks to the next room, as a
            // player does; a hostile's beat is crept.
            let pace = if mind.hostile {
                Pace::Creep
            } else {
                Pace::Walk
            };
            Steer {
                walk,
                pace,
                aim: at + ahead * look.patrol,
            }
        }
        Posture::Free if mind.holds => still(at + mind.look * look.free),
        Posture::Free => {
            if mind.pause_s > 0.0 {
                mind.pause_s -= DT;
                return still(at + mind.look * look.free);
            }
            let target = match mind.wander {
                Some(w) if w.distance(at) > t.arrive_m => w,
                Some(_) => {
                    mind.wander = None;
                    mind.pause_s = t.pause_s + t.pause_more_s * mind.roll();
                    mind.look = mind.unit();
                    return still(at + mind.look * look.free);
                }
                None => {
                    let w = mind.home + mind.unit() * minds.wander_m * mind.roll().sqrt();
                    let w = if nav.open(w) { w } else { mind.home };
                    mind.wander = Some(w);
                    w
                }
            };
            let walk = toward(mind, (nav, minds), at, target);
            let ahead = (walk + mind.look * 0.01).normalize_or(mind.look);
            Steer {
                walk,
                pace: Pace::Creep,
                aim: at + ahead * look.free,
            }
        }
    }
}

/// The gun in a bot's hands as it reads it: a round chambered, the
/// rounds left in it, its muzzle's tip and the way its bore points, and
/// how its class is fought with.
#[derive(Debug, Clone, Copy, Default)]
struct Gun {
    armed: bool,
    ready: bool,
    fed: usize,
    muzzle: Option<(Vec3, Vec3)>,
    fight: Option<crate::loadout::FightRow>,
}

fn gun(world: &World, me: PersonId) -> Gun {
    let Some(item) = items::in_hands(&world.items, me).and_then(|i| Some((i, world.items.get(i)?)))
    else {
        return Gun::default();
    };
    let chamber = item.1.rounds.len();
    let magazine = items::fed(&world.items, item.0)
        .and_then(|m| world.items.get(m))
        .map_or(0, |m| m.rounds.len());
    // Where its gun points now (kicked, or pushed off by a wall).
    let muzzle = crate::weapon::muzzle(world, item.0);
    let class = world
        .content
        .item(item.1.def)
        .and_then(|d| d.weapon())
        .map(|w| w.class);
    let fight = class
        .and_then(|c| world.content.plan.loadout.fight.get(&c))
        .copied();
    Gun {
        armed: true,
        ready: chamber > 0 && item.1.cocked,
        fed: chamber + magazine,
        muzzle,
        fight,
    }
}

/// What bot `me`'s hands are to do (`tasks::bot_hands`, threatened if it
/// `sees` a foe), and whether it uses what it holds: another gun drawn when
/// its own is dry (`other_gun`), else the door it presses on swung (`door`).
fn hands(world: &World, me: PersonId, (gun, sees): (Gun, bool), door: bool) -> (Option<Act>, bool) {
    let (act, use_held) = crate::tasks::bot_hands(world, me, sees);
    // A dressing on its way to the hands: its key kept held, or it is put
    // back the moment it arrives (a used one has worked) and drawn again.
    let medical = |i: ItemId| world.def(i).and_then(|d| d.medical()).is_some();
    let drawing = world.hands.get(me).is_some_and(|k| {
        k.doing
            .iter()
            .map(|d| d.task)
            .chain(k.next.iter().copied())
            .any(|t| matches!(t, crate::tasks::Task::Take(i) if medical(i)))
    });
    let use_held = use_held || drawing;
    match other_gun(world, me, gun) {
        Some(key) => (Some(Act::Slot(key)), use_held),
        None if door && act.is_none() => (Some(Act::Interact), use_held),
        None => (act, use_held),
    }
}

/// The key of the first gun bot `me` carries with rounds in it, when its
/// hands are empty or the gun in them is empty with nothing to load it
/// from (its pistol once its rifle is dry, and not the dry rifle again).
fn other_gun(world: &World, me: PersonId, gun: Gun) -> Option<u8> {
    let held = items::in_hands(&world.items, me);
    let dry = held.is_some_and(|g| crate::weapon::is_gun(world, g))
        && gun.fed == 0
        && crate::weapon::loaded(world, me).is_none_or(|l| l.spare_rounds == 0);
    if !(dry || held.is_none()) || crate::tasks::busy(world, me) {
        return None;
    }
    let kept = world.hands.get(me)?;
    let slot = kept.weapons.iter().position(|g| {
        g.is_some_and(|g| {
            let (_, in_gun, magazine) = crate::weapon::state(world, g);
            Some(g) != held && in_gun + magazine > 0
        })
    })?;
    u8::try_from(slot + 1).ok()
}

/// Whether any living friendly stands within `hold_fire_m` of `line`.
fn friendly_in_line(
    world: &World,
    me: PersonId,
    target: Option<PersonId>,
    line: (Vec2, Vec2),
) -> bool {
    let near = world.content.minds.tactics.hold_fire_m;
    let team = world.people.get(me).map(|p| p.team);
    world.people.iter().any(|(id, p)| {
        id != me
            && Some(id) != target
            && Some(p.team) == team
            && p.condition() != Condition::Dead
            && distance_to_segment(p.at.truncate(), line) < near
    })
}

/// Whether the bot may fire at `target` standing at `at` now: no friend
/// near the line to it (the round may go into them), and no matter (but
/// the shooter's own) along the bore for the distance to it (the bore goes
/// where its aim error sends it, so its miss is its own business).
fn clear_to_fire(
    world: &World,
    me: PersonId,
    muzzle: Option<(Vec3, Vec3)>,
    (target, at): (PersonId, Vec2),
) -> bool {
    let Some((tip, way)) = muzzle else {
        return false;
    };
    if friendly_in_line(world, me, Some(target), (tip.truncate(), at)) {
        return false;
    }
    let own = sight::matter(world, me);
    !sight::stopped(
        world,
        (tip, way, at.distance(tip.truncate())),
        sight::but(&own),
    )
}

/// How far `p` is from the segment `a` to `b` (m).
fn distance_to_segment(p: Vec2, (a, b): (Vec2, Vec2)) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// What a bot's eyes take in at a thought: every other person its view
/// could take in by the ground plan (a cheap filter that decides nothing
/// on its own) asked by the sight rule; the rest out of its view.
/// Returns the position of a newly noticed fallen friendly, if any.
fn perceive(
    world: &World,
    (me, mind): (PersonId, &mut Mind),
    ctx: &Context<'_>,
) -> Option<Vec2> {
    let content = &world.content;
    let minds = &content.minds;
    mind.age(minds, DT);
    let (Some(looker), Some(at)) = (
        sight::looker(world, me),
        world.people.get(me).map(|p| p.at.truncate()),
    ) else {
        return None;
    };
    let spread = spread(content, at, looker.facing);
    let view = looker.view;
    let half = content.people.rig.torso.radius_m;
    // How high a standing figure stands (m): a far one stands up a small
    // angle, and is noticed as much more slowly as it is smaller than
    // `notice_angle_rad`.
    let tall = content.people.rig.shoulder_m + 2.0 * content.people.rig.head_m;
    let mut saw_dead_friend = None;
    for (other, p) in world.people.iter() {
        if other == me {
            continue;
        }
        let friend = ctx.hostiles.contains(&other) == mind.hostile;
        // The dead are looked at only by those who knew of them: seen
        // lying dead, they are no longer fought or looked for.
        let dead = p.condition() != Condition::Up || ctx.resolved.contains(&other);
        if dead && !mind.contacts.iter().any(|c| c.person == Some(other)) {
            continue;
        }
        let to = p.at.truncate() - looker.eye.truncate();
        let soft = view.fade_m.max(to.length() * view.edge_rad);
        let check_torch_beam = |mind: &mut Mind| {
            if !mind.hostile || friend || dead || !p.torch || to.length_squared() > 14.0 * 14.0 {
                return;
            }
            let beam_dir = Vec2::from_angle(p.facing);
            for &reach in &[3.5f32, 1.8] {
                let splash = p.at.truncate() + beam_dir * reach;
                let to_splash = splash - looker.eye.truncate();
                let splash_dist = to_splash.length();
                let splash_soft = view.fade_m.max(splash_dist * view.edge_rad);
                if splash_dist <= 11.0
                    && view.outside(looker.facing, to_splash) <= splash_soft
                    && !sight::smoke_blocks(world, looker.eye, splash.extend(0.45))
                    && sight::clear(
                        world,
                        (p.at + Vec3::Z * 1.2, splash.extend(0.45)),
                        &sight::matter(world, other),
                    )
                    && sight::clear(
                        world,
                        (looker.eye, splash.extend(0.45)),
                        &sight::matter(world, me),
                    )
                {
                    mind.alert_s = mind.alert_s.max(minds.tactics.alert_hold_s);
                    let cue = splash.lerp(p.at.truncate(), 0.45);
                    mind.news(cue, &spread, true);
                    break;
                }
            }
        };
        // (The mind playing the player has the screen: all round it.)
        if mind.hostile && view.outside(looker.facing, to) > soft + half {
            mind.unseen(minds, other, DT);
            check_torch_beam(mind);
            continue;
        }
        let glimpse = sight::seen(world, (&looker, me), other).map(|g| {
            let stands = tall / g.at.distance(looker.eye).max(0.1);
            let torch_boost = if !dead && p.torch {
                let beam_dir = Vec2::from_angle(p.facing);
                let toward_me = (looker.eye.truncate() - p.at.truncate()).normalize_or_zero();
                if beam_dir.dot(toward_me) > -0.35 {
                    1.45
                } else {
                    1.15
                }
            } else {
                1.0
            };
            (
                (g.share * (stands / minds.notice_angle_rad).min(1.0) * torch_boost).min(1.0),
                g.at,
            )
        });
        if dead {
            mind.unseen(minds, other, DT);
            if glimpse.is_some() {
                mind.seen_dead(other);
                if friend {
                    saw_dead_friend = Some(p.at.truncate());
                }
            }
            continue;
        }
        mind.sighted((minds, &spread), (other, friend), glimpse, DT);
        if glimpse.is_none() {
            check_torch_beam(mind);
        }
    }
    let hostile = mind.hostile;
    mind.choose(at, |c| hostile || super::on_camera(world, c.at));
    saw_dead_friend
}

/// How long a bot that found itself stuck backs off for (s).
const BACK_OFF_S: f32 = 0.5;

/// A bot pushing and getting nowhere backs off aslant for a moment, then
/// tries the other side and plans again. Returns the way it walks.
fn unstick(mind: &mut Mind, tactics: &Tactics, walk: Vec2, speed: f32) -> Vec2 {
    if mind.back_off_s > 0.0 {
        mind.back_off_s -= DT;
        return mind.back_off;
    }
    if walk != Vec2::ZERO && speed < tactics.stuck_mps {
        mind.stuck_s += DT;
    } else {
        mind.stuck_s = 0.0;
    }
    if mind.stuck_s > tactics.stuck_s {
        mind.stuck_s = 0.0;
        mind.side = -mind.side;
        mind.route = Default::default();
        mind.wander = None;
        mind.back_off = (-walk + walk.perp() * mind.side).normalize_or_zero();
        mind.back_off_s = BACK_OFF_S;
        return mind.back_off;
    }
    walk
}

/// The quick key of a frag grenade bot `me` carries, and where to throw
/// it, if it means to now (`Throws`): at the foe it fights or looks for,
/// out of sight and lately placed, in its throwing range, no friend near
/// there, the arc to it clear (`lands_near`), and its own roll.
fn grenade(
    world: &World,
    (me, mind): (PersonId, &mut Mind),
    at: Vec2,
    hostiles: &[PersonId],
) -> Option<(u8, Vec2)> {
    let content = &world.content;
    let w = &content.minds.throws;
    let foe = mind.belief().copied()?;
    let distance = foe.at.distance(at);
    let wants = matches!(mind.plan, Plan::Fight | Plan::Search)
        && !foe.sees
        && foe.age_s() <= w.fresh_s
        && (w.near_m..=w.far_m).contains(&distance)
        && !crate::tasks::busy(world, me);
    if !wants {
        return None;
    }
    let kept = world.hands.get(me)?;
    let frag = |d| {
        content.item(d).and_then(|d| d.grenade()).is_some_and(|g| {
            g.kind == crate::content::items::GrenadeKind::Frag
                && items::first_stowed(&world.items, me, d).is_some()
        })
    };
    let slot = kept.quick.iter().position(|q| q.is_some_and(frag))?;
    let key = u8::try_from(slot + crate::tasks::WEAPON_SLOTS + 1).ok()?;
    let friend_near = world.people.iter().any(|(id, p)| {
        id != me
            && hostiles.contains(&id) == mind.hostile
            && p.condition() != Condition::Dead
            && p.at.truncate().distance(foe.at) < w.clear_m
    });
    if friend_near || mind.roll() >= 1.0 - (-w.rate_per_s * DT).exp() {
        return None;
    }
    lands_near(world, me, foe.at).then_some((key, foe.at))
}

/// Tactical screening smoke: a bot carrying a smoke grenade deploys it between
/// itself and a threat when retreating under fire or advancing across an open
/// sightline without an existing smoke cloud nearby.
fn smoke_grenade(
    world: &World,
    (me, mind): (PersonId, &mut Mind),
    at: Vec2,
) -> Option<(u8, Vec2)> {
    let content = &world.content;
    let w = &content.minds.throws;
    let foe = mind.belief().copied()?;
    let distance = foe.at.distance(at);
    let retreating = mind.plan == Plan::FallBack && foe.age_s() <= 4.0;
    let open_advance = mind.plan == Plan::Search
        && (7.0..=20.0).contains(&distance)
        && foe.age_s() <= 3.5
        && world.nav.grid_los(at, foe.at);
    if !(retreating || open_advance) || crate::tasks::busy(world, me) {
        return None;
    }
    let target = if retreating {
        at.lerp(foe.at, 0.30)
    } else {
        at.lerp(foe.at, 0.45)
    };
    if world
        .smokes
        .iter()
        .any(|s| s.at.truncate().distance_squared(target) < 4.5 * 4.5)
    {
        return None;
    }
    let kept = world.hands.get(me)?;
    let smoke = |d| {
        content.item(d).and_then(|d| d.grenade()).is_some_and(|g| {
            g.kind == crate::content::items::GrenadeKind::Smoke
                && items::first_stowed(&world.items, me, d).is_some()
        })
    };
    let slot = kept.quick.iter().position(|q| q.is_some_and(smoke))?;
    let key = u8::try_from(slot + crate::tasks::WEAPON_SLOTS + 1).ok()?;
    if mind.roll() >= 1.0 - (-w.rate_per_s * 1.4 * DT).exp() {
        return None;
    }
    lands_near(world, me, target).then_some((key, target))
}

/// Whether a grenade `me` threw now toward `to` would first touch matter
/// (its own body's aside) within `land_m` of it: its flight reckoned on
/// the throw's arc, as the throw launches it, drag and spin left out.
fn lands_near(world: &World, me: PersonId, to: Vec2) -> bool {
    /// The flight read in pieces this long (s), for at most this long.
    const PIECE_S: f32 = 1.0 / 30.0;
    const FLIGHT_S: f32 = 4.0;
    let Some(p) = world.people.get(me) else {
        return false;
    };
    let (mut from, mut velocity) = crate::weapon::throw::launch(p.at, to, p.facing);
    let own = sight::matter(world, me);
    let among = sight::but(&own);
    let gravity = Vec3::NEG_Z * crate::world::G;
    let land = world.content.minds.throws.land_m;
    for _ in 0..(FLIGHT_S / PIECE_S) as usize {
        let next = from + velocity * PIECE_S + gravity * (0.5 * PIECE_S * PIECE_S);
        let d = next - from;
        let length = d.length();
        if let Some(hit) = world
            .physics
            .ray_among(from, d / length.max(1e-6), length, &among)
        {
            let touch = from + d / length.max(1e-6) * hit.t_in;
            return touch.truncate().distance(to) <= land;
        }
        (from, velocity) = (next, velocity + gravity * PIECE_S);
    }
    false
}

/// Whether bot `me` (hostile or not) may fairly fire at a foe at `foe`:
/// nobody is shot by someone the player cannot see. A hostile shooter
/// must be on the picture and seen (`may_fire`); the player's side, its
/// foe on the camera. Off it, the shooter comes on and holds its fire.
fn fair(world: &World, (me, hostile): (PersonId, bool), foe: Vec2) -> bool {
    if hostile {
        super::may_fire(world, me)
    } else {
        super::on_camera(world, foe)
    }
}

/// Whether bot `me` fires at this thought, how far its aim goes off (its
/// error, laid across the line) and at what height.
fn firing(
    world: &World,
    (me, mind): (PersonId, &mut Mind),
    (at, seen, fair): (Vec2, Option<Contact>, bool),
    (gun, surprised, wounded): (Gun, bool, bool),
) -> (bool, Vec2, Option<f32>) {
    let minds = &world.content.minds;
    // The gun brought onto a newly seen foe takes its time; so does the
    // sight picture found again after each shot. A moment's loss of it
    // (behind a post, past the frame's edge) does not, but once it has none
    // for long enough its aim has gone all the way back, it does.
    let target = seen.filter(|_| fair);
    let foe = target.and_then(|c| c.person);
    if foe.is_some() && foe != mind.on {
        // Only finding a foe from nothing takes the time: choosing between
        // two in view each thought would never let it fire.
        if mind.on.is_none() {
            mind.settle_s = if surprised {
                minds.surprised_acquire_s
            } else {
                minds.acquire_s
            };
        }
        mind.on = foe;
    }
    if foe.is_none() {
        mind.poor = (mind.poor + DT / minds.aim.lost_s).min(1.0);
        if mind.poor >= 1.0 {
            mind.on = None;
        }
    }
    if wounded {
        mind.poor = 1.0;
    }
    mind.settle_s = (mind.settle_s - DT).max(0.0);
    let aimed = mind.plan == Plan::Fight && gun.ready && target.is_some();
    let can = aimed
        && target.is_some_and(|c| {
            c.person
                .is_some_and(|p| clear_to_fire(world, me, gun.muzzle, (p, c.at)))
        });
    // A new pull for each shot, a burst's held for its length.
    let fresh = can && mind.settle_s <= 0.0 && !mind.pulled;
    let held = can && mind.burst_left_s > 0.0;
    let mut trigger = fresh || held;
    // Seen but no shot taken (through a window's glass, past a post, a
    // gap it shows in and out of, never long enough to settle on): the
    // longer it lasts, the surer it goes round (`fight`, `search`). Kept
    // while it shows in and out; gone with a shot, or once nothing is known.
    mind.blocked_s = match (trigger, aimed) {
        (true, _) => 0.0,
        (false, true) => mind.blocked_s + DT,
        (false, false) if mind.belief().is_none() => 0.0,
        (false, false) => mind.blocked_s,
    };
    let mut off = Vec2::ZERO;
    let mut aim_z = seen.and_then(|c| c.z).filter(|_| mind.plan == Plan::Fight);
    if !trigger
        && mind.suppress_chance > 0.0
        && gun.ready
        && gun.fed > 0
        && matches!(mind.plan, Plan::Fight | Plan::Search)
        && let Some(c) = mind.belief().copied()
        && !c.sees
        && c.seen_s <= minds.tactics.suppress_fresh_s
        && self::fair(world, (me, mind.hostile), c.at)
        && let Some((tip, _)) = gun.muzzle
        && let Some(gun_id) = items::in_hands(&world.items, me)
    {
        let dist = c.at.distance(tip.truncate());
        let in_range = (1.5..=mind.engage_m).contains(&dist);
        let clear_allies = !friendly_in_line(world, me, c.person, (tip.truncate(), c.at));
        let want_burst = mind.suppress_left_s > 0.0
            || (mind.settle_s <= 0.0
                && !mind.pulled
                && mind.roll() < mind.suppress_chance * DT * 2.5);
        if in_range && clear_allies && want_burst {
            let target_z = c.z.unwrap_or(1.1);
            let aim_pt = c.at.extend(target_z);
            let way = (aim_pt - tip).normalize_or_zero();
            let own: HashSet<u32> = sight::matter(world, me).into_iter().map(|b| b.0).collect();
            if way != Vec3::ZERO
                && crate::rounds::can_penetrate(world, gun_id, (tip, way, dist), &own)
            {
                if mind.suppress_left_s <= 0.0 {
                    mind.suppress_left_s = 0.4;
                    mind.settle_s = mind.refire_s * 1.4;
                    mind.roll_miss();
                }
                let suppress_pull = !mind.pulled || gun.fight.is_some_and(|r| r.burst_s > 0.0);
                trigger = suppress_pull;
                let dir = (c.at - at).normalize_or_zero();
                let error = minds.aim.error_rad(0.85, dist, 0.0) * mind.skill * dist;
                off = dir.perp() * mind.miss.x * error;
                aim_z = Some(target_z);
            } else {
                mind.suppress_left_s = 0.0;
            }
        }
    }
    mind.pulled = trigger;
    mind.burst_left_s = (mind.burst_left_s - DT).max(0.0);
    if fresh {
        let row = gun.fight;
        mind.settle_s = mind.refire_s * row.map_or(1.0, |r| r.refire);
        mind.burst_left_s = row.map_or(0.0, |r| r.burst_s);
        mind.poor *= minds.aim.tighten;
        mind.roll_miss();
    }
    if let Some(c) = target
        && let Some(p) = c.person.and_then(|p| world.people.get(p))
    {
        let distance = (c.at - at).length();
        let dir = (c.at - at).normalize_or_zero();
        let error = minds
            .aim
            .error_rad(mind.poor, distance, p.velocity.length())
            * mind.skill
            * distance;
        off = dir.perp() * mind.miss.x * error;
        // At the middle of its torso, off by its miss; never the head first.
        aim_z = Some(p.rig.at(crate::body::Part::Torso).z - p.at.z + mind.miss.y * error);
    }
    (trigger, off, aim_z)
}

/// Kicks in place of what bot `me`'s hands would do: clearing (after a
/// foe), the shut door it presses on is kicked open, not pushed; a foe
/// seen at `seen` within a leg's reach, its gun not ready to fire (dry,
/// not chambered, put away), is kicked away.
fn kicking(
    world: &World,
    (me, mind, gun): (PersonId, &Mind, &Gun),
    (at, seen): (Vec2, Option<Vec2>),
    (act, aim, trigger): (&mut Option<Act>, &mut Vec2, &mut bool),
) {
    if *act == Some(Act::Interact) && matches!(mind.plan, Plan::Fight | Plan::Search) {
        *act = Some(Act::Kick);
    }
    let shove_m = world.content.minds.tactics.shove_m;
    if let Some(foe) = seen.filter(|f| f.distance(at) < shove_m)
        && !(gun.armed && gun.ready && gun.fed > 0)
        && !crate::tasks::busy(world, me)
    {
        (*act, *aim, *trigger) = (Some(Act::Kick), foe, false);
    }
}

/// Shared per-step awareness passed into each bot's thought.
struct Context<'a> {
    hostiles: &'a [PersonId],
    resolved: &'a [PersonId],
    grenades: &'a [(Vec3, f32)],
    claimed: &'a [Vec2],
    squad_active: usize,
    squad_flankers: usize,
}

/// Break contact along a clear lane leading away from the last known
/// threat, not merely to a point on the other side of a wall.
fn exit(world: &World, me: PersonId, at: Vec2, threat: Vec2) -> Option<Vec2> {
    let away = (at - threat).try_normalize()?;
    let room = world.run.rooms.iter().find(|r| r.hostiles.contains(&me));
    [0.0, 0.7, -0.7, 1.25, -1.25].into_iter()
        .map(|turn| at + Vec2::from_angle(turn).rotate(away) * 10.0)
        .find(|&to| {
            room.is_none_or(|r| to.clamp(r.min, r.max).distance(to) > 1.0)
                && world.nav.line_clear(at, to)
        })
}

/// Confidence erodes under sustained, locally witnessed pressure. Being
/// busy, drawing a dressing or reloading is not running out of ammunition.
fn react(world: &World, me: PersonId, mind: &mut Mind, at: Vec2, gun: Gun, crawl: bool) {
    if !mind.hostile {
        return;
    }
    if let Reaction::Flight(to) = mind.reaction {
        if at.distance(to) < 0.65 {
            // Crossing the line with pursuit still on our heels does not
            // count. Find another exit or give up if cornered.
            let followed = mind.belief().is_some_and(|c| c.age_s() < 1.5 && at.distance(c.at) < 6.0);
            let watched = world.player.is_some()
                && super::on_camera(world, at)
                && super::player_sees(world, me);
            if !followed && !watched {
                mind.reaction = Reaction::Escaped;
            } else {
                let threat = mind.belief().map_or(mind.home, |c| c.at);
                mind.reaction = if !crawl && let Some(next) = exit(world, me, at, threat) {
                    Reaction::Flight(next)
                } else {
                    Reaction::Surrender
                };
            }
            return;
        } else if !crawl && world.nav.line_clear(at, to) && mind.back_off_s <= 0.0 {
            return;
        }
    }
    let isolated = !mind.contacts.iter().any(|c| c.friend && c.seen_s < 3.0 && at.distance(c.at) < 12.0);
    let lost = mind.loss_s > 0.0;
    let pinned = mind.pressure_s > 0.0;
    let hurt = world.people.get(me).is_some_and(|p| p.health.hp < world.content.people.health.hp * 0.5);
    let dry = gun.fed == 0 && !crate::tasks::busy(world, me)
        && crate::weapon::loaded(world, me).is_some_and(|g| g.spare_rounds == 0)
        && other_gun(world, me, gun).is_none();
    let stress = if pinned || mind.shaken_s > 0.0 {
        0.17 + if isolated { 0.10 } else { 0.0 } + if lost { 0.28 } else { 0.0 }
    } else { -0.14 };
    mind.nerve = (mind.nerve - stress * DT).clamp(0.0, 1.0);
    let broken = mind.nerve < 0.22 && (lost || pinned);
    let cornered = mind.sees && mind.belief().is_some_and(|c| at.distance(c.at) < 6.0);
    mind.reaction = if (dry || broken) && (isolated || lost) && let Some(c) = mind.belief() {
        if !crawl && let Some(to) = exit(world, me, at, c.at) {
            Reaction::Flight(to)
        } else if cornered && mind.shaken_s <= 0.0 && (dry || hurt && lost) {
            Reaction::Surrender
        } else {
            Reaction::Panic
        }
    } else if pinned && mind.nerve < 0.65 {
        Reaction::Panic
    } else if !mind.sees && (crawl || hurt && (lost || mind.alert_s > 0.0)) {
        Reaction::Ambush
    } else {
        Reaction::Normal
    };
}

fn stand_down(world: &mut World, me: PersonId, mind: &mut Mind) {
    mind.plan = Plan::Idle;
    mind.cover = None;
    mind.role_flank = false;
    mind.contacts.clear();
    mind.choose(Vec2::ZERO, |_| false);
    world.hands.of.remove(&me);
    if mind.reaction == Reaction::Surrender {
        let mut loose: Vec<_> = items::worn(&world.items, me, items::Wear::Palm).collect();
        loose.extend(items::in_hands(&world.items, me));
        for item in loose {
            items::ops::lay_loose(world, me, item);
        }
    }
    if let Some(p) = world.people.get_mut(me) {
        p.intent = Intent { aim: p.intent.aim, stance: Stance::Crouch, ..Intent::default() };
        p.torch = false;
    }
}

/// One thought of bot `me`: perceive, plan, write its intent.
fn thought(world: &mut World, (me, mind): (PersonId, &mut Mind), ctx: &Context<'_>) {
    let was_seeing = mind.sees;
    let was_plan = mind.plan;
    let saw_dead_friend = perceive(world, (me, &mut *mind), ctx);
    super::trail::notice(world, me, mind);
    let content = world.content.clone();
    let minds = &content.minds;
    let Some((at, speed)) = world
        .people
        .get(me)
        .map(|p| (p.at.truncate(), p.velocity.length()))
    else {
        return;
    };
    if let Some(dead_at) = saw_dead_friend {
        mind.loss_s = 12.0;
        mind.alert_s = mind.alert_s.max(minds.tactics.alert_hold_s);
        emit_callout(
            world,
            (me, &mut *mind),
            CalloutKind::ManDown,
            dead_at - at,
            false,
        );
    }
    // React to any live grenade nearby (landed/rolling or visible close by).
    let flee_r = minds.tactics.grenade_flee_m;
    if let Some((gpos, _)) = ctx
        .grenades
        .iter()
        .copied()
        .filter(|(gpos, gspeed)| {
            let d = gpos.truncate().distance(at);
            d <= flee_r
                && ((*gspeed < 8.0 && gpos.z < 1.5)
                    || (d < 4.5 && world.nav.grid_los(at, gpos.truncate())))
        })
        .min_by(|(a, _), (b, _)| {
            a.truncate()
                .distance_squared(at)
                .total_cmp(&b.truncate().distance_squared(at))
        })
    {
        if mind.flee_grenade_s <= 0.0 {
            emit_callout(
                world,
                (me, &mut *mind),
                CalloutKind::FragOut,
                gpos.truncate() - at,
                true,
            );
        }
        mind.flee_grenade_s = 1.6;
        mind.flee_from = gpos.truncate();
        mind.alert_s = mind.alert_s.max(minds.tactics.alert_hold_s);
    }
    // The mind playing the player goes for the next room's hostiles.
    let kept = match mind.posture {
        Posture::Patrol { to } => Some(to),
        _ => None,
    };
    if !mind.hostile
        && let Some(to) = super::next_room(world, at, kept, ctx.resolved)
    {
        mind.posture = Posture::Patrol { to };
        mind.outbound = true;
    }
    // What it fights is what it sees, never more.
    let seen = mind.belief().copied().filter(|c| c.sees);
    let fair = seen.is_none_or(|c| fair(world, (me, mind.hostile), c.at));
    let gun = gun(world, me);
    if let Some(row) = gun.fight {
        mind.engage_m = row.engage_m;
        mind.ideal_m = row.ideal_m;
    }
    let surprised = mind.plan == Plan::Idle && !mind.alert && mind.alert_s <= 0.0;
    // A fresh wound shakes it off the fight for a while.
    let gone = world
        .people
        .get(me)
        .map_or(0, |p| p.health.wounds.len() as u32);
    if gone > mind.gone {
        mind.shaken_s = mind.shakes_s;
        mind.cover = None;
        mind.cover_threat = world.people.get(me).and_then(|p| p.health.push)
            .and_then(|(_, push)| push.truncate().try_normalize())
            .map_or(Vec2::ZERO, |way| at - way * 5.0);
        mind.alert_s = minds.tactics.alert_hold_s;
        mind.combat_quiet_s = 0.0;
        // Hit by someone it cannot see (through a wall): it holds its post
        // no longer, and goes after where the shot came from.
        mind.holds &= seen.is_some();
        let toward = mind.belief().map_or(mind.look, |c| c.at - at);
        emit_callout(
            world,
            (me, &mut *mind),
            CalloutKind::UnderFire,
            toward,
            false,
        );
    }
    let was_gone = std::mem::replace(&mut mind.gone, gone);
    mind.shaken_s = (mind.shaken_s - DT).max(0.0);
    let shaken = mind.shaken_s > 0.0;
    let helpless = !gun.armed || gun.fed == 0;
    let wounded_treat = seen.is_none()
        && world.people.get(me).is_some_and(|p| p.health.bleed_hp_s() > crate::tasks::treat::WORTH_HP_S)
        && crate::tasks::treat::key_for(world, me).is_some();
    if let Some(c) = seen {
        mind.alert_s = minds.tactics.alert_hold_s;
        mind.combat_quiet_s = 0.0;
        if !was_seeing {
            emit_callout(
                world,
                (me, &mut *mind),
                CalloutKind::Spotted,
                c.at - at,
                false,
            );
        }
    } else if mind.alert_s > 0.0 {
        mind.combat_quiet_s += DT;
        if mind.holds && mind.combat_quiet_s >= mind.hold_break_s {
            mind.holds = false;
            if matches!(mind.posture, Posture::Guard { .. } | Posture::Ambush) {
                mind.posture = Posture::Free;
            }
        }
    } else {
        mind.combat_quiet_s = 0.0;
    }
    let crawl = world.people.get(me).is_some_and(|p| p.health.crawling(content.people.health.down_hp));
    let lame = world.people.get(me).is_some_and(|p| p.health.lame());
    react(world, me, mind, at, gun, crawl);
    if mind.reaction.resolved() {
        stand_down(world, me, mind);
        return;
    }
    let pinned = mind.pressure_s > 0.0 || mind.reaction == Reaction::Panic;
    let ambush = mind.reaction == Reaction::Ambush;
    let flight = matches!(mind.reaction, Reaction::Flight(_));
    if pinned || crawl || ambush || flight { mind.holds = false; }
    mind.replan(helpless || shaken || wounded_treat || pinned || flight, DT);
    if pinned || flight || ambush { mind.plan = Plan::FallBack; }
    // News from far off and never seen (a fight heard in another building)
    // puts it on its guard where it is, not on its way there.
    let far = mind
        .belief()
        .is_some_and(|c| !c.seen_s.is_finite() && c.at.distance(at) > minds.tactics.respond_m);
    if mind.plan == Plan::Search && far {
        mind.plan = Plan::Idle;
    }
    // Dynamic squad role: flankers route around threat LOS while anchors pin.
    let active_combat = matches!(mind.plan, Plan::Fight | Plan::Search) && !mind.holds && !lame && !crawl;
    if active_combat && mind.hostile {
        let should_flank = mind.flank_bias >= 0.55
            || (mind.flank_bias > 0.25 && ctx.squad_active >= 2 && ctx.squad_flankers == 0);
        if should_flank && !mind.role_flank && mind.plan == Plan::Search {
            let toward = mind.belief().map_or(mind.look, |c| c.at - at);
            emit_callout(
                world,
                (me, &mut *mind),
                CalloutKind::Flanking,
                toward,
                false,
            );
        }
        mind.role_flank = should_flank;
    } else {
        mind.role_flank = false;
    }
    if mind.plan == Plan::FallBack && was_plan != Plan::FallBack && gun.armed && gun.fed == 0 {
        let toward = mind.belief().map_or(mind.look, |c| c.at - at);
        emit_callout(
            world,
            (me, &mut *mind),
            CalloutKind::Reloading,
            toward,
            false,
        );
    }
    let tracking = mind.trail.filter(|t| !mind.holds && !mind.sees && t.until >= world.steps
        && mind.belief().is_none_or(|c| c.age_s() > 1.0)
        && !matches!(mind.plan, Plan::FallBack | Plan::Fight));
    let ways = (&mut world.nav, minds);
    let mut steer = if mind.flee_grenade_s > 0.0 {
        flee_grenade(mind, ways, at, ctx.claimed)
    } else if let Reaction::Flight(to) = mind.reaction {
        Steer { walk: toward(mind, ways, at, to), pace: Pace::Run, aim: to }
    } else if crawl || ambush {
        shelter(mind, world, at, ctx.claimed)
    } else if let Some(track) = tracking {
        let ahead = track.at + track.heading * 1.2;
        let goal = if ways.0.line_clear(track.at, ahead) { ahead } else { track.at };
        if at.distance(goal) < 0.6 {
            let remaining = (track.until - world.steps) as f32 * STEP_S;
            mind.plan = Plan::LookAround { left_s: remaining };
            let axis = track.heading.normalize_or(mind.look);
            let scan = Vec2::from_angle((remaining * 2.5).sin() * 1.3).rotate(axis);
            Steer { walk: Vec2::ZERO, pace: Pace::Creep, aim: at + scan * 4.0 }
        } else {
            mind.plan = Plan::Search;
            Steer { walk: toward(mind, ways, at, goal), pace: Pace::Walk, aim: goal }
        }
    } else {
        match (mind.plan, seen) {
            (Plan::Fight, Some(target)) if fair => fight(mind, ways, at, target.at, ctx.claimed),
            (Plan::Fight, Some(target)) => Steer {
                walk: if mind.role_flank {
                    toward_flank(mind, ways, at, target.at, target.at)
                } else {
                    toward(mind, ways, at, target.at)
                },
                pace: mind.pace,
                aim: target.at,
            },
            (Plan::Search | Plan::Fight, _) => search(mind, ways, at),
            (Plan::LookAround { left_s }, _) => look_around(mind, minds, at, left_s),
            (Plan::FallBack, _) => fall_back(mind, ways, at, ctx.claimed),
            (Plan::Idle, _) => idle(mind, ways, at),
        }
    };
    let door = door_to_work(world, mind, (at, steer.walk, speed));
    if !crawl { steer.walk = unstick(mind, &minds.tactics, steer.walk, speed); }
    // Low cover in the way of its walk is vaulted (the route planned over
    // it at the vault's cost).
    let ahead = at + steer.walk * minds.tactics.vault_ahead_m;
    let vault = steer.walk != Vec2::ZERO && world.nav.cell(ahead) == Cell::Low;
    let threat = if mind.flee_grenade_s > 0.0 {
        Some(mind.flee_from)
    } else {
        mind.belief().map(|c| c.at)
    };
    let at_cover = mind
        .cover
        .filter(|c| c.at.distance(at) < 0.65)
        .or_else(|| threat.and_then(|t| world.nav.cover_at(at, t)));
    let ducking = mind.plan == Plan::FallBack
        || shaken
        || helpless
        || mind.flee_grenade_s > 0.0
        || crate::tasks::busy(world, me);
    let pop_up = mind.plan == Plan::Fight
        && !ducking
        && seen.is_some()
        && fair
        && gun.ready
        && mind.settle_s <= 0.15;
    let stance = if crawl {
        Stance::Prone
    } else if pinned {
        Stance::Crouch
    } else if steer.walk == Vec2::ZERO {
        match at_cover.map(|c| c.kind) {
            Some(CoverKind::Crouch) => {
                if pop_up {
                    Stance::Stand
                } else {
                    Stance::Crouch
                }
            }
            Some(CoverKind::Shelter) => {
                if ducking || mind.plan != Plan::Fight {
                    Stance::Crouch
                } else {
                    Stance::Stand
                }
            }
            Some(CoverKind::Corner { .. }) => {
                if ducking {
                    Stance::Crouch
                } else {
                    Stance::Stand
                }
            }
            None if ducking => Stance::Crouch,
            None => Stance::Stand,
        }
    } else {
        Stance::Stand
    };
    // Smart corner lean: lean strictly toward the open side detected on `Nav`,
    // never into a solid wall, and stay tucked when reloading/shaken/moving.
    let peeking = steer.walk == Vec2::ZERO
        && !ducking
        && matches!(mind.plan, Plan::Fight | Plan::Search)
        && mind.belief().is_some();
    let lean = if peeking
        && let Some(CoverSpot {
            kind: CoverKind::Corner { lean },
            ..
        }) = at_cover
    {
        lean
    } else {
        0.0
    };
    let (trigger, off, aim_z) = firing(
        world,
        (me, &mut *mind),
        (at, seen, fair),
        (gun, surprised, gone > was_gone),
    );
    let (mut act, use_held) = hands(world, me, (gun, seen.is_some()), door.is_some());
    let (mut aim, mut trigger) = (steer.aim + off, trigger);
    kicking(
        world,
        (me, mind, &gun),
        (at, seen.map(|c| c.at)),
        (&mut act, &mut aim, &mut trigger),
    );
    if let Some(way) = door.filter(|_| matches!(act, Some(Act::Interact | Act::Kick)) && !trigger) {
        // Its hand on the leaf it walked into (never overrides an active shot).
        (aim, trigger) = (at + way * 2.0, false);
    }
    mind.throw_s = (mind.throw_s - DT).max(0.0);
    let held_grenade = items::in_hands(&world.items, me)
        .and_then(|i| world.def(i)?.grenade().map(|g| g.kind));
    if let Some(kind) = held_grenade {
        // The grenade drawn is thrown where it was meant to land once the
        // hands are free; put away for the gun if that is now too near.
        // Smoke grenades can safely be popped much closer than frag blasts.
        let to = mind
            .throw_at
            .or_else(|| mind.belief().map(|c| c.at))
            .unwrap_or(steer.aim);
        let min_dist = if kind == crate::content::items::GrenadeKind::Smoke {
            2.0
        } else {
            minds.throws.near_m
        };
        if to.distance(at) >= min_dist {
            (aim, act) = (to, None);
            trigger = !crate::tasks::busy(world, me);
            if trigger && kind == crate::content::items::GrenadeKind::Frag {
                emit_callout(world, (me, &mut *mind), CalloutKind::FragOut, to - at, true);
            }
        }
    } else if !crawl && !ambush && !pinned && !flight && mind.throw_s <= 0.0
        && let Some((key, to)) = grenade(world, (me, &mut *mind), at, ctx.hostiles)
            .or_else(|| smoke_grenade(world, (me, &mut *mind), at))
    {
        act = Some(Act::Slot(key));
        mind.throw_at = Some(to);
        mind.throw_s = minds.throws.every_s;
    }
    let local_lamps_out = world
        .lamps
        .iter()
        .any(|l| !l.alive && l.at.truncate().distance_squared(at) <= 10.0 * 10.0);
    let dim_light = crate::calendar::weather(world).daylight < 0.62 || local_lamps_out;
    if let Some(p) = world.people.get_mut(me) {
        if mind.hostile && dim_light {
            let stealth = ambush || (matches!(mind.posture, Posture::Ambush) && mind.plan == Plan::Idle)
                || (mind.role_flank && seen.is_none());
            if stealth {
                p.torch = false;
            } else if matches!(mind.plan, Plan::Fight | Plan::Search | Plan::LookAround { .. }) {
                p.torch = true;
            }
        }
        p.intent = Intent {
            walk: steer.walk,
            aim,
            // The height aimed at: what it saw of the foe, at its height.
            aim_z,
            pace: if lame && steer.pace == Pace::Run { Pace::Walk } else { steer.pace },
            stance,
            trigger: trigger && !pinned && !flight,
            act: if (crawl || lame || flight) && act == Some(Act::Kick) { None } else { act },
            use_held,
            lean: if crawl { 0.0 } else { lean },
            vault: vault && !crawl && !lame,
        };
    }
}

/// The think stage: each bot whose turn it is thinks.
pub fn think(world: &mut World) {
    let mut minds = std::mem::take(&mut world.bots.minds);
    if minds.is_empty() {
        return;
    }
    let any_due = (0u64..minds.len() as u64).any(|i| (world.steps + i).is_multiple_of(THINK_EVERY));
    if any_due {
        let mut hostiles = Vec::new();
        let mut resolved = Vec::new();
        let mut claims = Vec::new();
        let mut hostile_active = 0usize;
        let mut hostile_flankers = 0usize;
        for (id, m) in &minds {
            if m.hostile {
                hostiles.push(*id);
            }
            if m.reaction.resolved() {
                resolved.push(*id);
            } else if world.people.get(*id).is_some_and(|p| p.condition() == Condition::Up) {
                if let Some(spot) = m.cover {
                    claims.push((*id, m.hostile, spot.at));
                }
                if m.hostile && matches!(m.plan, Plan::Fight | Plan::Search) {
                    hostile_active += 1;
                    hostile_flankers += usize::from(m.role_flank);
                }
            }
        }
        let grenades: Vec<(Vec3, f32)> = world
            .items
            .iter()
            .filter(|(id, item)| {
                item.lit.is_some()
                    && world
                        .def(*id)
                        .and_then(|d| d.grenade())
                        .is_some_and(|g| g.kind == crate::content::items::GrenadeKind::Frag)
            })
            .filter_map(|(_, item)| world.physics.body(item.body?))
            .map(|b| (b.middle(), b.linear().length()))
            .collect();
        let mut peer_claimed = Vec::new();
        for (i, (me, mind)) in (0u64..).zip(minds.iter_mut()) {
            if !(world.steps + i).is_multiple_of(THINK_EVERY) {
                continue;
            }
            // Incapacitated, surrendered or escaped: no new actions.
            match world.people.get_mut(*me) {
                Some(p) if p.condition() == Condition::Up && !mind.reaction.resolved() => {}
                Some(p) => {
                    p.intent = Intent {
                        aim: p.intent.aim,
                        stance: Stance::Crouch,
                        ..Intent::default()
                    };
                    continue;
                }
                None => continue,
            }
            peer_claimed.clear();
            for &(other, h, pos) in &claims {
                if other != *me && h == mind.hostile {
                    peer_claimed.push(pos);
                }
            }
            let was_flank = mind.role_flank;
            let ctx = Context {
                hostiles: &hostiles,
                resolved: &resolved,
                grenades: &grenades,
                claimed: &peer_claimed,
                squad_active: if mind.hostile { hostile_active } else { 0 },
                squad_flankers: if mind.hostile { hostile_flankers } else { 0 },
            };
            thought(world, (*me, mind), &ctx);
            if mind.reaction.resolved() {
                resolved.push(*me);
            }
            if mind.hostile && mind.role_flank != was_flank {
                if mind.role_flank {
                    hostile_flankers += 1;
                } else {
                    hostile_flankers = hostile_flankers.saturating_sub(1);
                }
            }
            claims.retain(|(id, _, _)| *id != *me);
            if !mind.reaction.resolved()
                && let Some(spot) = mind.cover
            {
                claims.push((*me, mind.hostile, spot.at));
            }
        }
    }
    world.bots.minds = minds;
    // Between its thoughts a bot's trigger stays as it left it: a hostile
    // the picture has lost since lets go now (`may_fire`).
    let mut i = 0;
    while let Some((h, hostile)) = world.bots.minds.get(i).map(|(h, m)| (*h, m.hostile)) {
        i += 1;
        if !hostile {
            continue;
        }
        let held = world.people.get(h).is_some_and(|p| p.intent.trigger);
        if held
            && !super::may_fire(world, h)
            && let Some(p) = world.people.get_mut(h)
        {
            p.intent.trigger = false;
        }
    }
}
