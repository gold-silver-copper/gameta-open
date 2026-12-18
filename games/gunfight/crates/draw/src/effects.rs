//! What a shot shows, glowing among the moving things (`people::Group::
//! Glow`, each voxel's tone a palette colour of its own, lit by nothing):
//!
//! - every round in flight: a tracer (`Round::tracer`, by its cartridge's
//!   `tracer_every`) as the streak its burning base leaves, `STREAK_S` of
//!   its flight, its head the flash's colour and the rest the fire's; any
//!   other round as a short pale trail (no one sees a real bullet; the
//!   player sees where theirs go). Fragments show none;
//! - a shot's muzzle flash: a cone of fire along the bore and a star
//!   across it, gone in `FLASH_STEPS`;
//! - where a round strikes steel (or anything as hard): sparks thrown off
//!   it, falling; where it strikes softer still matter, a puff of that
//!   matter's dust; on a person's soft matter, nothing (the wound's blood
//!   shows instead);
//! - a wound: blood thrown from it, falling to the floor.
//!
//! The effects are kept from each step's events (`Effects::saw`, called
//! after each step) and drawn by their age, smoothed by the frame's blend.
//! A round is drawn where it is now (a step behind, a round that struck
//! within its first step would never show).

use glam::{IVec3, Quat, Vec2, Vec3};
use gunfight_sim::{
    BreakKind, Event, PersonId, World, content::ballistics::ShapeFamily, event::break_kind,
};
use voxphys_matter::{MaterialId, Object, Pose, Voxel};

use crate::look::{Look, Ramp, Tone};

/// How long a tracer's streak burns behind its head (s), and a plain
/// round's trail (s).
/// The most strikes a step that show as sparks or dust, the most effects
/// showing at once, and the most rounds drawn as streaks (a grenade's
/// fragments are hundreds at once).
const STRIKES_A_STEP: u32 = 8;
const BREAKS_A_STEP: u32 = 8;
const MOST_FLASHES: usize = 12;
const MOST_STRIKES: usize = 20;
const MOST_BREAKS: usize = 16;
const MOST_STREAKS: usize = 48;
const MOST_BLOODS: usize = 8;
const MOST_CASINGS: usize = 20;
/// Maximum total local lights packed per frame (`light.wesl`'s `u32` tile bitmask).
const MOST_LIGHTS: usize = 32;
/// Volumetric smoke/dust cloud limits (`smoke.wesl`: 0.25 m cells, 8^3 blocks).
const MOST_CLOUDS: usize = 8;
const SMOKE_HEAD: usize = 8;
const SMOKE_CELL_M: f32 = 0.25;
const SMOKE_SIDE: i32 = 8;
const SMOKE_STEPS: f32 = 12.0;
const SMOKE_FAINTEST: f32 = 0.01;
const MOST_SMOKE_BLOCKS: usize = 32;
const STREAK_S: f32 = 0.03;
const TRAIL_S: f32 = 0.004;
/// The share of the streak at its head drawn the flash's colour.
const HEAD: f32 = 0.15;
/// The effects' voxel (m).
const VOXEL_M: f32 = 1.0 / 32.0;
/// How long each lasts (steps).
const FLASH_STEPS: u64 = 4;
const SPARK_STEPS: u64 = 12;
const PUFF_STEPS: u64 = 30;
const BLOOD_STEPS: u64 = 40;
const GLASS_STEPS: u64 = 44;
const PLASTER_STEPS: u64 = 48;
const TIMBER_STEPS: u64 = 38;
const MASONRY_STEPS: u64 = 36;
const CASING_STEPS: u64 = 38;
const RICOCHET_STEPS: u64 = 16;
const BLAST_FLASH_STEPS: u64 = 11;
/// Matter this hard or harder throws sparks (mild steel's).
const SPARKS_HARDNESS: f32 = 0.6;
/// Gravity (m/s²), and a step (s).
const G: f32 = 9.81;
const STEP_S: f32 = gunfight_sim::STEP_S;

/// The colours drawn.
const FLASH: Tone = Tone(Ramp::Accent, 5);
const FIRE: Tone = Tone(Ramp::Accent, 4);
const BLOOD: Tone = Tone(Ramp::Accent, 0);
const TRAIL: Tone = Tone(Ramp::Stone, 5);
const GLASS_BRIGHT: Tone = Tone(Ramp::Accent, 3);
const GLASS_COOL: Tone = Tone(Ramp::Steel, 5);
const BRASS: Tone = Tone(Ramp::Accent, 4);
const SHELL_RED: Tone = Tone(Ramp::Accent, 1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PoolKind {
    Flash,
    Strike,
    Break,
    Blood,
    Casing,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Flash {
        way: Vec3,
        by: PersonId,
        strength: f32,
    },
    Sparks,
    /// Dust of the struck matter's colour (a palette code).
    Puff {
        code: u8,
    },
    /// Flat glazed chips springing off a struck floor.
    Tile { code: u8 },
    /// Material-specific breakage burst driven by `Event::Broke`.
    Break {
        family: BreakKind,
        code: u8,
        voxels: u32,
        way: Vec3,
    },
    Blood,
    /// Ejected brass casing or shotgun shell hull arcing out the ejection port.
    Casing {
        shotgun: bool,
        way: Vec3,
    },
    /// Grazing ricochet spark streak deflected along `way`.
    Ricochet {
        way: Vec3,
    },
    /// Expanding explosion fireball and shockwave light burst.
    BlastFlash,
}

#[derive(Debug, Clone, Copy)]
struct Effect {
    kind: Kind,
    at: Vec3,
    born: u64,
    seed: u32,
    priority: bool,
}

impl Kind {
    fn pool(self) -> PoolKind {
        match self {
            Kind::Flash { .. } | Kind::BlastFlash => PoolKind::Flash,
            Kind::Sparks | Kind::Puff { .. } | Kind::Ricochet { .. } => PoolKind::Strike,
            Kind::Tile { .. } => PoolKind::Strike,
            Kind::Break { .. } => PoolKind::Break,
            Kind::Blood => PoolKind::Blood,
            Kind::Casing { .. } => PoolKind::Casing,
        }
    }
}

impl Effect {
    fn pool(&self) -> PoolKind {
        self.kind.pool()
    }

    fn life(&self) -> u64 {
        match self.kind {
            Kind::Flash { .. } => FLASH_STEPS,
            Kind::Sparks => SPARK_STEPS,
            Kind::Puff { .. } => PUFF_STEPS,
            Kind::Tile { .. } => MASONRY_STEPS,
            Kind::Break { family, .. } => match family {
                BreakKind::Glass => GLASS_STEPS,
                BreakKind::Plaster => PLASTER_STEPS,
                BreakKind::Wood => TIMBER_STEPS,
                BreakKind::Masonry => MASONRY_STEPS,
                BreakKind::Metal => SPARK_STEPS,
                BreakKind::Soft => PUFF_STEPS,
            },
            Kind::Blood => BLOOD_STEPS,
            Kind::Casing { .. } => CASING_STEPS,
            Kind::Ricochet { .. } => RICOCHET_STEPS,
            Kind::BlastFlash => BLAST_FLASH_STEPS,
        }
    }
}

/// A transient volumetric smoke or breakage dust cloud (`smoke.wesl` / `air.wesl`).
#[derive(Debug, Clone, Copy)]
struct Cloud {
    at: Vec3,
    radius: f32,
    height: f32,
    density: f32,
    born: u64,
    life: u64,
}

/// Packed smoke buffer bounds returned to `Bricks::prepare`.
#[derive(Debug, Clone, Copy)]
pub struct SmokeBox {
    pub n_blocks: u32,
    pub min_m: Vec2,
    pub max_m: Vec2,
}

/// The effects still showing.
#[derive(Default)]
pub struct Effects {
    list: Vec<Effect>,
    clouds: Vec<Cloud>,
    /// The last step seen, and how many effects have begun (their keys).
    seen: Option<u64>,
    begun: u32,
}

/// Something drawn: its key, its matter and where it is.
pub struct Streak {
    pub key: u64,
    pub object: Object,
    pub pose: Pose,
}

/// A hash of `n`, as a share (0..1).
fn unit(n: u32) -> f32 {
    seed::unit(seed::mix(0, u64::from(n)))
}

/// The `k`th of an effect's ways out (seeded): any way round, upward by
/// `up` at least.
fn way_out(seed: u32, k: u32, up: f32) -> Vec3 {
    let turn = unit(seed ^ k.wrapping_mul(7919)) * std::f32::consts::TAU;
    let z = up + (1.0 - up) * unit(seed.rotate_left(9) ^ k.wrapping_mul(104_729));
    let flat = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(turn.cos() * flat, turn.sin() * flat, z)
}

fn voxel(code: u8) -> Option<Voxel> {
    Some(Voxel::new(MaterialId(0), code))
}

impl Effects {
    fn push_bounded(&mut self, kind: Kind, at: Vec3, born: u64, priority: bool) {
        let pool = kind.pool();
        let cap = match pool {
            PoolKind::Flash => MOST_FLASHES,
            PoolKind::Strike => MOST_STRIKES,
            PoolKind::Break => MOST_BREAKS,
            PoolKind::Blood => MOST_BLOODS,
            PoolKind::Casing => MOST_CASINGS,
        };
        let count = self.list.iter().filter(|e| e.pool() == pool).count();
        if count >= cap {
            // Evict the oldest lower-priority entry in this pool, or oldest overall if priority.
            let victim = self
                .list
                .iter()
                .position(|e| e.pool() == pool && !e.priority)
                .or_else(|| {
                    priority
                        .then(|| self.list.iter().position(|e| e.pool() == pool))
                        .flatten()
                });
            let Some(i) = victim else {
                return;
            };
            self.list.remove(i);
        }
        self.begun = self.begun.wrapping_add(1);
        self.list.push(Effect {
            kind,
            at,
            born,
            seed: self.begun,
            priority,
        });
    }

    /// The step's events taken in: a shot's flash, a strike's sparks or dust,
    /// material breakage debris, and a wound's blood. Once a step.
    ///
    /// Each effect category keeps its own budget, and player-originated flashes
    /// and strikes are scheduled before ambient events so lingering dust puffs
    /// or distant shrapnel never starve player feedback.
    pub fn saw(&mut self, world: &World, look: &Look) {
        if self.seen == Some(world.steps) {
            return;
        }
        self.seen = Some(world.steps);
        let now = world.steps;
        self.list.retain(|e| now < e.born + e.life());
        self.clouds.retain(|c| now < c.born + c.life);
        let materials = world.physics.materials();
        let player = world.player;

        // 1. Flashes (player first, then others): never blocked by dust/blood.
        for &priority_pass in &[true, false] {
            for event in &world.events {
                if let Event::Shot { by, gun, at, toward } = *event {
                    let own = Some(by) == player;
                    if own == priority_pass {
                        let weapon_def = world.def(gun).and_then(|d| d.weapon());
                        let class = weapon_def
                            .map_or(gunfight_sim::content::items::GunClass::Rifle, |w| w.class);
                        let suppressed = gunfight_sim::weapon::is_suppressed(world, gun);
                        if !suppressed {
                            let base_strength = match class {
                                gunfight_sim::content::items::GunClass::Pistol
                                | gunfight_sim::content::items::GunClass::Smg => 0.75,
                                gunfight_sim::content::items::GunClass::Shotgun
                                | gunfight_sim::content::items::GunClass::Battle
                                | gunfight_sim::content::items::GunClass::Bolt
                                | gunfight_sim::content::items::GunClass::Revolver => 1.35,
                                _ => 1.05,
                            };
                            let flash_mul = gunfight_sim::weapon::assembly(world, gun)
                                .map_or(1.0, |a| a.flash_factor);
                            let strength = base_strength * flash_mul;
                            self.push_bounded(
                                Kind::Flash {
                                    way: toward,
                                    by,
                                    strength,
                                },
                                at,
                                now,
                                own,
                            );
                        }
                        if weapon_def.is_some_and(|w| !w.action.by_hand())
                            && !matches!(class, gunfight_sim::content::items::GunClass::Revolver)
                        {
                            let fwd = toward.truncate().normalize_or(Vec2::X);
                            let right = Vec2::new(fwd.y, -fwd.x);
                            let eject_at = at - toward.normalize_or_zero() * 0.28;
                            let eject_dir = (right * 0.85 - fwd * 0.35).extend(0.55).normalize_or(Vec3::Z);
                            let shotgun = matches!(class, gunfight_sim::content::items::GunClass::Shotgun);
                            self.push_bounded(
                                Kind::Casing { shotgun, way: eject_dir },
                                eject_at,
                                now,
                                own,
                            );
                        }
                        // Compact volumetric muzzle gunsmoke wisp that catches flashlights and lamps.
                        let heavy = matches!(
                            class,
                            gunfight_sim::content::items::GunClass::Shotgun
                                | gunfight_sim::content::items::GunClass::Battle
                                | gunfight_sim::content::items::GunClass::Bolt
                                | gunfight_sim::content::items::GunClass::Lmg
                        );
                        if heavy || own || (self.begun & 1) == 0 {
                            let (r, density, life) = if matches!(
                                class,
                                gunfight_sim::content::items::GunClass::Shotgun
                            ) {
                                (0.78, 0.19, 72)
                            } else if heavy {
                                (0.64, 0.15, 60)
                            } else {
                                (0.48, 0.11, 46)
                            };
                            self.spawn_cloud(
                                at + toward.normalize_or_zero() * 0.42,
                                r,
                                1.15,
                                density,
                                now,
                                life,
                            );
                        }
                    }
                }
            }
        }

        let tile = materials.id("tile");
        // 2. Strikes: reserve player strikes ahead of ambient shrapnel/bursts.
        let mut strikes = 0u32;
        for &priority_pass in &[true, false] {
            for event in &world.events {
                if let Event::Struck {
                    by, on, at, material, ..
                } = *event
                {
                    let own = Some(by) == player || on.is_some() && on == player;
                    if own != priority_pass {
                        continue;
                    }
                    if strikes >= STRIKES_A_STEP {
                        break;
                    }
                    let hard = world
                        .content
                        .material(materials, material)
                        .is_some_and(|m| m.hardness >= SPARKS_HARDNESS);
                    let code = crate::tables::material_code(
                        look,
                        (materials, &world.content),
                        material,
                        0,
                    );
                    let kind = match (hard, on, code) {
                        (_, None, Some(code)) if Some(material) == tile => Kind::Tile { code },
                        (true, _, _) => Kind::Sparks,
                        (false, None, Some(code)) => Kind::Puff { code },
                        _ => continue,
                    };
                    strikes += 1;
                    self.push_bounded(kind, at, now, own);
                }
            }
        }

        // 3. Material breakage bursts and hanging dust/blast clouds.
        let mut breaks = 0u32;
        for event in &world.events {
            match *event {
                Event::Blast { at, .. } => {
                    self.push_bounded(Kind::BlastFlash, at + Vec3::Z * 0.25, now, true);
                    self.spawn_cloud(at, 2.5, 2.3, 0.52, now, 250);
                }
                Event::FuelBlast { at, .. } => {
                    self.push_bounded(Kind::BlastFlash, at + Vec3::Z * 0.35, now, true);
                    self.spawn_cloud(at, 2.8, 2.5, 0.54, now, 280);
                }
                Event::Broke {
                    at,
                    material,
                    voxels,
                    impulse,
                } => {
                    if voxels == 0 || breaks >= BREAKS_A_STEP {
                        continue;
                    }
                    breaks += 1;
                    let family = break_kind(world, material);
                    let code = crate::tables::material_code(
                        look,
                        (materials, &world.content),
                        material,
                        0,
                    )
                    .unwrap_or_else(|| TRAIL.code());
                    let way = impulse.try_normalize().unwrap_or(Vec3::Z);
                    self.push_bounded(
                        Kind::Break {
                            family,
                            code,
                            voxels,
                            way,
                        },
                        at,
                        now,
                        family == BreakKind::Glass || voxels >= 18,
                    );
                    if voxels >= 4 && matches!(family, BreakKind::Plaster | BreakKind::Masonry) {
                        let r = (0.95 + 0.14 * (voxels as f32).sqrt()).min(1.85);
                        let density = if family == BreakKind::Plaster { 0.30 } else { 0.24 };
                        self.spawn_cloud(at, r, 1.9, density, now, 165);
                    } else if voxels >= 8 && family == BreakKind::Wood {
                        let r = (0.68 + 0.10 * (voxels as f32).sqrt()).min(1.25);
                        self.spawn_cloud(at, r, 1.4, 0.16, now, 90);
                    }
                }
                _ => {}
            }
        }

        // 3a. Manual-action (pump/bolt/break) shell/brass visual ejection on bolt cycle.
        for event in &world.events {
            if let Event::Handled {
                by,
                what: gunfight_sim::event::Handling::Bolt,
                at,
            } = *event
            {
                let weapon_def = gunfight_sim::items::in_hands(&world.items, by)
                    .and_then(|g| world.def(g)?.weapon());
                let class = weapon_def.map(|w| w.class);
                if weapon_def.is_some_and(|w| w.action.by_hand())
                    && !matches!(class, Some(gunfight_sim::content::items::GunClass::Revolver))
                {
                    let fwd = world
                        .people
                        .get(by)
                        .map_or(Vec2::X, |p| Vec2::from_angle(p.facing));
                    let right = Vec2::new(fwd.y, -fwd.x);
                    let eject_dir = (right * 0.85 - fwd * 0.35)
                        .extend(0.55)
                        .normalize_or(Vec3::Z);
                    let shotgun = matches!(
                        class,
                        Some(gunfight_sim::content::items::GunClass::Shotgun)
                    );
                    self.push_bounded(
                        Kind::Casing {
                            shotgun,
                            way: eject_dir,
                        },
                        at + Vec3::Z * 1.15,
                        now,
                        Some(by) == player,
                    );
                }
            }
        }

        // 3b. Grazing ricochet spark streaks.
        for event in &world.events {
            if let Event::Ricochet { by, at, out, .. } = *event {
                let own = Some(by) == player;
                self.push_bounded(Kind::Ricochet { way: out }, at, now, own);
            }
        }

        // 4. Wounds.
        let mut wounds = 0u32;
        for event in &world.events {
            if let Event::Wounded { person, by, at } = *event {
                wounds += 1;
                if wounds > 2 {
                    break;
                }
                let own = Some(person) == player || by == player;
                self.push_bounded(Kind::Blood, at, now, own);
            }
        }
    }

    fn spawn_cloud(
        &mut self,
        at: Vec3,
        radius: f32,
        height: f32,
        density: f32,
        born: u64,
        life: u64,
    ) {
        if !at.is_finite() {
            return;
        }
        if let Some(c) = self
            .clouds
            .iter_mut()
            .find(|c| c.at.truncate().distance_squared(at.truncate()) <= 1.0)
        {
            c.at = c.at.lerp(at, 0.5);
            c.radius = c.radius.max(radius);
            c.height = c.height.max(height);
            c.density = (c.density + density * 0.5).min(0.55);
            c.born = born;
            c.life = c.life.max(life);
            return;
        }
        if self.clouds.len() >= MOST_CLOUDS {
            // Evict the smallest/faintest cloud so short muzzle wisps never starve blast/plaster clouds.
            let victim = self
                .clouds
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    (a.radius * a.density).total_cmp(&(b.radius * b.density))
                })
                .map_or(0, |(i, _)| i);
            self.clouds.remove(victim);
        }
        self.clouds.push(Cloud {
            at,
            radius,
            height,
            density,
            born,
            life,
        });
    }

    /// Packs active volumetric smoke and dust clouds overlapping `bounds` into
    /// `smoke.wesl`'s block format. Returns `None` when no clouds are active.
    pub fn pack_smoke(
        &self,
        world: &World,
        blend: f32,
        (reg_min, reg_max): (Vec2, Vec2),
        out: &mut Vec<u32>,
    ) -> Option<SmokeBox> {
        if self.clouds.is_empty() && world.smokes.is_empty() {
            return None;
        }
        let pad = Vec2::splat(4.0);
        let view_lo = reg_min - pad;
        let view_hi = reg_max + pad;
        let mut active: Vec<(Vec3, f32, f32, f32, f32, f32)> = Vec::new();
        let mut min_m = Vec2::splat(f32::INFINITY);
        let mut max_m = Vec2::splat(f32::NEG_INFINITY);
        let mut max_z = 0.0f32;
        let block_m = SMOKE_CELL_M * SMOKE_SIDE as f32;
        // Anchor the bounded 8x8 smoke grid on authoritative tactical smoke grenades first
        // so distant cosmetic muzzle wisps or dust can never clip sight-blocking smoke.
        for s in &world.smokes {
            let sigma = s.density(world.steps, blend);
            if sigma <= SMOKE_FAINTEST {
                continue;
            }
            let r = s.active_radius(world.steps, blend);
            let p = s.at.truncate();
            if !(p + Vec2::splat(r)).cmpge(view_lo).all()
                || !(p - Vec2::splat(r)).cmple(view_hi).all()
            {
                continue;
            }
            let h = 2.4;
            min_m = min_m.min(p - Vec2::splat(r));
            max_m = max_m.max(p + Vec2::splat(r));
            max_z = max_z.max(2.6);
            active.push((Vec3::new(s.at.x, s.at.y, 0.85), r, h, 1.0 / r, 1.0 / (h * 0.75), sigma));
        }
        let has_tactical = !active.is_empty();
        let max_span = block_m * 7.5;
        for c in &self.clouds {
            let age = (world.steps.saturating_sub(c.born)) as f32 + blend;
            if age >= c.life as f32 {
                continue;
            }
            let share = (age / c.life as f32).clamp(0.0, 1.0);
            // Rapid expansion, gentle fade over the second half of life.
            let grow = 0.45 + 0.55 * (share * 4.0).min(1.0).sqrt();
            let fade = (1.0 - share).powf(1.25);
            let sigma = c.density * fade;
            if sigma <= SMOKE_FAINTEST {
                continue;
            }
            let r = c.radius * grow;
            let p = c.at.truncate();
            if !(p + Vec2::splat(r)).cmpge(view_lo).all()
                || !(p - Vec2::splat(r)).cmple(view_hi).all()
            {
                continue;
            }
            let cand_min = min_m.min(p - Vec2::splat(r));
            let cand_max = max_m.max(p + Vec2::splat(r));
            if has_tactical
                && ((cand_max.x - cand_min.x) > max_span || (cand_max.y - cand_min.y) > max_span)
            {
                continue;
            }
            let h = c.height * (0.65 + 0.35 * grow);
            min_m = cand_min;
            max_m = cand_max;
            max_z = max_z.max((c.at.z + h * 0.65).min(2.8));
            active.push((
                Vec3::new(c.at.x, c.at.y, (c.at.z * 0.5).max(0.45)),
                r,
                h,
                1.0 / r,
                1.0 / (h * 0.75),
                sigma,
            ));
        }
        if active.is_empty() {
            return None;
        }
        let lo_b = IVec3::new(
            (min_m.x / block_m).floor() as i32,
            (min_m.y / block_m).floor() as i32,
            0,
        );
        let mut hi_b = IVec3::new(
            (max_m.x / block_m).floor() as i32,
            (max_m.y / block_m).floor() as i32,
            ((max_z / block_m).floor() as i32).clamp(0, 1),
        );
        // Keep grid tightly bounded for predictable GPU work.
        hi_b.x = hi_b.x.min(lo_b.x + 7);
        hi_b.y = hi_b.y.min(lo_b.y + 7);
        let n = (hi_b - lo_b + IVec3::ONE).max(IVec3::ONE);
        let nx = n.x as usize;
        let ny = n.y as usize;
        let nz = n.z as usize;
        let n_slots = nx * ny * nz;
        let n_cols = nx * ny;
        let mut slots = [0u32; 8 * 8 * 2];
        let mut col_lo = [u16::MAX; 8 * 8];
        let mut col_hi = [0u16; 8 * 8];
        let mut blocks_bytes: Vec<[u8; 512]> = Vec::new();
        let drift = (world.steps as f32 + blend) * 0.018;
        let drift_y = drift * 0.75;
        let drift_z = drift * 0.5;
        for bz in 0..nz {
            for by in 0..ny {
                for bx in 0..nx {
                    if blocks_bytes.len() >= MOST_SMOKE_BLOCKS {
                        break;
                    }
                    let b = lo_b + IVec3::new(bx as i32, by as i32, bz as i32);
                    let b_min = b.as_vec3() * block_m;
                    let b_max = b_min + Vec3::splat(block_m);
                    let touches = active.iter().any(|&(center, r, h, ..)| {
                        let near = center.clamp(b_min, b_max);
                        let d = near - center;
                        (d.x * d.x + d.y * d.y) <= r * r && d.z.abs() <= h
                    });
                    if !touches {
                        continue;
                    }
                    let mut cells = [0u8; 512];
                    let mut any_cell = false;
                    let mut z_min = u16::MAX;
                    let mut z_max = 0u16;
                    for lz in 0..SMOKE_SIDE {
                        let gz = (bz as i32 * SMOKE_SIDE + lz) as u16;
                        let pz = (b.z * SMOKE_SIDE + lz) as f32 * SMOKE_CELL_M + SMOKE_CELL_M * 0.5;
                        let pz_term = pz * 2.9 - drift_z;
                        for ly in 0..SMOKE_SIDE {
                            let py = (b.y * SMOKE_SIDE + ly) as f32 * SMOKE_CELL_M + SMOKE_CELL_M * 0.5;
                            let cos_y = (py * 2.3 - drift_y).cos();
                            for lx in 0..SMOKE_SIDE {
                                let px = (b.x * SMOKE_SIDE + lx) as f32 * SMOKE_CELL_M + SMOKE_CELL_M * 0.5;
                                let mut raw = 0.0f32;
                                for &(center, _, _, inv_r, inv_h, density) in &active {
                                    let dx = (px - center.x) * inv_r;
                                    let dy = (py - center.y) * inv_r;
                                    let dz = (pz - center.z) * inv_h;
                                    let d2 = dx * dx + dy * dy + dz * dz;
                                    if d2 < 1.0 {
                                        let w = 1.0 - d2;
                                        raw += density * w * w;
                                    }
                                }
                                if raw <= 0.0 {
                                    continue;
                                }
                                let billow = (0.76
                                    + 0.28
                                        * ((px * 2.1 + drift).sin() * cos_y
                                            + (pz_term + px * 1.4).sin() * 0.45))
                                    .clamp(0.35, 1.25);
                                let sigma = raw * billow;
                                if sigma > SMOKE_FAINTEST {
                                    let octaves = (sigma / SMOKE_FAINTEST).log2().max(0.0);
                                    let code = (1.0 + (octaves * SMOKE_STEPS).round()).clamp(1.0, 255.0) as u8;
                                    let idx = ((lz * SMOKE_SIDE + ly) * SMOKE_SIDE + lx) as usize;
                                    if let Some(cell) = cells.get_mut(idx) {
                                        *cell = code;
                                    }
                                    any_cell = true;
                                    z_min = z_min.min(gz);
                                    z_max = z_max.max(gz + 1);
                                }
                            }
                        }
                    }
                    if any_cell {
                        let slot = blocks_bytes.len() as u32 + 1;
                        blocks_bytes.push(cells);
                        if let Some(s) = slots.get_mut((bz * ny + by) * nx + bx) {
                            *s = slot;
                        }
                        let ci = by * nx + bx;
                        if let Some(lo) = col_lo.get_mut(ci) {
                            *lo = (*lo).min(z_min);
                        }
                        if let Some(hi) = col_hi.get_mut(ci) {
                            *hi = (*hi).max(z_max);
                        }
                    }
                }
            }
        }
        if blocks_bytes.is_empty() {
            return None;
        }
        let codes_at = SMOKE_HEAD + n_slots + n_cols;
        out.clear();
        out.reserve(codes_at + blocks_bytes.len() * 128);
        out.extend_from_slice(&[
            lo_b.x as u32,
            lo_b.y as u32,
            lo_b.z as u32,
            nx as u32,
            ny as u32,
            nz as u32,
            SMOKE_FAINTEST.to_bits(),
            codes_at as u32,
        ]);
        out.extend_from_slice(slots.get(..n_slots).unwrap_or_default());
        for (&lo, &hi) in col_lo
            .iter()
            .take(n_cols)
            .zip(col_hi.iter().take(n_cols))
        {
            let word = if lo < hi {
                u32::from(lo) | (u32::from(hi) << 16)
            } else {
                0
            };
            out.push(word);
        }
        for cells in &blocks_bytes {
            for &chunk in cells.as_chunks::<4>().0 {
                out.push(u32::from_le_bytes(chunk));
            }
        }
        Some(SmokeBox {
            n_blocks: blocks_bytes.len() as u32,
            min_m: Vec2::new(lo_b.x as f32 * block_m, lo_b.y as f32 * block_m),
            max_m: Vec2::new((lo_b.x + n.x) as f32 * block_m, (lo_b.y + n.y) as f32 * block_m),
        })
    }

    /// Appends active muzzle flashes and visible tracer streaks into `out` in
    /// `light.wesl`'s layout (`FLASH_WORDS = 5`, `STREAK_WORDS = 7`), returning
    /// `(n_flashes, n_streaks)` bounded to `max_lights`.
    pub fn append_lights(
        &self,
        world: &World,
        blend: f32,
        (reg_min, reg_max): (Vec2, Vec2),
        max_lights: usize,
        out: &mut Vec<f32>,
    ) -> (u32, u32) {
        let limit = max_lights.min(MOST_LIGHTS);
        let pad = Vec2::splat(10.0);
        let lo = reg_min - pad;
        let hi = reg_max + pad;
        let owner_of = |who: PersonId| -> u32 {
            world
                .people
                .iter()
                .position(|(id, _)| id == who)
                .map_or(0, |i| i as u32 + 1)
        };
        let mut n_flashes = 0u32;
        // Pack flashes first (player priority first, then others).
        for &priority_pass in &[true, false] {
            for e in &self.list {
                if n_flashes as usize >= limit {
                    break;
                }
                let (pos, life, strength, holder) = match e.kind {
                    Kind::Flash { way, by, strength } => (
                        e.at + way.normalize_or_zero() * 0.14,
                        FLASH_STEPS as f32,
                        strength,
                        owner_of(by),
                    ),
                    Kind::BlastFlash => (e.at + Vec3::Z * 0.45, BLAST_FLASH_STEPS as f32, 3.2, 0),
                    Kind::Ricochet { .. } => (e.at, 5.0, 0.42, 0),
                    _ => continue,
                };
                if e.priority != priority_pass {
                    continue;
                }
                let p = pos.truncate();
                if !(p.cmpge(lo).all() && p.cmple(hi).all()) {
                    continue;
                }
                let age = (world.steps.saturating_sub(e.born)) as f32 + blend;
                let left = (1.0 - age / life).clamp(0.0, 1.0);
                if left <= 0.05 {
                    continue;
                }
                let intensity = strength * left * left;
                out.extend_from_slice(&[
                    pos.x,
                    pos.y,
                    pos.z,
                    intensity,
                    f32::from_bits(holder),
                ]);
                n_flashes += 1;
            }
        }
        let mut n_streaks = 0u32;
        let remaining = limit.saturating_sub(n_flashes as usize);
        for r in &world.rounds {
            if n_streaks as usize >= remaining {
                break;
            }
            if !r.tracer || r.projectile.shape == ShapeFamily::Fragment || !r.at.is_finite() {
                continue;
            }
            let p = r.at.truncate();
            if !(p.cmpge(lo).all() && p.cmple(hi).all()) {
                continue;
            }
            let speed = r.velocity.length();
            let Some(way) = r.velocity.try_normalize() else {
                continue;
            };
            let flown = (speed * r.age_s).max(0.0);
            let length = (speed * STREAK_S).min(flown);
            if length < VOXEL_M {
                continue;
            }
            let head = r.at;
            let tail = r.at - way * length;
            out.extend_from_slice(&[
                tail.x,
                tail.y,
                tail.z,
                head.x,
                head.y,
                head.z,
                f32::from_bits(0),
            ]);
            n_streaks += 1;
        }
        (n_flashes, n_streaks)
    }

    /// What is drawn this frame, `blend` of a step past the world's last:
    /// the rounds' streaks and the effects overlapping `bounds_m` (metres).
    pub fn streaks(
        &self,
        world: &World,
        blend: f32,
        (reg_min, reg_max): (Vec2, Vec2),
    ) -> Vec<Streak> {
        let round_min = reg_min - Vec2::splat(30.0);
        let round_max = reg_max + Vec2::splat(30.0);
        let mut out: Vec<Streak> = world
            .rounds
            .iter()
            .filter(|r| {
                let p = r.at.truncate();
                p.cmpge(round_min).all() && p.cmple(round_max).all()
            })
            .filter_map(round)
            .take(MOST_STREAKS)
            .collect();
        let fx_min = reg_min - Vec2::splat(4.0);
        let fx_max = reg_max + Vec2::splat(4.0);
        for e in &self.list {
            let p = e.at.truncate();
            if !(p.cmpge(fx_min).all() && p.cmple(fx_max).all()) {
                continue;
            }
            let age = (world.steps.saturating_sub(e.born)) as f32 + blend;
            if age >= e.life() as f32 {
                continue;
            }
            let key = 1 << 63 | 1 << 62 | u64::from(e.seed);
            let still = |object| Some((object, Quat::IDENTITY));
            let made = match e.kind {
                Kind::Flash { way, .. } => flash(way, age),
                Kind::Sparks => still(sparks(e.seed, age)),
                Kind::Puff { code } => still(puff(e.seed, age, code)),
                Kind::Tile { code } => still(tile_chips(e.seed, age, code)),
                Kind::Break {
                    family,
                    code,
                    voxels,
                    way,
                } => still(break_burst(e.seed, family, code, voxels, way, age, e.at.z)),
                Kind::Blood => still(blood(e.seed, age, e.at.z)),
                Kind::Casing { shotgun, way } => still(casing(e.seed, shotgun, way, age, e.at.z)),
                Kind::Ricochet { way } => still(ricochet_sparks(e.seed, way, age, e.at.z)),
                Kind::BlastFlash => still(blast_ring(e.seed, age, e.at.z)),
            };
            out.extend(made.map(|(object, rot)| Streak {
                key,
                object,
                pose: Pose { at: e.at, rot },
            }));
        }
        out
    }
}

/// A round's streak: a tracer's burning, or a plain round's pale trail.
fn round(r: &gunfight_sim::rounds::Round) -> Option<Streak> {
    if r.projectile.shape == ShapeFamily::Fragment {
        return None;
    }
    let speed = r.velocity.length();
    let way = r.velocity.try_normalize()?;
    let flown = (speed * r.age_s).max(0.0);
    let (burn_s, thick) = if r.tracer {
        (STREAK_S, 2)
    } else {
        (TRAIL_S, 1)
    };
    let length = (speed * burn_s).min(flown);
    if !r.at.is_finite() || length < VOXEL_M {
        return None;
    }
    let n = (length / VOXEL_M).ceil() as i32;
    let mut object = Object::new(VOXEL_M);
    let lit = ((1.0 - HEAD) * n as f32) as i32;
    for x in 0..n {
        let tone = match (r.tracer, x >= lit) {
            (true, true) => FLASH,
            (true, false) => FIRE,
            (false, _) => TRAIL,
        };
        for z in -thick / 2..thick - thick / 2 {
            for y in -thick / 2..thick - thick / 2 {
                object.set(IVec3::new(x, y, z), voxel(tone.code()));
            }
        }
    }
    let pose = Pose {
        at: r.at - way * length,
        rot: Quat::from_rotation_arc(Vec3::X, way),
    };
    Some(Streak {
        key: 1 << 63 | u64::from(r.seed),
        object,
        pose,
    })
}

/// A muzzle flash `age` steps old: a cone of fire along `way` from the
/// muzzle, white at its core, and a star across it, shrinking as it goes.
fn flash(way: Vec3, age: f32) -> Option<(Object, Quat)> {
    let way = way.try_normalize()?;
    let left = 1.0 - age / FLASH_STEPS as f32;
    let long = (24.0 * left).round() as i32;
    let wide = 6.0 * left;
    let mut object = Object::new(VOXEL_M);
    for x in 0..long.max(1) {
        let r = wide * (1.0 - x as f32 / long.max(1) as f32 * 0.7);
        let ri = r.ceil() as i32;
        for y in -ri..=ri {
            for z in -ri..=ri {
                let d = ((y * y + z * z) as f32).sqrt();
                if d <= r {
                    let core = d <= r * 0.5 && x < long * 2 / 3;
                    object.set(
                        IVec3::new(x, y, z),
                        voxel(if core { FLASH } else { FIRE }.code()),
                    );
                }
            }
        }
    }
    // The star: four short arms across the bore.
    let arm = (12.0 * left).round() as i32;
    for k in 1..=arm {
        let tone = if k <= arm / 2 { FLASH } else { FIRE };
        for (x, s) in [(1, 0), (2, 0), (1, 1), (2, 1)] {
            for p in [
                IVec3::new(x, k, s),
                IVec3::new(x, -k, s),
                IVec3::new(x, s, k),
                IVec3::new(x, s, -k),
            ] {
                object.set(p, voxel(tone.code()));
            }
        }
    }
    Some((object, Quat::from_rotation_arc(Vec3::X, way)))
}

/// Points thrown from an effect's place: the `k`th of `n` at `speed` m/s
/// (its share by the seed between `slow` and 1), `age` steps on, fallen
/// under gravity, no lower than `floor` below the place.
fn thrown(
    seed: u32,
    (n, up, speed, slow): (u32, f32, f32, f32),
    age: f32,
    floor: f32,
) -> impl Iterator<Item = (u32, Vec3)> {
    let t = age * STEP_S;
    (0..n).map(move |k| {
        let v = way_out(seed, k, up) * speed * (slow + (1.0 - slow) * unit(seed ^ k << 16));
        let p = v * t - Vec3::Z * (0.5 * G * t * t);
        (k, p.with_z(p.z.max(-floor)))
    })
}

/// Ejected brass casing or shotgun shell hull arcing out of the receiver and
/// taking one crisp bounce on the floor.
fn casing(seed: u32, shotgun: bool, way: Vec3, age: f32, floor: f32) -> Object {
    let mut object = Object::new(VOXEL_M);
    let t = age * STEP_S;
    let speed = (if shotgun { 2.1 } else { 2.6 }) * (0.85 + 0.30 * unit(seed ^ 0x51a7));
    let v0 = way * speed;
    let mut xy = v0.truncate() * t;
    let z_raw = v0.z * t - 0.5 * G * t * t;
    let z = if z_raw >= -floor {
        z_raw
    } else {
        // Simple floor bounce with horizontal friction.
        let disc = (v0.z * v0.z + 2.0 * G * floor).max(0.0);
        let t_hit = (v0.z + disc.sqrt()) / G;
        let dt = (t - t_hit).max(0.0);
        let vz_bounce = disc.sqrt() * 0.38;
        xy = v0.truncate() * (t_hit + dt * 0.55);
        (-floor + vz_bounce * dt - 0.5 * G * dt * dt).max(-floor)
    };
    let c = cell(xy.extend(z));
    let tone = if shotgun { SHELL_RED } else { BRASS };
    object.set(c, voxel(tone.code()));
    if shotgun {
        object.set(c + IVec3::X, voxel(BRASS.code()));
    }
    object
}

/// Hot golden-white directional spark streak kicked along a ricochet path.
fn ricochet_sparks(seed: u32, way: Vec3, age: f32, floor: f32) -> Object {
    let mut object = Object::new(VOXEL_M);
    let t = age * STEP_S;
    let dir = way.normalize_or(Vec3::X);
    let side = dir.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = side.cross(dir).normalize_or(Vec3::Z);
    for k in 0..8u32 {
        let spread_s = (unit(seed ^ k.wrapping_mul(2971)) - 0.5) * 0.38;
        let spread_u = (unit(seed.rotate_left(7) ^ k.wrapping_mul(5381)) - 0.35) * 0.30;
        let v = (dir + side * spread_s + up * spread_u).normalize_or(dir)
            * (4.5 + 3.5 * unit(seed ^ (k << 12)));
        let p = v * t - Vec3::Z * (0.5 * G * t * t);
        let p = p.with_z(p.z.max(-floor));
        let c = cell(p);
        let tone = if age < 5.0 && k < 4 { FLASH } else { FIRE };
        object.set(c, voxel(tone.code()));
        let tail = cell(p - dir * 0.045);
        object.set(tail, voxel(FIRE.code()));
    }
    object
}

/// Expanding fireball core and low shockwave dust/ember ring for `Event::Blast`.
fn blast_ring(seed: u32, age: f32, floor: f32) -> Object {
    let mut object = Object::new(VOXEL_M);
    let u = (age / BLAST_FLASH_STEPS as f32).clamp(0.0, 1.0);
    let core_r = (0.55 * (1.0 - u)).max(0.0);
    if core_r > 0.05 {
        let n = (core_r / VOXEL_M).ceil() as i32;
        let r2 = core_r * core_r;
        for z in -n / 2..=n {
            for y in -n..=n {
                for x in -n..=n {
                    let p = Vec3::new(x as f32, y as f32, z as f32) * VOXEL_M;
                    if p.length_squared() <= r2 && p.z >= -floor {
                        let tone = if p.length_squared() <= r2 * 0.35 && u < 0.4 {
                            FLASH
                        } else {
                            FIRE
                        };
                        object.set(IVec3::new(x, y, z), voxel(tone.code()));
                    }
                }
            }
        }
    }
    // Shockwave ring of bright embers expanding outward.
    let ring_r = 0.25 + 1.45 * u.sqrt();
    for k in 0..24u32 {
        let a = (k as f32 / 24.0) * std::f32::consts::TAU + unit(seed ^ k) * 0.15;
        let j = 0.85 + 0.30 * unit(seed.rotate_left(5) ^ k.wrapping_mul(31));
        let z = (0.12 + 0.35 * (1.0 - u) * unit(seed ^ (k << 8))).max(-floor);
        let p = Vec3::new(a.cos() * ring_r * j, a.sin() * ring_r * j, z);
        let tone = if u < 0.35 { FLASH } else if u < 0.7 { FIRE } else { TRAIL };
        object.set(cell(p), voxel(tone.code()));
    }
    object
}

/// The voxel `p` (m from the place) falls in.
fn cell(p: Vec3) -> IVec3 {
    (p / VOXEL_M).floor().as_ivec3()
}

/// A bit of an effect at `p` (m from the place): a cube `BIT` voxels a
/// side, big enough to read at the game's zoom.
fn bit(object: &mut Object, p: Vec3, code: u8) {
    let c = cell(p);
    for x in 0..BIT {
        for y in 0..BIT {
            for z in 0..BIT {
                object.set(c + IVec3::new(x, y, z), voxel(code));
            }
        }
    }
}

/// A bit's side (voxels).
const BIT: i32 = 2;

/// Sparks off steel `age` steps on: white, then fire, each a short streak
/// along its flight.
fn sparks(seed: u32, age: f32) -> Object {
    let mut object = Object::new(VOXEL_M);
    let tone = if age < SPARK_STEPS as f32 / 3.0 {
        FLASH
    } else {
        FIRE
    };
    // From the first moment, each already a streak from the place.
    let age = age + 1.0;
    let back = (age - 2.0).max(0.0);
    let throw = (16, 0.1, 5.0, 0.4);
    for ((_, p), (_, q)) in thrown(seed, throw, age, 2.0).zip(thrown(seed, throw, back, 2.0)) {
        for s in 0..6 {
            bit(&mut object, q.lerp(p, s as f32 / 5.0), tone.code());
        }
    }
    object
}

/// A puff of dust of colour `code` `age` steps on: a ball growing and
/// thinning out.
fn puff(seed: u32, age: f32, code: u8) -> Object {
    let share = age / PUFF_STEPS as f32;
    let r = 0.1 + 0.4 * share.sqrt();
    let mut object = Object::new(VOXEL_M);
    for k in 0..60u32 {
        if unit(seed ^ k.wrapping_mul(31_337)) < share {
            continue;
        }
        let at = way_out(seed, k, -1.0) * r * unit(seed.rotate_left(5) ^ k).cbrt();
        bit(&mut object, at + Vec3::Z * 0.15 * share, code);
    }
    object
}

/// Blood thrown from a wound `high` m over the floor, `age` steps on:
/// drops flying out and falling, lying where they land; a mist at first.
fn blood(seed: u32, age: f32, high: f32) -> Object {
    let mut object = Object::new(VOXEL_M);
    for (_, p) in thrown(seed, (55, -0.2, 2.5, 0.25), age, high) {
        bit(&mut object, p, BLOOD.code());
    }
    if age < 12.0 {
        let r = 0.1 + 0.04 * age;
        for k in 0..60u32 {
            let at = way_out(seed ^ 0x55, k, -1.0) * r * unit(seed ^ k << 8).cbrt();
            bit(&mut object, at, BLOOD.code());
        }
    }
    object
}

/// A chipped glaze throws thin plates, pale on the face and darker on
/// the underside. Stop horizontal motion on touchdown, too.
fn tile_chips(seed: u32, age: f32, code: u8) -> Object {
    let mut object = Object::new(VOXEL_M);
    for k in 0..14 {
        let velocity = way_out(seed, k, 0.24) * (1.25 + unit(seed ^ (k << 15)) * 1.6);
        let t = (age * STEP_S).min(2.0 * velocity.z / G);
        let p = velocity * t - Vec3::Z * (0.5 * G * t * t);
        let at = cell(p.with_z(p.z.max(0.0)));
        let glaze = ((age as u32 / 4 + k) & 1) == 0 && p.z > VOXEL_M;
        let tone = if glaze { Tone(Ramp::Stone, 5).code() } else { code };
        for offset in [IVec3::ZERO, IVec3::X, IVec3::Y] {
            object.set(at + offset, voxel(tone));
        }
    }
    object
}

/// Material-specific breakage burst for `Event::Broke`:
/// glass scatters bright shards that settle; plaster hangs in a pale plume;
/// timber throws chunky splinters; masonry drops heavy rubble; metal sparks.
fn break_burst(
    seed: u32,
    family: BreakKind,
    code: u8,
    voxels: u32,
    way: Vec3,
    age: f32,
    high: f32,
) -> Object {
    let scale = ((voxels as f32).sqrt() / 2.5).clamp(0.65, 2.2);
    match family {
        BreakKind::Metal => sparks(seed, age),
        BreakKind::Glass => {
            let mut object = Object::new(VOXEL_M);
            let count = (28.0 * scale).round() as u32;
            let t = age * STEP_S;
            let fwd = way.normalize_or_zero();
            for k in 0..count {
                let spread = way_out(seed, k, 0.05);
                let dir = (spread * 0.72 + fwd * 0.55).normalize_or_zero();
                let speed = (1.6 + 2.8 * unit(seed ^ (k << 12))) * (0.85 + 0.25 * scale);
                let p = dir * speed * t - Vec3::Z * (0.5 * G * t * t);
                let p = p.with_z(p.z.max(-high));
                // Bright glinting shards fade slightly once settled.
                let tone = if ((k + age as u32) & 3) == 0 && age < 22.0 {
                    GLASS_BRIGHT.code()
                } else {
                    GLASS_COOL.code()
                };
                bit(&mut object, p, tone);
            }
            object
        }
        BreakKind::Plaster => {
            let share = (age / PLASTER_STEPS as f32).clamp(0.0, 1.0);
            let t = age * STEP_S;
            let fwd = way.normalize_or_zero();
            let r = (0.16 + 0.60 * share.sqrt()) * scale.min(1.6);
            let drift = fwd * (0.55 * share.sqrt());
            let mut object = Object::new(VOXEL_M);
            let count = (58.0 * scale.min(1.6)).round() as u32;
            for k in 0..count {
                if unit(seed ^ k.wrapping_mul(31_337)) < share * 0.92 {
                    continue;
                }
                let at = way_out(seed, k, -0.4) * r * unit(seed.rotate_left(5) ^ k).cbrt();
                bit(&mut object, at + drift + Vec3::Z * 0.18 * share, code);
            }
            // Crisp falling drywall/gypsum chunks ejected out the exit vector.
            let chips = (12.0 * scale.min(1.6)).round() as u32;
            for k in 0..chips {
                let dir = (way_out(seed ^ 0x51, k, 0.1) * 0.55 + fwd * 0.72).normalize_or_zero();
                let speed = 1.2 + 2.0 * unit(seed ^ (k << 11));
                let p = dir * speed * t - Vec3::Z * (0.5 * G * t * t);
                bit(&mut object, p.with_z(p.z.max(-high)), code);
            }
            object
        }
        BreakKind::Wood => {
            let mut object = Object::new(VOXEL_M);
            let count = (16.0 * scale.min(1.8)).round() as u32;
            let t = age * STEP_S;
            let fwd = way.normalize_or_zero();
            for k in 0..count {
                let dir = (way_out(seed, k, 0.15) * 0.65 + fwd * 0.65).normalize_or_zero();
                let speed = 1.4 + 2.4 * unit(seed ^ (k << 14));
                let p = dir * speed * t - Vec3::Z * (0.5 * G * t * t);
                let p = p.with_z(p.z.max(-high));
                bit(&mut object, p, code);
                // Elongated splinter silhouette.
                bit(&mut object, p + dir * (VOXEL_M * 2.0), code);
            }
            object
        }
        BreakKind::Masonry => {
            let mut object = Object::new(VOXEL_M);
            let count = (26.0 * scale.min(1.9)).round() as u32;
            let t = age * STEP_S;
            let fwd = way.normalize_or_zero();
            for k in 0..count {
                let dir = (way_out(seed, k, 0.18) * 0.62 + fwd * 0.68).normalize_or_zero();
                let speed = 1.25 + 2.15 * unit(seed ^ (k << 10));
                let p = dir * speed * t - Vec3::Z * (0.5 * G * t * t);
                let p = p.with_z(p.z.max(-high));
                bit(&mut object, p, code);
            }
            if age < 24.0 {
                let share = age / 24.0;
                let r = (0.14 + 0.42 * share.sqrt()) * scale.min(1.5);
                let mortar = Tone(Ramp::Stone, 4).code();
                for k in 0..30u32 {
                    if unit(seed ^ k.wrapping_mul(17_389)) < share {
                        continue;
                    }
                    let at = way_out(seed ^ 0x33, k, -0.5) * r * unit(seed ^ k).cbrt();
                    let dust_code = if (k & 1) == 0 { mortar } else { code };
                    bit(&mut object, at + fwd * (0.28 * share.sqrt()) + Vec3::Z * 0.12 * share, dust_code);
                }
            }
            object
        }
        BreakKind::Soft => puff(seed, age, code),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use gunfight_sim::{content::Content, items::{Item, Place}};

    #[test]
    fn tile_strikes_throw_bounded_chips_that_settle_on_the_floor() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let look = Look::load().unwrap();
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, Object::new(VOXEL_M)),
        );
        let mut world = World::new(content, physics);
        let by = gunfight_sim::body::spawn(&mut world, Vec3::ZERO, 0.);
        let material = world.physics.materials().id("tile").unwrap();
        let mut fx = Effects::default();
        for _ in 0..100 {
            world.events.push(Event::Struck {
                by, material, at: Vec3::ZERO, on: None, energy_j: 250.,
            });
        }
        fx.saw(&world, &look);
        assert!(!fx.list.is_empty() && fx.list.len() <= STRIKES_A_STEP as usize);
        for e in &fx.list {
            let Kind::Tile { code } = e.kind else { panic!("expected tile chips") };
            let flying = tile_chips(e.seed, 5., code);
            assert!(flying.len() <= 14 * 3 && flying.voxels().any(|(p, _)| p.z > 0));
            let settled = tile_chips(e.seed, MASONRY_STEPS as f32, code);
            assert!(settled.voxels().all(|(p, _)| p.z == 0));
        }
    }

    #[test]
    fn lingering_puffs_do_not_starve_player_flashes_or_strikes() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let look = Look::load().expect("load look");
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, Object::new(VOXEL_M)),
        );
        let mut world = World::new(content, physics);
        let player = gunfight_sim::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let other = gunfight_sim::body::spawn(&mut world, Vec3::new(4.0, 0.0, 0.0), 0.0);
        world.player = Some(player);
        let wood = world.physics.materials().id("wood").expect("wood");
        let mut fx = Effects::default();

        // Fill strike pool with ambient puffs over several steps.
        for step in 1..=6u64 {
            world.steps = step;
            world.events.clear();
            for k in 0..4 {
                world.events.push(Event::Struck {
                    by: other,
                    on: None,
                    at: Vec3::new(3.0 + k as f32 * 0.1, 0.0, 1.0),
                    material: wood,
                    energy_j: 200.0,
                });
            }
            fx.saw(&world, &look);
        }
        // Next step: ambient strikes precede a player shot and player strike.
        world.steps = 7;
        world.events.clear();
        for k in 0..6 {
            world.events.push(Event::Struck {
                by: other,
                on: None,
                at: Vec3::new(5.0 + k as f32 * 0.1, 0.0, 1.0),
                material: wood,
                energy_j: 200.0,
            });
        }
        let def = world.content.items().next().expect("any item def").0;
        let gun = world.items.insert(Item::new(def, Place::Ground(Vec3::ZERO)));
        world.events.push(Event::Shot {
            by: player,
            gun,
            at: Vec3::new(0.5, 0.0, 1.3),
            toward: Vec3::X,
        });
        world.events.push(Event::Struck {
            by: player,
            on: None,
            at: Vec3::new(2.0, 0.0, 1.2),
            material: wood,
            energy_j: 300.0,
        });
        fx.saw(&world, &look);

        assert!(
            fx.list
                .iter()
                .any(|e| matches!(e.kind, Kind::Flash { by, .. } if by == player)),
            "player muzzle flash survived full puff pool"
        );
        assert!(
            fx.list
                .iter()
                .any(|e| e.priority && e.pool() == PoolKind::Strike && e.born == 7),
            "player strike prioritized ahead of ambient strikes"
        );
        let mut lights = Vec::new();
        let (flashes, _streaks) = fx.append_lights(
            &world,
            0.0,
            (Vec2::splat(-10.0), Vec2::splat(10.0)),
            MOST_LIGHTS,
            &mut lights,
        );
        assert_eq!(flashes, 1, "active flash packed for GPU lighting");
        assert_eq!(lights.len(), 5);

        // Verify volumetric dust/smoke packing on plaster break.
        let drywall = world.physics.materials().id("drywall").expect("drywall");
        world.steps = 8;
        world.events.clear();
        world.events.push(Event::Broke {
            at: Vec3::new(1.0, 1.0, 1.2),
            material: drywall,
            voxels: 12,
            impulse: Vec3::X,
        });
        fx.saw(&world, &look);
        let mut smoke = Vec::new();
        let sbox = fx
            .pack_smoke(&world, 0.0, (Vec2::splat(-10.0), Vec2::splat(10.0)), &mut smoke)
            .expect("plaster break spawns volumetric dust cloud");
        assert!(sbox.n_blocks >= 1);
        assert!(smoke.len() > SMOKE_HEAD);
        assert!(
            fx.clouds.len() <= MOST_CLOUDS && fx.clouds.len() >= 2,
            "shot gunsmoke wisp and plaster cloud coexist cleanly"
        );
    }

    #[test]
    fn distant_muzzle_wisp_never_clips_tactical_smoke_grenade() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).expect("content"));
        let still = Object::new(1.0 / 32.0);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        world.steps = 120;
        // Active tactical smoke grenade at x = +12 m.
        world.add_smoke(Vec3::new(12.0, 0.0, 0.2), 3.2, 600);
        world.steps = 180;
        let mut fx = Effects::default();
        // Distant cosmetic muzzle wisp 20 m west of the tactical smoke.
        fx.spawn_cloud(Vec3::new(-8.0, 0.0, 1.3), 0.6, 1.1, 0.15, 178, 50);
        let mut buf = Vec::new();
        let sbox = fx
            .pack_smoke(&world, 0.0, (Vec2::new(-16.0, -10.0), Vec2::new(20.0, 10.0)), &mut buf)
            .expect("tactical smoke must be packed");
        assert!(
            sbox.min_m.x <= 12.0 && sbox.max_m.x >= 12.0,
            "tactical smoke at x=12 m must stay inside SmokeBox ({:?}..{:?})",
            sbox.min_m,
            sbox.max_m
        );
    }

    #[test]
    fn manual_action_visual_casing_ejects_on_bolt_cycle_not_shot() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).expect("content"));
        let look = Look::load().expect("look");
        let mut world = gunfight_sim::map::world(content.clone(), 3, Some("office")).expect("world");
        let player = world.player.expect("player");
        let at = world.people.get(player).expect("person").at;
        let pump_def = content
            .items()
            .find(|(_, d)| {
                d.weapon().is_some_and(|w| {
                    w.action.by_hand() && w.class == gunfight_sim::content::items::GunClass::Shotgun
                })
            })
            .map(|(id, _)| id)
            .expect("pump shotgun");
        for (_, item) in world.items.iter_mut() {
            if item.place == gunfight_sim::items::Place::Hands(player) {
                item.place = gunfight_sim::items::Place::Ground(at);
            }
        }
        let pump = world.items.insert(gunfight_sim::items::Item::new(
            pump_def,
            gunfight_sim::items::Place::Hands(player),
        ));

        let mut fx = Effects::default();
        world.steps = 10;
        world.events.clear();
        world.events.push(Event::Shot {
            by: player,
            gun: pump,
            at,
            toward: Vec3::X,
        });
        fx.saw(&world, &look);
        assert!(
            !fx.list.iter().any(|e| matches!(e.kind, Kind::Casing { .. })),
            "pump shotgun shot must NOT visually eject a hull before the pump is cycled"
        );

        world.steps = 11;
        world.events.clear();
        world.events.push(Event::Handled {
            by: player,
            at,
            what: gunfight_sim::event::Handling::Bolt,
        });
        fx.saw(&world, &look);
        assert!(
            fx.list.iter().any(|e| matches!(e.kind, Kind::Casing { shotgun: true, .. })),
            "cycling pump shotgun (Handling::Bolt) must visually eject a red shotgun hull"
        );
    }
}
