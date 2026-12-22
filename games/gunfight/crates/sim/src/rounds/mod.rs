//! Rounds as rays. Each step a round flies from where it was to where the
//! drag law takes it (the closed form: `v / (1 + k v t)`), falling under
//! gravity, its path walked through the scene's voxels, and each run of
//! one owner's matter of one material it meets is decided in the order met
//! (`Ballistics::decide`): through, keeping what it keeps (turned by at
//! most the exit deviation); turned off the face it met; or stopped. What
//! it lost there is left in the matter (`matter::Deposit`). Each change of
//! course ends a leg; the next is walked from there with what is left of
//! the step. A round meets people too: each leg is tested against the rigs'
//! capsules (`body::rig`), and the first thing met, person or matter, is
//! what it strikes; a person takes it by the zone struck and the armour
//! worn (`body::health`).

use std::collections::HashSet;

use glam::{IVec3, Vec2, Vec3};
use voxphys::Owner;
use voxphys::matter::Hit;

use crate::{
    body::{Condition, health},
    content::{
        Content,
        ballistics::{Decision, MatterRow, Projectile},
        items::AmmoDef,
        people::Threat,
    },
    event::Event,
    ids::PersonId,
    map::dice::Rng,
    matter::Deposit,
    world::{G, STEP_S, World},
};

/// A round in flight.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Round {
    pub at: Vec3,
    pub velocity: Vec3,
    pub projectile: Projectile,
    /// Who fired it.
    pub by: PersonId,
    /// How long it has flown (s).
    pub age_s: f32,
    /// Its own rolls' seed.
    pub seed: u32,
    /// Whether it burns a trace (its cartridge's `tracer_every`).
    pub tracer: bool,
    /// What it does to a person.
    pub hurt: Hurt,
    /// The people it has already gone through.
    pub passed: Vec<PersonId>,
    /// True once this round has already triggered a near-miss crack/whiz.
    #[serde(default)]
    pub cracked: bool,
}

/// What a round does to a person: its damage at the muzzle (hp), its
/// energy there (J), how hard it is to stop, and the share of its energy
/// it keeps through a body.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hurt {
    pub damage: f32,
    pub muzzle_j: f32,
    pub threat: Threat,
    pub through_body: f32,
}

impl Hurt {
    /// A round of `ammo`, leaving the muzzle at `speed` (m/s).
    pub fn of(content: &Content, ammo: &AmmoDef, speed: f32) -> Self {
        let (damage, threat, through_body) = content
            .people
            .rounds
            .get(&ammo.cartridge)
            .map_or((20.0, Threat::Pistol, 0.0), |r| {
                (r.damage, r.threat, r.through_body)
            });
        let load = content.people.loads.get(&ammo.load);
        Self {
            damage: damage * load.map_or(1.0, |l| l.damage),
            muzzle_j: 0.5 * ammo.mass_kg * speed * speed,
            threat: threat.stepped(load.map_or(0, |l| l.threat)),
            through_body: (through_body * load.map_or(1.0, |l| l.through)).min(1.0),
        }
    }

    /// A fragment of `mass_kg` at `speed` (m/s): its damage from its energy.
    pub fn fragment(content: &Content, mass_kg: f32, speed: f32) -> Self {
        let muzzle_j = 0.5 * mass_kg * speed * speed;
        Self {
            damage: muzzle_j * content.people.fragment_hp_per_j,
            muzzle_j,
            threat: Threat::Pistol,
            through_body: 0.0,
        }
    }
}

/// The most legs (changes of course) a round flies in a step.
const LEGS: usize = 8;
/// How far off a face a round is put to fly on (m).
const OFF_M: f32 = 1e-3;

/// Where a round at `at` flying `velocity` is `time` s on, and its
/// velocity then: slowed along its way by drag and fallen under gravity.
fn ahead(k: f32, (at, velocity): (Vec3, Vec3), time: f32) -> (Vec3, Vec3) {
    let slowing = 1.0 + k * velocity.length() * time;
    let fall = Vec3::Z * G * time;
    let flown = velocity.normalize_or_zero() * slowing.ln() / k.max(1e-9);
    (at + flown - fall * time * 0.5, velocity / slowing - fall)
}

/// A run of one owner's matter of one material, met in order.
struct Run {
    owner: Owner,
    t_in: f32,
    t_out: f32,
    normal: Vec3,
    material: voxphys::matter::MaterialId,
    voxels: Vec<(IVec3, f32)>,
}

/// Whether a round from `gun` fired along `(from, way)` for `length` m can
/// penetrate the intervening matter using the real ballistics model (up to 2
/// consecutive material layers: e.g. drywall, wood, cubicle, closed door).
pub fn can_penetrate(
    world: &World,
    gun: crate::ids::ItemId,
    (from, way, length): (Vec3, Vec3, f32),
    skip: &HashSet<u32>,
) -> bool {
    let content = &world.content;
    let Some(item) = world.items.get(gun) else {
        return false;
    };
    let Some(wdef) = content.item(item.def).and_then(|d| d.weapon()) else {
        return false;
    };
    let ammo_def = item
        .rounds
        .first()
        .copied()
        .and_then(|d| content.item(d))
        .and_then(|d| d.ammo())
        .or_else(|| {
            content
                .items()
                .filter_map(|(_, d)| d.ammo())
                .find(|a| a.cartridge == wdef.cartridge)
        });
    let Some(ammo) = ammo_def else {
        return false;
    };
    let barrel = crate::weapon::assembly(world, gun).map_or(0.35, |a| a.barrel_length_m);
    let mut speed = crate::weapon::muzzle_velocity(content, ammo, barrel);
    let p = ammo.projectile();
    let b = &content.ballistics;
    let materials = world.physics.materials();
    let mut at = from;
    let mut left = length;
    let mut hit_any = false;
    for _ in 0..2 {
        if left <= 0.05 {
            return hit_any;
        }
        let Some(run) = first_run(world, (at, way, left), skip) else {
            return hit_any;
        };
        hit_any = true;
        let arriving = b.speed_after(&p, speed, run.t_in);
        let energy = 0.5 * p.mass_kg * arriving * arriving;
        let (Some(engine), Some(game)) = (
            materials.get(run.material),
            content.material(materials, run.material),
        ) else {
            return false;
        };
        let row = MatterRow {
            density: engine.density_kg_m3,
            strength: game.strength_j_m3,
            hardness: game.hardness,
        };
        let path: f32 = run.voxels.iter().map(|(_, c)| c).sum();
        let normal = if run.normal == Vec3::ZERO {
            -way
        } else {
            run.normal
        };
        let incidence = way.dot(normal).abs().clamp(0.0, 1.0).acos();
        match b.decide((energy, incidence), (row, path), &p) {
            Decision::Penetrate { residual_j } if residual_j > 30.0 => {
                speed = (2.0 * residual_j / p.mass_kg.max(1e-6)).sqrt();
                let step = (run.t_out + OFF_M).min(left);
                at += way * step;
                left -= step;
            }
            _ => return false,
        }
    }
    // Past 2 layers: check whether any third obstacle remains before target.
    left <= 0.05 || first_run(world, (at, way, left), skip).is_none()
}

/// The first run along `(from, way)` within `length` (m), of what `keep`
/// keeps.
fn first_run(
    world: &World,
    (from, way, length): (Vec3, Vec3, f32),
    skip: &HashSet<u32>,
) -> Option<Run> {
    let keep = |o: Owner| !matches!(o, Owner::Body(b) if skip.contains(&b.0));
    let materials = world.physics.materials();
    let mut run: Option<Run> = None;
    for h in world.physics.scene().walk_lazy((from, way, length), keep) {
        let Hit {
            owner,
            voxel,
            matter,
            t_in,
            t_out,
            normal,
        } = h;
        let fill = materials.get(matter.material).map_or(1.0, |m| m.fill);
        let crossed = (t_out - t_in).max(0.0) * fill;
        match &mut run {
            None => {
                let voxels = vec![(voxel, crossed)];
                run = Some(Run {
                    owner,
                    t_in,
                    t_out,
                    normal,
                    material: matter.material,
                    voxels,
                });
            }
            Some(r)
                if r.owner == owner && r.material == matter.material && t_in <= r.t_out + 1e-4 =>
            {
                r.t_out = r.t_out.max(t_out);
                r.voxels.push((voxel, crossed));
            }
            Some(_) => break,
        }
    }
    run
}

/// How a leg ended.
enum End {
    Flown,
    Turned {
        share: f32,
        at: Vec3,
        velocity: Vec3,
        passed: Option<PersonId>,
    },
    Spent,
}

/// One leg of `round`'s flight, `time` (s) on.
fn leg(
    world: &mut World,
    round: &mut Round,
    time: f32,
    (dice, skip): (&mut Rng, &HashSet<u32>),
) -> End {
    let content = world.content.clone();
    let b = &content.ballistics;
    let p = round.projectile;
    let k = b.drag_k(&p);
    let speed = round.velocity.length();
    let (end, _) = ahead(k, (round.at, round.velocity), time);
    let length = round.at.distance(end);
    let way = (end - round.at) / length.max(1e-6);
    let run = first_run(world, (round.at, way, length), skip);
    let before = run.as_ref().map_or(length, |r| r.t_in);
    let hit_person = nearest_person(world, round, (round.at, way, before));
    let span = hit_person.map_or(before, |(_, _, t)| t);
    world.shatter_lamps_on_segment(
        round.at,
        way,
        span,
        way * (p.mass_kg * speed),
    );
    if !round.cracked
        && p.shape != crate::content::ballistics::ShapeFamily::Fragment
        && span > 0.2
        && emit_near_misses(world, round, (round.at, way, span), hit_person.map(|h| h.0), speed)
    {
        round.cracked = true;
    }
    if let Some((person, part, t)) = hit_person {
        return strike_person(world, round, (person, part, t), (way, length), dice);
    }
    let Some(run) = run else {
        return End::Flown;
    };
    let arriving = b.speed_after(&p, speed, run.t_in);
    let energy = 0.5 * p.mass_kg * arriving * arriving;
    let materials = world.physics.materials();
    let (Some(engine), Some(game)) = (
        materials.get(run.material),
        content.material(materials, run.material),
    ) else {
        return End::Spent;
    };
    let row = MatterRow {
        density: engine.density_kg_m3,
        strength: game.strength_j_m3,
        hardness: game.hardness,
    };
    // Scale crater and stress-spall reach by effective expanded projectile diameter:
    // heavy deformable slugs/JHPs chew wider craters while hard narrow AP bores tighter channels.
    let proj_scale = ((p.calibre_m / 0.0057).max(0.5).sqrt()
        * (0.96 + 0.24 * p.jacket.deformability.clamp(0.0, 1.0)))
        .clamp(1.0, 1.38);
    let mut crater_m = game.crater_m * proj_scale;
    let spall_m = (game.spall_m * (0.94 + 0.06 * proj_scale)).min(0.16);
    let path: f32 = run.voxels.iter().map(|(_, c)| c).sum();
    let normal = if run.normal == Vec3::ZERO {
        -way
    } else {
        run.normal
    };
    let incidence = way.dot(normal).abs().clamp(0.0, 1.0).acos();
    let point = round.at + way * run.t_in;
    let decision = b.decide((energy, incidence), (row, path), &p);
    let ricochet_v = match decision {
        Decision::Ricochet {
            restitution,
            friction,
        } => Some(ricocheted(way * arriving, normal, restitution, friction)),
        _ => None,
    };
    // Conserve kinetic energy on ricochet: only energy not carried off by the bounced round enters matter.
    let kept = match decision {
        Decision::Penetrate { residual_j } => residual_j,
        Decision::Ricochet { .. } => {
            let out_s = ricochet_v.map_or(0.0, Vec3::length);
            0.5 * p.mass_kg * out_s * out_s
        }
        Decision::Stop => 0.0,
    };
    let lost = (energy - kept).max(0.0);
    let exit = matches!(decision, Decision::Penetrate { .. }).then(|| round.at + way * run.t_out);
    let voxels: Vec<(IVec3, f32)> = if ricochet_v.is_some() {
        // Glancing ricochet only scars the entry surface face rather than tunneling inside the wall.
        crater_m *= 0.45;
        let graze = run.voxels.len().clamp(1, 2);
        let inv = 1.0 / graze as f32;
        run.voxels.iter().take(graze).map(|&(v, _)| (v, inv)).collect()
    } else {
        let share = |c: f32| {
            if path > 0.0 {
                c / path
            } else {
                1.0 / run.voxels.len().max(1) as f32
            }
        };
        run.voxels.iter().map(|&(v, c)| (v, share(c))).collect()
    };
    // What it gave the matter of its momentum: off a face, what it no
    // longer carries into it; else what it lost along its way.
    let momentum = match decision {
        Decision::Ricochet { restitution, .. } => {
            normal * (way.dot(normal) * arriving * (1.0 + restitution) * p.mass_kg)
        }
        _ => way * (arriving - (2.0 * kept / p.mass_kg.max(1e-9)).sqrt()) * p.mass_kg,
    };
    // A narrow shot need not remove a whole voxel. Stain its entry face
    // even below the fracture threshold; a knockout leaves a real hole.
    let density = engine.density_kg_m3;
    if lost > 0.0
        && p.shape != crate::content::ballistics::ShapeFamily::Fragment
        && let Some(&(v, _)) = voxels.first()
        && let Some(soot) = content.materials.id("soot")
        && let Some(object) = world.physics.object_mut(run.owner)
    {
        object.lay_coat(v, soot, 0.01);
    }
    world.strain.pending.push(Deposit {
        owner: run.owner,
        voxels,
        energy_j: lost,
        entry: point,
        exit,
        crater_m,
        spall_m,
        momentum,
    });
    world.events.push(Event::Struck {
        by: round.by,
        on: None,
        at: point,
        material: run.material,
        energy_j: lost,
    });
    match decision {
        Decision::Penetrate { residual_j } if residual_j > b.rounds.spent_j => {
            let bound = b.exit_deviation(lost / energy.max(1e-6));
            let turn = (dice.unit() * 2.0 - 1.0) * bound;
            let flat = Vec2::from_angle(turn).rotate(way.truncate());
            let out = flat.extend(way.z).normalize_or(way);
            let speed = (2.0 * residual_j / p.mass_kg).sqrt();
            let at = round.at + way * (run.t_out + OFF_M);
            // Emit exit-face strike feedback and bounded secondary ballistic spall when
            // a high-energy round punches through dense brittle masonry or steel.
            let dense_spall = p.shape != crate::content::ballistics::ShapeFamily::Fragment
                && energy >= 800.0
                && ((crater_m >= 0.05 && density >= 1200.0) || density >= 7000.0);
            if dense_spall {
                world.events.push(Event::Struck {
                    by: round.by,
                    on: None,
                    at,
                    material: run.material,
                    energy_j: lost * 0.45,
                });
                let spall_mass = 0.0012f32;
                for s in 0..2u32 {
                    if world.rounds.len() >= MOST_ROUNDS {
                        break;
                    }
                    let yaw = (dice.unit() * 2.0 - 1.0) * 0.28;
                    let pitch = (dice.unit() * 2.0 - 1.0) * 0.14;
                    let sdir = Vec2::from_angle(yaw)
                        .rotate(out.truncate())
                        .extend(out.z + pitch)
                        .normalize_or(out);
                    let sspd = (145.0 + dice.unit() * 95.0).min(speed * 0.55);
                    if sspd > 65.0 {
                        world.rounds.push(Round {
                            at: at + sdir * 0.02,
                            velocity: sdir * sspd,
                            projectile: Projectile {
                                mass_kg: spall_mass,
                                calibre_m: 0.004,
                                shape: crate::content::ballistics::ShapeFamily::Fragment,
                                jacket: crate::content::ballistics::Jacket {
                                    hardness: game.hardness.clamp(0.2, 0.8),
                                    deformability: 0.1,
                                },
                            },
                            by: round.by,
                            age_s: 0.0,
                            seed: round.seed.wrapping_add(0x5a11_0001 + s * 97),
                            tracer: false,
                            hurt: Hurt::fragment(&content, spall_mass, sspd),
                            passed: Vec::new(),
                            cracked: true,
                        });
                    }
                }
            }
            End::Turned {
                share: run.t_out / length.max(1e-6),
                at,
                velocity: out * speed,
                passed: None,
            }
        }
        Decision::Ricochet { .. } => {
            let out_v = ricochet_v.unwrap_or(Vec3::ZERO);
            let out_speed = out_v.length();
            if out_speed > 35.0 {
                world.events.push(Event::Ricochet {
                    by: round.by,
                    at: point,
                    out: out_v.normalize_or(normal),
                    speed_mps: out_speed,
                });
            }
            End::Turned {
                share: run.t_in / length.max(1e-6),
                at: point + normal * OFF_M,
                velocity: out_v,
                passed: None,
            }
        }
        _ => End::Spent,
    }
}

/// A round going `v` off a face of `normal`, its `restitution` and `friction`.
fn ricocheted(v: Vec3, normal: Vec3, restitution: f32, friction: f32) -> Vec3 {
    let into = v.dot(normal);
    let along = v - normal * into;
    let push = -into * (1.0 + restitution);
    let kept = (along.length() - friction * push).max(0.0);
    along.normalize_or_zero() * kept - normal * into * restitution
}

/// Emits `Event::NearMiss` for living people within 2.6 m of a non-fragment
/// bullet's flight segment (excluding the shooter, hit target, and penetrated
/// bodies). Returns true if any near-miss was emitted.
fn emit_near_misses(
    world: &mut World,
    round: &Round,
    (from, way, length): (Vec3, Vec3, f32),
    hit: Option<PersonId>,
    speed_mps: f32,
) -> bool {
    const RADIUS_M: f32 = 2.6;
    const MIN_FLOWN_M: f32 = 2.2;
    if speed_mps < 60.0 {
        return false;
    }
    let flown_before = round.age_s * speed_mps;
    let r2 = RADIUS_M * RADIUS_M;
    let mut hits: Vec<(PersonId, Vec3)> = Vec::new();
    for (id, p) in world.people.iter() {
        if id == round.by
            || Some(id) == hit
            || round.passed.contains(&id)
            || p.condition() == Condition::Dead
        {
            continue;
        }
        let head = p.at + Vec3::Z * 1.45;
        let rel = head - from;
        let t = rel.dot(way).clamp(0.0, length);
        if flown_before + t < MIN_FLOWN_M {
            continue;
        }
        let closest = from + way * t;
        if closest.distance_squared(head) <= r2 {
            hits.push((id, closest));
        }
    }
    let any = !hits.is_empty();
    for (near, at) in hits {
        world.events.push(Event::NearMiss {
            by: round.by,
            near,
            at,
            speed_mps,
        });
    }
    any
}

/// The person a round flying from `from` along unit `way` first meets
/// within `length` (m): who, which part and how far along; its shooter and
/// those it has already gone through passed, and the dead.
fn nearest_person(
    world: &World,
    round: &Round,
    (from, way, length): (Vec3, Vec3, f32),
) -> Option<(PersonId, crate::body::Part, f32)> {
    let rig = &world.content.people.rig;
    world
        .people
        .iter()
        .filter(|(id, p)| {
            *id != round.by && !round.passed.contains(id) && p.condition() != Condition::Dead
        })
        .filter(|(_, p)| {
            // Near enough for its capsules to matter (a person is under 2 m
            // tall, on its feet or lying).
            let to = p.at + Vec3::Z * 0.9 - from;
            let along = to.dot(way).clamp(0.0, length);
            (to - way * along).length_squared() < 2.0 * 2.0
        })
        .filter_map(|(id, p)| {
            p.rig
                .ray(rig, (from, way, length))
                .map(|(part, t)| (id, part, t))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// `round` strikes `person`'s `part` `t` m along its way: the person takes
/// it (armour, zone, wound, flinch); it stops there, or goes on through
/// with what a body leaves it.
fn strike_person(
    world: &mut World,
    round: &Round,
    (person, part, t): (PersonId, crate::body::Part, f32),
    (way, length): (Vec3, f32),
    dice: &mut Rng,
) -> End {
    let content = world.content.clone();
    let b = &content.ballistics;
    let p = round.projectile;
    let arriving = b.speed_after(&p, round.velocity.length(), t);
    let energy = 0.5 * p.mass_kg * arriving * arriving;
    let hurt = round.hurt;
    let damage = hurt.damage * (energy / hurt.muzzle_j.max(1e-6)).sqrt().min(1.0);
    let point = round.at + way * t;
    let facing = world.people.get(person).map_or(0.0, |x| x.facing);
    let local = Vec2::from_angle(-facing).rotate(way.truncate());
    let hit = health::Hit {
        by: Some(round.by),
        part,
        damage,
        threat: hurt.threat,
        local_way: local,
    };
    let roll = Vec2::new(dice.unit() * 2.0 - 1.0, dice.unit() * 2.0 - 1.0);
    let stopped_by = health::take(world, person, hit, roll);
    if let Some(x) = world.people.get_mut(person) {
        x.health.push = Some((part, way * p.mass_kg * arriving));
    }
    let material = stopped_by
        .and_then(|i| world.items.get(i))
        .and_then(|i| content.item(i.def)?.armor())
        .and_then(|a| content.materials.id(&a.material))
        .or_else(|| content.materials.id(&content.people.flesh));
    if let Some(material) = material {
        world.events.push(Event::Struck {
            by: round.by,
            on: Some(person),
            at: point,
            material,
            energy_j: energy,
        });
    }
    if stopped_by.is_some() {
        return End::Spent;
    }
    health::splatter_wound(world, point, way, damage);
    world.events.push(Event::Wounded {
        person,
        by: Some(round.by),
        at: point,
    });
    let kept = energy * hurt.through_body;
    if kept <= b.rounds.spent_j {
        return End::Spent;
    }
    End::Turned {
        share: t / length.max(1e-6),
        at: point + way * 0.2,
        velocity: way * (2.0 * kept / p.mass_kg.max(1e-9)).sqrt(),
        passed: Some(person),
    }
}

/// The most rounds walked in a step (fragments mostly): past it the rest
/// wait for the next step.
const MOST_ROUNDS: usize = 96;

/// The rounds stage: every round flies its step, in the order fired.
pub fn rounds(world: &mut World) {
    let content = world.content.clone();
    let b = &content.ballistics;
    let mut flying = std::mem::take(&mut world.rounds);
    // Fallen bodies are not in rounds' way: rounds strike people by their
    // capsules (and only the living).
    let skip: HashSet<u32> = world
        .people
        .iter()
        .filter_map(|(_, p)| p.pool.as_ref())
        .flat_map(|bodies| bodies.iter().map(|b| b.0))
        .collect();
    let mut walked = 0;
    flying.retain_mut(|round| {
        if walked >= MOST_ROUNDS {
            return true;
        }
        walked += 1;
        let mut dice = Rng::new(u64::from(round.seed ^ (world.steps as u32)));
        let k = b.drag_k(&round.projectile);
        let mut left = STEP_S;
        for _ in 0..LEGS {
            if left <= 0.0 {
                break;
            }
            match leg(world, round, left, (&mut dice, &skip)) {
                End::Flown => {
                    (round.at, round.velocity) = ahead(k, (round.at, round.velocity), left);
                    left = 0.0;
                }
                End::Turned {
                    share,
                    at,
                    velocity,
                    passed,
                } => {
                    left -= left * share.clamp(0.0, 1.0);
                    round.at = at;
                    round.velocity = velocity;
                    round.passed.extend(passed);
                }
                End::Spent => return false,
            }
        }
        round.age_s += STEP_S;
        let energy = 0.5 * round.projectile.mass_kg * round.velocity.length_squared();
        round.age_s < b.rounds.lifetime_s
            && energy > b.rounds.spent_j
            && round.at.z > -1.0
            && round.at.is_finite()
    });
    // What this step threw (spall) flies from the next.
    flying.append(&mut world.rounds);
    world.rounds = flying;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use voxphys::Physics;
    use voxphys::matter::Object;

    #[test]
    fn supersonic_pass_emits_single_near_miss_without_duplication() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let shooter = crate::body::spawn(&mut world, Vec3::new(0.0, 0.0, 0.0), 0.0);
        let bystander = crate::body::spawn(&mut world, Vec3::new(6.0, 1.2, 0.0), 0.0);
        crate::body::walk::place(&mut world);
        let ammo = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge.contains("556") || a.propellant_j > 2000.0)
            .expect("rifle ammo");
        world.rounds.push(Round {
            at: Vec3::new(0.5, 0.0, 1.4),
            velocity: Vec3::new(820.0, 0.0, 0.0),
            projectile: ammo.projectile(),
            by: shooter,
            age_s: 0.0,
            seed: 42,
            tracer: false,
            hurt: Hurt::of(&content, ammo, 820.0),
            passed: Vec::new(),
            cracked: false,
        });
        rounds(&mut world);
        let misses: Vec<_> = world
            .events
            .iter()
            .filter(|e| matches!(e, Event::NearMiss { by, near, speed_mps, .. } if *by == shooter && *near == bystander && *speed_mps >= 343.0))
            .collect();
        assert_eq!(misses.len(), 1, "supersonic bullet emits one near-miss crack");
        // Stepping again does not double-emit for the same round.
        world.events.clear();
        rounds(&mut world);
        assert!(
            world.events.iter().all(|e| !matches!(e, Event::NearMiss { .. })),
            "same round must not emit near-miss twice"
        );
    }

    fn test_content() -> Arc<Content> {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        Arc::new(Content::load(&data).expect("load content"))
    }

    fn build_wall_world(
        content: &Arc<Content>,
        material_name: &str,
        thick_vox: i32,
        height_vox: i32,
    ) -> (World, PersonId) {
        use voxphys::matter::Voxel;
        let mat = content.materials.id(material_name).expect("material");
        let mut still = Object::new(crate::map::VOXEL_M);
        // Wall centred at x = 3.0 m (voxel x0 = 96), spanning y = -1.5..1.5 m (-48..48).
        let x0 = 96;
        for z in 0..height_vox {
            for y in -48..=48 {
                for dx in 0..thick_vox {
                    still.set(IVec3::new(x0 + dx, y, z), Some(Voxel::new(mat, 0)));
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        crate::nav::build(&mut world, Vec2::splat(8.0));
        let shooter = crate::body::spawn(&mut world, Vec3::new(0.0, 0.0, 0.0), 0.0);
        (world, shooter)
    }

    fn ammo_for<'a>(content: &'a Content, cartridge: &str) -> &'a AmmoDef {
        content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == cartridge && a.pellets == 1)
            .expect("cartridge ammo")
    }

    fn fire_round(
        world: &mut World,
        shooter: PersonId,
        ammo: &AmmoDef,
        speed_mps: f32,
        from: Vec3,
        dir: Vec3,
        seed: u32,
    ) {
        let vel = dir.normalize() * speed_mps;
        world.rounds.push(Round {
            at: from,
            velocity: vel,
            projectile: ammo.projectile(),
            by: shooter,
            age_s: 0.0,
            seed,
            tracer: false,
            hurt: Hurt::of(&world.content, ammo, speed_mps),
            passed: Vec::new(),
            cracked: false,
        });
        world.events.clear();
        rounds(world);
        crate::matter::damage(world);
        crate::nav::follow(world);
    }

    fn count_wall_voxels(world: &World) -> usize {
        let still = world.physics.object(Owner::Still).expect("still");
        let mut n = 0usize;
        for z in 0..84 {
            for y in -48..=48 {
                for x in 96..106 {
                    if still.get(IVec3::new(x, y, z)).is_some() {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    fn hang_door(world: &mut World) {
        crate::doors::hang(world, &[crate::doors::Doorway {
            at: Vec2::new(2.0, 0.0),
            along: Vec2::Y,
            width: 1.0,
            style: crate::content::plan::DoorStyle::Hinged,
        }]).unwrap();
    }

    #[test]
    fn wound_spray_sticks_to_a_leaf_not_the_wall_or_floor_behind_it() {
        let content = test_content();
        let (mut world, _) = build_wall_world(&content, "brick", 1, 80);
        hang_door(&mut world);
        let door = world.doors[0].body;
        let ground = world.physics.object_mut(Owner::Still).unwrap();
        let tile = content.materials.id("tile").unwrap();
        for x in 48..96 {
            for y in -12..12 {
                ground.set(IVec3::new(x, y, -1), Some(voxphys::matter::Voxel::new(tile, 0)));
            }
        }
        world.physics.edited(Owner::Still);
        health::splatter_wound(&mut world, Vec3::new(1.7, 0., 1.1), Vec3::X, 60.);
        let body = world.physics.object(Owner::Body(door)).unwrap();
        assert!(body.coats().iter().any(|(v, c)| body.get(*v).is_some()
            && c.laid.is_some_and(|(m, _)| Some(m) == content.materials.id("blood"))));
        let coats = world.physics.object(Owner::Still).unwrap().coats();
        assert!(!coats.is_empty());
        assert!(coats.iter().all(|(v, _)| v.x < 64 && v.z == -1));
    }

    #[test]
    fn thicker_panels_sap_more_energy_and_a_dent_leaves_a_dark_entry() {
        let content = test_content();
        let ammo = ammo_for(&content, "9x19");
        let through = |thick| {
            let (mut world, shooter) = build_wall_world(&content, "wood", thick, 48);
            fire_round(&mut world, shooter, ammo, 360., Vec3::new(1., 0., 1.), Vec3::X, 1);
            world.rounds.first().unwrap().velocity.length_squared()
        };
        assert!(through(1) > through(2));
        let (mut world, shooter) = build_wall_world(&content, "mild steel", 3, 48);
        fire_round(&mut world, shooter, ammo, 100., Vec3::new(2.5, 0., 1.), Vec3::X, 1);
        world.events.clear();
        let still = world.physics.object(Owner::Still).unwrap();
        let soot = content.materials.id("soot").unwrap();
        assert!(still.coats().iter().any(|(v, coat)| v.x == 96
            && still.get(*v).is_some() && coat.laid.is_some_and(|(m, _)| m == soot)));
    }

    #[test]
    fn shot_crosses_a_hung_leaf_and_cabinet_panel_but_stops_in_concrete() {
        let content = test_content();
        let ammo = ammo_for(&content, "9x19");
        let (mut world, shooter) = build_wall_world(&content, "concrete", 7, 80);
        hang_door(&mut world);
        let wood = content.materials.id("wood").unwrap();
        let cabinet = world.physics.object_mut(Owner::Still).unwrap();
        for y in -12..12 {
            for z in 0..32 {
                cabinet.set(IVec3::new(80, y, z), Some(voxphys::matter::Voxel::new(wood, 0)));
            }
        }
        world.physics.edited(Owner::Still);
        fire_round(&mut world, shooter, ammo, 360., Vec3::new(1., 0., 0.8), Vec3::X, 11);
        let impacts: Vec<_> = world.events.iter().filter_map(|e| match e {
            Event::Struck { material, energy_j, .. } => Some((*material, *energy_j)),
            _ => None,
        }).collect();
        let [(leaf, a), (panel, b), (wall, c)] = impacts.as_slice() else { panic!("{impacts:?}") };
        assert_eq!((*leaf, *panel), (wood, wood));
        assert_eq!(Some(*wall), content.materials.id("concrete"));
        assert!(*a > 0. && *b > 0. && *c > 0.);
        assert!(a + b + c <= 0.5 * ammo.projectile().mass_kg * 360. * 360.);
        assert!(world.rounds.is_empty());
    }

    #[test]
    fn blast_updates_sight_ballistics_acoustics_traversal_and_cover_together() {
        use crate::nav::{Cell, CoverKind};
        let content = test_content();
        let (mut world, _) = build_wall_world(&content, "drywall", 1, 80);
        let from = Vec3::new(2.25, 0.25, 1.0);
        let to = Vec3::new(4.5, 0.25, 1.0);
        let wall = Vec2::new(3.02, 0.25);
        let shot_blocked = |w: &World| first_run(w, (from, Vec3::X, 2.25), &HashSet::new()).is_some();
        let cover = |w: &World| w.nav.cover_at(from.truncate(), to.truncate()).map(|s| s.kind);
        let loss = crate::hearing::wall_db(&world, from, to);
        assert!(shot_blocked(&world) && !crate::sight::clear(&world, (from, to), &[]));
        assert_eq!(world.nav.cell(wall), Cell::Blocked);
        assert!(matches!(cover(&world), Some(CoverKind::Shelter | CoverKind::Corner { .. })));
        crate::weapon::throw::fuel_blast(&mut world, Vec3::new(2.55, 0.25, 0.5), 3.6);
        crate::matter::damage(&mut world);
        crate::nav::follow(&mut world);
        assert!(!shot_blocked(&world) && crate::sight::clear(&world, (from, to), &[]));
        assert!(crate::hearing::wall_db(&world, from, to) < loss);
        assert_ne!(world.nav.cell(wall), Cell::Blocked, "columns across opening: {:x?}",
            (0..=16).map(|y| world.physics.object(Owner::Still).unwrap()
                .column_bits_from((96, y), 0, |_| true)).collect::<Vec<_>>());
        assert!(matches!(cover(&world), None | Some(CoverKind::Crouch)));
    }

    #[test]
    fn ballistics_matrix_scales_by_caliber_and_material() {
        let content = test_content();
        let a9 = ammo_for(&content, "9x19");
        let a556 = ammo_for(&content, "5.56x45");
        let a762 = ammo_for(&content, "7.62x51");

        // 1. 9x19 penetrates drywall (1 vox) and wood (2 vox), stops in 22 cm concrete (7 vox).
        let (mut w_dry, s_dry) = build_wall_world(&content, "drywall", 1, 80);
        let dry_before = count_wall_voxels(&w_dry);
        fire_round(&mut w_dry, s_dry, a9, 360.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 1);
        let dry_lost = dry_before - count_wall_voxels(&w_dry);
        assert!(!w_dry.rounds.is_empty(), "9x19 must penetrate thin drywall");
        assert!(dry_lost >= 3, "drywall shot must knock a clear hole (lost {dry_lost})");

        let (mut w_wood, s_wood) = build_wall_world(&content, "wood", 2, 80);
        let wood_before = count_wall_voxels(&w_wood);
        fire_round(&mut w_wood, s_wood, a9, 360.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 2);
        let wood_lost = wood_before - count_wall_voxels(&w_wood);
        assert!(!w_wood.rounds.is_empty(), "9x19 must penetrate 6 cm wood");
        assert!(wood_lost >= 4, "wood shot must splinter voxels (lost {wood_lost})");

        let (mut w_conc, s_conc) = build_wall_world(&content, "concrete", 7, 80);
        fire_round(&mut w_conc, s_conc, a9, 360.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 3);
        assert!(w_conc.rounds.is_empty(), "9x19 must stop in 22 cm concrete");

        // 2. Caliber scaling on 22 cm brick (7 voxels, spaced hits so no round sails through an earlier hole):
        //    7.62x51 > 5.56x45 > 9x19.
        let shoot_brick = |ammo: &AmmoDef, speed: f32| -> usize {
            let (mut w, s) = build_wall_world(&content, "brick", 7, 80);
            let before = count_wall_voxels(&w);
            for i in 0..4u32 {
                let dy = (i as f32 - 1.5) * 0.35;
                fire_round(&mut w, s, ammo, speed, Vec3::new(1.0, dy, 1.25), Vec3::X, 10 + i);
            }
            before - count_wall_voxels(&w)
        };
        let brick_9 = shoot_brick(a9, 360.0);
        let brick_556 = shoot_brick(a556, 900.0);
        let brick_762 = shoot_brick(a762, 830.0);
        assert!(
            brick_762 > brick_556 && brick_556 > brick_9,
            "brick damage must scale with caliber energy: 7.62={brick_762}, 5.56={brick_556}, 9mm={brick_9}"
        );

        // 3. Material toughness hierarchy under identical spaced 7.62 hits: concrete tougher than brick.
        let (mut w_c7, s_c7) = build_wall_world(&content, "concrete", 7, 80);
        let c7_before = count_wall_voxels(&w_c7);
        for i in 0..4u32 {
            let dy = (i as f32 - 1.5) * 0.35;
            fire_round(&mut w_c7, s_c7, a762, 830.0, Vec3::new(1.0, dy, 1.25), Vec3::X, 30 + i);
        }
        let conc_762 = c7_before - count_wall_voxels(&w_c7);
        assert!(
            brick_762 > conc_762,
            "7-voxel concrete ({conc_762}) must be tougher than 7-voxel brick ({brick_762})"
        );
    }

    #[test]
    fn glancing_angle_ricochets_where_normal_incidence_deposits_energy() {
        let content = test_content();
        let a9 = ammo_for(&content, "9x19");

        // Glancing 78 deg incidence against hard concrete wall at x = 3.0 m.
        let (mut w_glance, s_glance) = build_wall_world(&content, "concrete", 6, 80);
        let angle = 78.0f32.to_radians();
        let dir = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let start = Vec3::new(3.0, 0.0, 1.25) - dir * 1.2;
        fire_round(&mut w_glance, s_glance, a9, 360.0, start, dir, 7);
        let ricocheted = w_glance
            .events
            .iter()
            .any(|e| matches!(e, Event::Ricochet { .. }));
        assert!(ricocheted, "78-deg glancing shot on concrete must ricochet");

        // Normal 0 deg incidence on identical wall stops without ricochet and cracks/chips it.
        let (mut w_norm, s_norm) = build_wall_world(&content, "concrete", 6, 80);
        fire_round(&mut w_norm, s_norm, a9, 360.0, Vec3::new(1.8, 0.0, 1.25), Vec3::X, 8);
        assert!(
            w_norm.events.iter().all(|e| !matches!(e, Event::Ricochet { .. })),
            "normal 0-deg shot must not ricochet"
        );
        assert!(
            w_norm.strain.cracked().next().is_some(),
            "normal shot on concrete must leave visible Strain::cracked() marks on hit 1"
        );
    }

    #[test]
    fn wall_thickness_governs_penetration_vs_stop() {
        let content = test_content();
        let a556 = ammo_for(&content, "5.56x45");

        // Thin brick (2 voxels = 6.25 cm): 5.56 punches right through.
        let (mut w_thin, s_thin) = build_wall_world(&content, "brick", 2, 80);
        fire_round(&mut w_thin, s_thin, a556, 900.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 11);
        assert!(
            !w_thin.rounds.is_empty(),
            "5.56 must penetrate 2-voxel (6.25 cm) brick wall"
        );

        // Thick brick (8 voxels = 25 cm): 5.56 stops inside.
        let (mut w_thick, s_thick) = build_wall_world(&content, "brick", 8, 80);
        fire_round(&mut w_thick, s_thick, a556, 900.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 12);
        assert!(
            w_thick.rounds.is_empty(),
            "single 5.56 must stop inside 8-voxel (25 cm) brick wall"
        );
    }

    #[test]
    fn breach_opens_sight_rubble_and_bounded_overhang_without_collapsing_wall() {
        let content = test_content();
        let a762 = ammo_for(&content, "7.62x51");
        let (mut world, shooter) = build_wall_world(&content, "brick", 5, 80);

        let left = Vec3::new(1.5, 0.0, 1.25);
        let right = Vec3::new(4.5, 0.0, 1.25);
        assert!(!crate::sight::clear(&world, (left, right), &[]), "intact brick wall blocks sight");

        // Fire a tight 6-round 7.62x51 burst into the center of the 2.5 m tall brick wall.
        let mut max_broke_voxels = 0u32;
        for i in 0..6u32 {
            let dy = (i as f32 - 2.5) * 0.022;
            fire_round(&mut world, shooter, a762, 830.0, Vec3::new(1.0, dy, 1.25), Vec3::X, 40 + i);
            for ev in &world.events {
                if let Event::Broke { voxels, .. } = *ev {
                    max_broke_voxels = max_broke_voxels.max(voxels);
                }
            }
        }
        assert!(
            max_broke_voxels >= 20,
            "structural overhang collapse must emit a heavy Event::Broke for collapse audio/dust (max={max_broke_voxels})"
        );

        assert!(
            crate::sight::clear(&world, (left, right), &[]),
            "breached brick wall must open real sight::clear LOS"
        );
        assert!(
            !world.rubble_marks.is_empty(),
            "masonry breach must record persistent floor rubble marks"
        );

        // Overhead-visible top cap (z = 79) directly above the breach is fractured open...
        let still = world.physics.object(Owner::Still).expect("still");
        let top_breached = (-3..=3).any(|y| {
            (96..101).all(|x| still.get(IVec3::new(x, y, 79)).is_none())
        });
        assert!(
            top_breached,
            "through-breach in brick must fracture overhanging top cap for overhead readability"
        );
        // ...while intact wings 1.0 m away (y = +/-32) remain standing (no runaway collapse).
        for wing_y in [-32, 32] {
            assert!(
                still.get(IVec3::new(98, wing_y, 79)).is_some(),
                "intact wall wing at y={wing_y} must remain standing"
            );
        }
    }

    #[test]
    fn chewing_wide_wall_breach_updates_nav_from_blocked() {
        let content = test_content();
        let a762 = ammo_for(&content, "7.62x51");
        let (mut world, shooter) = build_wall_world(&content, "drywall", 1, 80);
        let wall_pos = Vec2::new(3.02, 0.0);
        assert_eq!(
            world.nav.cell(wall_pos),
            crate::nav::Cell::Blocked,
            "intact drywall partition must block nav"
        );
        // Chew a ~1.2 m doorway-wide breach spanning the nav cell + body pad at waist height (z = 0.85 m).
        for i in -8..=20 {
            let y = i as f32 * 0.045;
            fire_round(
                &mut world,
                shooter,
                a762,
                830.0,
                Vec3::new(1.0, y, 0.85),
                Vec3::X,
                100 + (i + 10) as u32,
            );
        }
        assert_ne!(
            world.nav.cell(wall_pos),
            crate::nav::Cell::Blocked,
            "breached drywall partition must update nav from Blocked to vaultable/open"
        );
    }

    #[test]
    fn close_range_buckshot_shreds_drywall_and_wood_walls() {
        let content = test_content();
        let buck = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == "12ga" && a.pellets > 1)
            .expect("12ga buckshot ammo");
        let (mut world, shooter) = build_wall_world(&content, "wood", 2, 80);
        let before = count_wall_voxels(&world);
        let left = Vec3::new(1.5, 0.0, 1.25);
        let right = Vec3::new(4.5, 0.0, 1.25);
        assert!(!crate::sight::clear(&world, (left, right), &[]));
        // Fire a tight close-range buckshot pattern (all pellets) into the wood wall.
        for p in 0..buck.pellets {
            let ang = (p as f32 / buck.pellets as f32) * std::f32::consts::TAU;
            let spread = if p == 0 { 0.0 } else { 0.025 };
            let dir = Vec3::new(1.0, ang.cos() * spread, ang.sin() * spread).normalize();
            world.rounds.push(Round {
                at: Vec3::new(1.2, 0.0, 1.25),
                velocity: dir * 395.0,
                projectile: buck.projectile(),
                by: shooter,
                age_s: 0.0,
                seed: 200 + p,
                tracer: false,
                hurt: Hurt::of(&content, buck, 395.0),
                passed: Vec::new(),
                cracked: false,
            });
        }
        rounds(&mut world);
        crate::matter::damage(&mut world);
        let lost = before - count_wall_voxels(&world);
        assert!(
            lost >= 40,
            "close-range 12ga buckshot blast must shred wood wall cleanly (lost {lost})"
        );
        assert!(
            crate::sight::clear(&world, (left, right), &[]),
            "shotgun blast through wood wall must open real sight::clear LOS"
        );
    }

    #[test]
    fn penetrating_rifle_round_through_brick_throws_secondary_exit_spall() {
        let content = test_content();
        let a762 = ammo_for(&content, "7.62x51");
        let (mut world, shooter) = build_wall_world(&content, "brick", 2, 80);
        fire_round(&mut world, shooter, a762, 830.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 77);
        let spall_count = world
            .rounds
            .iter()
            .filter(|r| r.projectile.shape == crate::content::ballistics::ShapeFamily::Fragment)
            .count();
        assert!(
            spall_count >= 1,
            "high-energy rifle penetration through brick must launch secondary exit spall fragments"
        );
    }

    #[test]
    fn shattering_glazed_window_preserves_solid_lintel_and_doorway_header() {
        use voxphys::matter::Voxel;
        let content = test_content();
        let a556 = ammo_for(&content, "5.56x45");
        let brick_id = content.materials.id("brick").expect("brick");
        let glass_id = content.materials.id("glass").expect("glass");
        let mut still = Object::new(crate::map::VOXEL_M);
        // Build a brick wall along Y at x = 96..=100 (5 voxels = 15.6 cm) with:
        // - glazed window in y = -16..=16: brick sill z=1..=33, glass pane z=34..=65, brick lintel z=66..=80
        // - open doorway in y = 24..=52: empty z=1..=65, brick header z=66..=80
        // - solid brick jambs elsewhere z=1..=80.
        for ix in 96..=100 {
            for iy in -40..=64 {
                let in_window = (-16..=16).contains(&iy);
                let in_door = (24..=52).contains(&iy);
                for iz in 0..=80 {
                    if in_window && (34..=65).contains(&iz) {
                        if (97..=98).contains(&ix) {
                            still.set(IVec3::new(ix, iy, iz), Some(Voxel::new(glass_id, 0)));
                        }
                    } else if in_door && (1..=65).contains(&iz) {
                        continue;
                    } else {
                        still.set(IVec3::new(ix, iy, iz), Some(Voxel::new(brick_id, 0)));
                    }
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let shooter = crate::body::spawn(&mut world, Vec3::new(1.0, 0.0, 0.0), 0.0);

        let count_lintel = |w: &World, y_lo: i32, y_hi: i32| -> usize {
            let s = w.physics.object(Owner::Still).expect("still");
            let mut n = 0;
            for ix in 96..=100 {
                for iy in y_lo..=y_hi {
                    for iz in 66..=80 {
                        if s.get(IVec3::new(ix, iy, iz)).is_some() {
                            n += 1;
                        }
                    }
                }
            }
            n
        };
        let win_lintel_before = count_lintel(&world, -16, 16);
        let door_header_before = count_lintel(&world, 24, 52);

        // 1. Shoot out the glass window pane with a 6-round rifle burst.
        for i in 0..6 {
            let y = -0.25 + (i as f32) * 0.10;
            fire_round(&mut world, shooter, a556, 900.0, Vec3::new(1.0, y, 1.45), Vec3::X, 100 + i);
        }
        assert!(
            !world.glass_patches.is_empty(),
            "shattering glazed window must leave glass patches on the floor"
        );
        assert_eq!(
            count_lintel(&world, -16, 16),
            win_lintel_before,
            "shattering non-load-bearing glass pane must NOT collapse the framed brick lintel above it"
        );

        // 2. Graze the solid brick jamb right next to the open doorway (y = 23 * VOXEL_M).
        let jamb_y = 23.0 * crate::map::VOXEL_M;
        for i in 0..2 {
            fire_round(&mut world, shooter, a556, 900.0, Vec3::new(1.0, jamb_y, 1.25), Vec3::X, 200 + i);
        }
        assert_eq!(
            count_lintel(&world, 24, 52),
            door_header_before,
            "grazing a jamb beside a pre-existing doorway must NOT collapse the doorway header"
        );
    }

    #[test]
    fn ricochet_conserves_energy_on_surface_and_slug_craters_exceed_ap() {
        let content = test_content();
        // 1. Ricochet off thick concrete at 78 deg must conserve energy (struck energy_j < pre-impact E)
        // and must leave the back face of the wall completely intact.
        let a556 = ammo_for(&content, "5.56x45");
        let (mut world, shooter) = build_wall_world(&content, "concrete", 6, 80);
        let angle = 78.0f32.to_radians();
        let dir = Vec3::new(angle.cos(), angle.sin(), 0.0).normalize();
        let muzzle_j = 0.5 * a556.projectile().mass_kg * 900.0 * 900.0;
        fire_round(&mut world, shooter, a556, 900.0, Vec3::new(2.7, -1.0, 1.25), dir, 301);
        let struck_j = world
            .events
            .iter()
            .find_map(|e| match *e {
                Event::Struck { energy_j, .. } => Some(energy_j),
                _ => None,
            })
            .unwrap_or(muzzle_j);
        assert!(
            struck_j < muzzle_j * 0.75,
            "glancing ricochet must conserve kinetic energy in bounced round (lost={struck_j:.1} J of {muzzle_j:.1} J)"
        );
        let back_intact = {
            let s = world.physics.object(Owner::Still).expect("still");
            (-48..=48).all(|y| s.get(IVec3::new(101, y, 40)).is_some())
        };
        assert!(back_intact, "glancing ricochet must only graze entry face, leaving back face untouched");

        // 2. Heavy deformable 12-gauge slug carves a wider brick crater than narrow hardened 5.56 AP.
        let slug = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.calibre_m >= 0.015 && a.pellets == 1)
            .expect("12ga slug ammo");
        let ap556 = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == "5.56x45" && a.jacket.deformability <= 0.1)
            .unwrap_or(a556);
        let (mut w_slug, s1) = build_wall_world(&content, "brick", 5, 80);
        let before_slug = count_wall_voxels(&w_slug);
        fire_round(&mut w_slug, s1, slug, 480.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 401);
        let lost_slug = before_slug - count_wall_voxels(&w_slug);

        let (mut w_ap, s2) = build_wall_world(&content, "brick", 5, 80);
        let before_ap = count_wall_voxels(&w_ap);
        fire_round(&mut w_ap, s2, ap556, 900.0, Vec3::new(1.0, 0.0, 1.25), Vec3::X, 402);
        let lost_ap = before_ap - count_wall_voxels(&w_ap);
        assert!(
            lost_slug > lost_ap,
            "12-gauge deformable slug ({lost_slug} vox) must chew a wider brick crater than narrow 5.56 AP ({lost_ap} vox)"
        );
    }

    #[test]
    fn car_ballistics_penetrate_doors_shatter_glass_and_stop_at_engine_block() {
        let content = test_content();
        let a556 = ammo_for(&content, "5.56x45");
        let a762 = ammo_for(&content, "7.62x51");
        let laid = crate::map::layout::Laid {
            half: glam::Vec2::new(6.0, 6.0),
            props: vec![crate::map::layout::Prop {
                kind: "car".into(),
                at: glam::Vec2::ZERO,
                turn: 0,
            }],
            ..Default::default()
        };
        let mut materials = content.materials.clone();
        let still = crate::map::build::still(&laid, &mut materials, &content).expect("car still");
        let physics = Physics::new(materials, content.surfaces.clone(), (Owner::Still, still));
        let mut world = World::new(content.clone(), physics);
        let shooter = crate::body::spawn(&mut world, Vec3::new(0.0, -4.5, 0.0), 0.0);

        // Helper: fire a round along +Y across the car (y in [-0.88, +0.88]) and check if it exits past y > 1.2 m.
        let fire_across = |w: &mut World, ammo: &AmmoDef, speed: f32, x: f32, z: f32, seed: u32| -> bool {
            w.rounds.clear();
            w.rounds.push(Round {
                at: Vec3::new(x, -2.2, z),
                velocity: Vec3::Y * speed,
                projectile: ammo.projectile(),
                by: shooter,
                age_s: 0.0,
                seed,
                tracer: false,
                hurt: Hurt::of(&content, ammo, speed),
                passed: Vec::new(),
                cracked: false,
            });
            let mut exited = false;
            for _ in 0..8 {
                rounds(w);
                crate::matter::damage(w);
                if w.rounds.iter().any(|r| {
                    r.projectile.shape != crate::content::ballistics::ShapeFamily::Fragment
                        && r.at.y > 1.2
                }) {
                    exited = true;
                    break;
                }
            }
            exited
        };

        // 1. Thin 2 mm sheet-metal car doors (x = 0.0, z = 0.55) are penetrated cleanly by 5.56x45.
        assert!(
            fire_across(&mut world, a556, 900.0, 0.0, 0.55, 501),
            "5.56x45 rifle round must punch cleanly through thin 2 mm car doors"
        );

        // 2. Cabin tempered glass windows (x = 0.0, z = 1.10) shatter into floor glass_patches.
        world.glass_patches.clear();
        assert!(
            fire_across(&mut world, a556, 900.0, 0.0, 1.10, 502),
            "5.56x45 rifle round must punch through cabin glass"
        );
        assert!(
            !world.glass_patches.is_empty(),
            "shooting car cabin glass must scatter glass patches onto the ground"
        );

        // 3. Cast-iron engine block (x = 1.42, z = 0.56) stops 7.62x51 rifle rounds as hard cover.
        assert!(
            !fire_across(&mut world, a762, 830.0, 1.42, 0.56, 503),
            "cast-iron car engine block must stop 7.62x51 rifle round as hard ballistic cover"
        );

        // 4. Rear petrol tank (x = -1.45, z = 0.42) ruptures and detonates with Event::FuelBlast.
        world.events.clear();
        for i in 0..3 {
            fire_across(&mut world, a762, 830.0, -1.45, 0.42, 510 + i);
        }
        assert!(
            world.events.iter().any(|e| matches!(e, Event::FuelBlast { .. })),
            "shooting rear car petrol tank must trigger Event::FuelBlast"
        );
    }
}
