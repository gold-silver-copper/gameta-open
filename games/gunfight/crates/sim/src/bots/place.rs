//! The hostiles placed by each site's theme: some of its generator's
//! places to stand and its beats, each of an archetype and a posture
//! drawn by weight, standing on open ground the start can walk to and
//! cannot see, armed with a loadout drawn like its archetype's kit.

use glam::{Vec2, Vec3};

use super::{
    data::PostureKind,
    mind::{Mind, Posture},
};
use crate::{
    ids::PersonId,
    map::{
        dice::{Rng, Roll},
        layout::{Laid, Site, Spot},
        theme::Theme,
    },
    nav::{Cell, CoverKind, Nav},
    world::World,
};

/// The least room between two hostiles (m).
const APART_M: f32 = 1.2;
/// The height eyes are reckoned at for the start's view (m).
const EYES_M: f32 = 1.6;

/// The hostiles of every site of `laid`, the walking grid built first (it
/// is what they walk by, and what says the start can reach them). A site
/// left with no one on it is refused: the map is made again.
pub fn place(world: &mut World, laid: &Laid, dice: &mut Rng) -> Result<(), String> {
    let most = usize::from(world.content.plan.map.most_hostiles);
    place_most(world, laid, dice, (most, 0.0), (0, &|drawn| drawn))
}

/// As `place`, with at most `most` hostiles on the whole map, their kits
/// drawn `gear` above each theme's own tier (a campaign day's numbers);
/// `held` says how many of a site's own drawn number are there (the
/// caller's one rule for how thinly a place is held: the same draws
/// either way), and `each` how many are kept back for each site still to
/// come, so that however few hold the map, the last of it is held.
pub fn place_most(
    world: &mut World,
    laid: &Laid,
    dice: &mut Rng,
    (most_all, gear): (usize, f32),
    (each, held): (usize, &dyn Fn(usize) -> usize),
) -> Result<(), String> {
    crate::nav::build(world, laid.half);
    let reach = world.nav.reachable(laid.start);
    let content = world.content.clone();
    let plan = &content.plan.map;
    let mut placed: Vec<Vec2> = Vec::new();
    let mut left = most_all;
    for (n, site) in laid.sites.iter().enumerate() {
        if left == 0 {
            break;
        }
        let theme = plan
            .themes
            .get(&site.theme)
            .ok_or("people: no such theme")?;
        let rem = laid.sites.len() - n;
        let drawn = usize::from(dice.count(theme.hostiles));
        let most = if each > 0 {
            if most_all == 1 {
                // Final 1v1 showdown: place the lone adversary on the final site.
                usize::from(rem == 1)
            } else {
                let share = left.div_ceil(rem);
                let cap = left.saturating_sub(each * (rem - 1));
                share.min(cap)
            }
        } else {
            held(drawn).min(left)
        };
        if most == 0 {
            continue;
        }
        let before = placed.len();
        world.gear_tier = theme.gear_tier + gear;
        let fits = |world: &World, at: Vec2, placed: &[Vec2]| {
            world.nav.cell(at) == Cell::Open
                && reach.get(world.nav.index(at)).copied().unwrap_or(false)
                && placed.iter().all(|p| p.distance(at) > APART_M)
                && !seen_from(world, laid.start, at)
        };
        // Score valid spots on the built Nav grid (cover quality & sightline depth)
        // so drawn archetypes spawn into tactically appropriate positions.
        // On campaign arrivals (`each > 0`), avoid placing hostiles right outside
        // the player's starting doorway when deeper spots are available.
        let mut candidates: Vec<ScoredSpot> = site
            .spots
            .iter()
            .copied()
            .filter(|s| fits(world, s.at, &placed))
            .filter(|s| each == 0 || s.at.distance(laid.start) >= 8.0)
            .map(|spot| measure_spot(&world.nav, spot, dice.unit() * 0.6))
            .collect();
        if each > 0 && candidates.len() < most {
            let mut closer: Vec<ScoredSpot> = site
                .spots
                .iter()
                .copied()
                .filter(|s| fits(world, s.at, &placed))
                .filter(|s| {
                    let d = s.at.distance(laid.start);
                    (6.5..8.0).contains(&d)
                })
                .map(|spot| measure_spot(&world.nav, spot, dice.unit() * 0.6))
                .collect();
            closer.sort_by(|a, b| {
                b.spot.at.distance(laid.start).total_cmp(&a.spot.at.distance(laid.start))
            });
            candidates.extend(closer);
        }
        let mut drawn_roles: Vec<String> = (0..most)
            .filter_map(|_| {
                let archetypes = theme.archetypes.iter().map(|(n, w)| (n, *w));
                dice.by_weight(archetypes).cloned()
            })
            .collect();
        // Place specialists (marksmen, high-cover anchors) first so they get
        // first pick of long covered lanes before generalists fill remaining rooms.
        drawn_roles.sort_by(|a, b| {
            let ca = content.archetype(a).map_or(0.5, |x| x.cover_bias);
            let cb = content.archetype(b).map_or(0.5, |x| x.cover_bias);
            cb.total_cmp(&ca)
        });
        for name in drawn_roles {
            if placed.len() - before >= most {
                break;
            }
            let (cover_bias, flank_bias) = content
                .archetype(&name)
                .map_or((0.5, 0.4), |a| (a.cover_bias, a.flank_bias));
            let pick = candidates
                .iter()
                .enumerate()
                .filter(|(_, c)| placed.iter().all(|p| p.distance(c.spot.at) > APART_M))
                .max_by(|(_, a), (_, b)| {
                    role_score(a, cover_bias, flank_bias)
                        .total_cmp(&role_score(b, cover_bias, flank_bias))
                })
                .map(|(i, _)| i);
            let Some(i) = pick else {
                break;
            };
            let spot = candidates.swap_remove(i).spot;
            placed.push(spot.at);
            let posture = posture(theme, site, spot, dice);
            hostile(
                world,
                (&name, posture),
                (spot, laid.start),
                dice.unit().to_bits(),
            )?;
        }
        if placed.len() == before {
            return Err(format!("{}: no one could be placed", site.theme));
        }
        left = left.saturating_sub(placed.len() - before);
    }
    world.gear_tier = 0.0;
    Ok(())
}

/// Tactical measurements of a candidate spawn `Spot` on the built `Nav`.
struct ScoredSpot {
    spot: Spot,
    cover_score: f32,
    sightline_m: f32,
    jitter: f32,
}

fn measure_spot(nav: &Nav, spot: Spot, jitter: f32) -> ScoredSpot {
    let cover_score = match nav.cover_at(spot.at, spot.looks).map(|c| c.kind) {
        Some(CoverKind::Corner { .. }) => 3.0,
        Some(CoverKind::Crouch) => 2.6,
        Some(CoverKind::Shelter) => 1.4,
        None => {
            let near_cover = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .into_iter()
                .any(|d| nav.cell(spot.at + d * 0.6) != Cell::Open);
            if near_cover { 1.0 } else { 0.0 }
        }
    };
    let dir = (spot.looks - spot.at).normalize_or(Vec2::X);
    let mut sightline_m = 35.0;
    for d in 1..=35u32 {
        if nav.cell(spot.at + dir * d as f32) == Cell::Blocked {
            sightline_m = d as f32;
            break;
        }
    }
    ScoredSpot {
        spot,
        cover_score,
        sightline_m,
        jitter,
    }
}

fn role_score(s: &ScoredSpot, cover_bias: f32, flank_bias: f32) -> f32 {
    if cover_bias >= 0.85 {
        // Marksmen prefer long covered sightlines.
        s.cover_score * 1.4 + s.sightline_m.min(30.0) * 0.25 + s.jitter
    } else if flank_bias >= 0.65 {
        // Breachers and rushers prefer tight rooms & close corners.
        s.cover_score * 0.8 + (14.0 - s.sightline_m.min(18.0)).max(0.0) * 0.22 + s.jitter
    } else {
        // Riflemen, heavies, and guards anchor mid-range covered lanes.
        s.cover_score * 1.3 + (16.0 - (s.sightline_m - 14.0).abs()).max(0.0) * 0.15 + s.jitter
    }
}

/// Indices `0..n` shuffled.
fn shuffled(n: usize, dice: &mut Rng) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    dice.shuffle(&mut order);
    order
}

/// What a hostile standing at `spot` does: its theme's share walks a beat
/// (a beat of the site, the end farther away), the rest hold or hunt by
/// the theme's weights, looking where the spot says.
fn posture(theme: &Theme, site: &Site, spot: Spot, dice: &mut Rng) -> Posture {
    if dice.chance(theme.patrols)
        && let Some(i) = shuffled(site.beats.len(), dice).first()
        && let Some(&(a, b)) = site.beats.get(*i)
    {
        return Posture::Patrol {
            to: if a.distance(spot.at) > b.distance(spot.at) {
                a
            } else {
                b
            },
        };
    }
    match dice
        .by_weight(theme.postures.iter().copied())
        .unwrap_or(PostureKind::Ambush)
    {
        PostureKind::Free => Posture::Free,
        PostureKind::Ambush => Posture::Ambush,
        PostureKind::Guard => Posture::Guard { face: spot.looks },
        // A patrol with no beat here: to the spot's looking point.
        PostureKind::Patrol => Posture::Patrol { to: spot.looks },
    }
}

/// Whether eyes standing at `start` could see a person standing at `at`
/// (whichever way they look): within the light's reach, the line between
/// the eyes' heights clear of the still matter.
fn seen_from(world: &World, start: Vec2, at: Vec2) -> bool {
    let view = crate::sight::View::new(&world.content.senses.sight);
    start.distance(at) <= view.range_m
        && crate::sight::clear(world, (start.extend(EYES_M), at.extend(EYES_M)), &[])
}

/// A hostile of archetype `name` standing at the spot, looking where the
/// spot says (a guard's face or an ambush's door), with a loadout drawn
/// like its kit, its mind's choices rolled from `seed`.
pub(crate) fn hostile(
    world: &mut World,
    (name, posture): (&str, Posture),
    (spot, start): (Spot, Vec2),
    seed: u32,
) -> Result<PersonId, String> {
    let content = world.content.clone();
    let archetype = content
        .archetype(name)
        .ok_or_else(|| format!("people: {name}: no such archetype"))?;
    let at = spot.at;
    // A body starts looking at its spot's point; never straight at the
    // start's way in from the open (the far side of the view is the fair
    // one).
    let look = (spot.looks - at).normalize_or((at - start).normalize_or(Vec2::X));
    let person = crate::body::spawn(world, Vec3::new(at.x, at.y, 0.0), look.to_angle());
    if let Some(p) = world.people.get_mut(person) {
        p.intent.aim = at + look * 10.0;
    }
    crate::loadout::issue(world, person, &archetype.kit, seed.rotate_left(7))?;
    world
        .bots
        .minds
        .push((person, Mind::new(archetype, posture, at, look, seed)));
    Ok(person)
}

/// Up to `count` hunters of `archetype` on open ground the start can walk
/// to, 14 to 26 m from it and out of its sight: people who followed the
/// player here. Whoever has no such place is left out.
pub(crate) fn followers(
    world: &mut World,
    start: Vec2,
    (count, archetype): (usize, &str),
    dice: &mut Rng,
) -> Result<Vec<PersonId>, String> {
    let reach = world.nav.reachable(start);
    let mut placed: Vec<Vec2> = Vec::new();
    let mut who = Vec::new();
    for _ in 0..400 {
        if who.len() >= count {
            break;
        }
        let at = start + Vec2::from_angle(dice.between(0.0, std::f32::consts::TAU)) * dice.between(14.0, 26.0);
        let fits = world.nav.cell(at) == Cell::Open
            && reach.get(world.nav.index(at)).copied().unwrap_or(false)
            && placed.iter().all(|p| p.distance(at) > APART_M)
            && world.people.iter().all(|(_, p)| p.at.truncate().distance(at) > APART_M)
            && !seen_from(world, start, at);
        if !fits {
            continue;
        }
        placed.push(at);
        let spot = Spot { at, looks: start };
        who.push(hostile(world, (archetype, Posture::Free), (spot, start), dice.unit().to_bits())?);
    }
    Ok(who)
}
