//! The walk (the hands stage's movement): each person on its feet turns
//! toward its aim no faster than a body turns, speeds up or slows toward
//! the pace its intent asks, and moves as far as the still matter lets its
//! torso: a round body kept out of every voxel column with matter between
//! its knees and its head, carried half a voxel at a time and pushed back
//! out of what it meets, so it slides along a wall it meets slant and
//! rounds a corner. A body that is inside the matter all the same (put
//! there) is pushed out toward the nearest free place. Its stride goes on with the
//! ground it covers, a footstep each time a foot comes down. Then the
//! pose stage: its rig and what its hands hold placed for this step.

use std::f32::consts::{PI, TAU};

use glam::{IVec2, IVec3, Vec2};
use seed::num::angle_delta;
use voxphys::Owner;
use voxphys_matter::Object;

use super::{Condition, moves, rig};
use crate::{
    event::Event,
    ids::PersonId,
    intent::{Pace, Stance},
    world::{STEP_S, World},
};

/// How fast a body turns (rad/s).
const TURN_RAD_S: f32 = 10.0;
/// The torso's half breadth the way is kept clear by (m), and the heights
/// over the feet it is kept clear between (m): what is lower is stepped
/// over, a low wall or a table stops it.
const BREADTH_M: f32 = 0.24;
const BAND_M: [f32; 2] = [0.35, 1.65];
/// The engine's brick side (voxels).
const BRICK: i32 = 8;
/// How many times a step's move is pushed back out of what it meets.
const PUSHES: usize = 4;
/// How far round a body inside the matter the way out is looked for (m:
/// near first, then further), and how fast it is pushed out (m/s).
const ESCAPE_M: [f32; 3] = [0.5, 2.0, 6.0];
const ESCAPE_MPS: f32 = 2.0;
/// How fast the hips drop and rise for a stance (m/s), and the share of
/// its pace a body keeps crouched.
const DROP_MPS: f32 = 2.6;
const CROUCHED_PACE: f32 = 0.6;
/// How far the chest turns behind a long gun (rad, the left shoulder
/// forward).
const BLADE_RAD: f32 = 0.35;
/// The share of a vault's rise the knees draw up (the hips rise the rest),
/// and the share of the vault the support hand is on the top for.
const VAULT_TUCK: f32 = 0.65;
const VAULT_HAND: f32 = 0.6;
/// How far an arm reaches down from its shoulder (m), and the deepest a
/// body stoops to take something up (m of the hips).
const STOOP_ARM_M: f32 = 0.6;
const STOOP_M: f32 = 0.55;
/// How far the chest turns the throwing shoulder back as the arm winds up
/// (rad).
const WIND_RAD: f32 = 0.7;

/// The speed (m/s) of a pace.
fn speed(m: &crate::content::people::MoveRule, pace: Pace) -> f32 {
    match pace {
        Pace::Creep => m.creep_mps,
        Pace::Walk => m.walk_mps,
        Pace::Run => m.run_mps,
    }
}

/// Whether a torso standing at `at` (feet on `floor`) meets no still
/// matter.
pub(crate) fn clear(still: &Object, at: Vec2, floor: f32) -> bool {
    Around::torso(still, at, BREADTH_M, floor).free(at)
}

/// Whether `id` stands inside the still matter (on its feet, not in a
/// vault): what the walk never lets happen, counted by `gunfight --sim`.
pub fn in_matter(world: &World, id: PersonId) -> bool {
    let Some(still) = world.physics.object(Owner::Still) else {
        return false;
    };
    world.people.get(id).is_some_and(|p| {
        p.condition() == Condition::Up
            && p.vault.is_none()
            && !clear(still, p.at.truncate(), p.at.z)
    })
}

/// The still matter round a body, a voxel column at a time: whether each
/// column has matter between two heights, read a brick at a time; and the
/// round body of `radius` (m) kept out of it.
pub(crate) struct Around {
    lo: IVec2,
    size: IVec2,
    voxel_m: f32,
    radius: f32,
    columns: Vec<bool>,
}

impl Around {
    /// A torso's: the columns within `reach` (m) of `at` with matter
    /// between the heights a torso stands in (`BAND_M`) over `floor`.
    fn torso(still: &Object, at: Vec2, reach: f32, floor: f32) -> Self {
        Self::read(
            still,
            at,
            reach,
            (floor + BAND_M[0], floor + BAND_M[1]),
            BREADTH_M,
        )
    }

    /// The columns within `reach` (m) of `at` with matter between heights
    /// `low` and `high` (m), for a body of `radius` (m).
    pub(crate) fn read(
        still: &Object,
        at: Vec2,
        reach: f32,
        (low, high): (f32, f32),
        radius: f32,
    ) -> Self {
        const MAX_AROUND_CELLS: usize = 65_536;
        let voxel_m = still.voxel_m();
        let empty = || Self {
            lo: IVec2::ZERO,
            size: IVec2::ZERO,
            voxel_m,
            radius,
            columns: Vec::new(),
        };
        if !(at.is_finite()
            && reach.is_finite()
            && reach >= 0.0
            && low.is_finite()
            && high.is_finite()
            && voxel_m.is_finite()
            && voxel_m > 0.0)
        {
            return empty();
        }
        let lo_f = ((at - reach) / voxel_m).floor();
        let hi_f = ((at + reach) / voxel_m).floor();
        if !(lo_f.is_finite() && hi_f.is_finite()) {
            return empty();
        }
        let lo = lo_f.as_ivec2();
        let hi = hi_f.as_ivec2();
        let sx = i64::from(hi.x) - i64::from(lo.x) + 1;
        let sy = i64::from(hi.y) - i64::from(lo.y) + 1;
        let Some(cells) = usize::try_from(sx)
            .ok()
            .zip(usize::try_from(sy).ok())
            .and_then(|(x, y)| x.checked_mul(y))
            .filter(|&n| n <= MAX_AROUND_CELLS)
        else {
            return empty();
        };
        let size = IVec2::new(sx as i32, sy as i32);
        let mut columns = vec![false; cells];
        let z0 = (low / voxel_m).floor() as i32;
        let z1 = (high / voxel_m).floor() as i32;
        let brick = |v: i32| v.div_euclid(BRICK);
        for bz in brick(z0)..=brick(z1) {
            let (lz0, lz1) = ((z0 - bz * BRICK).max(0), (z1 - bz * BRICK).min(BRICK - 1));
            for by in brick(lo.y)..=brick(hi.y) {
                for bx in brick(lo.x)..=brick(hi.x) {
                    let Some(read) = still.brick_reader(IVec3::new(bx, by, bz)) else {
                        continue;
                    };
                    let full = read.uniform().is_some();
                    for ly in 0..BRICK {
                        for lx in 0..BRICK {
                            let cx =
                                i64::from(bx) * i64::from(BRICK) + i64::from(lx) - i64::from(lo.x);
                            let cy =
                                i64::from(by) * i64::from(BRICK) + i64::from(ly) - i64::from(lo.y);
                            if cx < 0 || cy < 0 || cx >= sx || cy >= sy {
                                continue;
                            }
                            let i = (lx + ly * BRICK) as usize;
                            let met = full
                                || (lz0..=lz1).any(|lz| {
                                    read.get(i + (lz * BRICK * BRICK) as usize).is_some()
                                });
                            if met && let Some(cell) = columns.get_mut((cx + cy * sx) as usize) {
                                *cell = true;
                            }
                        }
                    }
                }
            }
        }
        Self {
            lo,
            size,
            voxel_m,
            radius,
            columns,
        }
    }

    /// Whether column `c` (voxels) has matter in the band; outside what
    /// was read, it has.
    fn met(&self, c: IVec2) -> bool {
        let c = c - self.lo;
        if c.cmplt(IVec2::ZERO).any() || c.cmpge(self.size).any() {
            return true;
        }
        self.columns
            .get((c.x + c.y * self.size.x) as usize)
            .copied()
            .unwrap_or(true)
    }

    /// How the body at `at` meets the matter at worst: how deep (m) and
    /// the way out of it (a unit vector; none when its middle is in a
    /// column).
    fn deepest(&self, at: Vec2) -> Option<(f32, Option<Vec2>)> {
        let v = self.voxel_m;
        let lo = ((at - self.radius) / v).floor().as_ivec2();
        let hi = ((at + self.radius) / v).floor().as_ivec2();
        let mut worst: Option<(f32, Option<Vec2>)> = None;
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                if !self.met(IVec2::new(x, y)) {
                    continue;
                }
                let corner = Vec2::new(x as f32, y as f32) * v;
                let off = at - at.clamp(corner, corner + v);
                let gap = off.length();
                let depth = self.radius - gap;
                if depth > 0.0 && worst.is_none_or(|(d, _)| depth > d) {
                    worst = Some((depth, (gap > 1e-5).then(|| off / gap)));
                }
            }
        }
        worst
    }

    pub(crate) fn free(&self, at: Vec2) -> bool {
        self.deepest(at).is_none()
    }

    /// Where a free torso at `from` going `by` (m) ends: carried a short
    /// way at a time, each time pushed back out along the face or round
    /// the edge it meets, so it slides along walls and rounds corners; a
    /// way too narrow for it, it stays short of.
    fn travel(&self, from: Vec2, by: Vec2) -> Vec2 {
        if !self.columns.contains(&true) {
            return from + by;
        }
        let n = (by.length() / (self.voxel_m * 0.5)).ceil().max(1.0);
        let mut at = from;
        for _ in 0..n as u32 {
            let before = at;
            at += by / n;
            for _ in 0..PUSHES {
                match self.deepest(at) {
                    None => break,
                    Some((depth, Some(out))) => at += out * (depth + 1e-4),
                    Some((_, None)) => at = before,
                }
            }
            if !self.free(at) {
                return before;
            }
        }
        at
    }

    /// The free place nearest `at` within what was read, a voxel's middle
    /// at a time: looked for a ring of voxels at a time outward, until no
    /// ring can hold a nearer one.
    fn nearest_free(&self, at: Vec2) -> Option<Vec2> {
        let v = self.voxel_m;
        let n = (self.size.x.min(self.size.y) / 2) - (self.radius / v).ceil() as i32;
        let base = (at / v).floor().as_ivec2();
        let mut best: Option<(f32, Vec2)> = None;
        for r in 0..=n {
            if best.is_some_and(|(d, _)| d < (r - 1) as f32 * v) {
                break;
            }
            let ring = (-r..=r).flat_map(|i| {
                [
                    IVec2::new(i, -r),
                    IVec2::new(i, r),
                    IVec2::new(-r, i),
                    IVec2::new(r, i),
                ]
            });
            for c in ring.map(|o| base + o).filter(|c| !self.met(*c)) {
                let q = (c.as_vec2() + 0.5) * v;
                let d = q.distance(at);
                if best.is_none_or(|(b, _)| d < b) && self.free(q) {
                    best = Some((d, q));
                }
            }
        }
        best.map(|(_, q)| q)
    }
}

/// Where `p` goes this step at its velocity, kept out of the still matter:
/// sliding along what it meets; inside it (stood where matter came, or
/// put there), pushed out toward the nearest free place.
fn go(p: &mut super::Person, still: &Object) {
    let from = p.at.truncate();
    let step = p.velocity * STEP_S;
    let floor = p.at.z;
    let around = Around::torso(still, from, BREADTH_M + step.length() + 0.1, floor);
    let to = if around.free(from) {
        around.travel(from, step)
    } else {
        let out = ESCAPE_M.iter().find_map(|reach| {
            Around::torso(still, from, BREADTH_M + reach, floor).nearest_free(from)
        });
        out.map_or(from, |q| {
            from + (q - from).clamp_length_max(ESCAPE_MPS * STEP_S)
        })
    };
    p.velocity = (to - from) / STEP_S;
    p.at = to.extend(crate::map::build::footing(still, to, floor));
}

/// Alternate arms, with a long slump between pulls. The clock must keep
/// running even as the body stalls, so distance walked can't drive this.
fn crawl_pull(step: u64) -> f32 {
    let t = step as f32 * STEP_S;
    let arm = (4.1 * t + 0.35 * (2.7 * t).sin()).sin();
    arm * arm.abs().powi(3)
}

/// How far `person`'s aim wanders now (rad: across, up), from who it is,
/// how it stands and how fast it goes.
fn sway(world: &World, id: PersonId, p: &super::Person) -> Vec2 {
    let s = &world.content.people.sway;
    let phase = (id.stirred() % 6283) as f32 / 1000.0;
    let t = world.steps as f32 * STEP_S * s.rate;
    let amp = sway_amp(world, id, p);
    let wave = Vec2::new(
        (t + phase).sin() + 0.5 * (2.3 * t + 1.7 * phase).sin(),
        (0.8 * t + 2.1 * phase).cos() + 0.5 * (1.9 * t + phase).sin(),
    );
    wave * (amp / 1.5)
}

/// How far `p`'s aim wanders at most now (rad).
/// Normalized injury & bleeding severity (0.0 healthy, 1.0 gravely hurt).
fn hurt_share(content: &crate::Content, p: &super::Person) -> f32 {
    let max_hp = content.people.health.hp.max(1.0);
    let hp_loss = (1.0 - p.health.hp / max_hp).clamp(0.0, 1.0);
    let open = p.health.wounds.iter().filter(|w| !w.stopped).count() as f32;
    (hp_loss * 1.15 + open * 0.16).clamp(0.0, 1.0)
}

/// Weight tier of the held weapon (0.0 unarmed/pistol, 0.5 carbine/rifle, 1.0 heavy).
fn weapon_heft(world: &World, id: PersonId) -> f32 {
    use crate::content::items::GunClass;
    let Some(gun) = crate::items::in_hands(&world.items, id) else {
        return 0.0;
    };
    let Some(w) = world.def(gun).and_then(|d| d.weapon()) else {
        return 0.0;
    };
    match w.class {
        GunClass::Pistol | GunClass::Revolver | GunClass::Smg => 0.15,
        GunClass::Carbine | GunClass::Rifle => 0.55,
        GunClass::Battle | GunClass::Dmr | GunClass::Bolt | GunClass::Shotgun | GunClass::Lmg => {
            1.0
        }
    }
}

pub(crate) fn sway_amp(world: &World, id: PersonId, p: &super::Person) -> f32 {
    let s = &world.content.people.sway;
    let mut amp = s.rad * (1.0 + s.per_mps * p.velocity.length());
    if p.intent.stance != Stance::Stand {
        amp *= s.crouched;
    }
    if crate::weapon::held_handgun(world, id) {
        amp *= s.handgun;
    }
    if let Some(gun) = crate::items::in_hands(&world.items, id)
        && let Some(asm) = crate::weapon::assembly(world, gun)
    {
        amp *= asm.sway_factor;
        if asm.has_bipod && p.drop > 0.15 && p.velocity.length() < 0.2 {
            amp *= 0.68;
        }
    }
    let hurt = hurt_share(&world.content, p);
    let winded = (1.0 - p.wind).clamp(0.0, 1.0);
    let tremor = if p.health.crawling(world.content.people.health.down_hp) {
        0.035 + 0.06 * p.velocity.length().min(1.0)
    } else {
        0.0
    };
    amp * (1.0 + 0.45 * hurt + 0.25 * winded) + tremor
        + p.health.arms() * (0.018 + 0.025 * weapon_heft(world, id))
        + p.health.blood_loss() * 0.012
}

/// Weight falls on the left foot in the first half stride, the right in
/// the second. A bad leg buckles at mid-stance; signed toward the good leg.
fn buckle(legs: [f32; 2], stride: f32) -> f32 {
    let [left, right] = legs;
    let phase = stride.sin();
    phase.max(0.0) * left + phase.min(0.0) * right
}

/// The hands stage: every person on its feet walks.
pub fn walk(world: &mut World) {
    let content = world.content.clone();
    let rules = &content.people;
    // What each needs of the whole world, read before any of them moves:
    // the pace its load leaves it, its sway, whether it is kicking.
    let read: Vec<(f32, Vec2, bool)> = world
        .people
        .iter()
        .map(|(id, p)| {
            let doing = crate::tasks::doing(world, id);
            let kicking = doing.is_some_and(|d| d.task == crate::tasks::Task::Kick);
            (
                crate::items::ops::pace(world, id),
                sway(world, id, p),
                kicking,
            )
        })
        .collect();
    let World {
        physics,
        people,
        events,
        nav,
        ..
    } = world;
    let Some(still) = physics.object(Owner::Still) else {
        return;
    };
    for ((id, p), (loaded, sway, kicking)) in people.iter_mut().zip(read) {
        if p.condition() != Condition::Up {
            p.lean = 0.0;
            p.vault = None;
            continue;
        }
        p.sway = sway;
        let crawling = p.health.crawling(rules.health.down_hp);
        let legs = p.health.legs();
        let lame = p.health.lame();
        let want = p.intent.aim - p.at.truncate();
        if want.length_squared() > 1e-4 {
            let turn = if crawling { 2.2 } else { TURN_RAD_S };
            p.facing = rig::toward(p.facing, want.to_angle(), turn * STEP_S);
        }
        if crawling {
            p.lean = 0.0;
            p.vault = None;
        } else {
            moves::lean(p, still);
        }
        if !crawling
            && !lame
            && p.vault.is_none()
            && p.intent.vault
            && let Some(dir) = p
                .intent
                .walk
                .try_normalize()
                .filter(|_| p.intent.walk.length() > 0.3)
        {
            p.vault = moves::begin(p, still, nav, dir);
        }
        if p.vault.is_some() {
            moves::carry(id, p, events);
            continue;
        }
        let (stance, pace) = if crawling {
            (Stance::Prone, Pace::Creep)
        } else if lame && p.intent.pace == Pace::Run {
            (p.intent.stance, Pace::Walk)
        } else {
            (p.intent.stance, p.intent.pace)
        };
        let target = match stance {
            Stance::Stand => 0.0,
            Stance::Crouch => rules.rig.crouch_m,
            Stance::Prone => rules.rig.prone_m,
        };
        p.drop += (target - p.drop).clamp(-DROP_MPS * STEP_S, DROP_MPS * STEP_S);
        // A sprint spends its wind; out of wind, it walks.
        let sprinting = pace == Pace::Run && p.wind > 0.0 && p.velocity.length() > 0.5;
        let exertion = 1.0 + 2.0 * p.health.lungs() + p.health.blood_loss();
        p.wind = if sprinting {
            (p.wind - STEP_S * exertion / rules.moves.sprint_s).max(0.0)
        } else {
            (p.wind + STEP_S / (rules.moves.wind_s * exertion)).min(1.0)
        };
        let pace = match pace {
            Pace::Run if p.wind <= 0.0 => Pace::Walk,
            pace => pace,
        };
        let crouch_share = (p.drop / rules.rig.crouch_m.max(0.01)).clamp(0.0, 1.0);
        let crouched = 1.0 - (1.0 - CROUCHED_PACE) * crouch_share;
        let flinch = if p.health.flinch_s > 0.0 {
            rules.flinch.pace
        } else {
            1.0
        };
        let kick = if kicking { rules.kick.pace } else { 1.0 };
        // A kick's shove carries the body back, fading over its stagger.
        p.shove = p.shove.move_towards(
            Vec2::ZERO,
            rules.kick.shove_mps / rules.kick.stagger_s * STEP_S,
        );
        if !world.external_motion || world.player != Some(id) {
            let mut drive = p.intent.walk.clamp_length_max(1.0);
            if crawling {
                let pull = crawl_pull(world.steps);
                let strength = p.health.hp / rules.health.down_hp.max(0.01);
                // Each elbow hauls the body slightly to its own side.
                drive = (drive + drive.perp() * (0.48 * pull))
                    * (0.025 + pull.abs() * (0.42 + 0.48 * strength));
            } else {
                let dip = buckle(legs, p.stride);
                let load = (1.0 - loaded).clamp(0.0, 1.0)
                    + if sprinting { 0.5 } else { 0.0 };
                let stumble = dip.powi(4) * load;
                drive = drive * (1.0 - 0.55 * dip.abs() - 0.35 * stumble).max(0.15)
                    - drive.perp() * (0.2 * stumble * dip.signum());
            }
            let goal = drive
                * speed(&rules.moves, pace)
                * loaded
                * crouched
                * flinch
                * kick
                + p.shove;
            // Full pace in `accel_s`, from any pace: a run stops as fast as it starts.
            let reach = goal
                .length()
                .max(p.velocity.length())
                .max(rules.moves.walk_mps);
            let accel = if crawling && p.velocity.length() < 0.9 {
                // Struggle to change direction, but brake a pre-collapse sprint normally.
                3.2
            } else {
                reach / rules.moves.accel_s
            };
            p.velocity += (goal - p.velocity).clamp_length_max(accel * STEP_S);
            go(p, still);
        }
        let moved = p.velocity.length() * STEP_S;
        let before = (p.stride / PI).floor();
        if moved > 1e-4 {
            p.stride += PI * moved / rig::step_m(p.velocity.length());
        } else {
            // Standing: the feet come together.
            let rest = (p.stride / PI).round() * PI;
            p.stride += (rest - p.stride).clamp(-0.2, 0.2);
        }
        if (p.stride / PI).floor() > before {
            events.push(Event::Footstep { by: id, at: p.at });
        }
        p.stride = p.stride.rem_euclid(TAU * 64.0);
    }
}

/// The pose stage: every person on its feet posed: its rig, what its hands
/// hold.
pub fn place(world: &mut World) {
    let ids: Vec<_> = world.people.iter().map(|(id, _)| id).collect();
    for id in ids {
        if world.up(id) {
            pose_one(world, id);
        }
    }
}

/// `id`'s rig and held item placed as it stands now.
pub fn pose_one(world: &mut World, id: PersonId) {
    if let Some(pose) = sample(world, id)
        && let Some(p) = world.people.get_mut(id)
    {
        p.rig = pose.rig;
        p.feet = pose.feet;
        p.held = pose.held;
    }
}

pub(crate) struct Pose {
    rig: rig::Rig,
    feet: [f32; 2],
    pub held: Option<super::Held>,
}

/// Evaluate the current animation without advancing it. A click can land
/// before the pose stage publishes this step's new hand and foot frames.
pub(crate) fn sample(world: &World, id: PersonId) -> Option<Pose> {
    let content = &world.content;
    let p = world.people.get(id)?;
    // A hit shows: the body knocked along it, coming back as the flinch ends.
    let knocked = (p.health.flinch_s > 0.0)
        .then(|| {
            p.health
                .push
                .map(|(_, m)| m.with_z(0.0).normalize_or_zero())
        })
        .flatten()
        .map_or(glam::Vec3::ZERO, |way| {
            let flinch = &content.people.flinch;
            way * flinch.show_m * (p.health.flinch_s / flinch.s)
        });
    // The feet step round after the chest as it turns on the spot; the
    // hips face between them.
    let speed = p.velocity.length();
    let r = &content.people.rig;
    let (feet, lift) = rig::turn_feet(r, p.feet, p.facing, speed > 0.3, STEP_S);
    let [l, rt] = feet;
    // Subtle kinetic weight shift on brisk lateral movement when not manually leaning,
    // plus recoil shoulder follow-through and contact/hit bracing.
    let right_dir = Vec2::from_angle(p.facing).perp() * -1.0;
    let bank_lean = if p.lean.abs() < 0.02 && speed > 1.6 {
        (right_dir.dot(p.velocity) * 0.015).clamp(-0.055, 0.055)
    } else {
        0.0
    };
    let shove_speed = p.shove.length();
    let flinch_share = (p.health.flinch_s / content.people.flinch.s.max(0.01)).clamp(0.0, 1.0);
    let brace_share = flinch_share.max((shove_speed / 2.5).clamp(0.0, 1.0));
    let brace_lean = if brace_share > 0.01 {
        let push_dir = if shove_speed > 0.1 {
            p.shove / shove_speed
        } else {
            knocked.truncate().normalize_or_zero()
        };
        (right_dir.dot(push_dir) * 0.07 * brace_share).clamp(-0.07, 0.07)
    } else {
        0.0
    };
    let hurt = hurt_share(content, p);
    let dip = buckle(p.health.legs(), p.stride);
    let limp = ((hurt - 0.20) / 0.80).clamp(0.0, 1.0);
    let moving = (speed / 1.2).clamp(0.0, 1.0);
    let limp_dip = limp * 0.055 + 0.10 * moving * dip.abs();
    let limp_lean = if p.lean.abs() < 0.02 {
        0.09 * moving * dip
    } else {
        0.0
    };
    let heft = weapon_heft(world, id);
    let t_s = world.steps as f32 * STEP_S;
    let phase = (id.stirred() % 6283) as f32 / 1000.0;
    let breath_hz = 0.28 + 0.35 * (1.0 - p.wind).max(hurt);
    let idle_share = (1.0 - moving).clamp(0.0, 1.0);
    let breath_drop = idle_share * (0.008 + 0.012 * heft + 0.014 * hurt)
        * (0.5 + 0.5 * (t_s * TAU * breath_hz + phase).sin());
    let recoil_twist = (p.recoil.side * 0.55 - p.recoil.back * 1.1).clamp(-0.22, 0.22);
    let dims = &content.people.rig;
    let crawl = ((p.drop - dims.crouch_m) / (dims.prone_m - dims.crouch_m).max(0.01))
        .clamp(0.0, 1.0);
    let haul = if p.health.crawling(content.people.health.down_hp) {
        crawl_pull(world.steps) * crawl * p.intent.walk.length().min(1.0)
    } else {
        0.0
    };
    let mut stand = rig::Stand {
        crawl,
        at: p.at + knocked,
        facing: l + angle_delta(l, rt) * 0.5,
        chest: p.facing + recoil_twist + 0.09 * limp - 0.07 * heft + 0.24 * haul,
        speed,
        way: p.velocity.normalize_or_zero().extend(0.0),
        stride: p.stride,
        drop: p.drop + 0.07 * brace_share + limp_dip + breath_drop + 0.025 * heft
            - 0.08 * haul.abs(),
        lean: (p.lean + bank_lean + brace_lean + limp_lean).clamp(-moves::LEAN_M, moves::LEAN_M),
        feet,
        lift,
        left: None,
        right: None,
    };
    // Going over low matter: the hips rise less than the feet, the knees
    // drawn up under them, then compress briefly to absorb the landing.
    let vault = p.vault;
    if let Some(v) = vault {
        stand.drop += (p.at.z - v.floor).max(0.0) * VAULT_TUCK;
        let s = v.share();
        if s > 0.80 {
            let land = ((s - 0.80) / 0.20).clamp(0.0, 1.0);
            stand.drop += 0.12 * (land * PI).sin();
        }
        stand.speed = 0.0;
        stand.way = glam::Vec3::ZERO;
    }
    // Taking something off the floor or a body: a stoop down to it, as low
    // as the hand needs, and back up.
    let reaching = crate::tasks::pose::reaching(world, id);
    if let Some((point, share)) = reaching {
        let low = (r.shoulder_m - STOOP_ARM_M - (point.z - p.at.z)).clamp(0.0, STOOP_M);
        stand.drop = stand.drop.max(low * share);
    }
    // A leg's wound treated crouched down to it.
    if crate::tasks::treat::treating(world, id).is_some_and(|part| {
        matches!(
            part.zone(),
            crate::content::people::Zone::Leg | crate::content::people::Zone::Foot
        )
    }) {
        stand.drop = stand.drop.max(STOOP_M);
    }
    // Winding up to throw: the chest turns the throwing shoulder back.
    if let Some(s) = crate::tasks::pose::winding(world, id) {
        stand.chest -= WIND_RAD * s;
    }
    let mut posed = crate::weapon::hold::pose(world, id, &stand);
    if let Some(pose) = &posed {
        if pose.shouldered {
            stand.chest -= BLADE_RAD;
        }
        stand.left = Some(pose.left);
        stand.right = Some(pose.right);
    }
    if let Some((point, share)) = reaching {
        let (_, [shoulder, _], _) = rig::shoulders(r, &stand);
        let from = stand.left.unwrap_or(shoulder - glam::Vec3::Z * STOOP_ARM_M);
        stand.left = Some(from.lerp(point, share));
    }
    // A door swinging close ahead: the support hand on its leaf.
    if let Some(on) = crate::tasks::pose::door_hand(world, id) {
        stand.left = Some(on);
    }
    // A shove extends both hands together. Carry the held model with the
    // right hand so the contact frame reads even for a tiny item.
    if let Some(d) = crate::tasks::doing(world, id).filter(|d| d.task == crate::tasks::Task::Melee)
    {
        let s = d.progress();
        let c = crate::brawl::CONTACT;
        let out = if s < c {
            (s / c).powi(2)
        } else {
            (1.0 - s) / (1.0 - c)
        };
        let (_, [left, right], chest) = rig::shoulders(r, &stand);
        let extend = |hand: Option<glam::Vec3>, shoulder: glam::Vec3| {
            let rest = hand.unwrap_or(shoulder - glam::Vec3::Z * 0.45);
            rest.lerp(shoulder + chest * glam::Vec3::new(0.65, 0.0, -0.15), out)
        };
        let grip = extend(stand.right, right);
        stand.left = Some(extend(stand.left, left));
        stand.right = Some(grip);
        if let Some(pose) = &mut posed {
            let delta = grip - pose.right;
            pose.held.at.translation += glam::Vec3A::from(delta);
            pose.held.muzzle += delta;
        }
    }
    // An item just thrown: the throwing arm out ahead and coming across
    // and down, then back to what the hands do.
    if let Some(s) = crate::tasks::pose::thrown(world, id) {
        let (_, [_, shoulder], chest) = rig::shoulders(r, &stand);
        let out = shoulder + chest * glam::Vec3::new(0.55, 0.3 * s, 0.15 - 0.45 * s);
        stand.right = Some(stand.right.map_or(out, |hand| out.lerp(hand, s * s)));
    }
    // The support hand on the top as the body goes up over it.
    if let Some(v) = vault.filter(|v| v.share() < VAULT_HAND) {
        stand.left = Some(v.from.lerp(v.to, 0.4).extend(v.floor + v.lift));
    }
    let mut rig = rig::pose(&content.people.rig, &stand);
    // A kick under way: the right leg drawn up, out and back.
    if let Some(ankle) = crate::tasks::pose::kicking(world, id, &stand) {
        rig::kick_leg(&content.people.rig, &stand, &mut rig, ankle);
    }
    Some(Pose {
        rig,
        feet,
        held: posed.map(|pose| pose.held),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::content::Content;

    #[test]
    fn crouch_transition_is_smooth_and_poses_stay_finite_under_kinetic_loads() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let id = crate::body::spawn(&mut world, glam::Vec3::ZERO, 0.0);
        // Sprint then drop into crouch: velocity should decelerate smoothly without NaN or spikes.
        if let Some(p) = world.people.get_mut(id) {
            p.intent.walk = Vec2::X;
            p.intent.pace = Pace::Run;
            p.intent.aim = Vec2::new(5.0, 0.0);
        }
        for _ in 0..30 {
            walk(&mut world);
            place(&mut world);
        }
        let run_speed = world.people.get(id).expect("person").velocity.length();
        assert!(run_speed > 2.5, "reached running speed: {run_speed}");
        if let Some(p) = world.people.get_mut(id) {
            p.intent.stance = Stance::Crouch;
            p.shove = Vec2::new(0.0, 1.5);
            p.recoil.back = 0.04;
        }
        let mut prev_speed = run_speed;
        for _ in 0..20 {
            walk(&mut world);
            place(&mut world);
            let p = world.people.get(id).expect("person");
            assert!(!in_matter(&world, id));
            assert!(p.rig.parts.iter().all(|f| f.translation.is_finite()));
            let s = p.velocity.length();
            assert!(s.is_finite());
            prev_speed = s;
        }
        assert!(prev_speed < run_speed, "crouched pace settled below sprint");
    }

    #[test]
    fn trauma_changes_distinct_physical_limits_at_equal_hp() {
        use super::super::Part;
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let physics = voxphys::Physics::new(
            content.materials.clone(), content.surfaces.clone(),
            (Owner::Still, Object::new(crate::map::VOXEL_M)),
        );
        let mut world = World::new(content, physics);
        let mut runner = |part| {
            let id = crate::body::spawn(&mut world, glam::Vec3::ZERO, 0.0);
            let p = world.people.get_mut(id).unwrap();
            if let Some(part) = part { p.health.injury.hit(part, 30.0, true); }
            p.intent.pace = Pace::Run;
            p.intent.walk = Vec2::X;
            id
        };
        let healthy = runner(None);
        let chest = runner(Some(Part::Torso));
        let arm = runner(Some(Part::ForearmL));
        let leg = runner(Some(Part::ShinL));
        let legs = world.people.get(leg).unwrap().health.legs();
        assert!(buckle(legs, PI * 0.5) > 0.7 && buckle(legs, PI * 1.5).abs() < 0.01);
        for _ in 0..60 { walk(&mut world); }
        let p = |id| world.people.get(id).unwrap();
        assert!(p(leg).at.x < p(healthy).at.x * 0.65);
        assert!(p(chest).wind < p(healthy).wind);
        assert!(sway_amp(&world, arm, p(arm)) > sway_amp(&world, healthy, p(healthy)));
    }

    #[test]
    fn wounded_limp_and_sway_stay_finite_and_readable() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let id = crate::body::spawn(&mut world, glam::Vec3::ZERO, 0.0);
        let healthy_sway = sway_amp(&world, id, world.people.get(id).expect("person"));
        if let Some(p) = world.people.get_mut(id) {
            p.health.hp *= 0.35;
            p.health.wounds.push(crate::body::health::Wound {
                part: crate::body::Part::Torso,
                bleed_hp_s: 0.2,
                stopped: false,
            });
            p.intent.walk = Vec2::X;
            p.intent.aim = Vec2::new(5.0, 0.0);
        }
        let hurt_sway = sway_amp(&world, id, world.people.get(id).expect("person"));
        assert!(
            hurt_sway > healthy_sway * 1.25,
            "wounded survivor has noticeably heavier sway ({hurt_sway:.4} vs {healthy_sway:.4})"
        );
        for _ in 0..25 {
            walk(&mut world);
            place(&mut world);
            let p = world.people.get(id).expect("person");
            assert!(p.rig.parts.iter().all(|f| f.translation.is_finite()));
        }
    }
}
