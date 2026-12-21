//! What rounds leave in the matter (the damage stage). A round that
//! loses energy in a run of matter leaves it in the voxels it crossed,
//! each its share by the matter it crossed there; each voxel keeps what it
//! has taken over every hit, and is knocked out once that passes what
//! knocks it out (its material's `knock_j` for its size and fill). A
//! brittle material breaks out besides: a cone about the channel, a third
//! of its `crater_m` wide where the round came in and all of it where it
//! left (for 100 J, as the cube root of the energy lost), its volume worn
//! out of the voxels about it as their share of what knocks each out. A
//! round pushes a body by the momentum it gave it. No more than
//! `MOST_WORK` of spreading is taken up in a step; the rest wait for the
//! next (a grenade's fragments into the ground, a burst through a hedge). What is knocked out is gone from
//! the engine's matter; what it held up falls away as bodies of their own.

use std::collections::{BTreeMap, HashMap, HashSet};

use glam::{IVec3, Vec2, Vec3};
use rayon::prelude::*;
use voxphys::{Owner, Physics};
use voxphys_matter::BRICK;

use crate::{event::Event, ids::BodyKey, world::World};

/// Energy a round left in one run of one owner's matter.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Deposit {
    pub owner: Owner,
    /// The voxels it crossed (in the owner's object), each with the share
    /// of the run's matter crossed there.
    pub voxels: Vec<(IVec3, f32)>,
    pub energy_j: f32,
    /// Where it came in, and where it left if it went through (the world).
    pub entry: Vec3,
    pub exit: Option<Vec3>,
    /// Its material's crater width (m for 100 J; 0 for a ductile one).
    pub crater_m: f32,
    /// How far (m) the energy spreads about the path in it.
    pub spall_m: f32,
    /// The momentum the round gave this matter (N·s, the world).
    pub momentum: Vec3,
}

/// The strain in the matter: what each voxel has taken that has not
/// knocked it out yet (J), and what this step's rounds left, for the
/// damage stage.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Strain {
    /// By the voxel's share (`share`), each a hashed table: looked up,
    /// never walked for an order the step reads, and the shares taken at
    /// once (`damage`). A frag grenade's fragments into the ground add to
    /// half a million voxels' takes in the step it goes off: in one sorted
    /// map, 65 ms of it.
    taken: Vec<Taken>,
    /// The voxels that have taken `CRACKED` of what knocks them out: what
    /// the screen draws cracked, without reading every voxel ever struck.
    cracked: HashSet<(Owner, [i32; 3]), foldhash::fast::FixedState>,
    /// Subset of `cracked` that have taken `DEEP_CRACKED` strain or border a
    /// wall breach: drawn two palette steps darker for clear overhead readability.
    #[serde(default)]
    deep_cracked: HashSet<(Owner, [i32; 3]), foldhash::fast::FixedState>,
    version: u64,
    pub pending: Vec<Deposit>,
}

/// The share of what knocks a voxel out it has taken past which it is
/// cracked.
const CRACKED: f32 = 0.20;
/// The share past which a voxel is deeply fractured (drawn two steps darker).
const DEEP_CRACKED: f32 = 0.60;

/// One share of the voxels' takes (`Strain::taken`).
type Taken = HashMap<(Owner, [i32; 3]), f32, foldhash::fast::FixedState>;

/// How many shares the voxels' takes are kept in (`Strain::taken`).
const SHARES: usize = 64;

/// Voxel `v`'s share (`Strain::taken`): its place mixed, its top bits.
fn share_of(v: IVec3) -> usize {
    let h = (v.x as u32).wrapping_mul(0x9e37_79b1)
        ^ (v.y as u32).wrapping_mul(0x85eb_ca77)
        ^ (v.z as u32).wrapping_mul(0xc2b2_ae3d);
    (h.wrapping_mul(0x27d4_eb2f) >> 26) as usize
}
const _: () = assert!(SHARES == 1 << (32 - 26));

impl Strain {
    /// Monotonic counter bumped whenever the set of cracked voxels changes.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Each voxel that has taken enough to be drawn cracked, not enough to
    /// be knocked out: its owner and the voxel (in the owner's object);
    /// in no order.
    pub fn cracked(&self) -> impl Iterator<Item = (Owner, IVec3)> + '_ {
        self.cracked.iter().map(|&(o, v)| (o, IVec3::from_array(v)))
    }

    /// Each cracked voxel with its severity level (`1` = hairline crack,
    /// `2` = deep fracture / breach lip).
    pub fn cracked_levels(&self) -> impl Iterator<Item = (Owner, IVec3, u8)> + '_ {
        self.cracked.iter().map(|&(o, v)| {
            let level = if self.deep_cracked.contains(&(o, v)) { 2 } else { 1 };
            (o, IVec3::from_array(v), level)
        })
    }

    fn mark_crack(&mut self, owner: Owner, v: IVec3, deep: bool) {
        let key = (owner, v.to_array());
        let mut changed = self.cracked.insert(key);
        if deep && self.deep_cracked.insert(key) {
            changed = true;
        }
        if changed {
            self.version = self.version.wrapping_add(1);
        }
    }

    /// Every share, made the first time.
    fn shares_mut(&mut self) -> &mut [Taken] {
        if self.taken.len() < SHARES {
            self.taken.resize_with(SHARES, Taken::default);
        }
        &mut self.taken
    }

    /// What voxel `v` of `owner`'s matter has taken (J).
    fn take(&mut self, owner: Owner, v: IVec3) -> Option<&mut f32> {
        let share = self.shares_mut().get_mut(share_of(v))?;
        Some(share.entry((owner, v.to_array())).or_insert(0.0))
    }

    /// What voxel `v` of `owner`'s matter has taken (J), let go of: its
    /// matter leaves (armour taken off) and takes it along.
    pub fn lift(&mut self, owner: Owner, v: IVec3) -> f32 {
        let removed_light = self.cracked.remove(&(owner, v.to_array()));
        let removed_deep = self.deep_cracked.remove(&(owner, v.to_array()));
        if removed_light || removed_deep {
            self.version = self.version.wrapping_add(1);
        }
        let share = self.shares_mut().get_mut(share_of(v));
        share
            .and_then(|s| s.remove(&(owner, v.to_array())))
            .unwrap_or(0.0)
    }

    /// Voxel `v` of `owner`'s matter holding `joules` it took before it
    /// came there (armour put on).
    pub fn set(&mut self, owner: Owner, v: IVec3, joules: f32) {
        if let Some(t) = self.take(owner, v) {
            *t = joules;
        }
    }
}

/// The furthest voxel reach a single damage or kick cube may walk (1.0 m
/// at 32 voxels/m), capping work even for direct callers or extreme energy.
const MAX_CUBE: i32 = 32;

/// Convert a radius in metres into a bounded non-negative voxel extent.
fn reach_voxels(metres: f32, voxel_m: f32, round_up: bool) -> i32 {
    if !(metres.is_finite() && metres >= 0.0 && voxel_m.is_finite() && voxel_m > 0.0) {
        return 0;
    }
    let ratio = metres / voxel_m;
    let steps = if round_up {
        ratio.ceil()
    } else {
        ratio.floor()
    };
    if !steps.is_finite() {
        return MAX_CUBE;
    }
    (steps as i32).clamp(0, MAX_CUBE)
}

/// Checked voxel translation: returns `None` if any axis would overflow `i32`.
fn shift(v: IVec3, o: IVec3) -> Option<IVec3> {
    Some(IVec3::new(
        v.x.checked_add(o.x)?,
        v.y.checked_add(o.y)?,
        v.z.checked_add(o.z)?,
    ))
}

/// The voxels of `owner`'s object whose middles are within `radius` (m)
/// of `at` (the world).
pub(crate) fn within(
    physics: &Physics<BodyKey>,
    owner: Owner,
    at: Vec3,
    radius: f32,
) -> Vec<IVec3> {
    if !(at.is_finite() && radius.is_finite() && radius >= 0.0) {
        return Vec::new();
    }
    let scene = physics.scene();
    let (Some(object), Some(pose)) = (scene.object(owner), scene.pose(owner)) else {
        return Vec::new();
    };
    let local = pose.to_local(at);
    let centre = object.voxel_at(local);
    let n = reach_voxels(radius, object.voxel_m(), true);
    cube(n)
        .filter_map(|o| shift(centre, o))
        .filter(|&v| object.get(v).is_some() && object.centre_of(v).distance(local) <= radius)
        .collect()
}

/// Every step within `n` voxels each way of a voxel, itself among them: x
/// fastest, then y, then z. Negative extents are empty (without negating
/// `i32::MIN`); extents above `MAX_CUBE` are clamped.
fn cube(n: i32) -> impl Iterator<Item = IVec3> {
    let (lo, hi) = if n < 0 {
        (1, 0)
    } else {
        let bound = n.min(MAX_CUBE);
        (-bound, bound)
    };
    (lo..=hi)
        .flat_map(move |z| (lo..=hi).flat_map(move |y| (lo..=hi).map(move |x| IVec3::new(x, y, z))))
}

/// What knocks a voxel `voxel_m` a side of material `id` out (J).
fn knocks(physics: &Physics<BodyKey>, id: voxphys_matter::MaterialId, voxel_m: f32) -> f32 {
    physics
        .materials()
        .get(id)
        .map_or(0.0, |m| m.knock_j * m.fill * (voxel_m * 32.0).powi(3))
}

/// The most spreading the deposits taken up in a step may ask (`work`),
/// the rest carried to the next, a deposit at least: a grenade's
/// fragments, or a burst through a hedge (1 500 voxels crossed, each
/// spread over 343 about it: 4 ms of six cores), spread out over steps.
const MOST_WORK: usize = 100_000;

/// What deposit `d` asks of the damage stage: each voxel it crossed
/// spread over those within its `spall_m` (`spread`).
fn work(physics: &Physics<BodyKey>, d: &Deposit) -> usize {
    let voxel_m = physics
        .object(d.owner)
        .map_or(crate::map::VOXEL_M, |o| o.voxel_m());
    let n = reach_voxels(d.spall_m, voxel_m, false) as usize;
    d.voxels
        .len()
        .max(1)
        .saturating_mul(n.saturating_mul(2).saturating_add(1).saturating_pow(3))
}

/// The damage stage: what this step's rounds left knocks voxels out, at
/// most `MOST_WORK`'s worth (the rest carried over, in order). A round
/// pushes the body it strikes by the momentum it gave it.
pub fn damage(world: &mut World) {
    if world.strain.pending.is_empty() {
        return;
    }
    let mut pending = std::mem::take(&mut world.strain.pending);
    let mut asked = 0usize;
    let taken = pending
        .iter()
        .take_while(|d| {
            let first = asked == 0;
            asked = asked.saturating_add(work(&world.physics, d));
            first || asked <= MOST_WORK
        })
        .count();
    let later = pending.split_off(taken);
    world.strain.pending = later;
    let loads = pending;
    for d in &loads {
        if let Owner::Body(body) = d.owner {
            world.physics.impulse(body, d.momentum, d.entry);
        }
    }
    let mut gone: BTreeMap<Owner, Vec<IVec3>> = BTreeMap::new();
    // What each deposit adds to each voxel's take, worked out for all at
    // once: each reads only the matter, as it is before any of them takes.
    // (A frag grenade's 400 fragments into the ground each spread over
    // thousands of voxels: one at a time, 280 ms.)
    let physics = &world.physics;
    let shared: Vec<Option<Shares>> = loads.par_iter().map(|d| shares(physics, d)).collect();
    // Then taken, share by share of the voxels at once: each voxel's
    // takes added in the deposits' order, as one by one.
    let owners: Vec<Owner> = loads.iter().map(|d| d.owner).collect();
    let found = world
        .strain
        .shares_mut()
        .par_iter_mut()
        .enumerate()
        .map(|(s, taken)| {
            let (mut found, mut cracks, mut deep) = (Vec::new(), Vec::new(), Vec::new());
            for (i, (sh, owner)) in shared.iter().zip(&owners).enumerate() {
                let Some(sh) = sh else { continue };
                let from = sh.from.get(s).copied().unwrap_or(0);
                let to = sh.from.get(s + 1).copied().unwrap_or(from);
                for &(v, adds, need) in sh.adds.get(from..to).unwrap_or(&[]) {
                    let t = taken.entry((*owner, v.to_array())).or_insert(0.0);
                    *t += adds;
                    if *t >= need {
                        found.push((i, v));
                    } else if !(*owner == Owner::Still && v.z < 0) {
                        // Sub-ground still voxels (z < 0) are never drawn by Marks; skipping them
                        // prevents grenades/floor hits from bloating the crack set.
                        if *t >= need * DEEP_CRACKED {
                            cracks.push((*owner, v.to_array()));
                            deep.push((*owner, v.to_array()));
                        } else if *t >= need * CRACKED {
                            cracks.push((*owner, v.to_array()));
                        }
                    }
                }
            }
            (found, cracks, deep)
        })
        .collect::<Vec<_>>();
    let mut knocked: Vec<Vec<IVec3>> = vec![Vec::new(); loads.len()];
    let mut still_cracked_seeds: Vec<IVec3> = Vec::new();
    for (share, cracks, deep) in found {
        if !cracks.is_empty() {
            let before_c = world.strain.cracked.len();
            let before_d = world.strain.deep_cracked.len();
            for &(o, raw) in &cracks {
                if o == Owner::Still && raw[2] >= 10 && still_cracked_seeds.len() < 96 {
                    let v = IVec3::from_array(raw);
                    let non_structural = world
                        .physics
                        .object(Owner::Still)
                        .and_then(|obj| obj.get(v))
                        .is_some_and(|vox| {
                            matches!(
                                crate::event::break_kind(world, vox.material),
                                crate::event::BreakKind::Glass | crate::event::BreakKind::Soft
                            )
                        });
                    if !non_structural {
                        still_cracked_seeds.push(v);
                    }
                }
            }
            world.strain.cracked.extend(cracks);
            world.strain.deep_cracked.extend(deep);
            if world.strain.cracked.len() != before_c || world.strain.deep_cracked.len() != before_d {
                world.strain.version = world.strain.version.wrapping_add(1);
            }
        }
        for (i, v) in share {
            if let Some(k) = knocked.get_mut(i) {
                k.push(v);
            }
        }
    }
    // Summarize per-deposit breaks while the voxels still exist in `physics`,
    // so material and local centroids stay accurate even when two distant
    // windows on `Owner::Still` shatter in the same tick.
    const COALESCE_M2: f32 = 0.5 * 0.5;
    const MOST_BREAK_EVENTS: usize = 16;
    struct BreakSummary {
        owner: Owner,
        at: Vec3,
        material: voxphys_matter::MaterialId,
        voxels: u32,
        impulse: Vec3,
    }
    let mut claimed: HashSet<(Owner, [i32; 3]), foldhash::fast::FixedState> = HashSet::default();
    let mut breaks: Vec<BreakSummary> = Vec::new();
    {
        let scene = world.physics.scene();
        for (d, mut knocked) in loads.into_iter().zip(knocked) {
            if knocked.is_empty() {
                continue;
            }
            knocked.sort_unstable_by_key(|v| v.to_array());
            knocked.dedup();
            knocked.retain(|v| claimed.insert((d.owner, v.to_array())));
            if knocked.is_empty() {
                continue;
            }
            let count = u32::try_from(knocked.len()).unwrap_or(u32::MAX);
            let (at, material) = if let (Some(object), Some(pose)) =
                (scene.object(d.owner), scene.pose(d.owner))
            {
                let mut sum = Vec3::ZERO;
                let mut mats: Vec<(voxphys_matter::MaterialId, u32)> = Vec::new();
                for &v in &knocked {
                    sum += pose.at + pose.rot * object.centre_of(v);
                    if let Some(vox) = object.get(v) {
                        if let Some((_, n)) = mats.iter_mut().find(|(m, _)| *m == vox.material) {
                            *n += 1;
                        } else {
                            mats.push((vox.material, 1));
                        }
                    }
                }
                let mat = mats
                    .into_iter()
                    .max_by_key(|&(_, n)| n)
                    .map_or(voxphys_matter::MaterialId(0), |(m, _)| m);
                let center = sum / knocked.len() as f32;
                // Bias penetrating break bursts toward the exit face so exit spall flies out the back.
                let pos = d.exit.map_or(center, |e| center.lerp(e, 0.65));
                (pos, mat)
            } else {
                (d.exit.unwrap_or(d.entry), voxphys_matter::MaterialId(0))
            };
            if let Some(existing) = breaks.iter_mut().find(|b| {
                b.owner == d.owner
                    && b.material == material
                    && b.at.distance_squared(at) <= COALESCE_M2
            }) {
                let total = existing.voxels.saturating_add(count);
                let w = count as f32 / total.max(1) as f32;
                existing.at = existing.at.lerp(at, w);
                existing.voxels = total;
                existing.impulse += d.momentum;
            } else {
                breaks.push(BreakSummary {
                    owner: d.owner,
                    at,
                    material,
                    voxels: count,
                    impulse: d.momentum,
                });
            }
            gone.entry(d.owner).or_default().extend(knocked);
        }
    }
    let mut still_bounds: Option<(Vec2, Vec2)> = None;
    // Bound the number of columns, not the number of voxels. A blast can
    // cut hundreds away at waist height before it reaches the upper lip.
    let mut columns = BreachedColumns::new();
    for (owner, voxels) in gone {
        for v in &voxels {
            world.strain.lift(owner, *v);
        }
        if owner == Owner::Still
            && let Some(object) = world.physics.object(owner)
        {
            for &v in &voxels {
                let key = (v.x, v.y);
                if v.z >= 8 && (columns.len() < 96 || columns.contains_key(&key)) {
                    // Non-load-bearing glass panes and soft cover (hedges, upholstery) must never
                    // trigger structural overhang collapse on framed lintels above them.
                    let non_structural = object.get(v).is_some_and(|vox| {
                        matches!(
                            crate::event::break_kind(world, vox.material),
                            crate::event::BreakKind::Glass | crate::event::BreakKind::Soft
                        )
                    });
                    if !non_structural {
                        let (lo, hi) = columns.entry(key).or_insert((v.z, v.z));
                        *lo = (*lo).min(v.z);
                        *hi = (*hi).max(v.z);
                    }
                }
            }
            let (lo, hi) =
                voxels
                    .iter()
                    .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), v| {
                        let c = object.centre_of(*v).truncate();
                        (lo.min(c), hi.max(c))
                    });
            let half = object.voxel_m() * 0.5;
            let (a, b) = (lo - half, hi + half);
            world.changes.log(a, b);
            still_bounds = Some(match still_bounds {
                Some((p0, p1)) => (p0.min(a), p1.max(b)),
                None => (a, b),
            });
        }
        let spawned = world.physics.knock(owner, &voxels, Owner::Body);
        world.track_debris(spawned);
    }
    if (!still_cracked_seeds.is_empty() || !columns.is_empty())
        && let Some(collapse) = propagate_wall_damage(world, &still_cracked_seeds, &columns)
    {
        let (lo, hi) = collapse.bounds;
        still_bounds = Some(match still_bounds {
            Some((p0, p1)) => (p0.min(lo), p1.max(hi)),
            None => (lo, hi),
        });
        if collapse.voxels >= 12 {
            breaks.push(BreakSummary {
                owner: Owner::Still,
                at: collapse.at,
                material: collapse.material,
                voxels: collapse.voxels,
                impulse: Vec3::new(0.0, 0.0, -3.5),
            });
        }
    }
    if let Some((lo, hi)) = still_bounds {
        release_broken_fixtures(world, lo, hi);
    }
    crate::doors::check_damaged(world);
    if breaks.len() > MOST_BREAK_EVENTS {
        breaks.sort_by_key(|a| std::cmp::Reverse(a.voxels));
        let overflow = breaks.split_off(MOST_BREAK_EVENTS);
        for extra in overflow {
            let idx = breaks
                .iter()
                .enumerate()
                .filter(|(_, b)| b.material == extra.material)
                .min_by(|(_, a), (_, b)| {
                    a.at.distance_squared(extra.at)
                        .total_cmp(&b.at.distance_squared(extra.at))
                })
                .map(|(i, _)| i)
                .unwrap_or(breaks.len() - 1);
            if let Some(dst) = breaks.get_mut(idx) {
                dst.voxels = dst.voxels.saturating_add(extra.voxels);
            }
        }
    }
    let diesel = world.content.materials.id("diesel");
    let petrol = world.content.materials.id("petrol");
    let is_fuel = |m: voxphys_matter::MaterialId| Some(m) == diesel || Some(m) == petrol;
    let mut fuel_ignitions: Vec<Vec3> = Vec::new();
    for b in breaks {
        let kind = crate::event::break_kind(world, b.material);
        if kind == crate::event::BreakKind::Glass {
            world.add_glass_patch(b.at.truncate());
        } else if b.voxels >= 3 {
            let is_brick = world
                .physics
                .materials()
                .get(b.material)
                .is_some_and(|m| m.name == "brick");
            let rubble_kind = match kind {
                crate::event::BreakKind::Masonry if is_brick => Some(3u8),
                crate::event::BreakKind::Masonry => Some(0u8),
                crate::event::BreakKind::Plaster => Some(1u8),
                crate::event::BreakKind::Wood => Some(2u8),
                _ => None,
            };
            if let Some(rk) = rubble_kind {
                let push = b.impulse.truncate().normalize_or_zero() * 0.24;
                world.add_rubble_mark(b.at.truncate() + push, rk);
            }
        }
        if is_fuel(b.material)
            && b.voxels >= 6
            && fuel_ignitions
                .iter()
                .all(|prev| prev.distance_squared(b.at) > 1.0)
        {
            fuel_ignitions.push(b.at);
        }
        world.events.push(Event::Broke {
            at: b.at,
            material: b.material,
            voxels: b.voxels,
            impulse: b.impulse,
        });
    }
    for at in fuel_ignitions {
        consume_fuel_cluster(world, at, 0.68, diesel, petrol);
        crate::weapon::throw::fuel_blast(world, at, 3.6);
    }
}

/// Propagates overhead-visible rim stress cracks above damaged wall columns
/// and performs bounded structural overhang fracture when gunfire or blasts
/// open a full-thickness through-breach wider than the wall's bending span.
///
/// Authoritative: knocked overhang voxels are removed from `Owner::Still` via
/// `physics.knock` and logged to `world.changes`, keeping `StillMap`,
/// `sight::looker`, `pixel.wesl`, and `world.nav` strictly identical.
struct OverhangCollapse {
    bounds: (Vec2, Vec2),
    at: Vec3,
    material: voxphys_matter::MaterialId,
    voxels: u32,
}

/// Wall column (x, y) to lowest and highest voxel knocked out this step.
type BreachedColumns = BTreeMap<(i32, i32), (i32, i32)>;

fn propagate_wall_damage(
    world: &mut World,
    cracked_seeds: &[IVec3],
    cols: &BreachedColumns,
) -> Option<OverhangCollapse> {
    const MAX_WALL_Z: i32 = 96;
    const MAX_THICK: i32 = 10;
    const MAX_OVERHANG_VOXELS: usize = 960;

    // 1. Collect unique (x, y) columns that cracked or lost voxels.
    let mut rim_marks: Vec<(IVec3, bool)> = Vec::new();
    let mut overhang: Vec<IVec3> = Vec::new();
    let mut breach_lips: Vec<IVec3> = Vec::new();
    {
        let still = world.physics.object(Owner::Still)?;
        let materials = world.physics.materials();

        // Helper: find top intact voxel z_top (with open air above) in column (x, y) starting at z0.
        let find_wall_top = |x: i32, y: i32, z0: i32| -> Option<i32> {
            let mut top = None;
            for z in z0.max(0)..=MAX_WALL_Z {
                if still.get(IVec3::new(x, y, z)).is_some() {
                    top = Some(z);
                } else if top.is_some() {
                    break;
                }
            }
            top.filter(|&zt| zt >= 20 && still.get(IVec3::new(x, y, zt + 1)).is_none())
        };

        // Propagate visual rim stress cracks up to the overhead-visible wall cap.
        let mut seen_rim: HashSet<(i32, i32), foldhash::fast::FixedState> = HashSet::default();
        // A cap drops away on collapse, taking its strain with it. Keep
        // evidence of the cut on the surviving lower lip too, so the next
        // impact can extend this breach without counting unbroken doorways.
        let lower_lip = |x, y, z: i32| {
            ((z - 8).max(0)..z).rev().map(|k| IVec3::new(x, y, k))
                .find(|&p| still.get(p).is_some())
        };
        for (&(x, y), &(low, high)) in cols {
            if let Some(lip) = lower_lip(x, y, low) {
                rim_marks.push((lip, true));
            }
            seen_rim.insert((x, y));
            let v = IVec3::new(x, y, high);
            if let Some(zt) = find_wall_top(v.x, v.y, v.z) {
                rim_marks.push((IVec3::new(v.x, v.y, zt), true));
                rim_marks.push((IVec3::new(v.x, v.y, zt - 1), true));
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let n = IVec3::new(v.x + dx, v.y + dy, zt);
                    // Only propagate rim cracks into adjacent solid wall shoulders (not across open doorways/windows).
                    if still.get(n).is_some()
                        && still.get(IVec3::new(v.x + dx, v.y + dy, v.z)).is_some()
                    {
                        rim_marks.push((n, false));
                    }
                }
            }
        }
        for &v in cracked_seeds {
            if seen_rim.len() >= 140 {
                break;
            }
            if !seen_rim.insert((v.x, v.y)) {
                continue;
            }
            if let Some(zt) = find_wall_top(v.x, v.y, v.z) {
                rim_marks.push((IVec3::new(v.x, v.y, zt), false));
            }
        }

        // Spend the bounded collapse budget at the largest ruptures first,
        // not on the western or southern edge of a wide blast.
        let mut ruptures: Vec<_> = cols.iter().collect();
        ruptures.sort_by_key(|(_, (lo, hi))| lo - hi);
        let mut queued: HashSet<[i32; 3], foldhash::fast::FixedState> = HashSet::default();

        for (&(cx, cy), &(z_lo, z_hi)) in ruptures {
            if overhang.len() >= MAX_OVERHANG_VOXELS {
                break;
            }
            // Find first solid overhang voxel above the knocked hole.
            let Some(z_above) = ((z_hi + 1)..=(z_hi + 6).min(MAX_WALL_Z))
                .find(|&z| still.get(IVec3::new(cx, cy, z)).is_some())
            else {
                continue;
            };
            // Find the top of this contiguous overhang.
            let mut z_top = z_above;
            while z_top < MAX_WALL_Z && still.get(IVec3::new(cx, cy, z_top + 1)).is_some() {
                z_top += 1;
            }
            if z_top < z_above + 2 {
                continue;
            }
            let Some(over_vox) = still.get(IVec3::new(cx, cy, z_above)) else {
                continue;
            };
            let Some(mat) = materials.get(over_vox.material) else {
                continue;
            };
            // Glass panes, soft cover, and heavy ductile steel/armour hold without brittle overhang collapse.
            if matches!(
                crate::event::break_kind(world, over_vox.material),
                crate::event::BreakKind::Glass | crate::event::BreakKind::Soft
            ) || (mat.crush_mpa >= 200.0 && mat.bend_mpa <= 0.0)
            {
                continue;
            }

            // Determine wall cross-section axis (thin axis) at z_above.
            // Try Y-thin (wall runs along X) and X-thin (wall runs along Y), picking thinner.
            let measure_span = |dx: i32, dy: i32| -> Option<(i32, i32)> {
                let mut lo = 0i32;
                while lo > -MAX_THICK
                    && still
                        .get(IVec3::new(cx + (lo - 1) * dx, cy + (lo - 1) * dy, z_above))
                        .is_some()
                {
                    lo -= 1;
                }
                let mut hi = 0i32;
                while hi < MAX_THICK
                    && still
                        .get(IVec3::new(cx + (hi + 1) * dx, cy + (hi + 1) * dy, z_above))
                        .is_some()
                {
                    hi += 1;
                }
                let thick = hi - lo + 1;
                (thick <= MAX_THICK).then_some((lo, hi))
            };
            let y_thin = measure_span(0, 1);
            let x_thin = measure_span(1, 0);
            let Some((thin_dir, tan_dir, t_lo, t_hi)) = (match (y_thin, x_thin) {
                (Some((ylo, yhi)), Some((xlo, xhi))) => {
                    if (yhi - ylo) <= (xhi - xlo) {
                        Some(((0i32, 1i32), (1i32, 0i32), ylo, yhi))
                    } else {
                        Some(((1i32, 0i32), (0i32, 1i32), xlo, xhi))
                    }
                }
                (Some((ylo, yhi)), None) => Some(((0, 1), (1, 0), ylo, yhi)),
                (None, Some((xlo, xhi))) => Some(((1, 0), (0, 1), xlo, xhi)),
                (None, None) => None,
            }) else {
                continue;
            };
            let thick = t_hi - t_lo + 1;
            let z_mid = (z_lo + z_hi) / 2;

            // The roof of a jagged hole is not level. Use each column's
            // own gap for both the through-test and the collapse below.
            let gap_at = |x, y| {
                [z_mid, z_mid + 1, z_mid - 1].into_iter()
                    .find(|&z| z >= 0 && still.get(IVec3::new(x, y, z)).is_none())
            };
            // True when column shifted `s` along wall tangent has a full-thickness
            // through-hole across [t_lo..=t_hi] near z_mid AND was actually breached
            // (present in `cols` or carrying prior rim/wall strain) rather than being
            // a pre-existing doorway or framed window opening.
            let is_through = |s: i32| -> bool {
                let bx = cx + s * tan_dir.0;
                let by = cy + s * tan_dir.1;
                let damaged_col = s == 0
                    || (t_lo..=t_hi).any(|t| {
                        let vx = bx + t * thin_dir.0;
                        let vy = by + t * thin_dir.1;
                        cols.contains_key(&(vx, vy))
                            || gap_at(vx, vy).and_then(|z| lower_lip(vx, vy, z))
                                .is_some_and(|lip| world.strain.deep_cracked.contains(&(Owner::Still, lip.to_array())))
                            || world.strain.cracked.contains(&(Owner::Still, [vx, vy, z_top]))
                            || world
                                .strain
                                .cracked
                                .contains(&(Owner::Still, [vx, vy, z_top - 1]))
                    });
                damaged_col
                    && (t_lo..=t_hi).all(|t| {
                        let vx = bx + t * thin_dir.0;
                        let vy = by + t * thin_dir.1;
                        gap_at(vx, vy).is_some()
                    })
            };
            if !is_through(0) {
                continue;
            }

            // A tall puncture can still bridge sideways. Require a continuous
            // unsupported span, not the height or energy of one impact.
            // At 32 voxels/m: 37.5 cm of sheet up to 75 cm of concrete.
            let min_span = if thick <= 2 {
                12
            } else if mat.bend_mpa > 0.0 && mat.bend_mpa <= 0.6 {
                16
            } else if mat.bend_mpa > 0.0 && mat.bend_mpa <= 1.2 {
                20
            } else {
                24
            };
            // The latest round can land at either end of an existing gap.
            let mut s_lo = 0i32;
            while s_lo > 1 - min_span && is_through(s_lo - 1) {
                s_lo -= 1;
            }
            let mut s_hi = 0i32;
            while s_hi < min_span - 1 && is_through(s_hi + 1) {
                s_hi += 1;
            }
            let breach_span = s_hi - s_lo + 1;
            if breach_span < min_span {
                continue;
            }

            // Drop unsupported overhanging wall voxels directly above the contiguous
            // through-breach `[s_lo..=s_hi]` column-by-column across full thickness
            // so capping never leaves a thin sheet behind on the back face.
            for s in s_lo..=s_hi {
                for t in t_lo..=t_hi {
                    let vx = cx + s * tan_dir.0 + t * thin_dir.0;
                    let vy = cy + s * tan_dir.1 + t * thin_dir.1;
                    let Some(gap) = gap_at(vx, vy) else { continue };
                    for z in gap + 1..=z_top {
                        let p = IVec3::new(vx, vy, z);
                        if still.get(p).is_some()
                            && overhang.len() < MAX_OVERHANG_VOXELS
                            && queued.insert(p.to_array())
                        {
                            overhang.push(p);
                        }
                    }
                }
            }
            // Natural jagged V-flare stepping on the immediate upper breach lips
            // plus dark deep-cracked fracture teeth along the surviving edges.
            let span_h = (z_top - z_above).max(1);
            for (side_idx, side) in [s_lo - 1, s_hi + 1].into_iter().enumerate() {
                let h = ((cx.wrapping_mul(73_856_093) ^ cy.wrapping_mul(19_349_663)) as u32)
                    .wrapping_add(side_idx as u32 * 0x9e37_79b9);
                let notch_depth = (3 + (h % 7) as i32).min(span_h / 2).max(2);
                let z_lip = (z_top - notch_depth).max(z_above);
                for t in t_lo..=t_hi {
                    let lx = cx + side * tan_dir.0 + t * thin_dir.0;
                    let ly = cy + side * tan_dir.1 + t * thin_dir.1;
                    for z in (z_lip + 1)..=z_top {
                        let p = IVec3::new(lx, ly, z);
                        if still.get(p).is_some()
                            && overhang.len() < MAX_OVERHANG_VOXELS
                            && queued.insert(p.to_array())
                        {
                            overhang.push(p);
                        }
                    }
                    for dz in 0..=2 {
                        let tooth = IVec3::new(lx, ly, z_lip - dz);
                        if tooth.z >= 0 && still.get(tooth).is_some() {
                            breach_lips.push(tooth);
                        }
                    }
                    // Also mark the outer shoulder top voxel one step past the notch.
                    let outer = side + if side < 0 { -1 } else { 1 };
                    let ox = cx + outer * tan_dir.0 + t * thin_dir.0;
                    let oy = cy + outer * tan_dir.1 + t * thin_dir.1;
                    let shoulder = IVec3::new(ox, oy, z_top);
                    if still.get(shoulder).is_some() {
                        breach_lips.push(shoulder);
                    }
                }
            }
        }
    }

    for (v, deep) in rim_marks {
        world.strain.mark_crack(Owner::Still, v, deep);
    }
    for v in breach_lips {
        world.strain.mark_crack(Owner::Still, v, true);
    }
    if overhang.is_empty() {
        return None;
    }
    for &v in &overhang {
        world.strain.lift(Owner::Still, v);
    }
    let summary = world.physics.object(Owner::Still).map(|object| {
        let mut lo = Vec2::INFINITY;
        let mut hi = Vec2::NEG_INFINITY;
        let mut sum = Vec3::ZERO;
        let mut mat = voxphys_matter::MaterialId(0);
        for &v in &overhang {
            let c3 = object.centre_of(v);
            sum += c3;
            let c = c3.truncate();
            lo = lo.min(c);
            hi = hi.max(c);
            if mat.0 == 0
                && let Some(vox) = object.get(v)
            {
                mat = vox.material;
            }
        }
        let half = object.voxel_m() * 0.5;
        let (a, b) = (lo - half, hi + half);
        world.changes.log(a, b);
        OverhangCollapse {
            bounds: (a, b),
            at: sum / overhang.len().max(1) as f32,
            material: mat,
            voxels: u32::try_from(overhang.len()).unwrap_or(u32::MAX),
        }
    });
    let spawned = world.physics.knock(Owner::Still, &overhang, Owner::Body);
    world.track_debris(spawned);
    summary
}

/// Removes remaining diesel/petrol voxels in a ruptured drum so the same
/// container cannot double-detonate on subsequent impacts.
fn consume_fuel_cluster(
    world: &mut World,
    at: Vec3,
    radius_m: f32,
    diesel: Option<voxphys_matter::MaterialId>,
    petrol: Option<voxphys_matter::MaterialId>,
) {
    let mut removed = Vec::new();
    let Some(still) = world.physics.object_mut(Owner::Still) else {
        return;
    };
    let voxel_m = still.voxel_m();
    let r = (radius_m / voxel_m).ceil() as i32;
    let c = still.voxel_at(at);
    let r2 = (radius_m / voxel_m) * (radius_m / voxel_m);
    for dz in -r..=r {
        for dy in -r..=r {
            for dx in -r..=r {
                if (dx * dx + dy * dy + dz * dz) as f32 > r2 {
                    continue;
                }
                let v = c + IVec3::new(dx, dy, dz);
                if v.z < 0 {
                    continue;
                }
                if still
                    .get(v)
                    .is_some_and(|vox| Some(vox.material) == diesel || Some(vox.material) == petrol)
                {
                    still.set(v, None);
                    removed.push(v);
                }
            }
        }
    }
    if !removed.is_empty() {
        let pad = Vec2::splat(radius_m + voxel_m);
        world.changes.log(at.truncate() - pad, at.truncate() + pad);
    }
}

/// Scans still matter within `radius_m` of `origin` for distinct intact diesel
/// or petrol clusters (up to 3), consumes each so it cannot re-ignite, and
/// returns their world centers for secondary chain blasts.
pub(crate) fn ignite_fuel_in_radius(world: &mut World, origin: Vec3, radius_m: f32) -> Vec<Vec3> {
    let diesel = world.content.materials.id("diesel");
    let petrol = world.content.materials.id("petrol");
    if diesel.is_none() && petrol.is_none() {
        return Vec::new();
    }
    let clamped = radius_m.clamp(0.5, 3.4);
    let seeds: Vec<Vec3> = {
        let Some(still) = world.physics.object(Owner::Still) else {
            return Vec::new();
        };
        let voxel_m = still.voxel_m();
        let r = (clamped / voxel_m).ceil() as i32;
        let c = still.voxel_at(origin);
        let r2 = (clamped / voxel_m) * (clamped / voxel_m);
        let mut found: Vec<Vec3> = Vec::new();
        'scan: for dz in (-r..=r).step_by(2) {
            let vz = c.z + dz;
            if !(0..=36).contains(&vz) {
                continue;
            }
            for dy in (-r..=r).step_by(2) {
                for dx in (-r..=r).step_by(2) {
                    if (dx * dx + dy * dy + dz * dz) as f32 > r2 {
                        continue;
                    }
                    let v = IVec3::new(c.x + dx, c.y + dy, vz);
                    if still
                        .get(v)
                        .is_some_and(|vox| Some(vox.material) == diesel || Some(vox.material) == petrol)
                    {
                        let pos = still.centre_of(v);
                        if found.iter().all(|p| p.distance_squared(pos) > 1.0) {
                            found.push(pos);
                            if found.len() >= 3 {
                                break 'scan;
                            }
                        }
                    }
                }
            }
        }
        found
    };
    for &pos in &seeds {
        consume_fuel_cluster(world, pos, 0.68, diesel, petrol);
    }
    seeds
}

/// Explicit loot policy for destroyed searchable cabinets/crates: when still
/// destruction removes the solid matter backing a `Place::Fixture`, spill its
/// stored items once onto the floor and remove the destroyed container so loot
/// is never duplicated or silently erased.
fn release_broken_fixtures(world: &mut World, lo: Vec2, hi: Vec2) {
    const REMAINING_FLOOR: usize = 6;
    let pad = Vec2::splat(0.25);
    let broken: Vec<(crate::ids::ItemId, Vec3)> = {
        let Some(still) = world.physics.object(Owner::Still) else {
            return;
        };
        world
            .items
            .iter()
            .filter_map(|(id, item)| {
                let crate::items::Place::Fixture { at, half } = item.place else {
                    return None;
                };
                let f_lo = at.truncate() - half;
                let f_hi = at.truncate() + half;
                if f_hi.x < lo.x - pad.x
                    || f_lo.x > hi.x + pad.x
                    || f_hi.y < lo.y - pad.y
                    || f_lo.y > hi.y + pad.y
                {
                    return None;
                }
                let v0 = still.voxel_at(Vec3::new(f_lo.x, f_lo.y, 0.05));
                let v1 = still.voxel_at(Vec3::new(f_hi.x, f_hi.y, 1.55));
                let mut solid = 0usize;
                'count: for z in v0.z..=v1.z {
                    for y in v0.y..=v1.y {
                        for x in v0.x..=v1.x {
                            if still.get(IVec3::new(x, y, z)).is_some() {
                                solid += 1;
                                if solid >= REMAINING_FLOOR {
                                    break 'count;
                                }
                            }
                        }
                    }
                }
                (solid < REMAINING_FLOOR).then_some((id, at))
            })
            .collect()
    };
    for (fixture_id, at) in broken {
        let children: Vec<crate::ids::ItemId> = world
            .items
            .iter()
            .filter(|(_, item)| item.place.within() == Some(fixture_id))
            .map(|(id, _)| id)
            .collect();
        for (i, child) in children.into_iter().enumerate() {
            let angle = i as f32 * 2.1;
            let spread = Vec2::from_angle(angle) * (0.14 * (i > 0) as u8 as f32);
            let drop_at = (at.truncate() + spread).extend(0.0);
            if let Some(item) = world.items.get_mut(child) {
                item.place = crate::items::Place::Ground(drop_at);
            }
            let _ = crate::items::ops::on_ground(world, child);
        }
        world.items.remove(fixture_id);
    }
}

/// What each voxel of `object` takes of deposit `d`: each crossed voxel's
/// share spread over the matter within `spall_m` of it that `keep` keeps,
/// the nearer the more (falling to nothing at `spall_m`).
fn spread(
    object: &voxphys_matter::Object,
    d: &Deposit,
    keep: impl Fn(Option<voxphys_matter::Voxel>) -> bool,
) -> Vec<(IVec3, f32, Option<voxphys_matter::MaterialId>)> {
    let voxel_m = object.voxel_m();
    let n = reach_voxels(d.spall_m, voxel_m, false);
    // 3D spherical stress-wave falloff: concentrates kinetic work on the bullet
    // channel while still radiating crack-inducing stress out to `spall_m`.
    let weight = |o: IVec3| {
        let t = (1.0 - o.as_vec3().length() * voxel_m / d.spall_m.max(voxel_m)).max(0.0);
        t * t * t
    };
    let reach: Vec<(IVec3, f32)> = cube(n)
        .map(|o| (o, weight(o)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    // Summed by voxel brick by brick, each brick's voxels asked once
    // whether they are kept, each voxel's sum taken in the same order as
    // ever. (A frag grenade's 400 fragments into the ground spread 20 000
    // voxels' shares over some 180 voxels each; asked of the matter and
    // summed in a sorted map for each, 280 ms.)
    SCRATCH.with(|scratch| {
        let mut fresh = Scratch::default();
        let mut held = scratch.try_borrow_mut();
        let s = match held.as_deref_mut() {
            Ok(s) => s,
            Err(_) => &mut fresh,
        };
        s.begin();
        let mut near = Vec::new();
        for &(v, share) in &d.voxels {
            near.clear();
            for &(o, w) in &reach {
                let Some(p) = shift(v, o) else { continue };
                let at = s.cell(object, p, &keep);
                if at.is_some_and(|at| s.kept(at)) {
                    near.extend(at.map(|at| (at, w)));
                }
            }
            let total: f32 = near.iter().map(|(_, w)| w).sum();
            if total <= 0.0 {
                if let Some((b, c)) = s.cell(object, v, &keep) {
                    s.add(b, c, d.energy_j * share);
                }
                continue;
            }
            for &((b, c), w) in &near {
                s.add(b, c, d.energy_j * share * w / total);
            }
        }
        // In the voxels' order (x, then y, then z).
        let mut out = s.summed();
        out.sort_unstable_by_key(|(u, ..)| u.to_array());
        out
    })
}

/// A brick's voxels in `Scratch`: whether each is kept, and its sum if it
/// has one.
#[derive(Clone)]
struct Cells {
    key: IVec3,
    kept: [bool; CELLS],
    materials: [Option<voxphys_matter::MaterialId>; CELLS],
    sums: [Option<f32>; CELLS],
}

const CELLS: usize = (BRICK * BRICK * BRICK) as usize;

/// A thread's bricks for `spread`, kept from deposit to deposit (none
/// made anew for each): the bricks a deposit reads, by key, and its
/// voxels summed.
#[derive(Default)]
struct Scratch {
    slots: HashMap<IVec3, usize, foldhash::fast::FixedState>,
    bricks: Vec<Cells>,
    used: usize,
    touched: Vec<(usize, usize)>,
}

impl Scratch {
    /// A deposit begun: nothing read or summed.
    fn begin(&mut self) {
        self.slots.clear();
        self.used = 0;
        self.touched.clear();
    }

    /// Voxel `u`'s brick's place and its cell there, its brick's voxels
    /// asked of `object` by `keep` the first time.
    fn cell(
        &mut self,
        object: &voxphys_matter::Object,
        u: IVec3,
        keep: &impl Fn(Option<voxphys_matter::Voxel>) -> bool,
    ) -> Option<(usize, usize)> {
        let key = u.div_euclid(IVec3::splat(BRICK));
        let local = u - key * BRICK;
        let c = (local.x + BRICK * (local.y + BRICK * local.z)) as usize;
        if let Some(&b) = self.slots.get(&key) {
            return Some((b, c));
        }
        let b = self.used;
        if self.bricks.len() <= b {
            self.bricks.push(Cells {
                key,
                kept: [false; CELLS],
                materials: [None; CELLS],
                sums: [None; CELLS],
            });
        }
        let brick = self.bricks.get_mut(b)?;
        brick.key = key;
        brick.sums = [None; CELLS];
        // (Its cells come x fastest, then y, then z.)
        let mut cells = object.brick_cells(key);
        for (kept, material) in brick.kept.iter_mut().zip(&mut brick.materials) {
            let voxel = cells.as_mut().and_then(|c| c.next()).flatten();
            (*kept, *material) = (keep(voxel), voxel.map(|x| x.material));
        }
        self.used += 1;
        self.slots.insert(key, b);
        Some((b, c))
    }

    fn kept(&self, (b, c): (usize, usize)) -> bool {
        self.bricks
            .get(b)
            .and_then(|x| x.kept.get(c))
            .copied()
            .unwrap_or(false)
    }

    fn add(&mut self, b: usize, c: usize, joules: f32) {
        let Some(s) = self.bricks.get_mut(b).and_then(|x| x.sums.get_mut(c)) else {
            return;
        };
        match s {
            Some(s) => *s += joules,
            None => {
                *s = Some(joules);
                self.touched.push((b, c));
            }
        }
    }

    /// Each voxel summed, and its sum.
    fn summed(&self) -> Vec<(IVec3, f32, Option<voxphys_matter::MaterialId>)> {
        let place = |c: usize| {
            let c = c as i32;
            IVec3::new(c % BRICK, (c / BRICK) % BRICK, c / (BRICK * BRICK))
        };
        self.touched
            .iter()
            .filter_map(|&(b, c)| {
                let brick = self.bricks.get(b)?;
                let sum = (*brick.sums.get(c)?)?;
                Some((brick.key * BRICK + place(c), sum, *brick.materials.get(c)?))
            })
            .collect()
    }
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

/// What deposit `d` gives the voxels of its owner's matter (none if it
/// has none): whether it is a channel through living tissue, the voxels
/// its cavity tears, and what it adds to each voxel's take (J) with what
/// knocks that voxel out and whether, not knocked out, it tears (a
/// channel's), in its order; by the voxels' shares of the takes
/// (`Strain::taken`), each share's from `from[s]` to `from[s + 1]`.
struct Shares {
    adds: Vec<(IVec3, f32, f32)>,
    from: Vec<usize>,
}

fn shares(physics: &Physics<BodyKey>, d: &Deposit) -> Option<Shares> {
    let object = physics.object(d.owner)?;
    let voxel_m = object.voxel_m();
    let spread_out = spread(object, d, |x| x.is_some());
    // (What knocks each material out, asked once each.)
    let mut needs: Vec<(voxphys_matter::MaterialId, f32)> = Vec::new();
    let mut need = |m: voxphys_matter::MaterialId| match needs.iter().find(|(k, _)| *k == m) {
        Some(&(_, n)) => n,
        None => {
            let n = knocks(physics, m, voxel_m);
            needs.push((m, n));
            n
        }
    };
    let mut adds: Vec<(IVec3, f32, f32)> = spread_out
        .into_iter()
        .filter_map(|(v, joules, material)| Some((v, joules, need(material?))))
        .collect();
    if d.crater_m > 0.0 {
        let size = (d.energy_j / 100.0).max(0.0).cbrt();
        let craters = match d.exit {
            Some(e) => [
                Some((d.entry, d.crater_m * 0.38 * size)),
                Some((e, d.crater_m * 1.15 * size)),
            ],
            None => [
                Some((d.entry, d.crater_m * 0.58 * size)),
                None,
            ],
        };
        for (at, across) in craters.into_iter().flatten() {
            let made = crater(physics, d.owner, at, across);
            adds.extend(made);
        }
    }
    // By share, each share's in their order (counted, then laid out).
    let mut from = vec![0; SHARES + 1];
    for a in &adds {
        if let Some(f) = from.get_mut(share_of(a.0) + 1) {
            *f += 1;
        }
    }
    for s in 1..from.len() {
        let before = from.get(s - 1).copied().unwrap_or(0);
        if let Some(f) = from.get_mut(s) {
            *f += before;
        }
    }
    let mut next = from.clone();
    let mut laid = vec![(IVec3::ZERO, 0.0, 0.0); adds.len()];
    for a in adds {
        let Some(at) = next.get_mut(share_of(a.0)) else {
            continue;
        };
        if let Some(slot) = laid.get_mut(*at) {
            *slot = a;
        }
        *at += 1;
    }
    Some(Shares { adds: laid, from })
}

/// A crater `across` (m) wide broken out of `owner`'s brittle matter at
/// `at`: a cone as deep as half its width, its volume (pi d^3 / 24) shared
/// among the voxels about it as their share of what knocks each out, so a
/// crater smaller than a voxel wears its voxel away over several hits and
/// a larger one takes the voxels it holds. What it adds to each voxel's
/// take (J), and what knocks that voxel out.
fn crater(
    physics: &Physics<BodyKey>,
    owner: Owner,
    at: Vec3,
    across: f32,
) -> Vec<(IVec3, f32, f32)> {
    let Some(object) = physics.object(owner) else {
        return Vec::new();
    };
    let voxel_m = object.voxel_m();
    // (Measured to the voxels' middles, half a voxel in from the face.)
    let radius = (across * 0.5 + voxel_m * 0.5).max(voxel_m);
    let near = within(physics, owner, at, radius);
    if near.is_empty() {
        return Vec::new();
    }
    let local = physics.scene().pose(owner).map_or(at, |p| p.to_local(at));
    let weights: Vec<(IVec3, f32)> = near
        .into_iter()
        .map(|v| {
            let dist = object.centre_of(v).distance(local);
            let w = (1.2 - dist / radius).clamp(0.15, 1.2);
            (v, w)
        })
        .collect();
    let w_sum: f32 = weights.iter().map(|&(_, w)| w).sum();
    if w_sum <= 0.0 {
        return Vec::new();
    }
    let volume = std::f32::consts::PI * across.powi(3) / 24.0;
    let total_voxels = volume / voxel_m.powi(3);
    weights
        .into_iter()
        .filter_map(|(v, w)| {
            let need = physics.knocks_at(object.get(v)?.material, voxel_m);
            Some((v, need * total_voxels * (w / w_sum), need))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_order_membership_and_edge_bounds() {
        assert_eq!(cube(0).collect::<Vec<_>>(), vec![IVec3::ZERO]);
        let one: Vec<IVec3> = cube(1).collect();
        assert_eq!(one.len(), 27);
        // x fastest, then y, then z.
        assert_eq!(one[0], IVec3::new(-1, -1, -1));
        assert_eq!(one[1], IVec3::new(0, -1, -1));
        assert_eq!(one[3], IVec3::new(-1, 0, -1));
        assert_eq!(one[9], IVec3::new(-1, -1, 0));
        assert_eq!(*one.last().unwrap(), IVec3::new(1, 1, 1));

        // Negative extents (including i32::MIN) are empty without overflowing.
        assert_eq!(cube(-1).next(), None);
        assert_eq!(cube(i32::MIN).next(), None);

        // Edge translations skip overflow instead of wrapping.
        assert_eq!(shift(IVec3::splat(i32::MAX), IVec3::X), None);
        assert_eq!(shift(IVec3::splat(i32::MIN), IVec3::NEG_X), None);
        assert_eq!(
            shift(IVec3::splat(i32::MAX), IVec3::ZERO),
            Some(IVec3::splat(i32::MAX))
        );

        // Excessive and invalid reaches are strictly bounded.
        assert_eq!(reach_voxels(1e9, 0.03125, true), MAX_CUBE);
        assert_eq!(reach_voxels(f32::INFINITY, 0.03125, true), 0);
        assert_eq!(reach_voxels(f32::NAN, 0.03125, true), 0);
        assert_eq!(reach_voxels(-1.0, 0.03125, true), 0);
    }

    #[test]
    fn distant_still_breaks_emit_separate_events_with_materials_and_impulses() {
        use std::sync::Arc;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let glass = content.materials.id("glass").expect("glass");
        let wood = content.materials.id("wood").expect("wood");
        let mut still = Object::new(crate::map::VOXEL_M);
        let g0 = IVec3::new(10, 10, 16);
        let w0 = IVec3::new(160, 10, 16);
        still.set(g0, Some(Voxel::new(glass, 0)));
        still.set(w0, Some(Voxel::new(wood, 0)));
        let g_at = still.centre_of(g0);
        let w_at = still.centre_of(w0);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        world.strain.pending.push(Deposit {
            owner: Owner::Still,
            voxels: vec![(g0, 1.0)],
            energy_j: 500.0,
            entry: g_at,
            exit: None,
            crater_m: 0.0,
            spall_m: 0.0,
            momentum: Vec3::new(2.0, 0.0, 0.0),
        });
        world.strain.pending.push(Deposit {
            owner: Owner::Still,
            voxels: vec![(w0, 1.0)],
            energy_j: 500.0,
            entry: w_at,
            exit: None,
            crater_m: 0.0,
            spall_m: 0.0,
            momentum: Vec3::new(0.0, -3.0, 0.0),
        });
        damage(&mut world);
        let broke: Vec<_> = world
            .events
            .iter()
            .filter_map(|e| match *e {
                Event::Broke { at, material, voxels, impulse } => Some((at, material, voxels, impulse)),
                _ => None,
            })
            .collect();
        assert_eq!(broke.len(), 2, "distant breaks stay separate");
        assert!(broke.iter().any(|&(at, m, n, imp)| {
            m == glass && n == 1 && at.distance(g_at) < 0.05 && imp.x > 1.0
        }));
        assert!(broke.iter().any(|&(at, m, n, imp)| {
            m == wood && n == 1 && at.distance(w_at) < 0.05 && imp.y < -1.0
        }));
    }

    #[test]
    fn destroying_searchable_fixture_releases_contents_once_onto_floor() {
        use std::sync::Arc;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let wood = content.materials.id("wood").expect("wood");
        let mut still = Object::new(crate::map::VOXEL_M);
        let c0 = IVec3::new(32, 32, 10);
        still.set(c0, Some(Voxel::new(wood, 0)));
        let at = still.centre_of(c0);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let crate_def = content.item_id("container.crate").expect("crate");
        let bandage_def = content.item_id("med.bandage").expect("bandage");
        let fixture = world.items.insert(crate::items::Item::new(
            crate_def,
            crate::items::Place::Fixture {
                at,
                half: Vec2::splat(0.35),
            },
        ));
        let slot = crate::items::room(&content, &world.items, bandage_def, None, &[fixture])
            .expect("fits in crate");
        let loot = world
            .items
            .insert(crate::items::Item::new(bandage_def, slot));
        world.strain.pending.push(Deposit {
            owner: Owner::Still,
            voxels: vec![(c0, 1.0)],
            energy_j: 500.0,
            entry: at,
            exit: None,
            crater_m: 0.0,
            spall_m: 0.0,
            momentum: Vec3::X,
        });
        damage(&mut world);
        assert!(world.items.get(fixture).is_none(), "destroyed fixture removed");
        let item = world.items.get(loot).expect("loot preserved");
        assert!(
            matches!(item.place, crate::items::Place::Ground(_)),
            "loot spilled onto floor"
        );
        assert!(item.body.is_some(), "spilled loot realized as physical pickup");
        assert_eq!(world.items.iter().count(), 1, "no duplication or silent erasure");
    }

    #[test]
    fn ruptured_diesel_cluster_ignites_once_and_consumes_fuel() {
        use std::sync::Arc;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let diesel = content.materials.id("diesel").expect("diesel");
        let mut still = Object::new(crate::map::VOXEL_M);
        let mut fuel_voxels = Vec::new();
        for dx in 0..3 {
            for dy in 0..3 {
                for dz in 1..4 {
                    let v = IVec3::new(10 + dx, 10 + dy, dz);
                    still.set(v, Some(Voxel::new(diesel, 0)));
                    fuel_voxels.push(v);
                }
            }
        }
        let at = still.centre_of(IVec3::new(11, 11, 2));
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let struck: Vec<(IVec3, f32)> = fuel_voxels.iter().take(8).map(|&v| (v, 1.0 / 8.0)).collect();
        world.strain.pending.push(Deposit {
            owner: Owner::Still,
            voxels: struck,
            energy_j: 4000.0,
            entry: at,
            exit: None,
            crater_m: 0.0,
            spall_m: 0.0,
            momentum: Vec3::X,
        });
        damage(&mut world);
        let blasts = world
            .events
            .iter()
            .filter(|e| matches!(e, Event::FuelBlast { .. }))
            .count();
        assert_eq!(blasts, 1, "rupturing diesel cluster triggers one fuel blast");
        assert!(!world.scorch_marks.is_empty(), "fuel blast leaves a ground scorch mark");
        let remaining = fuel_voxels
            .iter()
            .filter(|&&v| world.physics.object(Owner::Still).unwrap().get(v).is_some())
            .count();
        assert_eq!(remaining, 0, "remaining drum fuel is consumed so it cannot double-ignite");
    }

    #[test]
    fn fuel_blast_chain_detonates_adjacent_drum_and_spawns_smoke() {
        use std::sync::Arc;
        use voxphys_matter::{Object, Voxel};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(crate::content::Content::load(&data).expect("load content"));
        let petrol = content.materials.id("petrol").expect("petrol");
        let mut still = Object::new(crate::map::VOXEL_M);
        let mut drum1 = Vec::new();
        let mut drum3 = Vec::new();
        // Drum 1 at x=0.5m, Drum 2 at x=2.6m (2.1 m away -> chains), Drum 3 at x=8.5m (spared).
        for (base_x, mut out) in [(10, Some(&mut drum1)), (52, None), (170, Some(&mut drum3))] {
            for dx in 0..4 {
                for dy in 0..4 {
                    for dz in 1..6 {
                        let v = IVec3::new(base_x + dx, 10 + dy, dz);
                        still.set(v, Some(Voxel::new(petrol, 0)));
                        if let Some(ref mut list) = out {
                            list.push(v);
                        }
                    }
                }
            }
        }
        let at = still.centre_of(IVec3::new(11, 11, 3));
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let struck: Vec<(IVec3, f32)> = drum1.iter().take(8).map(|&v| (v, 1.0 / 8.0)).collect();
        world.strain.pending.push(Deposit {
            owner: Owner::Still,
            voxels: struck,
            energy_j: 4000.0,
            entry: at,
            exit: None,
            crater_m: 0.0,
            spall_m: 0.0,
            momentum: Vec3::X,
        });
        damage(&mut world);
        let blasts = world
            .events
            .iter()
            .filter(|e| matches!(e, Event::FuelBlast { .. }))
            .count();
        assert_eq!(blasts, 2, "adjacent drum within blast radius should chain-detonate (got {blasts})");
        assert!(!world.smokes.is_empty(), "fuel blast should spawn lingering volumetric smoke");
        let distant_left = drum3
            .iter()
            .filter(|&&v| world.physics.object(Owner::Still).unwrap().get(v).is_some())
            .count();
        assert_eq!(distant_left, drum3.len(), "distant drum 8 m away must remain intact");
    }

    #[test]
    fn detached_debris_bodies_are_culled_capped_and_retired() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(crate::content::Content::load(&data).unwrap());
        let brick = content.materials.id("brick").expect("brick");
        let still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let make_chunk = |w: &mut World, n: i32| -> voxphys::BodyId {
            let mut obj = voxphys_matter::Object::new(crate::map::VOXEL_M);
            for x in 0..n {
                obj.set(IVec3::new(x, 0, 0), Some(voxphys_matter::Voxel::new(brick, 0)));
            }
            w.physics.add(
                obj,
                voxphys_matter::Pose::new(Vec3::new(0.0, 0.0, 1.0), glam::Quat::IDENTITY),
                voxphys::Kind::Dynamic,
            )
        };
        let sliver = make_chunk(&mut world, 3);
        world.track_debris(vec![sliver]);
        assert!(world.physics.body(sliver).is_none(), "micro-sliver <=4 voxels must be culled immediately");
        assert!(world.debris.is_empty());

        let mut chunks = Vec::new();
        for _ in 0..32 {
            chunks.push(make_chunk(&mut world, 8));
        }
        world.track_debris(chunks);
        assert_eq!(world.debris.len(), 24, "active debris bodies must stay strictly capped at 24");

        world.steps += 400;
        world.prune_debris();
        assert!(world.debris.is_empty(), "expired debris bodies must retire cleanly");
    }
}
