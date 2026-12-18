//! Single-site fights. Resolve the starting positions against the built
//! map, not a diagram of it: doors may be broken and props can block them.

use std::sync::Arc;

use glam::Vec2;
use voxphys::Owner;

use super::{
    build_world_with, dice::Rng, finish,
    layout::{self, Laid, Shape, Spot},
};
use crate::{
    World,
    bots::{self, Posture},
    content::Content, nav, run, sight,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Defend,
    Exposed,
    Trail,
}

/// Same sites, people, loadouts, navigation and objectives as a quick
/// fight. A peaceful site deliberately has no objective to auto-complete.
pub fn encounter(
    content: Arc<Content>,
    seed: u32,
    building: &str,
    kit: &str,
    enemy: &str,
    count: u8,
    opening: Opening,
) -> Result<World, String> {
    let mut dice = Rng::new(u64::from(seed));
    let mut why = format!("No layout for {building}. Try another seed.");
    for _ in 0..super::WORLDS {
        let Some(laid) = layout::lay_named(
            &content.plan.map,
            &content.fixtures,
            &mut dice,
            (&[building], Shape::Row),
        ) else {
            break;
        };
        let mut world = build_world_with(content.clone(), seed, &laid, (kit, Vec2::X))?;
        nav::build(&mut world, laid.half);
        let Some((start, opposite, spots)) = positions(&world, &laid, opening) else {
            why = format!("No clear door in {building}. Roll a seed.");
            continue;
        };
        if spots.len() < usize::from(count) {
            why = format!("Room for {} foes. Choose fewer or roll a seed.", spots.len());
            continue;
        }
        let player = world.player.ok_or("Missing defender")?;
        let p = world.people.get_mut(player).ok_or("Missing defender")?;
        p.at = start.extend(0.0);
        p.facing = (opposite - start).to_angle();
        p.feet = [p.facing; 2];
        p.intent.aim = opposite;
        world.settlement.arrival = start;
        crate::needs::stock(&mut world, player)?;
        // A wounded quarry patrols away from the doorway instead of
        // walking into the defender. Its trail is made as it moves.
        let patrol = if opening == Opening::Trail {
            spots.iter().copied()
                .max_by(|a, b| a.distance(opposite).total_cmp(&b.distance(opposite)))
                .unwrap_or(start)
        } else {
            start
        };
        for (i, at) in spots.into_iter().take(usize::from(count)).enumerate() {
            let to = if i == 0 { patrol } else { start };
            let spot = Spot { at, looks: to };
            bots::hostile(
                &mut world,
                (enemy, Posture::Patrol { to }),
                (spot, start),
                seed.wrapping_add(i as u32),
            )?;
        }
        if count > 0 {
            run::plan(&mut world, &laid)?;
        }
        finish(&mut world);
        return Ok(world);
    }
    Err(why)
}

/// Keep the same door and order of opponents as count changes. The player
/// is on a room floor, the first opponent across a leaf or in a firing lane.
fn positions(world: &World, laid: &Laid, opening: Opening) -> Option<(Vec2, Vec2, Vec<Vec2>)> {
    let site = laid.sites.first()?;
    let theme = world.content.plan.map.themes.get(&site.theme)?;
    let still = world.physics.object(Owner::Still)?;
    let connected = world.nav.reachable(laid.start);
    let open = |at| {
        world.nav.cell(at) == nav::Cell::Open
            && connected.get(world.nav.index(at)) == Some(&true)
            && crate::body::walk::clear(still, at, 0.0)
    };
    for door in &world.doors {
        let middle = door.hinge + door.shut * (door.length * 0.5);
        for normal in [door.shut.perp(), -door.shut.perp()] {
            let start = middle + normal * 1.25;
            let inside = laid.zones.iter().any(|(zone, floor)| {
                *zone != site.bounds && zone.contains(start)
                    && theme.floors.iter().any(|(name, _)| name == floor)
            });
            if !inside || !open(start) {
                continue;
            }
            let opposite = if opening == Opening::Exposed {
                // A closed door would make the suppressor invisible. Use a
                // real open lane; never circumvent the bot's fair-fire test.
                let lane = [6.0, 4.0, 3.2].into_iter().find_map(|range| {
                    (0..8).map(|i| start + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * range)
                        .find(|&at| open(at) && sight::clear(world, (start.extend(1.2), at.extend(1.2)), &[]))
                });
                let Some(at) = lane else { continue };
                at
            } else {
                let at = middle - normal * 2.0;
                let ray = (start.extend(1.5), at.extend(1.5));
                if !open(at) || !sight::clear(world, ray, &[door.body]) {
                    continue;
                }
                at
            };
            let mut spots = vec![opposite];
            for spot in &site.spots {
                if spot.at.distance(start) > 4.0 && open(spot.at)
                    && spots.iter().all(|p| p.distance(spot.at) > 1.2)
                {
                    spots.push(spot.at);
                }
            }
            return Some((start, opposite, spots));
        }
    }
    None
}
