//! A scene of objects, each placed by a pose, and the walk through them
//! all: the cells of a coarse grid of the objects' boxes along the ray
//! first, then each object met there in its own frame.

use std::hash::Hash;

use glam::{IVec3, Quat, Vec3};

use crate::matter::{Map, material::Voxel, object::Object};

/// Where an object is: the place of its frame's origin and its turn.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub at: Vec3,
    pub rot: Quat,
}

impl Pose {
    pub const IDENTITY: Self = Self {
        at: Vec3::ZERO,
        rot: Quat::IDENTITY,
    };

    pub fn new(at: Vec3, rot: Quat) -> Self {
        Self { at, rot }
    }

    /// A point of the world in the object's frame.
    pub fn to_local(&self, point: Vec3) -> Vec3 {
        self.rot.inverse() * (point - self.at)
    }

    /// A point of the object's frame in the world.
    pub fn to_world(&self, point: Vec3) -> Vec3 {
        self.at + self.rot * point
    }
}

/// A voxel of an object a ray met in a scene: whose, which, what, where
/// along the ray (m) and the face it went in by (its outward normal, in
/// the world; zero if the ray started inside).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit<K> {
    pub owner: K,
    pub voxel: IVec3,
    pub matter: Voxel,
    pub t_in: f32,
    pub t_out: f32,
    pub normal: Vec3,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Placed {
    object: Object,
    pose: Pose,
    /// Its bricks' box turned into the world (m), and the grid's cells
    /// that covers: the least and the most.
    #[serde(skip)]
    world: Option<(Vec3, Vec3)>,
    #[serde(skip)]
    cells: Option<(IVec3, IVec3)>,
}

/// Objects by their owner, and the coarse grid of where their boxes are.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "K: serde::Deserialize<'de> + Eq + Hash"))]
pub struct Scene<K> {
    cell_m: f32,
    placed: Map<K, Placed>,
    #[serde(skip)]
    grid: Map<IVec3, Vec<K>>,
}

impl Placed {
    /// The voxels of its object a ray of the world meets (as `Scene::walk`'s),
    /// each handed to `each` as `owner`'s, in order.
    fn hits<K: Copy>(
        &self,
        owner: K,
        (origin, dir, max_t): (Vec3, Vec3, f32),
        mut each: impl FnMut(Hit<K>),
    ) {
        let (o, d) = (self.pose.to_local(origin), self.pose.rot.inverse() * dir);
        self.object.walk_with(o, d, max_t, |c| {
            each(Hit {
                owner,
                voxel: c.voxel,
                matter: c.matter,
                t_in: c.t_in,
                t_out: c.t_out,
                normal: self.pose.rot * c.normal.as_vec3(),
            });
            true
        });
    }
}

impl<K: Copy + Eq + Hash + Ord> Scene<K> {
    /// An empty scene, its grid's cells `cell_m` (m) on a side.
    pub fn new(cell_m: f32) -> Self {
        Self {
            cell_m,
            placed: Map::default(),
            grid: Map::default(),
        }
    }

    /// Validate the checkpoint and rebuild the spatial index before any queries.
    pub fn after_load(&mut self, materials: &crate::matter::Materials) -> Result<(), String> {
        if !self.cell_m.is_finite() || self.cell_m <= 0.0 {
            return Err("invalid scene cell size".into());
        }
        // Bound expansion of sparse, widely separated bricks into grid entries.
        let mut remaining = 4_000_000usize;
        for placed in self.placed.values() {
            let pose = placed.pose;
            if !pose.at.is_finite() || !pose.rot.is_normalized() {
                return Err("invalid scene pose".into());
            }
            placed.object.validate_loaded(materials)?;
            if let Some((lo, hi)) = world_box(&placed.object, pose) {
                let lo = (lo / self.cell_m).floor();
                let hi = (hi / self.cell_m).floor();
                if !lo.is_finite()
                    || !hi.is_finite()
                    || lo.abs().max(hi.abs()).max_element() >= i32::MAX as f32
                {
                    return Err("scene bounds out of range".into());
                }
                let size = hi.as_i64vec3() - lo.as_i64vec3() + glam::I64Vec3::ONE;
                let entries = size
                    .to_array()
                    .into_iter()
                    .try_fold(1usize, |n, side| n.checked_mul(usize::try_from(side).ok()?));
                remaining = entries
                    .and_then(|n| remaining.checked_sub(n))
                    .ok_or("scene grid too large")?;
            }
        }
        self.grid.clear();
        let mut owners: Vec<_> = self.placed.keys().copied().collect();
        owners.sort_unstable();
        for owner in owners {
            if let Some(p) = self.placed.get_mut(&owner) {
                p.cells = None;
            }
            self.regrid(owner);
        }
        Ok(())
    }

    /// Puts `object` in the scene at `pose`, owned by `owner` (in place of
    /// what `owner` had).
    pub fn insert(&mut self, owner: K, object: Object, pose: Pose) {
        self.remove(owner);
        self.placed.insert(
            owner,
            Placed {
                object,
                pose,
                world: None,
                cells: None,
            },
        );
        self.regrid(owner);
    }

    /// Takes `owner`'s object out of the scene.
    pub fn remove(&mut self, owner: K) -> Option<Object> {
        let placed = self.placed.remove(&owner)?;
        unfile(&mut self.grid, owner, placed.cells);
        Some(placed.object)
    }

    /// Moves `owner`'s object to `pose`.
    pub fn set_pose(&mut self, owner: K, pose: Pose) {
        if let Some(p) = self.placed.get_mut(&owner)
            && p.pose != pose
        {
            p.pose = pose;
            self.regrid(owner);
        }
    }

    pub fn object(&self, owner: K) -> Option<&Object> {
        self.placed.get(&owner).map(|p| &p.object)
    }

    pub fn pose(&self, owner: K) -> Option<Pose> {
        self.placed.get(&owner).map(|p| p.pose)
    }

    /// The box `owner`'s object's bricks fill, turned into the world (m).
    pub fn bounds(&self, owner: K) -> Option<(Vec3, Vec3)> {
        self.placed
            .get(&owner)
            .and_then(|p| world_box(&p.object, p.pose))
    }

    /// `owner`'s object, to edit; its place in the grid is made again
    /// after (`edited`).
    pub fn object_mut(&mut self, owner: K) -> Option<&mut Object> {
        self.placed.get_mut(&owner).map(|p| &mut p.object)
    }

    /// `owner`'s object was edited: its place in the grid follows it.
    pub fn edited(&mut self, owner: K) {
        self.regrid(owner);
    }

    /// The cells `owner`'s object's box (its bricks', turned into the
    /// world) covers, filed in the grid where they changed.
    fn regrid(&mut self, owner: K) {
        let Some(placed) = self.placed.get_mut(&owner) else {
            return;
        };
        placed.world = world_box(&placed.object, placed.pose);
        let cells = placed.world.map(|(lo, hi)| {
            (
                (lo / self.cell_m).floor().as_ivec3(),
                (hi / self.cell_m).floor().as_ivec3(),
            )
        });
        if cells == placed.cells {
            return;
        }
        let was = std::mem::replace(&mut placed.cells, cells);
        unfile(&mut self.grid, owner, was);
        for cell in each_cell(cells) {
            self.grid.entry(cell).or_default().push(owner);
        }
    }

    /// What the ray from `origin` along `dir` (a unit vector, m) meets
    /// within `max_t` (m), voxel by voxel, in order along it (one object's
    /// before another's at the same place, by owner).
    pub fn walk(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Vec<Hit<K>> {
        self.walk_where(origin, dir, max_t, |_| true)
    }

    /// As `walk`, among the objects `keep` keeps.
    pub fn walk_where(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_t: f32,
        keep: impl Fn(K) -> bool,
    ) -> Vec<Hit<K>> {
        let mut owners = self.near(origin, dir, max_t);
        owners.retain(|k| keep(*k));
        self.walk_among(&owners, origin, dir, max_t)
    }

    /// As `walk_where`, found as it goes: the grid's cells taken in the
    /// order the ray passes them, each object walked whole the first time
    /// its cells are met, and its voxels handed on once no object not yet
    /// met can come before them. What stops early walks only the objects
    /// as far as it went.
    pub fn walk_lazy<F: Fn(K) -> bool>(
        &self,
        (origin, dir, max_t): (Vec3, Vec3, f32),
        keep: F,
    ) -> Walk<'_, K, F> {
        let mut cells = Cells::along(origin / self.cell_m, dir, max_t / self.cell_m);
        let next = if self.grid.is_empty() {
            None
        } else {
            cells.next()
        };
        Walk {
            scene: self,
            ray: (origin, dir, max_t),
            keep,
            cells,
            next,
            seen: Vec::new(),
            pending: std::collections::BinaryHeap::new(),
        }
    }

    /// The first voxel `stops` keeps the ray from `origin` along `dir` (a
    /// unit vector, m) meets within `max_t` (m) of the objects `keep` keeps
    /// (of two at the same place, the first owner's): the grid's cells
    /// taken in the order the ray passes them, each object walked once, the
    /// first time its cells are met (a cell's in the order the ray meets
    /// their boxes), and none past the nearest met so far.
    pub fn first(
        &self,
        (origin, dir, max_t): (Vec3, Vec3, f32),
        keep: impl Fn(K) -> bool,
        stops: impl Fn(Voxel) -> bool,
    ) -> Option<Hit<K>> {
        let mut best: Option<Hit<K>> = None;
        let mut seen: Vec<K> = Vec::new();
        let mut here: Vec<(f32, K)> = Vec::new();
        let inv = dir.recip();
        for (cell, t_in) in Cells::along(origin / self.cell_m, dir, max_t / self.cell_m) {
            if best.is_some_and(|b| b.t_in < t_in * self.cell_m) {
                break;
            }
            // The cell's objects not yet met whose boxes in the world the
            // ray crosses (most of what shares a cell lies off it), nearest
            // box first, so the nearest hit bounds the rest soonest.
            here.clear();
            for &owner in self.grid.get(&cell).into_iter().flatten() {
                if seen.contains(&owner) {
                    continue;
                }
                seen.push(owner);
                let Some((lo, hi)) = self.placed.get(&owner).and_then(|p| p.world) else {
                    continue;
                };
                if let Some((near, far)) = through_box(origin, inv, (lo, hi))
                    && far >= 0.0
                    && near <= max_t
                {
                    here.push((near, owner));
                }
            }
            here.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for &(near, owner) in &here {
                let reach = best.map_or(max_t, |b| b.t_in.min(max_t));
                if near > reach {
                    break;
                }
                let Some(p) = self.placed.get(&owner) else {
                    continue;
                };
                if !keep(owner) {
                    continue;
                }
                let (o, d) = (p.pose.to_local(origin), p.pose.rot.inverse() * dir);
                let mut met = None;
                p.object.walk_with(o, d, reach, |c| {
                    met = stops(c.matter).then_some(c);
                    met.is_none()
                });
                let Some(c) = met else { continue };
                let hit = Hit {
                    owner,
                    voxel: c.voxel,
                    matter: c.matter,
                    t_in: c.t_in,
                    t_out: c.t_out,
                    normal: p.pose.rot * c.normal.as_vec3(),
                };
                if best.is_none_or(|b| (hit.t_in, owner) < (b.t_in, b.owner)) {
                    best = Some(hit);
                }
            }
        }
        best
    }

    /// Whether no object `keep` keeps comes within `radius` (m, no more than
    /// a cell) of the segment from `origin` along `dir` (a unit vector) for
    /// `length` (m): its box in the world, grown by `radius` along each
    /// axis, missed by the segment (so a ray from `origin` to any point
    /// within `radius` of the segment's end meets none of them).
    pub fn clear_around(
        &self,
        (origin, dir, length): (Vec3, Vec3, f32),
        radius: f32,
        keep: impl Fn(K) -> bool,
    ) -> bool {
        if radius > self.cell_m {
            return false;
        }
        let mut seen: Vec<K> = Vec::new();
        let inv = dir.recip();
        let r = Vec3::splat(radius);
        for (cell, _) in Cells::along(origin / self.cell_m, dir, length / self.cell_m) {
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let near = cell + IVec3::new(dx, dy, dz);
                        for &owner in self.grid.get(&near).into_iter().flatten() {
                            if seen.contains(&owner) {
                                continue;
                            }
                            seen.push(owner);
                            let Some((lo, hi)) = self.placed.get(&owner).and_then(|p| p.world)
                            else {
                                continue;
                            };
                            if let Some((t0, t1)) = through_box(origin, inv, (lo - r, hi + r))
                                && t1 >= 0.0
                                && t0 <= length
                                && keep(owner)
                            {
                                return false;
                            }
                        }
                    }
                }
            }
        }
        true
    }

    /// The owners of the objects whose cells the ray from `origin` along
    /// `dir` passes within `max_t` (m): those it may meet, each once, in the
    /// order their cells come.
    pub fn near(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Vec<K> {
        let mut owners: Vec<K> = Vec::new();
        if self.grid.is_empty() {
            return owners;
        }
        for (cell, _) in Cells::along(origin / self.cell_m, dir, max_t / self.cell_m) {
            for owner in self.grid.get(&cell).into_iter().flatten() {
                if !owners.contains(owner) {
                    owners.push(*owner);
                }
            }
        }
        owners
    }

    /// The owners of the objects whose cells the box from `lo` to `hi` (m)
    /// covers, each once, in order.
    pub fn within(&self, lo: Vec3, hi: Vec3) -> Vec<K> {
        let cells = (
            (lo / self.cell_m).floor().as_ivec3(),
            (hi / self.cell_m).floor().as_ivec3(),
        );
        let mut owners: Vec<K> = each_cell(Some(cells))
            .filter_map(|c| self.grid.get(&c))
            .flatten()
            .copied()
            .collect();
        owners.sort_unstable();
        owners.dedup();
        owners
    }

    /// Every object, its owner and its pose (in no fixed order).
    pub fn each(&self) -> impl Iterator<Item = (K, &Object, Pose)> + '_ {
        self.placed.iter().map(|(k, p)| (*k, &p.object, p.pose))
    }

    /// The object of those `keep` keeps whose matter is at `point` (m), and
    /// that voxel, if any (the first owner's, if more than one's are there).
    pub fn at(&self, point: Vec3, keep: impl Fn(K) -> bool) -> Option<(K, Voxel)> {
        let cell = (point / self.cell_m).floor().as_ivec3();
        let mut found: Option<(K, Voxel)> = None;
        for &owner in self
            .grid
            .get(&cell)
            .into_iter()
            .flatten()
            .filter(|k| keep(**k))
        {
            let Some(p) = self.placed.get(&owner) else {
                continue;
            };
            let local = p.pose.to_local(point);
            if let Some(v) = p.object.get(p.object.voxel_at(local))
                && found.is_none_or(|(k, _)| owner < k)
            {
                found = Some((owner, v));
            }
        }
        found
    }

    /// As `walk`, among `owners`' objects only.
    pub fn walk_among(&self, owners: &[K], origin: Vec3, dir: Vec3, max_t: f32) -> Vec<Hit<K>> {
        let mut hits = Vec::new();
        for &owner in owners {
            if let Some(placed) = self.placed.get(&owner) {
                placed.hits(owner, (origin, dir, max_t), |hit| hits.push(hit));
            }
        }
        hits.sort_by(|a, b| a.t_in.total_cmp(&b.t_in).then(a.owner.cmp(&b.owner)));
        hits
    }
}

/// How far (m) short of the next cell a voxel met is handed on: well over
/// the rounding of where the ray is at the map's extent, well under a
/// voxel.
const CELL_SLACK_M: f32 = 1e-3;

/// A voxel met, waiting to be handed on: by where along the ray it is
/// met, then its owner, then the order it was found in (`walk_among`'s
/// order).
struct Pending<K>(Hit<K>, u32);

impl<K: Ord> PartialEq for Pending<K> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl<K: Ord> Eq for Pending<K> {}

impl<K: Ord> PartialOrd for Pending<K> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<K: Ord> Ord for Pending<K> {
    /// The heap's greatest is the first to hand on.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let (a, b) = (&self.0, &other.0);
        b.t_in
            .total_cmp(&a.t_in)
            .then(b.owner.cmp(&a.owner))
            .then(other.1.cmp(&self.1))
    }
}

/// A walk found as it goes (`Scene::walk_lazy`).
pub struct Walk<'a, K, F> {
    scene: &'a Scene<K>,
    ray: (Vec3, Vec3, f32),
    keep: F,
    cells: Cells,
    /// The next cell to take, and where along the ray (cells) it begins.
    next: Option<(IVec3, f32)>,
    seen: Vec<K>,
    pending: std::collections::BinaryHeap<Pending<K>>,
}

impl<K: Copy + Eq + Hash + Ord, F: Fn(K) -> bool> Iterator for Walk<'_, K, F> {
    type Item = Hit<K>;

    fn next(&mut self) -> Option<Hit<K>> {
        let (origin, dir, max_t) = self.ray;
        let cell_m = self.scene.cell_m;
        loop {
            // What comes before the next cell is final: anything met
            // further on lies in a cell not yet taken.
            let bound = self
                .next
                .map_or(f32::INFINITY, |(_, t)| t * cell_m - CELL_SLACK_M);
            if self.pending.peek().is_some_and(|p| p.0.t_in < bound) {
                return self.pending.pop().map(|p| p.0);
            }
            let (cell, _) = self.next.take()?;
            self.next = self.cells.next();
            for &owner in self.scene.grid.get(&cell).into_iter().flatten() {
                if self.seen.contains(&owner) {
                    continue;
                }
                self.seen.push(owner);
                if !(self.keep)(owner) {
                    continue;
                }
                let Some(placed) = self.scene.placed.get(&owner) else {
                    continue;
                };
                let mut order = 0u32;
                placed.hits(owner, (origin, dir, max_t), |hit| {
                    self.pending.push(Pending(hit, order));
                    order = order.saturating_add(1);
                });
            }
        }
    }
}

/// Where along the ray from `origin` (its way's reciprocal `inv`) it is
/// within the box from `lo` to `hi`: from and to, if anywhere. Along an
/// axis it does not go along (or by less than a float's reciprocal holds)
/// it is within the box as its start is, on a face too (where the slabs'
/// zero times endless is not a number, and would miss it).
fn through_box(origin: Vec3, inv: Vec3, (lo, hi): (Vec3, Vec3)) -> Option<(f32, f32)> {
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for a in 0..3 {
        if inv[a].is_infinite() {
            if origin[a] < lo[a] || origin[a] > hi[a] {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((lo[a] - origin[a]) * inv[a], (hi[a] - origin[a]) * inv[a]);
        (near, far) = (near.max(t0.min(t1)), far.min(t0.max(t1)));
    }
    (near <= far).then_some((near, far))
}

/// The box `object`'s bricks fill at `pose`, in the world (m): its
/// corners turned, the least and the most.
pub fn world_box(object: &Object, pose: Pose) -> Option<(Vec3, Vec3)> {
    turned_box(object.brick_bounds()?, object.voxel_m(), pose)
}

/// The box `object`'s voxels fill at `pose`, in the world (m): as
/// `world_box`, closer (its voxels read, not its bricks).
pub fn matter_box(object: &Object, pose: Pose) -> Option<(Vec3, Vec3)> {
    turned_box(object.bounds()?, object.voxel_m(), pose)
}

/// The box (voxel coordinates, `s` m each) at `pose`, in the world (m).
fn turned_box((lo, hi): (IVec3, IVec3), s: f32, pose: Pose) -> Option<(Vec3, Vec3)> {
    let corners = (lo.as_vec3() * s, hi.as_vec3() * s);
    Some(box_of(corners, |c| pose.to_world(c)))
}

/// The box round the eight corners of the box `lo`..`hi`, each moved by
/// `to`: the least and the most.
pub fn box_of((lo, hi): (Vec3, Vec3), to: impl Fn(Vec3) -> Vec3) -> (Vec3, Vec3) {
    let corners = (0..8).map(|i| {
        let pick = |bit: i32, a: f32, b: f32| if i & bit == 0 { a } else { b };
        to(Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        ))
    });
    corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), c| {
        (a.min(c), b.max(c))
    })
}

/// Every cell from the least to the most of `cells`.
fn each_cell(cells: Option<(IVec3, IVec3)>) -> impl Iterator<Item = IVec3> {
    cells.into_iter().flat_map(|(lo, hi)| {
        (lo.z..=hi.z).flat_map(move |z| {
            (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| IVec3::new(x, y, z)))
        })
    })
}

/// `owner` taken out of the grid's `cells`.
fn unfile<K: Eq + Hash>(grid: &mut Map<IVec3, Vec<K>>, owner: K, cells: Option<(IVec3, IVec3)>) {
    for cell in each_cell(cells) {
        if let Some(list) = grid.get_mut(&cell) {
            list.retain(|k| *k != owner);
            if list.is_empty() {
                grid.remove(&cell);
            }
        }
    }
}

/// The unit cells a ray from `o` along `d` passes within `max` (in cell
/// units), in order, each with where along the ray it comes in (none, if
/// it is no ray: `walk::walkable`).
struct Cells {
    v: IVec3,
    t: f32,
    t_max: Vec3,
    t_delta: Vec3,
    step: IVec3,
    max: f32,
    done: bool,
    /// The cells it may yet pass (`walk::turns`), and the ray, to say
    /// which went past them.
    turns: u32,
    ray: (Vec3, Vec3, f32),
}

impl Cells {
    fn along(o: Vec3, d: Vec3, max: f32) -> Self {
        let ray = (o, d, max);
        let walkable = crate::matter::walk::walkable(o, d, max);
        let max = walkable.unwrap_or(0.0);
        let v = o.floor().as_ivec3();
        let (t_max, t_delta) = crate::matter::walk::dda(o, d, v);
        let turns = crate::matter::walk::turns(d, max);
        // (An axis it does not go along is never stepped along.)
        let step = d.signum().as_ivec3();
        Self {
            v,
            t: 0.0,
            t_max,
            t_delta,
            step,
            max,
            done: walkable.is_none(),
            turns,
            ray,
        }
    }
}

impl Iterator for Cells {
    type Item = (IVec3, f32);

    fn next(&mut self) -> Option<(IVec3, f32)> {
        if self.done {
            return None;
        }
        let (o, d, max) = self.ray;
        debug_assert!(
            self.turns > 0,
            "a walk past every cell its ray crosses: from {o} along {d} within {max} (cells)"
        );
        self.turns = self.turns.checked_sub(1)?;
        let out = (self.v, self.t);
        let t = self.t_max;
        let a = if t.x < t.y {
            if t.x < t.z { 0 } else { 2 }
        } else if t.y < t.z {
            1
        } else {
            2
        };
        if t[a] > self.max {
            self.done = true;
        } else {
            self.t = t[a];
            self.v[a] += self.step[a];
            self.t_max[a] += self.t_delta[a];
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::material::MaterialId;

    fn one(material: u8) -> Object {
        let mut o = Object::new(0.1);
        o.set(IVec3::ZERO, Some(Voxel::new(MaterialId(material), 0)));
        o
    }

    /// The box an object's voxels fill (`matter_box`) is within the box its
    /// bricks fill (`world_box`), and closer: a voxel at a brick's corner
    /// fills its own 0.1 m, not its brick's.
    #[test]
    fn the_box_of_the_matter_is_closer_than_its_bricks() {
        let pose = Pose::new(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY);
        let (lo, hi) = matter_box(&one(0), pose).unwrap();
        assert!(lo.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-5), "{lo}");
        assert!(hi.abs_diff_eq(Vec3::new(1.1, 2.1, 3.1), 1e-5), "{hi}");
        let (blo, bhi) = world_box(&one(0), pose).unwrap();
        assert!(blo.cmple(lo).all() && bhi.cmpge(hi).all() && bhi.x > hi.x + 0.1);
    }

    /// A physical fact: a ray into a turned and tilted object meets what
    /// is there, and misses where nothing is.
    #[test]
    fn a_ray_into_a_turned_and_tilted_object_meets_what_is_there() {
        let mut scene = Scene::new(2.0);
        let pose = Pose::new(
            Vec3::new(3.0, -1.0, 0.5),
            Quat::from_euler(glam::EulerRot::ZYX, 0.7, 0.4, -0.9),
        );
        scene.insert(1u32, one(0), pose);
        let middle = pose.to_world(Vec3::splat(0.05));
        for from in [
            Vec3::new(-2.0, 0.0, 1.0),
            Vec3::new(3.0, 3.0, 3.0),
            Vec3::new(8.0, -4.0, -1.0),
        ] {
            let dir = (middle - from).normalize();
            let hits = scene.walk(from, dir, 20.0);
            assert_eq!(hits.len(), 1, "from {from}");
            let h = hits[0];
            assert_eq!((h.owner, h.voxel), (1, IVec3::ZERO));
            // It went in by a face that faces it.
            assert!(h.normal.dot(dir) < 0.0, "the face toward it");
            let at = from + dir * h.t_in;
            assert!(
                pose.to_local(at).cmpge(Vec3::splat(-1e-4)).all(),
                "in at the voxel"
            );
            // Aimed a voxel aside, it misses.
            let beside = pose.to_world(Vec3::new(0.05, 0.25, 0.05));
            assert!(
                scene
                    .walk(from, (beside - from).normalize(), 20.0)
                    .is_empty()
            );
        }
    }

    /// A physical fact: objects along a ray are met in the order they lie
    /// along it, whatever order they were put in the scene, each with its
    /// owner; a moved object is met where it is now.
    #[test]
    fn objects_along_a_ray_are_met_in_order_and_where_they_are() {
        let mut scene = Scene::new(1.0);
        scene.insert(
            7u32,
            one(2),
            Pose::new(Vec3::new(5.0, 0.0, 0.0), Quat::IDENTITY),
        );
        scene.insert(
            3u32,
            one(1),
            Pose::new(Vec3::new(2.0, 0.0, 0.0), Quat::IDENTITY),
        );
        let from = Vec3::new(0.0, 0.05, 0.05);
        let owners: Vec<u32> = scene
            .walk(from, Vec3::X, 10.0)
            .iter()
            .map(|h| h.owner)
            .collect();
        assert_eq!(owners, vec![3, 7]);
        // The first met is the nearest, and the next past what is left out.
        let first = |max: f32, keep: fn(u32) -> bool| {
            scene
                .first((from, Vec3::X, max), keep, |_| true)
                .map(|h| h.owner)
        };
        assert_eq!(first(10.0, |_| true), Some(3));
        assert_eq!(first(10.0, |k| k != 3), Some(7));
        assert_eq!(first(4.0, |k| k != 3), None);
        scene.set_pose(3, Pose::new(Vec3::new(8.0, 0.0, 0.0), Quat::IDENTITY));
        let owners: Vec<u32> = scene
            .walk(from, Vec3::X, 10.0)
            .iter()
            .map(|h| h.owner)
            .collect();
        assert_eq!(owners, vec![7, 3]);
        assert!(
            scene.walk(from, Vec3::X, 4.0).iter().all(|h| h.owner != 3),
            "out of reach"
        );
    }

    /// Each walk through `scene` of the ray from `from` along `dir` for
    /// `max` (m): the owners `first`, `walk_lazy` and `walk` meet
    /// (`clear_around` asked too). Each ends.
    fn every_walk(scene: &Scene<u32>, from: Vec3, dir: Vec3, max: f32) -> [Vec<u32>; 3] {
        let first = scene
            .first((from, dir, max), |_| true, |_| true)
            .map(|h| h.owner);
        let lazy = scene
            .walk_lazy((from, dir, max), |_| true)
            .map(|h| h.owner)
            .collect();
        let whole = scene.walk(from, dir, max).iter().map(|h| h.owner).collect();
        scene.clear_around((from, dir, max), 0.1, |_| true);
        [first.into_iter().collect(), lazy, whole]
    }

    /// A ray that is no ray (a point or a way not a number, or past
    /// anything a float can step through; a length not a number, or
    /// without end) meets nothing in a scene, and each walk ends; a ray
    /// without a way, or less of one than a float holds, ends too.
    #[test]
    fn a_ray_that_is_not_finite_meets_nothing_in_a_scene() {
        let mut scene = Scene::new(4.0);
        scene.insert(
            1u32,
            one(0),
            Pose::new(Vec3::new(5.0, 0.0, 0.0), Quat::IDENTITY),
        );
        let (from, dir) = (Vec3::new(0.0, 0.05, 0.05), Vec3::X);
        assert_eq!(
            every_walk(&scene, from, dir, 10.0),
            [vec![1], vec![1], vec![1]]
        );
        let nan = f32::NAN;
        for (from, dir, max) in [
            (Vec3::new(nan, 0.05, 0.05), dir, 10.0),
            (from, Vec3::new(nan, 0.0, 0.0), 10.0),
            (from, Vec3::new(1.0, 0.0, nan), 10.0),
            (from, dir, nan),
            (from, dir, f32::INFINITY),
            (from, Vec3::ZERO, f32::INFINITY),
            (Vec3::new(f32::INFINITY, 0.05, 0.05), Vec3::NEG_X, 10.0),
            (Vec3::new(-1e12, 0.05, 0.05), dir, 2e12),
            (Vec3::new(-1e30, 0.05, 0.05), dir, 1e31),
        ] {
            let met = every_walk(&scene, from, dir, max);
            assert!(met.iter().all(Vec::is_empty), "{from} {dir} {max}: {met:?}");
        }
        for dir in [
            Vec3::ZERO,
            Vec3::new(1e-40, 0.0, 0.0),
            Vec3::new(1e-45, -1e-40, 1e-39),
        ] {
            let met = every_walk(&scene, from, dir, 10.0);
            assert!(met.iter().all(Vec::is_empty), "{dir}: {met:?}");
        }
        // A long ray (as far as anything can be met) still meets what is
        // near.
        let met = every_walk(&scene, from, dir, 1e30);
        assert_eq!(met, [vec![1], vec![1], vec![1]]);
    }

    /// A ray along the grid's planes, or from a cell's corner, meets what
    /// is along it and ends; an object with no bricks, or one far out of
    /// any map, is met by no ray, and a ray toward it ends.
    #[test]
    fn rays_along_the_grid_and_toward_far_objects_end() {
        let mut scene = Scene::new(4.0);
        scene.insert(
            1u32,
            one(0),
            Pose::new(Vec3::new(8.0, 0.0, 0.0), Quat::IDENTITY),
        );
        scene.insert(
            2u32,
            Object::new(0.1),
            Pose::new(Vec3::new(4.0, 0.0, 0.0), Quat::IDENTITY),
        );
        let far = Vec3::new(1e9, 0.0, 0.0);
        scene.insert(3u32, one(1), Pose::new(far, Quat::IDENTITY));
        for (from, dir) in [
            (Vec3::new(0.0, 0.0, 0.0), Vec3::X),
            (Vec3::new(4.0, 0.0, 0.05), Vec3::X),
            (Vec3::new(8.0, 4.0, 0.0), Vec3::NEG_Y),
            (
                Vec3::new(4.0, 4.0, 4.0),
                (Vec3::new(8.05, 0.05, 0.05) - 4.0).normalize(),
            ),
        ] {
            assert_eq!(
                every_walk(&scene, from, dir, 20.0),
                [vec![1], vec![1], vec![1]],
                "{from}"
            );
        }
        let met = every_walk(&scene, Vec3::new(0.0, 0.05, 0.05), Vec3::X, 2e9);
        assert!(
            met.iter().all(|m| !m.contains(&3) && !m.contains(&2)),
            "{met:?}"
        );
        let met = every_walk(&scene, far + Vec3::new(-1.0, 0.05, 0.05), Vec3::X, 2.0);
        assert!(met.iter().all(Vec::is_empty), "{met:?}");
    }
}
