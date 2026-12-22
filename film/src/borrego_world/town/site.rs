//! Where the town stands: the flattest dry ground near a given spot, away
//! from water and, as far as the ground allows, from washes, dunes and dry
//! lakes.

use crate::borrego_world::World;
use glam::Vec2;
use seed::num::smoothstep;

/// Half the town's extent along its main street and across it, metres.
pub(super) const HALF: Vec2 = Vec2::new(650.0, 450.0);
/// Candidates lie on a grid this fine, metres...
const STEP: f32 = 150.0;
/// ...this far from the spot at most, and this far at least, so the spot
/// itself (a lookout) stays outside the town with a road to it.
const FARTHEST: f32 = 3_500.0;
const NEAREST: f32 = HALF.x + 300.0;
/// The ground of a site is sampled on a grid this fine, metres.
const SAMPLE: f32 = 50.0;
/// Steeper than this anywhere and the site is refused: a street grid on a
/// fan steeper than 6 % needs cut and fill a small town would not do.
const STEEPEST: f32 = 0.06;

/// A site: the circle's centre, and the main street's direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Site {
    pub centre: Vec2,
    pub along: Vec2,
    /// The spot the town is reached from.
    pub near: Vec2,
}

/// The best site near `near`, if any is flat and dry enough.
pub(super) fn find(world: &World, near: Vec2) -> Option<Site> {
    if !near.is_finite() {
        return None;
    }
    let reach = (FARTHEST / STEP) as i32;
    let mut best: Option<(f32, Site)> = None;
    for j in -reach..=reach {
        for i in -reach..=reach {
            let centre = near + Vec2::new(i as f32, j as f32) * STEP;
            let off = centre.distance(near);
            if !(NEAREST..=FARTHEST).contains(&off) {
                continue;
            }
            let Some((cost, along)) = judge(world, centre) else {
                continue;
            };
            // Nearer is better, as a tiebreak among good sites.
            let cost = cost + 0.004 * off / 1000.0;
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((
                    cost,
                    Site {
                        centre,
                        along,
                        near,
                    },
                ));
            }
        }
    }
    best.map(|(_, s)| s)
}

/// The cost of a town centred at `centre` (lower is better), and the way its
/// main street runs: across the fall of the land, so it runs level and the
/// side streets drain downhill. `None` where it cannot stand.
fn judge(world: &World, centre: Vec2) -> Option<(f32, Vec2)> {
    let fall = Vec2::new(
        world.base(centre + Vec2::X * 100.0).height - world.base(centre - Vec2::X * 100.0).height,
        world.base(centre + Vec2::Y * 100.0).height - world.base(centre - Vec2::Y * 100.0).height,
    );
    // On dead flat ground any way will do: east to west.
    let along = fall.perp().try_normalize().unwrap_or(Vec2::X);
    let across = along.perp();
    let (nu, nv) = ((HALF.x / SAMPLE) as i32 + 1, (HALF.y / SAMPLE) as i32 + 1);
    let mut cost = 0.0;
    let mut count = 0.0f32;
    for v in -nv..=nv {
        for u in -nu..=nu {
            let p = centre + along * (u as f32 * SAMPLE) + across * (v as f32 * SAMPLE);
            let g = world.base(p);
            if g.height < 5.0 || g.water > -6.0 || g.slope > STEEPEST {
                return None;
            }
            let desert = world.desert(p);
            let river = world.river(p);
            let by_river = river.presence()
                * (1.0 - smoothstep(river.half, river.half + 40.0, river.distance));
            cost += 4.0 * g.slope
                + 2.0 * desert.wash
                + 2.0 * desert.playa
                + 1.5 * smoothstep(0.2, 2.0, desert.sand)
                + 3.0 * by_river;
            count += 1.0;
        }
    }
    Some((cost / count.max(1.0), along))
}
