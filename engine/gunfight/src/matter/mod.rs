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
    version: u64,
    pub pending: Vec<Deposit>,
}

/// The share of what knocks a voxel out it has taken past which it is
/// cracked.
const CRACKED: f32 = 0.25;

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
        if self.cracked.remove(&(owner, v.to_array())) {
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
    let mut gone: BTreeMap<Owner, (Vec<IVec3>, Vec3)> = BTreeMap::new();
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
            let (mut found, mut cracks) = (Vec::new(), Vec::new());
            for (i, (sh, owner)) in shared.iter().zip(&owners).enumerate() {
                let Some(sh) = sh else { continue };
                let from = sh.from.get(s).copied().unwrap_or(0);
                let to = sh.from.get(s + 1).copied().unwrap_or(from);
                for &(v, adds, need) in sh.adds.get(from..to).unwrap_or(&[]) {
                    let t = taken.entry((*owner, v.to_array())).or_insert(0.0);
                    *t += adds;
                    if *t >= need {
                        found.push((i, v));
                    } else if *t >= need * CRACKED {
                        cracks.push((*owner, v.to_array()));
                    }
                }
            }
            (found, cracks)
        })
        .collect::<Vec<_>>();
    let mut knocked: Vec<Vec<IVec3>> = vec![Vec::new(); loads.len()];
    for (share, cracks) in found {
        if !cracks.is_empty() {
            let before = world.strain.cracked.len();
            world.strain.cracked.extend(cracks);
            if world.strain.cracked.len() != before {
                world.strain.version = world.strain.version.wrapping_add(1);
            }
        }
        for (i, v) in share {
            if let Some(k) = knocked.get_mut(i) {
                k.push(v);
            }
        }
    }
    for (d, knocked) in loads.into_iter().zip(knocked) {
        if !knocked.is_empty() {
            let entry = gone.entry(d.owner).or_insert((Vec::new(), d.entry));
            entry.0.extend(knocked);
        }
    }
    for (owner, (mut voxels, at)) in gone {
        voxels.sort_unstable_by_key(|v| v.to_array());
        voxels.dedup();
        for v in &voxels {
            world.strain.lift(owner, *v);
        }
        if owner == Owner::Still
            && let Some(object) = world.physics.object(owner)
        {
            let (lo, hi) =
                voxels
                    .iter()
                    .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), v| {
                        let c = object.centre_of(*v).truncate();
                        (lo.min(c), hi.max(c))
                    });
            let half = object.voxel_m() * 0.5;
            world.changes.log(lo - half, hi + half);
        }
        let count = u32::try_from(voxels.len()).unwrap_or(u32::MAX);
        world.physics.knock(owner, &voxels, Owner::Body);
        world.events.push(Event::Broke { at, voxels: count });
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
    // The offsets within reach and their weights, once for every voxel.
    let weight = |o: IVec3| 1.0 - o.as_vec3().length() * voxel_m / d.spall_m.max(voxel_m);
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
        let craters = [
            Some((d.entry, d.crater_m / 3.0 * size)),
            d.exit.map(|e| (e, d.crater_m * size)),
        ];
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
    let near = within(physics, owner, at, across * 0.5 + voxel_m * 0.5);
    if near.is_empty() {
        return Vec::new();
    }
    let volume = std::f32::consts::PI * across.powi(3) / 24.0;
    let share = volume / voxel_m.powi(3) / near.len() as f32;
    near.into_iter()
        .filter_map(|v| {
            let need = physics.knocks_at(object.get(v)?.material, voxel_m);
            Some((v, need * share, need))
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
}
