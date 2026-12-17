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
use voxphys_matter::Hit;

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
    material: voxphys_matter::MaterialId,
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
    round: &Round,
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
    if let Some((person, part, t)) = nearest_person(world, round, (round.at, way, before)) {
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
    let (crater_m, spall_m) = (game.crater_m, game.spall_m);
    let path: f32 = run.voxels.iter().map(|(_, c)| c).sum();
    let normal = if run.normal == Vec3::ZERO {
        -way
    } else {
        run.normal
    };
    let incidence = way.dot(normal).abs().clamp(0.0, 1.0).acos();
    let point = round.at + way * run.t_in;
    let decision = b.decide((energy, incidence), (row, path), &p);
    let kept = match decision {
        Decision::Penetrate { residual_j } => residual_j,
        _ => 0.0,
    };
    let lost = (energy - kept).max(0.0);
    let exit = matches!(decision, Decision::Penetrate { .. }).then(|| round.at + way * run.t_out);
    let share = |c: f32| {
        if path > 0.0 {
            c / path
        } else {
            1.0 / run.voxels.len().max(1) as f32
        }
    };
    let voxels = run.voxels.iter().map(|&(v, c)| (v, share(c))).collect();
    // What it gave the matter of its momentum: off a face, what it no
    // longer carries into it; else what it lost along its way.
    let momentum = match decision {
        Decision::Ricochet { restitution, .. } => {
            normal * (way.dot(normal) * arriving * (1.0 + restitution) * p.mass_kg)
        }
        _ => way * (arriving - (2.0 * kept / p.mass_kg.max(1e-9)).sqrt()) * p.mass_kg,
    };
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
            End::Turned {
                share: run.t_out / length.max(1e-6),
                at,
                velocity: out * speed,
                passed: None,
            }
        }
        Decision::Ricochet {
            restitution,
            friction,
        } => End::Turned {
            share: run.t_in / length.max(1e-6),
            at: point + normal * OFF_M,
            velocity: ricocheted(way * arriving, normal, restitution, friction),
            passed: None,
        },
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
