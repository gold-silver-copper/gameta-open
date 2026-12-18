//! Trail reading uses the same paint as the picture. No owner or current
//! position is recorded: an ally's blood can lead a search astray.
use glam::{Vec2, Vec3};
use voxphys::Owner;

use super::{Bots, Mind};
use crate::{ids::PersonId, sight, world::World};

const FRESH: u64 = 25 * crate::STEPS_PER_S as u64;

impl Bots {
    pub(crate) fn mark_blood(&mut self, at: Vec2, step: u64) {
        while self.drops.len() >= 384
            || self.drops.front().is_some_and(|(_, then)| step.saturating_sub(*then) > FRESH)
        {
            self.drops.pop_front();
        }
        self.drops.push_back((at, step));
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Track {
    pub at: Vec2,
    pub heading: Vec2,
    stamp: u64,
    pub until: u64,
}

impl Track {
    /// Prefer continuation to jumping onto a fresher crossing trail.
    fn cost(self, at: Vec2) -> Option<f32> {
        let delta = at - self.at;
        let d = delta.length();
        let align = self.heading.dot(delta.normalize_or_zero());
        ((0.24..=1.8).contains(&d) && align >= -0.2).then_some(d - align * 0.8)
    }
}

fn lit(world: &World, point: Vec3, torch: bool) -> bool {
    torch || crate::calendar::weather(world).daylight > 0.32 || world.lamps.iter().any(|lamp| {
        let ray = point - lamp.at;
        lamp.alive && ray.length_squared() < 36.0 * lamp.intensity
            && -ray.normalize_or_zero().z >= lamp.half_angle.cos()
            && sight::clear(world, (lamp.at, point), &[])
    })
}

/// Stop at the first visible continuation, never skipping a blind corner.
/// The search has a timeout even if the destination proves unreachable.
pub(super) fn notice(world: &World, me: PersonId, mind: &mut Mind) {
    if !mind.hostile || mind.sees || world.bots.drops.back().is_none_or(|(_, stamp)| {
        world.steps.saturating_sub(*stamp) > FRESH || mind.trail.is_some_and(|t| *stamp <= t.stamp)
    }) {
        return;
    }
    let Some(eye) = sight::looker(world, me) else { return };
    let Some(still) = world.physics.object(Owner::Still) else { return };
    let Some(blood) = world.content.materials.id("blood") else { return };
    let torch = world.people.get(me).is_some_and(|p| p.torch);
    let previous = mind.trail.filter(|t| t.until >= world.steps);
    let mut best = f32::INFINITY;
    let mut next = None;
    for &(at, stamp) in &world.bots.drops {
        if world.steps.saturating_sub(stamp) > FRESH || mind.trail.is_some_and(|t| stamp <= t.stamp) {
            continue;
        }
        let to = at - eye.eye.truncate();
        if to.length_squared() > 36.0 || eye.view.share(eye.facing, to) < 0.4 {
            continue;
        }
        let cost = if let Some(last) = previous {
            let Some(cost) = last.cost(at) else { continue };
            cost
        } else {
            to.length()
        };
        if cost >= best {
            continue;
        }
        let point = at.extend(0.015);
        let voxel = still.voxel_at(at.extend(-0.01));
        let beam = torch && eye.facing.dot(to.normalize_or_zero()) > 0.88;
        if still.coat(voxel).and_then(|c| c.laid).is_none_or(|(m, _)| m != blood)
            || !lit(world, point, beam) || sight::smoke_blocks(world, eye.eye, point)
            || !sight::clear(world, (eye.eye, point), &[])
        {
            continue;
        }
        best = cost;
        next = Some(Track {
            at,
            stamp,
            heading: previous.map_or(Vec2::ZERO, |last| (at - last.at).normalize_or_zero()),
            until: world.steps + 8 * crate::STEPS_PER_S as u64,
        });
    }
    if let Some(track) = next {
        mind.trail = Some(track);
        mind.alert_s = mind.alert_s.max(4.0);
    }
}
