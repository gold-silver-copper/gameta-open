//! Hearing, one rule for every pair of ears (`senses.ron`): a sound's
//! level at 1 m (a shot's report from what its propellant gave the air, a
//! strike from what the round handed over, a footfall from how fast the
//! foot came down) falls 6 dB a doubling of distance, loses what the air
//! takes along the way and what the matter crossed takes by the mass law,
//! and is heard where it is still over the day's own noise. The hearing
//! stage hands what each bot hears to its mind; the sound crate may ask
//! the same of the player's ears.

use glam::{Vec2, Vec3};
use rayon::prelude::*;
use serde::Deserialize;
use voxphys::Owner;

use crate::{
    event::{BreakKind, CalloutKind, Event, Handling, break_kind},
    ids::PersonId,
    world::World,
};

fn default_callout_db() -> f32 {
    88.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct HearingMeasures {
    /// A walking footfall's level at 1 m (dB), at the walking speed (m/s).
    pub footfall_walk_db: f32,
    pub walk_mps: f32,
    /// 1 kJ released into the air at a point as a level at 1 m (dB): 10 dB
    /// more for each tenfold.
    pub report_db_kj: f32,
    /// What the air takes along the way (dB/m).
    pub absorption_db_m: f32,
    /// The frequency the mass law is read at (Hz).
    pub mass_law_hz: f32,
    /// The day's own noise (dB).
    pub noise_db: f32,
    /// A shouted vocal callout's level at 1 m (dB).
    #[serde(default = "default_callout_db")]
    pub callout_db: f32,
}

impl HearingMeasures {
    /// A footfall's level at 1 m at `speed` (m/s).
    pub fn footfall_db(&self, speed: f32) -> f32 {
        self.footfall_walk_db + 20.0 * (speed.max(0.05) / self.walk_mps).log10()
    }

    /// The level at 1 m (dB) of `j` J released into the air at a point.
    pub fn released_db(&self, j: f32) -> f32 {
        self.report_db_kj + 10.0 * (j.max(1e-3) / 1000.0).log10()
    }
}

/// A sound: where, how loud at 1 m (dB), who made it (none for impacts),
/// and optional vocal callout payload (kind and rough facing direction).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    pub at: Vec3,
    pub db: f32,
    pub maker: Option<PersonId>,
    pub callout: Option<(CalloutKind, Vec2)>,
    /// True for loud structural breaches (kicked doors, shattered glass/partitions).
    pub breach: bool,
    /// True for a round snapping right past a listener.
    pub near_miss: bool,
}

/// Contact under the foot or dragging body. Shared by the mix and NPCs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepSurface {
    Hard, Wood, Soft, Gravel, Metal, Glass, Snow,
}

pub fn step_surface(world: &World, at: Vec3) -> StepSurface {
    if world.on_broken_glass(at.truncate()) {
        return StepSurface::Glass;
    }
    if world.on_rubble(at.truncate()) {
        return StepSurface::Gravel;
    }
    if crate::calendar::weather(world).snow > 0.25 && open_sky(world, at) {
        return StepSurface::Snow;
    }
    let material = world.physics.object(Owner::Still)
        .and_then(|still| still.get(still.voxel_at(at.with_z(-0.02))))
        .and_then(|vox| world.physics.materials().get(vox.material));
    let Some(mat) = material else { return StepSurface::Hard };
    let name = mat.name.as_str();
    if name.contains("wood") || name.contains("parquet") || name.contains("plywood") {
        StepSurface::Wood
    } else if name.contains("gravel") {
        StepSurface::Gravel
    } else if name.contains("steel") || name.contains("iron") || name.contains("metal") {
        StepSurface::Metal
    } else if ["turf", "carpet", "earth", "mud", "sand", "cloth"].iter().any(|word| name.contains(word)) {
        StepSurface::Soft
    } else {
        StepSurface::Hard
    }
}

pub struct Footfall {
    pub surface: StepSurface,
    pub crawling: bool,
    pub speed: f32,
    pub db: f32,
}

pub fn footfall(world: &World, by: PersonId, at: Vec3) -> Footfall {
    let person = world.people.get(by);
    let rig = &world.content.people.rig;
    let crawling = person.is_some_and(|p| {
        p.health.crawling(world.content.people.health.down_hp)
            || p.drop > (rig.crouch_m + rig.prone_m) * 0.5
    });
    let speed = person.map_or(0.0, |p| p.velocity.length());
    let surface = step_surface(world, at);
    let delta = match surface {
        StepSurface::Glass => 14.0,
        StepSurface::Gravel => 6.0,
        StepSurface::Metal => 4.0,
        StepSurface::Wood => 2.0,
        StepSurface::Hard => 0.0,
        StepSurface::Soft | StepSurface::Snow => -4.0,
    };
    // Even a fast collapse is cloth dragging along the floor, not a sprint.
    let contact = if crawling { speed.min(0.8) } else { speed };
    let db = world.content.senses.hearing.footfall_db(contact) + delta;
    Footfall { surface, crawling, speed, db }
}

/// The sound an event makes, if it makes one.
pub fn sound(world: &World, event: &Event) -> Option<Sound> {
    let hearing = &world.content.senses.hearing;
    let mut breach = false;
    let mut near_miss = false;
    let (db, maker, callout) = match *event {
        Event::Shot { by, gun, .. } => (hearing.released_db(report_j(world, gun)?), Some(by), None),
        Event::Struck { energy_j, .. } => (hearing.released_db(energy_j), None, None),
        Event::Footstep { by, at } => {
            (footfall(world, by, at).db, Some(by), None)
        }
        Event::Blast { by, item, .. } => {
            breach = true;
            (hearing.released_db(blast_j(world, item)?), Some(by), None)
        }
        Event::FuelBlast { .. } => {
            breach = true;
            (118.0, None, None)
        }
        Event::SmokePop { by, .. } => (76.0, Some(by), None),
        Event::Kicked { by, on, .. } => {
            let k = &world.content.people.kick;
            (
                if on.is_some() { k.thud_db } else { k.bang_db },
                Some(by),
                None,
            )
        }
        Event::Callout {
            by, kind, toward, ..
        } => (hearing.callout_db, Some(by), Some((kind, toward))),
        Event::Door { by, slam, .. } => {
            breach = slam;
            (if slam { 84.0 } else { 64.0 }, by, None)
        }
        Event::Broke { material, voxels, .. } => {
            if voxels == 0 {
                return None;
            }
            let kind = break_kind(world, material);
            breach = voxels >= 4 && !matches!(kind, BreakKind::Soft);
            (break_db(world, material, voxels), None, None)
        }
        Event::NearMiss { by, speed_mps, .. } => {
            near_miss = true;
            let db = if speed_mps >= 343.0 { 98.0 } else { 76.0 };
            (db, Some(by), None)
        }
        Event::Ricochet { speed_mps, .. } => {
            let db = (80.0 + (speed_mps / 120.0).min(12.0)).clamp(78.0, 94.0);
            (db, None, None)
        }
        Event::Handled { by, what, .. } => {
            let db = match what {
                Handling::Bolt => 56.0,
                Handling::PinPull => 52.0,
                Handling::MagOut | Handling::MagIn => 50.0,
                Handling::DryFire => 48.0,
                Handling::RoundIn | Handling::Bandage | Handling::Tourniquet => 44.0,
                Handling::Selector => 38.0,
            };
            (db, Some(by), None)
        }
        Event::Died { person, .. } => (48.0, Some(person), None),
        Event::Wounded { .. } => return None,
    };
    let at = event.at();
    Some(Sound {
        at,
        db,
        maker,
        callout,
        breach,
        near_miss,
    })
}

/// Sound level at 1 m (dB) of `voxels` breaking out of `material`.
fn break_db(world: &World, material: voxphys_matter::MaterialId, voxels: u32) -> f32 {
    let base = match break_kind(world, material) {
        BreakKind::Glass => 84.0,
        BreakKind::Metal => 78.0,
        BreakKind::Masonry => 76.0,
        BreakKind::Wood => 74.0,
        BreakKind::Plaster => 70.0,
        BreakKind::Soft => 62.0,
    };
    (base + 10.0 * (voxels.max(1) as f32).log10()).clamp(60.0, 108.0)
}

/// Whether `at` has unobstructed open sky overhead (no ceiling within 4 m).
pub fn open_sky(world: &World, at: Vec3) -> bool {
    let Some(still) = world.physics.object(Owner::Still) else {
        return true;
    };
    let mut hit = false;
    still.walk_with(at, Vec3::Z, 4.0, |c| {
        if c.t_in > 0.05 {
            hit = true;
            return false;
        }
        true
    });
    !hit
}

/// One horizontal acoustic ray probe result for stereo early reflections.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AcousticRay {
    /// Distance to the reflecting surface in metres (0.0 if open / no hit).
    pub dist_m: f32,
    /// Stereo pan of the reflecting wall (-1.0 left .. +1.0 right).
    pub pan: f32,
    /// Surface acoustic reflectivity (0.0 absorptive .. 1.0 hard masonry/tile/steel).
    pub reflect: f32,
}

/// 8-ray horizontal + overhead acoustic geometry snapshot around the listener.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticRoom {
    pub enclosed: f32,
    pub mean_dist_m: f32,
    pub reflectivity: f32,
    pub open_sky: bool,
    pub rays: [AcousticRay; 8],
}

impl Default for AcousticRoom {
    fn default() -> Self {
        Self {
            enclosed: 0.0,
            mean_dist_m: 14.0,
            reflectivity: 0.35,
            open_sky: true,
            rays: [AcousticRay::default(); 8],
        }
    }
}

/// The still volume excludes hinged leaves. Cull by distance from each
/// hinge to the ray segment before tracing the surviving wood in its own
/// frame, so swung and shot-through doors affect both light and sound.
fn through_doors(
    world: &World,
    from: Vec3,
    dir: Vec3,
    reach: f32,
    mut visit: impl FnMut(f32, f32, voxphys_matter::MaterialId) -> bool,
) {
    let delta = dir.truncate();
    let inv_len_sq = delta.length_squared().max(1e-8).recip();
    for door in &world.doors {
        let offset = door.hinge - from.truncate();
        let t = (offset.dot(delta) * inv_len_sq).clamp(0.0, reach);
        if (offset - delta * t).length_squared() > (door.length + 0.1).powi(2) {
            continue;
        }
        let Some(body) = world.physics.body(door.body) else { continue };
        let Some(leaf) = world.physics.object(Owner::Body(door.body)) else { continue };
        let pose = body.pose();
        leaf.walk_with(pose.to_local(from), pose.rot.inverse() * dir, reach, |c| {
            visit(c.t_in, c.length(), c.matter.material)
        });
    }
}

/// 8-ray horizontal + overhead acoustic room probe around `at` (up to 14 m
/// through still matter), returning per-ray wall distances, stereo pans, and
/// material-derived acoustic reflectivity for early reflections and FDN reverb.
pub fn acoustic_room(world: &World, at: Vec3) -> AcousticRoom {
    const REACH_M: f32 = 14.0;
    const DIRS: [Vec2; 8] = [
        Vec2::new(1.0, 0.0),
        Vec2::new(0.707_106_77, 0.707_106_77),
        Vec2::new(0.0, 1.0),
        Vec2::new(-0.707_106_77, 0.707_106_77),
        Vec2::new(-1.0, 0.0),
        Vec2::new(-0.707_106_77, -0.707_106_77),
        Vec2::new(0.0, -1.0),
        Vec2::new(0.707_106_77, -0.707_106_77),
    ];
    let open = open_sky(world, at);
    let Some(still) = world.physics.object(Owner::Still) else {
        return AcousticRoom {
            open_sky: open,
            ..AcousticRoom::default()
        };
    };
    let materials = world.physics.materials();
    let mut rays = [AcousticRay::default(); 8];
    let mut score = 0.0f32;
    let mut dist_sum = 0.0f32;
    let mut refl_sum = 0.0f32;
    let mut hits = 0u32;
    for (idx, dir) in DIRS.into_iter().enumerate() {
        let mut hit: Option<(f32, voxphys_matter::MaterialId)> = None;
        still.walk_with(at, dir.extend(0.0), REACH_M, |c| {
            if c.t_in > 0.15 {
                hit = Some((c.t_in, c.matter.material));
                return false;
            }
            true
        });
        let reach = hit.map_or(REACH_M, |(d, _)| d);
        through_doors(world, at, dir.extend(0.0), reach, |d, _, mat| {
            if d <= 0.15 { return true; }
            if hit.is_none_or(|(previous, _)| d < previous) {
                hit = Some((d, mat));
            }
            false
        });
        if let Some((d, mat)) = hit {
            let reflect = materials.get(mat).map_or(0.55, |m| {
                if m.modulus_mpa >= 8_000.0 || m.density_kg_m3 >= 1_800.0 {
                    0.88 // concrete, brick, tile, stone, steel, glass
                } else if m.density_kg_m3 >= 450.0 {
                    0.62 // wood, drywall, plaster
                } else {
                    0.24 // hedges, soft earth, fabric
                }
            });
            if let Some(slot) = rays.get_mut(idx) {
                *slot = AcousticRay {
                    dist_m: d,
                    pan: dir.x.clamp(-1.0, 1.0),
                    reflect,
                };
            }
            score += (1.0 - (d / REACH_M) * 0.45).clamp(0.35, 1.0);
            dist_sum += d;
            refl_sum += reflect;
            hits += 1;
        }
    }
    let mut enclosed = (score / 8.0).clamp(0.0, 1.0);
    if !open {
        enclosed = (enclosed + 0.18).min(1.0);
    }
    let mean_dist_m = if hits > 0 {
        (dist_sum / hits as f32).clamp(1.2, REACH_M)
    } else {
        REACH_M
    };
    // Sample floor material directly beneath the listener so tiled wards / concrete
    // warehouses ring brighter than carpeted offices or grassy yards (Sabine absorption).
    let weather = crate::calendar::weather(world);
    let floor_v = still.voxel_at(Vec3::new(at.x, at.y, -0.02));
    let floor_reflect = if open && weather.snow > 0.25 {
        // Fresh snow cover strongly absorbs ground reflections (Sabine α ≈ 0.85).
        Some(0.14)
    } else {
        still.get(floor_v).and_then(|vox| materials.get(vox.material)).map(|m| {
            let base: f32 = if m.name.contains("carpet") || m.name.contains("turf") || m.name.contains("mud") || m.name.contains("earth") {
                0.22
            } else if m.modulus_mpa >= 8_000.0 || m.density_kg_m3 >= 1_800.0 {
                0.88
            } else if m.density_kg_m3 >= 450.0 {
                0.58
            } else {
                0.24
            };
            if open && weather.rain > 0.25 {
                (base + 0.06).min(0.92)
            } else {
                base
            }
        })
    };
    let wall_reflect = if hits > 0 {
        (refl_sum / hits as f32).clamp(0.15, 0.95)
    } else {
        0.22
    };
    let reflectivity = match floor_reflect {
        Some(fr) => (0.70 * wall_reflect + 0.30 * fr).clamp(0.15, 0.95),
        None => wall_reflect,
    };
    AcousticRoom {
        enclosed,
        mean_dist_m,
        reflectivity,
        open_sky: open,
        rays,
    }
}

/// Cheap 8-ray horizontal enclosure probe around `at`, returning
/// `(enclosed 0..1, mean_wall_dist_m)`.
pub fn enclosure(world: &World, at: Vec3) -> (f32, f32) {
    let r = acoustic_room(world, at);
    (r.enclosed, r.mean_dist_m)
}

/// Mass-law attenuation (dB) of walls and leaves along the straight line from
/// `from` to `ear`, shared between bot hearing and the player's audio mix.
pub fn wall_db(world: &World, from: Vec3, ear: Vec3) -> f32 {
    wall_db_capped(world, from, ear, f32::INFINITY)
}

/// Mass-law wall attenuation (dB) with single-bend acoustic edge diffraction
/// around nearby open doorways, windows, and freshly blown wall breaches.
///
/// Returns `(loss_db, apparent_origin)`: when a nearby aperture (`±1.0 m` off
/// the midpoint) offers a clearer 2-segment path (`seg1 + seg2 + 7.5 dB` edge
/// diffraction loss) than straight-through transmission, `apparent_origin` is
/// shifted toward the aperture so stereo panning and ITD pull naturally toward
/// the doorway or breach while preserving true propagation distance.
pub fn diffracted_wall_path(world: &World, from: Vec3, ear: Vec3) -> (f32, Vec3) {
    const EDGE_DIFFRACTION_DB: f32 = 7.5;
    let direct = wall_db(world, from, ear);
    if direct <= 6.0 {
        return (direct, from);
    }
    let delta = ear - from;
    let horiz = delta.truncate();
    let dist = horiz.length();
    if !(0.6..=22.0).contains(&dist) {
        return (direct, from);
    }
    let Some(still) = world.physics.object(Owner::Still) else {
        return (direct, from);
    };
    let perp = (horiz / dist).perp();
    let mid = from.lerp(ear, 0.5);
    let mut best_db = direct;
    let mut best_bend: Option<Vec3> = None;
    for sign in [-1.0f32, 1.0] {
        let bend = mid + (perp * (sign * 1.0)).extend(0.0);
        if still.get(still.voxel_at(bend)).is_some() {
            continue;
        }
        let d1 = wall_db_capped(world, from, bend, best_db);
        if d1 + EDGE_DIFFRACTION_DB >= best_db {
            continue;
        }
        let d2 = wall_db_capped(world, bend, ear, best_db - d1);
        let total = d1 + d2 + EDGE_DIFFRACTION_DB;
        if total < best_db {
            best_db = total;
            best_bend = Some(bend);
        }
    }
    let apparent = match best_bend {
        Some(bend) => {
            // Preserve acoustic distance from `ear` while steering apparent bearing toward `bend`.
            let blended_dir = (from.lerp(bend, 0.65) - ear).normalize_or_zero();
            if blended_dir != Vec3::ZERO {
                ear + blended_dir * delta.length()
            } else {
                from
            }
        }
        None => from,
    };
    (best_db, apparent)
}

fn wall_db_capped(world: &World, from: Vec3, ear: Vec3, cap_db: f32) -> f32 {
    let hearing = &world.content.senses.hearing;
    let d = ear - from;
    let distance = d.length();
    if distance <= 1e-3 || cap_db <= 0.0 {
        return 0.0;
    }
    let Some(still) = world.physics.object(Owner::Still) else {
        return 0.0;
    };
    let wall = |kg_m2: f32| {
        if kg_m2 > 0.0 {
            (20.0 * (kg_m2 * hearing.mass_law_hz).log10() - 47.0).max(0.0)
        } else {
            0.0
        }
    };
    let materials = world.physics.materials();
    let mut kg_m2 = 0.0;
    still.walk_with(from, d / distance, distance, |c| {
        let density = materials
            .get(c.matter.material)
            .map_or(0.0, |m| m.density_kg_m3);
        kg_m2 += density * c.length();
        wall(kg_m2) < cap_db
    });
    if wall(kg_m2) < cap_db {
        through_doors(world, from, d / distance, distance, |_, length, mat| {
            kg_m2 += length * materials.get(mat).map_or(0.0, |m| m.density_kg_m3);
            wall(kg_m2) < cap_db
        });
    }
    wall(kg_m2)
}

/// What a shot of `gun` gives the air (J): its round's propellant less
/// what the projectile takes away. The round is its cartridge's first in
/// the data (the one fired has left the gun).
fn report_j(world: &World, gun: crate::ids::ItemId) -> Option<f32> {
    let content = &world.content;
    let item = world.items.get(gun)?;
    let def = content.item(item.def)?.weapon()?;
    let loaded_ammo = item
        .rounds
        .last()
        .copied()
        .or_else(|| {
            crate::items::fed(&world.items, gun)
                .and_then(|m| world.items.get(m))
                .and_then(|m| m.rounds.last().copied())
        })
        .and_then(|id| content.item(id)?.ammo());
    let ammo = loaded_ammo.or_else(|| {
        content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == def.cartridge)
    })?;
    let asm = crate::weapon::assembly(world, gun)?;
    let speed = crate::weapon::muzzle_velocity(content, ammo, asm.barrel_length_m);
    let pellets = ammo.pellets.max(1) as f32;
    let raw = (ammo.propellant_j - 0.5 * ammo.mass_kg * pellets * speed * speed).max(0.0);
    // A suppressor baffles muzzle blast by at least 26 dB; compensators add report_db,
    // and subsonic loads further avoid supersonic crack / cut muzzle energy.
    let db_delta = if asm.suppressed {
        asm.report_db.min(-26.0)
    } else {
        asm.report_db
    };
    let mut scale = 10.0_f32.powf(db_delta / 10.0);
    if ammo.load == crate::content::items::Load::Subsonic {
        scale *= 0.55;
    }
    Some(raw * scale)
}

/// The level (dB) `sound` reaches the ears at `ear` with: 6 dB less a
/// doubling of distance past 1 m, the air's toll, and the mass law's for
/// the matter crossed (its mass per area, as one wall).
pub fn level(world: &World, sound: &Sound, ear: Vec3) -> f32 {
    level_over(world, sound, ear, f32::NEG_INFINITY)
}

/// `level`, allowing early termination for impacts once the level falls
/// below the listener's threshold. A result at or below `floor` is an upper bound.
pub(crate) fn level_over(world: &World, sound: &Sound, ear: Vec3, floor: f32) -> f32 {
    let open = free_field_db(world, sound.db, sound.at.distance(ear));
    // Localized actions can bend through a nearby aperture, just as in
    // the stereo mix. Keep the capped direct ray for mass impact events.
    if sound.maker.is_some() && open > floor {
        open - diffracted_wall_path(world, sound.at, ear).0
    } else {
        open - wall_db_capped(world, sound.at, ear, open - floor)
    }
}

/// Broadband level before the wall path, for AI and the stereo mix.
pub fn free_field_db(world: &World, db: f32, distance: f32) -> f32 {
    db - 20.0 * distance.max(1.0).log10() - world.content.senses.hearing.absorption_db_m * distance
}

/// Rain on a roof is audible but masks far less than rain on the listener.
pub fn rain_bed(rain: f32, open_sky: bool) -> f32 {
    if open_sky { rain } else { rain * 0.22 }
}

/// Shared listening threshold; evaluate once per listener, not per fragment.
pub fn noise_db(world: &World, ear: Vec3) -> f32 {
    let rain = crate::calendar::weather(world).rain;
    world.content.senses.hearing.noise_db + 10.0 * rain_bed(rain, rain > 0.0 && open_sky(world, ear))
}

/// Whether `sound` is heard at `ear`: over the day's noise. (A frag
/// grenade's 400 fragments each strike the ground with a sound: walked
/// whole through the ground to every ear, 18 ms.)
pub fn hears(world: &World, sound: &Sound, ear: Vec3) -> bool {
    let noise = noise_db(world, ear);
    level_over(world, sound, ear, noise) > noise
}

/// The hearing stage: each bot's ears take this step's sounds (but its
/// own), and its mind has news of each it hears.
pub fn hearing(world: &mut World) {
    let sounds: Vec<Sound> = world
        .events
        .iter()
        .filter_map(|e| sound(world, e))
        .collect();
    if sounds.is_empty() {
        return;
    }
    // Residents have their own controllers, not entries in bots.minds.
    // Let them hear this tick before its events are cleared.
    crate::residents::hear(world, &sounds);
    let mut ears = Vec::new();
    for (person, _) in &world.bots.minds {
        let Some(listener) = world.people.get(*person).filter(|p| p.health.alive()) else {
            continue;
        };
        let ear = listener.head();
        let noise = noise_db(world, ear);
        ears.extend(
            sounds
                .iter()
                .filter(|s| s.maker != Some(*person))
                .map(|s| (*person, ear, *s, noise)),
        );
    }
    // Each walked to each ear at once, kept in their order (a frag
    // grenade's 400 fragments each strike with a sound: one by one, 18 ms).
    let world_ref = &*world;
    let heard: Vec<(PersonId, Vec3, Sound)> = ears
        .into_par_iter()
        .filter(|(_, ear, s, noise)| level_over(world_ref, s, *ear, *noise) > *noise)
        .map(|(person, ear, s, _)| (person, ear, s))
        .collect();
    for (person, ear, s) in heard {
        crate::bots::heard(world, person, ear, &s);
    }
}

/// What a grenade going off gives the air (J): its charge's, as TNT's.
fn blast_j(world: &World, item: crate::ids::ItemId) -> Option<f32> {
    let def = world.def(item)?.grenade()?;
    Some(def.blast.charge_kg * TNT_J_KG)
}

/// TNT's energy (J/kg), the measure blasts are given in.
const TNT_J_KG: f32 = 4.184e6;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{content::Content, event::CalloutKind};

    #[test]
    fn callout_sound_attenuates_through_wall() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let concrete = content.materials.id("concrete").unwrap();
        // Build a concrete partition wall at x = 0 between caller (-3, 0) and listener (+3, 0).
        let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        for y in -40..=40 {
            for z in 0..50 {
                for x in -2..=2 {
                    still.set(
                        glam::IVec3::new(x, y, z),
                        Some(voxphys_matter::Voxel::new(concrete, 0)),
                    );
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let p = crate::body::spawn(&mut world, Vec3::new(-3.0, 0.0, 0.0), 0.0);
        let ev = Event::Callout {
            by: p,
            at: Vec3::new(-3.0, 0.0, 1.4),
            kind: CalloutKind::Spotted,
            toward: Vec2::X,
        };
        let snd = sound(&world, &ev).expect("callout maps to sound");
        assert_eq!(snd.callout, Some((CalloutKind::Spotted, Vec2::X)));
        let open_db = level(&world, &snd, Vec3::new(-3.0, 6.0, 1.4));
        let walled_db = level(&world, &snd, Vec3::new(3.0, 0.0, 1.4));
        assert!(
            walled_db + 10.0 < open_db,
            "concrete wall must strongly attenuate callout ({walled_db:.1} dB vs open {open_db:.1} dB)"
        );
    }

    #[test]
    fn breakage_events_produce_heard_sounds_and_wall_db_matches_barrier() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let concrete = content.materials.id("concrete").unwrap();
        let glass = content.materials.id("glass").unwrap();
        let earth = content.materials.id("earth").unwrap();
        let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        for y in -40..=40 {
            for z in 0..50 {
                for x in -2..=2 {
                    still.set(
                        glam::IVec3::new(x, y, z),
                        Some(voxphys_matter::Voxel::new(concrete, 0)),
                    );
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let world = World::new(content, physics);
        let glass_ev = Event::Broke {
            at: Vec3::new(-3.0, 0.0, 1.4),
            material: glass,
            voxels: 8,
            impulse: Vec3::X,
        };
        let earth_ev = Event::Broke {
            at: Vec3::new(-3.0, 0.0, 1.4),
            material: earth,
            voxels: 8,
            impulse: Vec3::X,
        };
        let glass_snd = sound(&world, &glass_ev).expect("glass break maps to sound");
        let earth_snd = sound(&world, &earth_ev).expect("earth break maps to sound");
        assert!(glass_snd.db > earth_snd.db + 15.0, "glass shatter louder than earth");
        assert!(hears(&world, &glass_snd, Vec3::new(-3.0, 8.0, 1.4)));
        let open_loss = wall_db(&world, Vec3::new(-3.0, 0.0, 1.4), Vec3::new(-3.0, 6.0, 1.4));
        let wall_loss = wall_db(&world, Vec3::new(-3.0, 0.0, 1.4), Vec3::new(3.0, 0.0, 1.4));
        assert_eq!(open_loss, 0.0);
        assert!(wall_loss > 15.0, "concrete barrier yields strong mass-law loss: {wall_loss}");
        let (enc_open, _) = enclosure(&world, Vec3::new(-3.0, 0.0, 1.4));
        assert!(enc_open < 0.6, "single wall is mostly open: {enc_open}");
    }

    #[test]
    fn handling_sounds_carry_at_close_range_and_respect_relative_loudness() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let p = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let mut sky = crate::calendar::weather(&world);
        sky.rain = 0.0;
        world.sky = Some(sky);
        let bolt = sound(
            &world,
            &Event::Handled {
                by: p,
                at: Vec3::Z,
                what: Handling::Bolt,
            },
        )
        .expect("bolt rack is audible");
        let pin = sound(
            &world,
            &Event::Handled {
                by: p,
                at: Vec3::Z,
                what: Handling::PinPull,
            },
        )
        .expect("pin pull is audible");
        let selector = sound(
            &world,
            &Event::Handled {
                by: p,
                at: Vec3::Z,
                what: Handling::Selector,
            },
        )
        .expect("selector click is audible");
        assert!(bolt.db > pin.db && pin.db > selector.db);
        // Audible in the same room (6 m) for bolt/pin, quiet for selector.
        assert!(hears(&world, &bolt, Vec3::new(6.0, 0.0, 1.4)));
        assert!(hears(&world, &pin, Vec3::new(6.0, 0.0, 1.4)));
        assert!(!hears(&world, &selector, Vec3::new(6.0, 0.0, 1.4)));
    }

    #[test]
    fn tiled_room_is_more_reflective_than_carpeted_room() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let build_floor_room = |floor_name: &str| -> AcousticRoom {
            let floor_mat = content.materials.id(floor_name).expect("floor material");
            let drywall = content.materials.id("drywall").expect("drywall");
            let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
            // Floor at z = -1 under (0, 0) plus a small drywall room wall at x = +3 m.
            for y in -16..=16 {
                for x in -16..=16 {
                    still.set(glam::IVec3::new(x, y, -1), Some(voxphys_matter::Voxel::new(floor_mat, 0)));
                }
            }
            for z in 0..80 {
                for y in -32..=32 {
                    still.set(glam::IVec3::new(96, y, z), Some(voxphys_matter::Voxel::new(drywall, 0)));
                }
            }
            let physics = voxphys::Physics::new(
                content.materials.clone(),
                content.surfaces.clone(),
                (voxphys::Owner::Still, still),
            );
            let world = World::new(content.clone(), physics);
            acoustic_room(&world, Vec3::new(0.0, 0.0, 1.5))
        };
        let tile_room = build_floor_room("tile");
        let carpet_room = build_floor_room("carpet");
        assert!(
            tile_room.reflectivity > carpet_room.reflectivity + 0.12,
            "tiled room ({:.2}) must be measurably more reflective than carpeted room ({:.2})",
            tile_room.reflectivity,
            carpet_room.reflectivity
        );
    }

    #[test]
    fn diffracted_wall_path_bends_through_nearby_doorway_but_keeps_sealed_wall_occluded() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let concrete = content.materials.id("concrete").expect("concrete");
        let build = |with_doorway: bool| -> World {
            let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
            // 25 cm concrete wall along Y at x = 0 (voxels -4..=3), y = -96..=96 (-3..+3 m).
            for z in 0..80 {
                for y in -96..=96 {
                    // Optional open doorway/breach at y = +0.75..+1.55 m (voxels 24..=50).
                    if with_doorway && (24..=50).contains(&y) {
                        continue;
                    }
                    for x in -4..=3 {
                        still.set(
                            glam::IVec3::new(x, y, z),
                            Some(voxphys_matter::Voxel::new(concrete, 0)),
                        );
                    }
                }
            }
            let physics = voxphys::Physics::new(
                content.materials.clone(),
                content.surfaces.clone(),
                (voxphys::Owner::Still, still),
            );
            World::new(content.clone(), physics)
        };
        let from = Vec3::new(-2.0, 0.0, 1.4);
        let ear = Vec3::new(2.0, 0.0, 1.4);

        let sealed = build(false);
        let (sealed_db, sealed_origin) = diffracted_wall_path(&sealed, from, ear);
        assert!(
            sealed_db > 30.0,
            "sealed concrete wall must retain heavy mass-law occlusion ({sealed_db:.1} dB)"
        );
        assert!(
            sealed_origin.distance(from) < 0.01,
            "sealed wall should keep direct apparent origin"
        );

        let doorway = build(true);
        let near_door = ear.with_y(1.0);
        assert!(acoustic_room(&doorway, near_door).enclosed < acoustic_room(&sealed, near_door).enclosed);
        let (diff_db, diff_origin) = diffracted_wall_path(&doorway, from, ear);
        assert!(
            diff_db < 10.0 && diff_db < sealed_db - 20.0,
            "nearby doorway/breach must let sound diffract around edge (diff={diff_db:.1} dB, sealed={sealed_db:.1} dB)"
        );
        assert!(
            diff_origin.y > 0.35,
            "diffracted apparent origin must steer toward the +Y doorway/breach (y={:.2})",
            diff_origin.y
        );
    }

    #[test]
    fn swinging_a_leaf_opens_the_path_and_removes_its_reflection() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let physics = voxphys::Physics::new(
            content.materials.clone(), content.surfaces.clone(),
            (Owner::Still, voxphys_matter::Object::new(crate::map::VOXEL_M)),
        );
        let mut world = World::new(content, physics);
        crate::doors::hang(&mut world, &[crate::doors::Doorway {
            at: Vec2::ZERO, along: Vec2::X, width: 1.0,
            style: crate::content::plan::DoorStyle::Hinged,
        }]).unwrap();
        let ear = Vec3::new(0.0, -1.0, 1.4);
        let source = Vec3::new(0.0, 1.0, 1.4);
        let shut = diffracted_wall_path(&world, source, ear).0;
        assert!(shut > 6.0 && acoustic_room(&world, ear).rays[2].reflect > 0.0);
        let door = world.doors[0];
        world.physics.set_pose(door.body, voxphys_matter::Pose::new(
            (door.hinge + Vec2::Y * door.length * 0.5).extend(1.02),
            glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ));
        assert!(diffracted_wall_path(&world, source, ear).0 < 1.0);
        assert!(acoustic_room(&world, ear).rays[2].reflect < 0.01);
    }

    #[test]
    fn rain_masks_a_walk_but_not_a_sprint_or_a_sheltered_listener() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        let concrete = content.materials.id("concrete").unwrap();
        let outside = Vec3::new(3.0, 0.0, 1.4);
        let inside = Vec3::new(-3.0, 0.0, 1.4);
        still.set(still.voxel_at(inside + Vec3::Z * 1.5), Some(voxphys_matter::Voxel::new(concrete, 0)));
        let physics = voxphys::Physics::new(
            content.materials.clone(), content.surfaces.clone(), (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let by = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let ev = Event::Footstep { by, at: Vec3::ZERO };
        let mut sky = crate::calendar::weather(&world);
        sky.rain = 0.0;
        sky.snow = 0.0;
        world.sky = Some(sky);
        world.people.get_mut(by).unwrap().velocity = Vec2::X * 1.4;
        let walk = sound(&world, &ev).unwrap();
        assert!(hears(&world, &walk, outside));
        assert!(!hears(&world, &walk, outside * 4.0));
        sky.rain = 1.0;
        world.sky = Some(sky);
        assert!(!hears(&world, &walk, outside));
        assert!(hears(&world, &walk, inside));
        world.people.get_mut(by).unwrap().velocity = Vec2::X * 5.0;
        assert!(hears(&world, &sound(&world, &ev).unwrap(), outside));
        world.people.get_mut(by).unwrap().health.hp = world.content.people.health.down_hp;
        let drag = footfall(&world, by, Vec3::ZERO);
        assert!(drag.crawling && drag.db < walk.db);
    }

    #[test]
    fn rubble_footsteps_carry_louder_than_clean_floor() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let p = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        if let Some(person) = world.people.get_mut(p) {
            person.velocity = Vec2::new(2.0, 0.0);
        }
        let ev = Event::Footstep { by: p, at: Vec3::ZERO };
        let clean = sound(&world, &ev).expect("clean step").db;
        world.add_rubble_mark(Vec2::ZERO, 3);
        let rubble = sound(&world, &ev).expect("rubble step").db;
        world.add_glass_patch(Vec2::ZERO);
        let glass = sound(&world, &ev).expect("glass step").db;
        assert!(
            rubble >= clean + 5.5 && glass >= rubble + 7.5,
            "expected glass ({glass:.1}) > rubble ({rubble:.1}) > clean ({clean:.1}) dB"
        );
    }
}
