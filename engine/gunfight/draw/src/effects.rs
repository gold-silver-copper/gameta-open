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
use gunfight_sim::{Event, World, content::ballistics::ShapeFamily};
use voxphys_matter::{MaterialId, Object, Pose, Voxel};

use crate::look::{Look, Ramp, Tone};

/// How long a tracer's streak burns behind its head (s), and a plain
/// round's trail (s).
/// The most strikes a step that show as sparks or dust, the most effects
/// showing at once, and the most rounds drawn as streaks (a grenade's
/// fragments are hundreds at once).
const STRIKES_A_STEP: u32 = 2;
const MOST_EFFECTS: usize = 16;
const MOST_STREAKS: usize = 48;
const MOST_BLOODS: usize = 6;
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

#[derive(Debug, Clone, Copy)]
enum Kind {
    Flash {
        way: Vec3,
    },
    Sparks,
    /// Dust of the struck matter's colour (a palette code).
    Puff {
        code: u8,
    },
    Blood,
}

#[derive(Debug, Clone, Copy)]
struct Effect {
    kind: Kind,
    at: Vec3,
    born: u64,
    seed: u32,
}

impl Effect {
    fn life(&self) -> u64 {
        match self.kind {
            Kind::Flash { .. } => FLASH_STEPS,
            Kind::Sparks => SPARK_STEPS,
            Kind::Puff { .. } => PUFF_STEPS,
            Kind::Blood => BLOOD_STEPS,
        }
    }
}

/// The effects still showing.
#[derive(Default)]
pub struct Effects {
    list: Vec<Effect>,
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
    /// The step's events taken in: a shot's flash, a strike's sparks or
    /// dust, a wound's blood. Once a step.
    pub fn saw(&mut self, world: &World, look: &Look) {
        if self.seen == Some(world.steps) {
            return;
        }
        self.seen = Some(world.steps);
        let now = world.steps;
        self.list.retain(|e| now < e.born + e.life());
        let materials = world.physics.materials();
        let (mut strikes, mut wounds) = (0, 0);
        for event in &world.events {
            let (kind, at) = match *event {
                Event::Shot { at, toward, .. } => (Kind::Flash { way: toward }, at),
                Event::Struck {
                    on, at, material, ..
                } => {
                    // A shot shell's pellets, a grenade's fragments: a few
                    // strikes a step show, the rest are too many to see.
                    strikes += 1;
                    if strikes > STRIKES_A_STEP || self.list.len() >= MOST_EFFECTS {
                        continue;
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
                    match (hard, on, code) {
                        (true, _, _) => (Kind::Sparks, at),
                        (false, None, Some(code)) => (Kind::Puff { code }, at),
                        _ => continue,
                    }
                }
                Event::Wounded { at, .. } => {
                    // A shell's pellets land as one wound to see.
                    wounds += 1;
                    let bleeding = self
                        .list
                        .iter()
                        .filter(|e| matches!(e.kind, Kind::Blood))
                        .count();
                    if wounds > 1 || bleeding >= MOST_BLOODS {
                        continue;
                    }
                    (Kind::Blood, at)
                }
                _ => continue,
            };
            self.begun = self.begun.wrapping_add(1);
            self.list.push(Effect {
                kind,
                at,
                born: now,
                seed: self.begun,
            });
        }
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
                Kind::Flash { way } => flash(way, age),
                Kind::Sparks => still(sparks(e.seed, age)),
                Kind::Puff { code } => still(puff(e.seed, age, code)),
                Kind::Blood => still(blood(e.seed, age, e.at.z)),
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
