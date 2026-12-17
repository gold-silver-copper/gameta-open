//! Grenades: one in the hands is thrown when the trigger is pulled, the
//! arm first drawn back (the hands' task, `crate::tasks::Task::Throw`, the
//! longer the harder the throw), then let go toward the aimed point (an
//! arc of 35°, no faster than an arm throws), its fuse lit; it flies, bounces and rolls as a body of its casing's matter until
//! the fuse burns down. A fragmentation grenade then breaks its casing
//! into fragments, each a round: as heavy as Mott's statistics say for its
//! wall and fill (Mott 1947: N(>m) = N exp(-sqrt(m/mu)), N = M / 2 mu,
//! sqrt(mu) = B t^5/6 d^1/3 (1 + t/d)), as fast as Gurney's relation drives
//! the casing (a sphere: V = sqrt(2E) (M/C + 3/5)^-1/2), out through the
//! whole sphere. A smoke grenade goes off with no smoke until the air
//! comes. The blast's push is not played yet.

use glam::Vec3;
use voxphys::{Filter, Kind, Owner};

use crate::{
    body::{LOOSE, STILL},
    content::{
        ballistics::{Jacket, Projectile, ShapeFamily},
        items::GrenadeKind,
    },
    event::Event,
    ids::{ItemId, PersonId},
    items::Place,
    rounds::Round,
    world::{G, STEP_S, World},
};

/// The arc it is thrown on (rad), and the fastest an arm throws it (m/s:
/// a grenade some 30 m at best).
const ARC_RAD: f32 = 0.61;
const ARM_MPS: f32 = 17.0;
/// Where it leaves the hand: ahead of the body and up (m).
const HAND_M: (f32, f32) = (0.4, 1.5);
/// Fragments thrown at most (the casing's share of them, drawn evenly over
/// its masses).
const FRAGMENTS: usize = 800;
/// How far a steel fragment's face spreads in matter (little: it is steel).
const FRAGMENT_DEFORMABILITY: f32 = 0.1;

/// Whether `item` is a grenade.
pub fn is_grenade(world: &World, item: ItemId) -> bool {
    world.def(item).is_some_and(|d| d.grenade().is_some())
}

/// Where a grenade thrown by a person standing at `at` (its feet), facing
/// `facing`, toward `aim` leaves the hand, and how fast: on the arc, as
/// fast as reaches `aim` and no faster than an arm throws. Also what a
/// mind reckons a throw's flight by (`bots`).
pub fn launch(at: Vec3, aim: glam::Vec2, facing: f32) -> (Vec3, Vec3) {
    let way = (aim - at.truncate()).normalize_or(glam::Vec2::from_angle(facing));
    let from = at + (way * HAND_M.0).extend(HAND_M.1);
    let reach = aim.distance(from.truncate()).max(1.0);
    let speed = (G * reach / (2.0 * ARC_RAD).sin()).sqrt().min(ARM_MPS);
    (from, (way * ARC_RAD.cos()).extend(ARC_RAD.sin()) * speed)
}

/// How hard `person` would throw toward its aim now: its launch speed's
/// share of the fastest an arm throws (0 to 1).
pub fn strength(world: &World, person: PersonId) -> f32 {
    world.people.get(person).map_or(1.0, |p| {
        (launch(p.at, p.intent.aim, p.facing).1.length() / ARM_MPS).clamp(0.0, 1.0)
    })
}

/// `person` throws grenade `item` from its hands toward its aim: lit, a
/// loose body of its casing flying.
pub fn throw(world: &mut World, person: PersonId, item: ItemId) {
    let content = world.content.clone();
    let Some(p) = world.people.get(person) else {
        return;
    };
    let (from, velocity) = launch(p.at, p.intent.aim, p.facing);
    let Some(def) = world.items.get(item).and_then(|i| content.item(i.def)) else {
        return;
    };
    let Some(g) = def.grenade() else { return };
    let material = content.materials.id(&def.look.material).and_then(|m| {
        world
            .physics
            .materials_mut()
            .share(m, def.look.fill.unwrap_or(1.0))
    });
    let Some(material) = material else { return };
    let size = def.size_m.0.max(g.blast.casing_m).max(crate::map::VOXEL_M);
    let object = crate::body::model::block(Vec3::splat(size), material);
    let pose = voxphys_matter::Pose::new(from, glam::Quat::IDENTITY);
    let body = world.physics.add(object, pose, Kind::Dynamic);
    world.physics.set_filter(
        body,
        Filter {
            category: LOOSE,
            mask: STILL | LOOSE,
            group: 0,
        },
    );
    world.physics.set_velocity(body, velocity, Vec3::ZERO);
    let fuse = (g.fuse_s / STEP_S).ceil() as u64;
    if let Some(i) = world.items.get_mut(item) {
        i.place = Place::Ground(from);
        i.body = Some(body);
        i.lit = Some((world.steps + fuse, person));
    }
    crate::tasks::rearm(world, person);
}

/// Every lit grenade whose fuse has burnt down goes off; one that went
/// off the step before is gone (kept that step for what heard it).
pub fn fuses(world: &mut World) {
    let spent: Vec<ItemId> = world
        .items
        .iter()
        .filter(|(_, i)| i.lit.is_some() && i.body.is_none())
        .map(|(id, _)| id)
        .collect();
    for item in spent {
        world.items.remove(item);
    }
    let due: Vec<(ItemId, PersonId)> = world
        .items
        .iter()
        .filter_map(|(id, i)| {
            i.lit
                .filter(|(step, _)| world.steps >= *step && i.body.is_some())
                .map(|(_, by)| (id, by))
        })
        .collect();
    for (item, by) in due {
        go_off(world, item, by);
    }
}

/// Deposits radial blast overpressure into nearby `Owner::Still` walls so
/// close-range frag grenades and fuel drum explosions genuinely breach drywall,
/// wood, cinderblock, and brick walls rather than merely charring their paint.
fn blast_breach_walls(world: &mut World, at: Vec3, radius_m: f32, peak_j: f32) {
    const RAYS: u32 = 24;
    const MAX_DEPOSITS: usize = 36;
    if !(at.is_finite() && radius_m > 0.2 && peak_j > 0.0) {
        return;
    }
    let deposits: Vec<crate::matter::Deposit> = {
        let Some(still) = world.physics.object(Owner::Still) else {
            return;
        };
        let materials = world.physics.materials();
        let voxel_m = still.voxel_m();
        let steps = (radius_m / voxel_m).ceil() as i32;
        let mut out = Vec::new();
        'outer: for &z in &[0.95f32, 1.15] {
            for k in 0..RAYS {
                if out.len() >= MAX_DEPOSITS {
                    break 'outer;
                }
                let ang = (k as f32 / RAYS as f32) * std::f32::consts::TAU;
                let dir = glam::Vec2::new(ang.cos(), ang.sin());
                let mut hit_voxels: Vec<(glam::IVec3, f32)> = Vec::new();
                let mut entry = Vec3::ZERO;
                let mut hit_dist = 0.0f32;
                let mut mat_id = None;
                for step in 3..=steps {
                    let t = step as f32 * voxel_m;
                    let p = Vec3::new(at.x + dir.x * t, at.y + dir.y * t, z);
                    let v = still.voxel_at(p);
                    if v.z < 0 {
                        continue;
                    }
                    if let Some(vox) = still.get(v) {
                        if hit_voxels.is_empty() {
                            entry = p;
                            hit_dist = t;
                            mat_id = Some(vox.material);
                        }
                        if hit_voxels.last().is_none_or(|&(prev, _)| prev != v) {
                            hit_voxels.push((v, 1.0));
                        }
                        if hit_voxels.len() >= 8 {
                            break;
                        }
                    } else if !hit_voxels.is_empty() {
                        break;
                    }
                }
                let Some(mid) = mat_id else {
                    continue;
                };
                let falloff = (1.0 - hit_dist / radius_m).clamp(0.0, 1.0);
                let energy_j = peak_j * falloff * falloff;
                if energy_j < 80.0 {
                    continue;
                }
                let inv = 1.0 / hit_voxels.len().max(1) as f32;
                for (_, share) in &mut hit_voxels {
                    *share = inv;
                }
                let game = world.content.material(materials, mid);
                let crater_m = game.map_or(0.14, |g| (g.crater_m * 1.45).max(0.12));
                let spall_m = game.map_or(0.13, |g| g.spall_m.max(0.12));
                let exit = hit_voxels.last().map(|&(v, _)| still.centre_of(v));
                out.push(crate::matter::Deposit {
                    owner: Owner::Still,
                    voxels: hit_voxels,
                    energy_j,
                    entry,
                    exit,
                    crater_m,
                    spall_m,
                    momentum: dir.extend(0.15) * (energy_j * 0.012),
                });
            }
        }
        out
    };
    world.strain.pending.extend(deposits);
}

/// Blows out unobstructed building and vehicle glass panes within `radius_m` of an
/// explosive shockwave while respecting solid non-glass walls as blast shields.
fn shatter_glass_in_blast(world: &mut World, at: Vec3, radius_m: f32) {
    const MAX_BLAST_GLASS: usize = 2400;
    const COALESCE_M2: f32 = 1.2 * 1.2;
    let Some(glass_id) = world.content.materials.id("glass") else {
        return;
    };
    let (knocked, clusters, bounds) = {
        let materials = world.physics.materials();
        let is_glass = |m: voxphys_matter::MaterialId| {
            m == glass_id
                || world
                    .content
                    .material(materials, m)
                    .is_some_and(|g| g.look.clear)
        };
        let Some(still) = world.physics.object(Owner::Still) else {
            return;
        };
        let mut seen: std::collections::HashSet<[i32; 3], foldhash::fast::FixedState> =
            std::collections::HashSet::default();
        let mut voxels: Vec<glam::IVec3> = Vec::new();
        let mut clusters: Vec<(Vec3, u32, Vec3)> = Vec::new();
        let mut lo = glam::Vec2::INFINITY;
        let mut hi = glam::Vec2::NEG_INFINITY;
        let steps = (radius_m / crate::map::VOXEL_M).ceil() as i32;
        'rays: for k in 0..32u32 {
            let ang = (k as f32 / 32.0) * std::f32::consts::TAU;
            let dir = glam::Vec2::new(ang.cos(), ang.sin());
            for &z in &[1.15f32, 1.55] {
                for step in 4..=steps {
                    let t = step as f32 * crate::map::VOXEL_M;
                    let p = Vec3::new(at.x + dir.x * t, at.y + dir.y * t, z);
                    let v = still.voxel_at(p);
                    if v.z < 0 {
                        continue;
                    }
                    let Some(vox) = still.get(v) else {
                        continue;
                    };
                    if !is_glass(vox.material) {
                        // Solid wall/pillar shields glass behind it from blast overpressure.
                        break;
                    }
                    // Expand a bounded shatter patch strictly within glass voxels of this pane.
                    let mut patch_count = 0u32;
                    let mut patch_sum = Vec3::ZERO;
                    for dz in -16..=16 {
                        for dy in -12..=12 {
                            for dx in -12..=12 {
                                if voxels.len() >= MAX_BLAST_GLASS {
                                    break;
                                }
                                let q = v + glam::IVec3::new(dx, dy, dz);
                                if q.z < 0 || !seen.insert(q.to_array()) {
                                    continue;
                                }
                                if still.get(q).is_some_and(|m| is_glass(m.material)) {
                                    let c = still.centre_of(q);
                                    lo = lo.min(c.truncate());
                                    hi = hi.max(c.truncate());
                                    patch_sum += c;
                                    patch_count += 1;
                                    voxels.push(q);
                                }
                            }
                        }
                    }
                    if patch_count > 0 {
                        let center = patch_sum / patch_count as f32;
                        let impulse = dir.extend(0.25) * (patch_count as f32 * 0.45);
                        if let Some((c_at, c_n, c_imp)) = clusters
                            .iter_mut()
                            .find(|(prev, _, _)| prev.distance_squared(center) <= COALESCE_M2)
                        {
                            let total = c_n.saturating_add(patch_count);
                            let w = patch_count as f32 / total.max(1) as f32;
                            *c_at = c_at.lerp(center, w);
                            *c_n = total;
                            *c_imp += impulse;
                        } else if clusters.len() < 4 {
                            clusters.push((center, patch_count, impulse));
                        }
                    }
                    if voxels.len() >= MAX_BLAST_GLASS {
                        break 'rays;
                    }
                    break;
                }
            }
        }
        if voxels.is_empty() {
            return;
        }
        let half = still.voxel_m() * 0.5;
        (voxels, clusters, (lo - half, hi + half))
    };
    for v in &knocked {
        world.strain.lift(Owner::Still, *v);
    }
    let spawned = world.physics.knock(Owner::Still, &knocked, Owner::Body);
    world.track_debris(spawned);
    world.changes.log(bounds.0, bounds.1);
    for (pos, count, impulse) in clusters {
        world.add_glass_patch(pos.truncate());
        world.events.push(Event::Broke {
            at: pos,
            material: glass_id,
            voxels: count,
            impulse,
        });
    }
}

/// Coats nearby solid still wall voxels with soot from an explosion and marks dirty GPU bounds.
fn char_blast_walls(world: &mut World, at: Vec3, radius_m: f32) {
    let Some(soot) = world.content.materials.id("soot") else {
        return;
    };
    let bounds = {
        let Some(still) = world.physics.object_mut(Owner::Still) else {
            return;
        };
        let mut lo = glam::Vec2::INFINITY;
        let mut hi = glam::Vec2::NEG_INFINITY;
        let mut touched = false;
        for k in 0..24u32 {
            let ang = (k as f32 / 24.0) * std::f32::consts::TAU;
            let dir = glam::Vec2::new(ang.cos(), ang.sin());
            for &z in &[0.25f32, 0.75, 1.35] {
                let steps = (radius_m / crate::map::VOXEL_M).ceil() as i32;
                for step in 4..=steps {
                    let t = step as f32 * crate::map::VOXEL_M;
                    let p = Vec3::new(at.x + dir.x * t, at.y + dir.y * t, z);
                    let v = still.voxel_at(p);
                    if v.z >= 0 && still.get(v).is_some() {
                        still.lay_coat(v, soot, 0.02);
                        let c = still.centre_of(v).truncate();
                        lo = lo.min(c);
                        hi = hi.max(c);
                        touched = true;
                        break;
                    }
                }
            }
        }
        let half = still.voxel_m() * 0.5;
        touched.then_some((lo - half, hi + half))
    };
    if let Some((a, b)) = bounds {
        world.changes.log(a, b);
    }
}

/// Radial blast overpressure impulse on unobstructed loose ground items and nearby people.
fn blast_knockback(world: &mut World, at: Vec3, radius_m: f32) {
    let origin = at + Vec3::Z * 0.5;
    let loose: Vec<(voxphys::BodyId, Vec3)> = world
        .items
        .iter()
        .filter_map(|(_, item)| {
            if !matches!(item.place, Place::Ground(_)) {
                return None;
            }
            let body = item.body?;
            let pos = world.physics.body(body)?.middle();
            let delta = pos - at;
            let dist = delta.length();
            if dist <= 0.05 || dist > radius_m {
                return None;
            }
            if world.solid_wall_between(origin, pos + Vec3::Z * 0.2) {
                return None;
            }
            let falloff = (1.0 - dist / radius_m).clamp(0.0, 1.0);
            let dir = delta.truncate().normalize_or(glam::Vec2::X);
            Some((body, (dir * (5.2 * falloff)).extend(2.2 * falloff)))
        })
        .collect();
    for (body, vel) in loose {
        let prev = world.physics.body(body).map_or(Vec3::ZERO, |b| b.linear());
        world
            .physics
            .set_velocity(body, prev + vel, Vec3::new(3.0, -2.5, 4.0));
    }
    let mut living_shoves: Vec<(PersonId, glam::Vec2)> = Vec::new();
    let mut ragdoll_pushes: Vec<(voxphys::BodyId, Vec3, Vec3)> = Vec::new();
    for (id, person) in world.people.iter() {
        let delta = person.at.truncate() - at.truncate();
        let dist = delta.length();
        if dist <= 0.05 || dist > radius_m {
            continue;
        }
        if world.solid_wall_between(origin, person.at + Vec3::Z * 1.0) {
            continue;
        }
        let falloff = (1.0 - dist / radius_m).clamp(0.0, 1.0);
        let dir = delta / dist;
        if person.condition() == crate::body::Condition::Up {
            living_shoves.push((id, dir * (4.5 * falloff)));
        } else if let Some(r) = person.ragdoll.as_ref().filter(|r| !r.frozen) {
            let impulse = (dir * (26.0 * falloff)).extend(11.0 * falloff);
            for &body in &r.bodies {
                if let Some(pos) = world.physics.body(body).map(|b| b.middle()) {
                    ragdoll_pushes.push((body, impulse, pos));
                }
            }
        }
    }
    for (id, shove) in living_shoves {
        if let Some(p) = world.people.get_mut(id) {
            p.shove += shove;
        }
    }
    for (body, impulse, pos) in ragdoll_pushes {
        world.physics.impulse(body, impulse, pos);
    }
}

/// Grounded secondary fuel deflagration triggered when gunfire or shrapnel
/// ruptures a diesel or petrol drum: scorches ground and walls, shatters lamps,
/// slams nearby doors, shoves items/people, and injures anyone caught close by.
pub(crate) fn fuel_blast(world: &mut World, at: Vec3, radius_m: f32) {
    fuel_blast_depth(world, at, radius_m, 2);
}

fn fuel_blast_depth(world: &mut World, at: Vec3, radius_m: f32, depth: u8) {
    world.events.push(Event::FuelBlast { at, radius_m });
    world.add_scorch_mark(at.truncate(), (radius_m * 0.6).clamp(1.5, 2.4));
    world.add_smoke(at, 2.8, 360);
    char_blast_walls(world, at, (radius_m * 0.78).clamp(1.8, 3.0));
    blast_breach_walls(world, at, (radius_m * 0.68).clamp(1.6, 2.5), 7200.0);
    shatter_glass_in_blast(world, at, (radius_m * 1.45).clamp(4.2, 6.0));
    world.shatter_lamps_in_blast(at, radius_m + 1.2);
    crate::doors::blast_doors(world, at, radius_m + 1.4);
    blast_knockback(world, at, radius_m + 1.0);
    // Close-range thermal/overpressure injury on unobstructed living people.
    let victims: Vec<(PersonId, f32, glam::Vec2)> = world
        .people
        .iter()
        .filter_map(|(id, p)| {
            if !p.health.alive() {
                return None;
            }
            let d = p.at.truncate().distance(at.truncate());
            if d > radius_m {
                return None;
            }
            let target = p.at + Vec3::Z * 1.0;
            let origin = at + Vec3::Z * 0.5;
            if !crate::sight::clear(world, (origin, target), &crate::sight::matter(world, id)) {
                return None;
            }
            let falloff = (1.0 - d / radius_m).clamp(0.0, 1.0);
            let dmg = 78.0 * falloff * falloff;
            let away = (p.at.truncate() - at.truncate()).normalize_or(glam::Vec2::X);
            let local = glam::Vec2::from_angle(-p.facing).rotate(-away);
            (dmg >= 4.0).then_some((id, dmg, local))
        })
        .collect();
    for (victim, damage, local_way) in victims {
        let hit = crate::body::health::Hit {
            by: None,
            part: crate::body::Part::Torso,
            damage,
            threat: crate::content::people::Threat::Pistol,
            local_way,
        };
        let stopped = crate::body::health::take(world, victim, hit, glam::Vec2::new(0.4, -0.3));
        if stopped.is_none()
            && let Some(pos) = world.people.get(victim).map(|p| p.at + Vec3::Z * 1.0)
        {
            world.events.push(Event::Wounded {
                person: victim,
                by: None,
                at: pos,
            });
        }
    }
    if depth > 0 {
        let chain = crate::matter::ignite_fuel_in_radius(world, at, radius_m * 0.85);
        for next in chain {
            fuel_blast_depth(world, next, 3.4, depth - 1);
        }
    }
}

/// Grenade `item`, thrown by `by`, goes off where it lies.
fn go_off(world: &mut World, item: ItemId, by: PersonId) {
    let content = world.content.clone();
    let Some(gone) = world.items.get_mut(item) else {
        return;
    };
    let (def, body) = (gone.def, gone.body.take());
    let at = body.and_then(|b| world.physics.body(b)).map(|b| b.middle());
    if let Some(body) = body {
        world.physics.remove(body);
    }
    let Some(at) = at else { return };
    let Some(g) = content.item(def).and_then(|d| d.grenade()) else {
        return;
    };
    if g.kind == GrenadeKind::Smoke {
        let burn_s = g.smoke.map_or(24.0, |s| s.burn_s.clamp(12.0, 28.0));
        let life = (burn_s / STEP_S).round().max(60.0) as u64;
        world.add_smoke(at, 3.4, life);
        world.events.push(Event::SmokePop { by, at });
        return;
    }
    world.events.push(Event::Blast { by, item, at });
    world.add_scorch_mark(at.truncate(), 1.65);
    char_blast_walls(world, at, 2.2);
    blast_breach_walls(world, at, 1.95, 5600.0);
    shatter_glass_in_blast(world, at, 5.2);
    world.shatter_lamps_in_blast(at, 4.5);
    crate::doors::blast_doors(world, at, 5.5);
    blast_knockback(world, at, 4.5);
    for next in crate::matter::ignite_fuel_in_radius(world, at, 3.2) {
        fuel_blast_depth(world, next, 3.6, 1);
    }
    if g.kind != GrenadeKind::Frag {
        return;
    }
    let b = &g.blast;
    let Some(id) = content.materials.id(&b.casing_material) else {
        return;
    };
    let (Some(steel), Some(game)) = (
        content.materials.get(id),
        content.material(&content.materials, id),
    ) else {
        return;
    };
    let (density, hardness) = (steel.density_kg_m3, game.hardness);
    let r = b.casing_m * 0.5;
    let wall = b.casing_kg / (density * 4.0 * std::f32::consts::PI * r * r);
    let inside = (b.casing_m - 2.0 * wall).max(wall);
    let mu = (b.mott_b * wall.powf(5.0 / 6.0) * inside.cbrt() * (1.0 + wall / inside)).powi(2);
    let all = (b.casing_kg / (2.0 * mu)).round().max(1.0) as usize;
    let n = all.min(FRAGMENTS);
    let speed = b.gurney_mps / (b.casing_kg / b.fill_kg.max(1e-6) + 0.6).sqrt();
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    for k in 0..n {
        // The k-th of n by mass (Mott's quantile), out on a spiral that
        // covers the sphere evenly, the masses in its order mixed.
        let place = (k as f32 + 0.5) / n as f32;
        let share = ((k * 7919) % n) as f32 / n as f32 + 0.5 / n as f32;
        let mass_kg = mu * share.recip().ln().powi(2);
        let z = 1.0 - 2.0 * place;
        let ring = (1.0 - z * z).max(0.0).sqrt();
        let turn = golden * k as f32;
        let way = Vec3::new(ring * turn.cos(), ring * turn.sin(), z);
        world.rounds.push(Round {
            at: at + way * r,
            velocity: way * speed,
            projectile: Projectile {
                mass_kg,
                calibre_m: (mass_kg / density).cbrt(),
                shape: ShapeFamily::Fragment,
                jacket: Jacket {
                    hardness,
                    deformability: FRAGMENT_DEFORMABILITY,
                },
            },
            by,
            age_s: 0.0,
            seed: seed::mix(k as u64, world.steps) as u32,
            tracer: false,
            hurt: crate::rounds::Hurt::fragment(&content, mass_kg, speed),
            passed: Vec::new(),
            cracked: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use voxphys::Physics;
    use voxphys_matter::{Object, Pose, Voxel};

    #[test]
    fn smoke_grenade_deploys_non_destructive_cloud_that_blocks_sight() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = Object::new(crate::map::VOXEL_M);
        for x in -160..=160 {
            for y in -160..=160 {
                still.set(glam::IVec3::new(x, y, -1), Some(Voxel::new(concrete, 0)));
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let viewer = crate::body::spawn(&mut world, Vec3::new(-4.0, 0.0, 0.0), 0.0);
        let target = crate::body::spawn(&mut world, Vec3::new(4.0, 0.0, 0.0), std::f32::consts::PI);
        crate::body::walk::place(&mut world);
        let looker = crate::sight::looker(&world, viewer).unwrap();
        assert!(
            crate::sight::seen(&world, (&looker, viewer), target).is_some(),
            "target visible before smoke deploys"
        );

        let smoke_def = content
            .items()
            .find_map(|(id, d)| {
                d.grenade()
                    .filter(|g| g.kind == GrenadeKind::Smoke)
                    .map(|_| id)
            })
            .expect("smoke grenade def");
        let gpos = Vec3::new(0.0, 0.0, 0.15);
        let g = world
            .items
            .insert(crate::items::Item::new(smoke_def, Place::Ground(gpos)));
        let steel = content.materials.id("mild steel").unwrap();
        let obj = crate::body::model::block(Vec3::splat(0.1), steel);
        let body = world
            .physics
            .add(obj, Pose::new(gpos, glam::Quat::IDENTITY), Kind::Dynamic);
        if let Some(it) = world.items.get_mut(g) {
            it.body = Some(body);
            it.lit = Some((world.steps, viewer));
        }
        world.lamps.push(crate::world::Lamp {
            at: Vec3::new(0.0, 0.0, 2.25),
            kind: crate::world::LampKind::Warm,
            half_angle: 0.9,
            intensity: 1.0,
            alive: true,
        });
        fuses(&mut world);
        assert!(world.smokes.len() == 1, "smoke grenade spawns active smoke cloud");
        assert!(
            world.events.iter().any(|e| matches!(e, Event::SmokePop { .. })),
            "smoke grenade emits SmokePop"
        );
        assert!(
            world.events.iter().all(|e| !matches!(e, Event::Blast { .. })),
            "smoke grenade must not emit frag Blast"
        );
        assert!(world.scorch_marks.is_empty(), "smoke grenade leaves no scorch mark");
        assert!(world.lamps[0].alive, "smoke grenade does not shatter overhead lamps");

        // Advance 1.5 seconds so the plume fills in.
        world.steps += 90;
        assert!(
            crate::sight::seen(&world, (&looker, viewer), target).is_none(),
            "dense tactical smoke blocks sight across the plume"
        );
    }

    #[test]
    fn fuel_blast_overpressure_breaches_adjacent_brick_wall_and_opens_sight() {
        use std::sync::Arc;
        use voxphys::Physics;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let brick = content.materials.id("brick").expect("brick");
        let mut still = Object::new(crate::map::VOXEL_M);
        // 15.6 cm (5-voxel) tall brick wall at x = 1.0 m (voxel x = 32..37), y = -1.5..1.5 m.
        for z in 0..80 {
            for y in -48..=48 {
                for x in 32..37 {
                    still.set(glam::IVec3::new(x, y, z), Some(Voxel::new(brick, 0)));
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let left = Vec3::new(-0.5, 0.0, 1.0);
        let right = Vec3::new(2.5, 0.0, 1.0);
        assert!(
            !crate::sight::clear(&world, (left, right), &[]),
            "intact brick wall blocks sight before explosion"
        );
        // Detonate a fuel drum 0.45 m from the wall.
        fuel_blast(&mut world, Vec3::new(0.55, 0.0, 0.5), 3.6);
        crate::matter::damage(&mut world);
        assert!(
            crate::sight::clear(&world, (left, right), &[]),
            "close-range fuel blast must breach adjacent brick wall and open sight"
        );
    }

    #[test]
    fn blast_overpressure_blows_out_exposed_glass_but_shields_windows_behind_concrete() {
        use std::sync::Arc;
        use voxphys::Physics;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let glass = content.materials.id("glass").expect("glass");
        let brick = content.materials.id("brick").expect("brick");
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = Object::new(crate::map::VOXEL_M);
        // Framed exposed glazed wall at x = +3.2 m (voxel x = 102..=103), y = -20..=20:
        // solid brick jambs at y = -20..-17 and 17..=20, brick sill z = 0..=33,
        // glass pane in y = -16..=16, z = 34..=65, and solid brick lintel z = 66..=80.
        for y in -20..=20 {
            let in_pane = (-16..=16).contains(&y);
            for x in 102..=103 {
                for z in 0..=80 {
                    if in_pane && (34..=65).contains(&z) {
                        still.set(glam::IVec3::new(x, y, z), Some(Voxel::new(glass, 0)));
                    } else {
                        still.set(glam::IVec3::new(x, y, z), Some(Voxel::new(brick, 0)));
                    }
                }
            }
        }
        // Solid concrete shield wall at x = -1.6 m (voxel x = -54..=-48), blocking a shielded
        // glass window behind it at x = -3.2 m (voxel x = -103..=-102).
        for y in -32..=32 {
            for z in 0..=80 {
                for x in -54..=-48 {
                    still.set(glam::IVec3::new(x, y, z), Some(Voxel::new(concrete, 0)));
                }
            }
        }
        for y in -16..=16 {
            for x in -103..=-102 {
                for z in 34..=65 {
                    still.set(glam::IVec3::new(x, y, z), Some(Voxel::new(glass, 0)));
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let count_box = |w: &World, xr: std::ops::RangeInclusive<i32>, zr: std::ops::RangeInclusive<i32>| -> usize {
            let s = w.physics.object(Owner::Still).expect("still");
            let mut n = 0;
            for x in xr {
                for y in -16..=16 {
                    for z in zr.clone() {
                        if s.get(glam::IVec3::new(x, y, z)).is_some() {
                            n += 1;
                        }
                    }
                }
            }
            n
        };
        let exposed_before = count_box(&world, 102..=103, 34..=65);
        let lintel_before = count_box(&world, 102..=103, 66..=80);
        let shielded_before = count_box(&world, -103..=-102, 34..=65);

        shatter_glass_in_blast(&mut world, Vec3::new(0.0, 0.0, 0.5), 5.2);
        let exposed_after = count_box(&world, 102..=103, 34..=65);
        let lintel_after = count_box(&world, 102..=103, 66..=80);
        let shielded_after = count_box(&world, -103..=-102, 34..=65);

        assert!(
            exposed_after < exposed_before / 2,
            "exposed window 3.2 m from blast must shatter cleanly ({exposed_before} -> {exposed_after})"
        );
        assert_eq!(
            lintel_after, lintel_before,
            "blast glass blowout must leave framed brick lintel 100% intact"
        );
        assert_eq!(
            shielded_after, shielded_before,
            "solid concrete wall must shield far-side window from blast overpressure"
        );
        assert!(
            !world.glass_patches.is_empty()
                && world.events.iter().any(|e| matches!(e, Event::Broke { material, .. } if *material == glass)),
            "blast glass blowout must leave floor glass patches and emit Event::Broke"
        );
    }

    #[test]
    fn blast_blows_out_real_sheet_glass_windows_and_car_cabin_glass() {
        use std::sync::Arc;
        use voxphys::Physics;
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let laid = crate::map::layout::Laid {
            half: glam::Vec2::new(8.0, 8.0),
            pieces: vec![crate::map::layout::Piece {
                bounds: crate::map::layout::Bounds {
                    min: glam::Vec2::new(2.8, -0.8),
                    max: glam::Vec2::new(2.804, 0.8),
                },
                z: (0.9, 2.0),
                material: "glass".into(),
                form: crate::map::layout::Form::Solid,
            }],
            props: vec![crate::map::layout::Prop {
                kind: "car".into(),
                at: glam::Vec2::new(0.0, 2.6),
                turn: 0,
            }],
            ..Default::default()
        };
        let mut materials = content.materials.clone();
        let still = crate::map::build::still(&laid, &mut materials, &content).expect("still");
        let physics = Physics::new(materials, content.surfaces.clone(), (Owner::Still, still));
        let mut world = World::new(content, physics);

        let count_clear = |w: &World, x_lo: f32, x_hi: f32, y_lo: f32, y_hi: f32| -> usize {
            let mats = w.physics.materials();
            let s = w.physics.object(Owner::Still).expect("still");
            let a = s.voxel_at(Vec3::new(x_lo, y_lo, 0.8));
            let b = s.voxel_at(Vec3::new(x_hi, y_hi, 2.1));
            let mut n = 0;
            for ix in a.x..=b.x {
                for iy in a.y..=b.y {
                    for iz in a.z..=b.z {
                        if let Some(v) = s.get(glam::IVec3::new(ix, iy, iz))
                            && w.content.material(mats, v.material).is_some_and(|g| g.look.clear)
                        {
                            n += 1;
                        }
                    }
                }
            }
            n
        };
        let win_before = count_clear(&world, 2.6, 3.0, -0.9, 0.9);
        let car_before = count_clear(&world, -1.5, 1.5, 1.6, 3.6);
        assert!(win_before > 40, "real 4mm sheet window must have glass voxels ({win_before})");
        assert!(car_before > 40, "real car fixture must have cabin glass voxels ({car_before})");

        shatter_glass_in_blast(&mut world, Vec3::new(0.0, 0.0, 0.5), 5.2);
        let win_after = count_clear(&world, 2.6, 3.0, -0.9, 0.9);
        let car_after = count_clear(&world, -1.5, 1.5, 1.6, 3.6);
        assert!(
            win_after < win_before / 2,
            "blast must shatter real 4mm sheet building window ({win_before} -> {win_after})"
        );
        assert!(
            car_after < car_before,
            "blast must blow out real 4mm sheet car cabin glass ({car_before} -> {car_after})"
        );
        assert!(!world.glass_patches.is_empty(), "real sheet glass blowout must scatter floor glass patches");
    }

    #[test]
    fn blast_knockback_and_lamp_shatter_respect_solid_wall_shielding() {
        use std::sync::Arc;
        use voxphys::Physics;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = Object::new(crate::map::VOXEL_M);
        // Thick concrete wall at x = -1.0 m (voxel x = -34..=-30, z = 0..=80).
        for ix in -34..=-30 {
            for iy in -32..=32 {
                for iz in 0..=80 {
                    still.set(glam::IVec3::new(ix, iy, iz), Some(Voxel::new(concrete, 0)));
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let shielded_p = crate::body::spawn(&mut world, Vec3::new(-2.0, 0.0, 0.0), 0.0);
        let exposed_p = crate::body::spawn(&mut world, Vec3::new(2.0, 0.0, 0.0), 0.0);
        world.lamps.push(crate::world::Lamp {
            at: Vec3::new(-2.0, 0.0, 2.0),
            kind: crate::world::LampKind::Warm,
            half_angle: 0.9,
            intensity: 1.0,
            alive: true,
        });
        world.lamps.push(crate::world::Lamp {
            at: Vec3::new(2.0, 0.0, 2.0),
            kind: crate::world::LampKind::Warm,
            half_angle: 0.9,
            intensity: 1.0,
            alive: true,
        });

        let blast_at = Vec3::new(0.0, 0.0, 0.5);
        blast_knockback(&mut world, blast_at, 4.5);
        world.shatter_lamps_in_blast(blast_at, 4.5);

        assert!(
            world.people.get(shielded_p).unwrap().shove.length() < 1e-4,
            "solid concrete wall must shield person behind it from blast knockback"
        );
        assert!(
            world.people.get(exposed_p).unwrap().shove.length() > 1.0,
            "exposed person in blast radius must receive overpressure shove"
        );
        assert!(world.lamps[0].alive, "lamp behind solid concrete wall must survive blast");
        assert!(!world.lamps[1].alive, "exposed lamp within blast radius must shatter");
    }
}
