//! The moving things' bricks, made every frame: every object of the
//! engine's scene but the still matter (a body's parts, what it wears and
//! holds, every item, every piece broken loose) sampled on the drawing's
//! grid where it stands, into a sparse map of chunk columns over the
//! frame's region whose storage is kept from frame to frame. A voxel's
//! entry is its material and tone, marked `THING`: toned as the still
//! voxels are; or, for a thing of a paint group (a person's body, an
//! effect), the paint the frame gives its group for that material and
//! tone (`MovingMap::paints`): a body in its person's colours, seen
//! through by its own eyes; a tracer glowing.
//!
//! Each thing is kept as a copy at the drawing's density (`Dense`), every
//! voxel centre over its turned box asked of the copy in its own frame;
//! sampled again only when it moves or its object changes
//! (`Object::stamp`), else laid as it was. Each chunk column is built on
//! its own thread from the things over it, in the scene's order (a later
//! thing's voxel over an earlier's), so the map is the same on any number
//! of threads.

use std::collections::HashMap;

use glam::{IVec2, IVec3, Vec3};
use rayon::prelude::*;
use voxphys::matter::{Object, Pose};

use crate::constants::THING;
use crate::map::{Builder, Column, Entry, SIDE};
use crate::pack::record;

thread_local! {
    /// Each worker's builder and packed column, kept from frame to frame.
    static BUILDER: std::cell::RefCell<Option<(Builder, Column)>> = const { std::cell::RefCell::new(None) };
}

/// Sentinel stored in interior freed slots of `MovingMap::paints` so active
/// paint indices do not shift when transient effects or distant things leave.
const UNUSED_PAINT: (u32, u16) = (u32::MAX, 0);

/// Cache key for a `Dense` voxel copy: shared across every instance pointing to
/// the same `Object` revision and voxel size (e.g. authored body-part models).
type DenseKey = (u64, u64, u64, u32);

fn dense_key(t: &Sampled) -> DenseKey {
    let o = t.object;
    // Two clones can have the same local coat count and different stains.
    let owner = if o.has_coats() { t.key } else { 0 };
    (o.stamp(), owner, o.coat_stamp(), o.voxel_m().to_bits())
}

/// Conservative O(1) test whether `object` placed at `pose` can overlap
/// `region` (chunk columns at `d` voxels/m), using `Object::brick_bounds`.
pub(crate) fn overlaps_region(object: &Object, pose: Pose, region: Region, d: f32) -> bool {
    let Some((blo, bhi)) = object.brick_bounds() else {
        return false;
    };
    let s = object.voxel_m();
    let lo = blo.as_vec3() * s;
    let hi = bhi.as_vec3() * s;
    let mid = (lo + hi) * 0.5;
    let radius = (hi - lo).length() * 0.5 + 1.0 / d;
    let centre = pose.to_world(mid);
    let cell_m = SIDE as f32 / d;
    let rmin = region.min.as_vec2() * cell_m;
    let rmax = (region.max + IVec2::ONE).as_vec2() * cell_m;
    centre.x + radius >= rmin.x
        && centre.x - radius <= rmax.x
        && centre.y + radius >= rmin.y
        && centre.y - radius <= rmax.y
}

/// A thing as the frame samples it: its object, where it is, and what it
/// is kept by from frame to frame.
pub struct Sampled<'a> {
    pub object: &'a Object,
    pub pose: Pose,
    pub key: u64,
    /// Its paint group (`MovingMap::paints`), if it is painted.
    pub group: Option<u32>,
}

/// The still slot a thing's voxel names (none of the still owners': no
/// mark of the still matter's is looked up for it).
const THING_SLOT: u32 = 0x7ffe;

/// A voxel entry's material and tone.
fn code(e: Entry) -> u16 {
    (e & 0xffff) as u16
}

/// A painted voxel's entry: its paint's place + 1, shifted past the
/// partial bit (none: whole voxels).
fn painted(paint: u32) -> Entry {
    (paint + 1) << 1
}

/// Its box's (its frame's, m) corners in the world, placed at `pose`.
fn corners(pose: Pose, (lo, hi): (Vec3, Vec3)) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
        pose.to_world(Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        ))
    })
}

/// Its box in the world (m) at `pose`: least and most corners.
fn bounds(pose: Pose, bx: (Vec3, Vec3)) -> (Vec3, Vec3) {
    corners(pose, bx)
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), c| {
            (a.min(*c), b.max(*c))
        })
}

/// Whether sampled at `was` (on a grid of `d` a metre) it is as at `is`:
/// none of its box's corners an eighth of a voxel from where it was.
fn still(was: Pose, is: Pose, bx: (Vec3, Vec3), d: f32) -> bool {
    if was.at == is.at && was.rot == is.rot {
        return true;
    }
    let (a, b) = (corners(was, bx), corners(is, bx));
    let lim2 = (0.125 / d) * (0.125 / d);
    a.iter().zip(&b).all(|(a, b)| a.distance_squared(*b) < lim2)
}

/// A run of a thing's voxels in a voxel column: across and along in its
/// chunk column, from and to (not), its entry.
type Run = (i32, i32, i32, i32, Entry);

/// A thing's object laid out in an array over its box at the drawing's
/// density, each voxel its entry (0 none). A finer object (an item at 128
/// a metre) is kept coarser: a voxel of the copy is on where any of its
/// finer voxels is, in the material and tone most of them are.
struct Dense {
    last_frame: u64,
    /// Each material and tone among its voxels, once.
    codes: Vec<u16>,
    lo: IVec3,
    size: IVec3,
    voxel: f32,
    entries: Vec<Entry>,
}

impl Dense {
    fn of(o: &Object, d: f32) -> Self {
        let k = ((1.0 / d) / o.voxel_m()).round().max(1.0) as i32;
        let (lo, hi) = o.bounds().unwrap_or((IVec3::ZERO, IVec3::ZERO));
        let (lo, hi) = (
            lo.div_euclid(IVec3::splat(k)),
            (hi + (k - 1)).div_euclid(IVec3::splat(k)),
        );
        let size = (hi - lo).max(IVec3::ZERO);
        let index = |p: IVec3| {
            let q = p.div_euclid(IVec3::splat(k)) - lo;
            (q.x + size.x * (q.y + size.y * q.z)) as usize
        };
        let entry = |v: voxphys::matter::Voxel| THING | crate::still::entry(THING_SLOT, v);
        let mut entries = vec![0; (size.x * size.y * size.z).max(0) as usize];
        let mut each: Vec<(usize, Entry)> = o.voxels().map(|(p, v)| (index(p), entry(v))).collect();
        each.sort_unstable();
        for run in each.chunk_by(|a, b| a.0 == b.0) {
            let most = run
                .chunk_by(|a, b| a.1 == b.1)
                .max_by_key(|same| same.len())
                .and_then(|s| s.first());
            if let Some(&(i, e)) = most
                && let Some(slot) = entries.get_mut(i)
            {
                *slot = e;
            }
        }
        // Moving matter has no still-mark lookup. Paint blood and impact
        // scars in object space, before sampling into the frame's columns.
        for (p, coat) in o.coats() {
            if let Some((material, _)) = coat.laid
                && o.get(p).is_some()
                && let Some(slot) = entries.get_mut(index(p))
            {
                *slot = entry(voxphys::matter::Voxel::new(material, 0));
            }
        }
        let mut codes: Vec<u16> = entries
            .iter()
            .filter(|e| **e != 0)
            .map(|e| code(*e))
            .collect();
        codes.sort_unstable();
        codes.dedup();
        Self {
            last_frame: 0,
            codes,
            lo,
            size,
            voxel: o.voxel_m() * k as f32,
            entries,
        }
    }

    fn box_m(&self) -> (Vec3, Vec3) {
        (
            self.lo.as_vec3() * self.voxel,
            (self.lo + self.size).as_vec3() * self.voxel,
        )
    }

    #[inline]
    fn at_grid(&self, g: Vec3) -> Option<Entry> {
        let q = g.floor().as_ivec3();
        if q.x < 0
            || q.y < 0
            || q.z < 0
            || q.x >= self.size.x
            || q.y >= self.size.y
            || q.z >= self.size.z
        {
            return None;
        }
        let e = *self
            .entries
            .get((q.x + self.size.x * (q.y + self.size.y * q.z)) as usize)?;
        (e != 0).then_some(e)
    }

    /// The last of its voxels the line from `p` (in one) along `dir` (a
    /// unit) meets within `len`: what shows on top where a column's samples
    /// leave it at `p`. A sample a voxel apart can step over the corner of
    /// a turned thing's outer voxel into the one under it (a forearm's
    /// bone, a torso's muscle: inside, never seen); the line through the
    /// voxels between finds the outer one.
    fn top(&self, p: Vec3, dir: Vec3, len: f32) -> Option<Entry> {
        let inv_v = 1.0 / self.voxel;
        let lo_f = self.lo.as_vec3();
        let mut last = self.at_grid(p * inv_v - lo_f);
        // Fast path when `dir` is nearly aligned with +Z/-Z (upright body parts).
        if dir.x.abs() < 1e-4 && dir.y.abs() < 1e-4 {
            let step_z = if dir.z > 0.0 { 1.0 } else { -1.0 };
            let cur_z = (p.z * inv_v).floor();
            let next_edge = if dir.z > 0.0 { cur_z + 1.0 } else { cur_z };
            let t = (next_edge * self.voxel - p.z) / dir.z;
            if t < len {
                let g = Vec3::new(p.x * inv_v, p.y * inv_v, cur_z + step_z + 0.5) - lo_f;
                if let Some(e) = self.at_grid(g) {
                    last = Some(e);
                }
            }
            return last;
        }
        let mut cell = (p * inv_v).floor();
        let step = dir.signum();
        let next = |c: f32, s: f32| if s > 0.0 { c + 1.0 } else { c };
        let far = |c: f32, s: f32, p: f32, d: f32| {
            if d.abs() < 1e-9 {
                f32::INFINITY
            } else {
                (next(c, s) * self.voxel - p) / d
            }
        };
        let mut t = Vec3::new(
            far(cell.x, step.x, p.x, dir.x),
            far(cell.y, step.y, p.y, dir.y),
            far(cell.z, step.z, p.z, dir.z),
        );
        let delta =
            (Vec3::splat(self.voxel) / dir.abs().max(Vec3::splat(1e-9))).min(Vec3::splat(1e9));
        // A line a voxel long crosses at most three voxel faces.
        for _ in 0..4 {
            // The face it crosses first: x, y or z.
            let (at, face) = if t.x <= t.y && t.x <= t.z {
                (t.x, Vec3::X)
            } else if t.y <= t.z {
                (t.y, Vec3::Y)
            } else {
                (t.z, Vec3::Z)
            };
            if at >= len {
                break;
            }
            cell += step * face;
            t += delta * face;
            if let Some(e) = self.at_grid(cell + Vec3::splat(0.5) - lo_f) {
                last = Some(e);
            }
        }
        last
    }
}

/// A thing's voxels as sampled: its key, its object's stamp, the pose it
/// was sampled at, its world box, revision, and its runs by chunk column.
struct Runs {
    key: u64,
    stamp: DenseKey,
    pose: Pose,
    world_box: (Vec3, Vec3),
    rev: u64,
    last_frame: u64,
    by: HashMap<IVec2, Vec<Run>>,
}

/// Cached GPU record for one moving chunk column, reused across frames while
/// its overlapping things and the specific paint indices baked into it stay
/// unchanged.
struct CachedCol {
    sig: Vec<(u64, u64, Option<u32>)>,
    /// Each `(group, code, paint_index)` baked into `rec`.
    used_paints: Vec<(u32, u16, u32)>,
    top: u8,
    rec: Vec<u32>,
}

/// The moving things' sparse map over the frame's region.
#[derive(Default)]
pub struct MovingMap {
    /// The region's first chunk column and its size (chunk columns).
    pub origin: IVec2,
    pub size: IVec2,
    frame: u64,
    next_rev: u64,
    cache_nz: usize,
    generation: u64,
    slots: Vec<u32>,
    bins: Vec<Vec<u32>>,
    jobs: Vec<usize>,
    visible: Vec<usize>,
    sampled: Vec<Runs>,
    sampled_map: HashMap<u64, Runs>,
    dense: HashMap<DenseKey, Dense>,
    col_cache: HashMap<IVec2, CachedCol>,
    active_ccs: Vec<IVec2>,
    prev_active_ccs: Vec<IVec2>,
    dirty: Vec<(IVec2, usize)>,
    /// The highest voxel + 1 of any.
    pub tallest: u8,
    /// The frame's paints, in their order: each a paint group and a
    /// material and tone among its things' voxels (freed interior slots hold
    /// `UNUSED_PAINT` so active indices stay stable across frames).
    pub paints: Vec<(u32, u16)>,
    paint_seen: Vec<u64>,
    paint_at: HashMap<(u32, u16), u32>,
    new_paints: Vec<(u32, u16)>,
    free_paints: Vec<u32>,
}

/// A chunk-column rectangle, both corners kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub min: IVec2,
    pub max: IVec2,
}

impl MovingMap {
    /// Monotonic counter bumped whenever the moving columns' grid, active
    /// column list, or any active column record changed.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn index(&self, cc: IVec2) -> Option<usize> {
        let p = cc - self.origin;
        (p.x >= 0 && p.y >= 0 && p.x < self.size.x && p.y < self.size.y)
            .then(|| (p.y * self.size.x + p.x) as usize)
    }

    /// Writes each active moving chunk column's cached GPU record words into
    /// `dynamic` (starting at word `base`), and fills `d_slots` with each
    /// region slot's word offset + 1 (or 0 if empty).
    pub fn write_records(&self, base: u32, dynamic: &mut Vec<u32>, d_slots: &mut Vec<u32>) {
        dynamic.clear();
        d_slots.clear();
        d_slots.reserve(self.slots.len());
        for &s in &self.slots {
            let Some(k) = s.checked_sub(1) else {
                d_slots.push(0);
                continue;
            };
            let Some(cc) = self.active_ccs.get(k as usize) else {
                d_slots.push(0);
                continue;
            };
            let Some(cached) = self.col_cache.get(cc).filter(|c| c.top > 0) else {
                d_slots.push(0);
                continue;
            };
            let place = base + dynamic.len() as u32;
            dynamic.extend_from_slice(&cached.rec);
            d_slots.push(place + 1);
        }
    }

    /// The things sampled over chunk columns `region` at `d`, `nz` chunks
    /// tall.
    pub fn build(&mut self, things: &[Sampled], (region, d, nz): (Region, f32, usize)) {
        let prev_bounds = (self.origin, self.size);
        self.frame += 1;
        let frame = self.frame;
        let mut changed = false;
        if self.cache_nz != nz {
            self.col_cache.clear();
            self.sampled.clear();
            self.sampled_map.clear();
            self.cache_nz = nz;
            changed = true;
        }
        self.origin = region.min;
        self.size = (region.max - region.min + IVec2::ONE).max(IVec2::ZERO);
        let n = (self.size.x * self.size.y) as usize;
        self.slots.clear();
        self.slots.resize(n, 0);
        if self.bins.len() < n {
            self.bins.resize_with(n, Vec::new);
        }
        self.bins.iter_mut().take(n).for_each(Vec::clear);
        self.visible.clear();
        for (i, t) in things.iter().enumerate() {
            if overlaps_region(t.object, t.pose, region, d) {
                self.visible.push(i);
            }
        }
        for &ti in &self.visible {
            let Some(t) = things.get(ti) else {
                continue;
            };
            let key = dense_key(t);
            match self.dense.get_mut(&key) {
                Some(a) => {
                    a.last_frame = frame;
                }
                None => {
                    let mut dense = Dense::of(t.object, d);
                    dense.last_frame = frame;
                    self.dense.insert(key, dense);
                }
            }
        }
        // Many short-lived effects reuse a key with a new stamp every
        // frame. Only share dense copies that are actually in this view.
        self.dense.retain(|_, a| a.last_frame == frame);
        self.update_paints(things, frame);
        self.resample(things, (region, d, nz));
        for (k, runs) in self.sampled.iter().enumerate() {
            for cc in columns(runs.world_box, d, region) {
                if runs.by.get(&cc).is_none_or(Vec::is_empty) {
                    continue;
                }
                if let Some(bin) = self.index(cc).and_then(|i| self.bins.get_mut(i)) {
                    bin.push(k as u32);
                }
            }
        }
        let mut jobs = std::mem::take(&mut self.jobs);
        jobs.clear();
        jobs.extend(
            self.bins
                .iter()
                .take(n)
                .enumerate()
                .filter(|(_, b)| !b.is_empty())
                .map(|(i, _)| i),
        );
        let (origin, width) = (self.origin, self.size.x.max(1));
        std::mem::swap(&mut self.prev_active_ccs, &mut self.active_ccs);
        self.active_ccs.clear();
        self.active_ccs.reserve(jobs.len());
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.clear();
        for &slot in &jobs {
            let cc = origin + IVec2::new(slot as i32 % width, slot as i32 / width);
            self.active_ccs.push(cc);
            let Some(bin) = self.bins.get(slot) else {
                continue;
            };
            let hit = self.col_cache.get(&cc).is_some_and(|c| {
                c.sig.len() == bin.len()
                    && c.used_paints
                        .iter()
                        .all(|&(g, code, idx)| self.paint_at.get(&(g, code)) == Some(&idx))
                    && c.sig.iter().zip(bin).all(|(&(k, rev, g), &bi)| {
                        let thing_group = self
                            .visible
                            .get(bi as usize)
                            .and_then(|&ti| things.get(ti))
                            .and_then(|t| t.group);
                        self.sampled
                            .get(bi as usize)
                            .is_some_and(|r| r.key == k && r.rev == rev)
                            && thing_group == g
                    })
            });
            if !hit {
                dirty.push((cc, slot));
            }
        }
        if !dirty.is_empty() {
            changed = true;
            let (bins, visible, sampled, paint_at) =
                (&self.bins, &self.visible, &self.sampled, &self.paint_at);
            let build_one = |&(cc, slot): &(IVec2, usize)| -> (IVec2, CachedCol) {
                let mut rec = Vec::new();
                let mut sig = Vec::new();
                let mut used_paints: Vec<(u32, u16, u32)> = Vec::new();
                let mut top = 0u8;
                if let Some(bin) = bins.get(slot) {
                    sig.reserve(bin.len());
                    BUILDER.with_borrow_mut(|slot| {
                        let (b, col) =
                            slot.get_or_insert_with(|| (Builder::new(nz), Column::default()));
                        b.begin(nz);
                        for &k in bin {
                            let Some(thing) = sampled.get(k as usize) else {
                                continue;
                            };
                            let group = visible
                                .get(k as usize)
                                .and_then(|&ti| things.get(ti))
                                .and_then(|t| t.group);
                            sig.push((thing.key, thing.rev, group));
                            for &(x, y, from, to, e) in thing.by.get(&cc).into_iter().flatten() {
                                let e = match group {
                                    Some(g) => {
                                        let c = code(e);
                                        match paint_at.get(&(g, c)) {
                                            Some(&p) => {
                                                if !used_paints.contains(&(g, c, p)) {
                                                    used_paints.push((g, c, p));
                                                }
                                                painted(p)
                                            }
                                            None => e,
                                        }
                                    }
                                    None => e,
                                };
                                b.put(x, y, from, to, e);
                            }
                        }
                        b.pack(col);
                        top = col.top;
                        record(col, &mut rec);
                    });
                }
                (
                    cc,
                    CachedCol {
                        sig,
                        used_paints,
                        top,
                        rec,
                    },
                )
            };
            let rebuilt: Vec<(IVec2, CachedCol)> = if dirty.len() >= 4 {
                dirty.par_iter().map(build_one).collect()
            } else {
                dirty.iter().map(build_one).collect()
            };
            for (cc, cached) in rebuilt {
                self.col_cache.insert(cc, cached);
            }
        }
        self.dirty = dirty;
        self.tallest = 0;
        for (k, (&slot, &cc)) in jobs.iter().zip(&self.active_ccs).enumerate() {
            if let Some(c) = self.col_cache.get(&cc) {
                self.tallest = self.tallest.max(c.top);
                if c.top > 0
                    && let Some(s) = self.slots.get_mut(slot)
                {
                    *s = k as u32 + 1;
                }
            }
        }
        if frame.is_multiple_of(64) && self.col_cache.len() > self.active_ccs.len() * 2 + 64 {
            let keep: std::collections::HashSet<IVec2> = self.active_ccs.iter().copied().collect();
            self.col_cache.retain(|cc, _| keep.contains(cc));
        }
        if changed
            || prev_bounds != (self.origin, self.size)
            || self.active_ccs != self.prev_active_ccs
        {
            self.generation += 1;
        }
        self.jobs = jobs;
    }

    /// Updates `self.paints` and `self.paint_at` for visible things while
    /// keeping existing `(group, code)` entries at their previous indices so
    /// unrelated cached columns stay valid when effects or distant things
    /// enter or leave.
    fn update_paints(&mut self, things: &[Sampled], frame: u64) {
        self.new_paints.clear();
        for &ti in &self.visible {
            let Some(t) = things.get(ti) else {
                continue;
            };
            let (Some(g), Some(dense)) = (t.group, self.dense.get(&dense_key(t))) else {
                continue;
            };
            for &c in &dense.codes {
                if let Some(&idx) = self.paint_at.get(&(g, c)) {
                    if let Some(seen) = self.paint_seen.get_mut(idx as usize) {
                        *seen = frame;
                    }
                } else {
                    self.new_paints.push((g, c));
                }
            }
        }
        self.free_paints.clear();
        for (i, seen) in self.paint_seen.iter().enumerate() {
            if *seen != frame
                && let Some(slot) = self.paints.get_mut(i)
            {
                if *slot != UNUSED_PAINT {
                    self.paint_at.remove(slot);
                    *slot = UNUSED_PAINT;
                }
                self.free_paints.push(i as u32);
            }
        }
        for (g, c) in self.new_paints.drain(..) {
            if self.paint_at.contains_key(&(g, c)) {
                continue;
            }
            if let Some(idx) = self.free_paints.pop() {
                if let Some(slot) = self.paints.get_mut(idx as usize) {
                    *slot = (g, c);
                }
                if let Some(seen) = self.paint_seen.get_mut(idx as usize) {
                    *seen = frame;
                }
                self.paint_at.insert((g, c), idx);
            } else {
                let idx = self.paints.len() as u32;
                self.paints.push((g, c));
                self.paint_seen.push(frame);
                self.paint_at.insert((g, c), idx);
            }
        }
        while self.paints.last() == Some(&UNUSED_PAINT) {
            self.paints.pop();
            self.paint_seen.pop();
        }
        if self.paints.len() > self.paint_at.len() * 2 + 128 {
            self.paint_at.clear();
            let mut write = 0usize;
            for read in 0..self.paints.len() {
                let Some(&pair) = self.paints.get(read) else {
                    continue;
                };
                if pair == UNUSED_PAINT {
                    continue;
                }
                if let Some(dst) = self.paints.get_mut(write) {
                    *dst = pair;
                }
                if let Some(seen) = self.paint_seen.get_mut(write) {
                    *seen = frame;
                }
                self.paint_at.insert(pair, write as u32);
                write += 1;
            }
            self.paints.truncate(write);
            self.paint_seen.truncate(write);
        }
    }

    /// Each visible thing's chunk columns over `region` sampled where not kept:
    /// all of a thing that moved or whose object changed, else only those
    /// it was not sampled over before; in `things`' order.
    fn resample(&mut self, things: &[Sampled], (region, d, nz): (Region, f32, usize)) {
        let frame = self.frame;
        for r in self.sampled.drain(..) {
            self.sampled_map.insert(r.key, r);
        }
        let dense = &self.dense;
        let box_of = |t: &Sampled| {
            dense
                .get(&dense_key(t))
                .map_or((Vec3::ZERO, Vec3::ZERO), Dense::box_m)
        };
        for &ti in &self.visible {
            let Some(t) = things.get(ti) else {
                continue;
            };
            let (key, stamp, bx) = (t.key, dense_key(t), box_of(t));
            let kept = self
                .sampled_map
                .remove(&key)
                .filter(|r| r.stamp == stamp && still(r.pose, t.pose, bx, d));
            let mut runs = match kept {
                Some(r) => r,
                None => {
                    self.next_rev += 1;
                    Runs {
                        key,
                        stamp,
                        pose: t.pose,
                        world_box: bounds(t.pose, bx),
                        rev: self.next_rev,
                        last_frame: frame,
                        by: HashMap::new(),
                    }
                }
            };
            runs.last_frame = frame;
            self.sampled.push(runs);
        }
        if frame.is_multiple_of(64) {
            self.sampled_map
                .retain(|_, r| frame.saturating_sub(r.last_frame) < 64);
        }
        let todo: Vec<(usize, IVec2)> = self
            .sampled
            .iter()
            .enumerate()
            .flat_map(|(i, runs)| {
                columns(runs.world_box, d, region)
                    .filter(|cc| !runs.by.contains_key(cc))
                    .map(move |cc| (i, cc))
            })
            .collect();
        if todo.is_empty() {
            return;
        }
        let (visible, sampled, dense) = (&self.visible, &self.sampled, &self.dense);
        let sample_one = |&(i, cc): &(usize, IVec2)| {
            let ti = *visible.get(i)?;
            let t = things.get(ti)?;
            let runs = sampled.get(i)?;
            let array = dense.get(&dense_key(t))?;
            Some((
                i,
                cc,
                sample((runs.pose, array), runs.world_box, cc, (d, nz)),
            ))
        };
        let made: Vec<(usize, IVec2, Vec<Run>)> = if todo.len() >= 4 {
            todo.par_iter().filter_map(sample_one).collect()
        } else {
            todo.iter().filter_map(sample_one).collect()
        };
        for (i, cc, runs) in made {
            if let Some(r) = self.sampled.get_mut(i) {
                let non_empty = !runs.is_empty();
                r.by.insert(cc, runs);
                if non_empty {
                    self.next_rev += 1;
                    r.rev = self.next_rev;
                }
            }
        }
    }
}

/// The chunk columns of `region` under the box from `lo` to `hi` (metres),
/// at `d` voxels a metre.
fn columns((lo, hi): (Vec3, Vec3), d: f32, region: Region) -> impl Iterator<Item = IVec2> {
    let cc = |p: Vec3| (p.truncate() * d).floor().as_ivec2() >> 4_i32;
    let (c0, c1) = (cc(lo).max(region.min), cc(hi).min(region.max));
    (c0.y..=c1.y).flat_map(move |y| (c0.x..=c1.x).map(move |x| IVec2::new(x, y)))
}

/// A thing at `pose` sampled over chunk column `cc` on the world's grid at
/// `d` (`nz` chunks tall): each world voxel's centre over its box asked of
/// its copy, each run of one entry.
fn sample(
    (pose, dense): (Pose, &Dense),
    (wlo, whi): (Vec3, Vec3),
    cc: IVec2,
    (d, nz): (f32, usize),
) -> Vec<Run> {
    let mut out = Vec::new();
    let bx = dense.box_m();
    let top = (nz as i32 * SIDE).min(255);
    let (lo, hi) = (
        (wlo.truncate() * d).floor().as_ivec2(),
        (whi.truncate() * d).floor().as_ivec2(),
    );
    let base = cc * SIDE;
    let (x0, x1) = ((lo.x - base.x).max(0), (hi.x - base.x).min(SIDE - 1));
    let (y0, y1) = ((lo.y - base.y).max(0), (hi.y - base.y).min(SIDE - 1));
    if x0 > x1 || y0 > y1 {
        return out;
    }
    let inv_d = 1.0 / d;
    let inv_v = 1.0 / dense.voxel;
    let lo_f = dense.lo.as_vec3();
    // The world's axes in the thing's frame: incremental linear stepping per
    // column instead of quaternion rotation at every (x, y).
    let rot_inv = pose.rot.inverse();
    let up = rot_inv * Vec3::Z;
    let dx = (rot_inv * Vec3::X) * inv_d;
    let dy = (rot_inv * Vec3::Y) * inv_d;
    let g_step = up * (inv_d * inv_v);
    let foot0 = Vec3::new(
        ((base.x + x0) as f32 + 0.5) * inv_d,
        ((base.y + y0) as f32 + 0.5) * inv_d,
        0.0,
    );
    let mut o_row = pose.to_local(foot0);
    for y in y0..=y1 {
        let mut o = o_row;
        for x in x0..=x1 {
            if let Some((t0, t1)) = through_box(o, up, bx) {
                let k0 = ((t0 * d - 0.5).floor() as i32).max(0);
                let k1 = ((t1 * d - 0.5).ceil() as i32 + 1).min(top);
                let mut run: Option<(i32, Entry)> = None;
                let mut g = (o + up * ((k0 as f32 + 0.5) * inv_d)) * inv_v - lo_f;
                for k in k0..=k1 {
                    let here = (k < k1).then(|| dense.at_grid(g)).flatten();
                    g += g_step;
                    match (run, here) {
                        (Some((_, e)), Some(h)) if h == e => {}
                        (Some((from, e)), None) => {
                            // Its top: what the line from its last sample meets
                            // last (`Dense::top`).
                            let last = o + up * ((k as f32 - 0.5) * inv_d);
                            match dense.top(last, up, inv_d).filter(|t| *t != e) {
                                Some(t) if from < k - 1 => {
                                    out.push((x, y, from, k - 1, e));
                                    out.push((x, y, k - 1, k, t));
                                }
                                t => out.push((x, y, from, k, t.unwrap_or(e))),
                            }
                            run = None;
                        }
                        (Some((from, e)), _) => {
                            out.push((x, y, from, k, e));
                            run = here.map(|h| (k, h));
                        }
                        (None, Some(h)) => run = Some((k, h)),
                        (None, None) => {}
                    }
                }
            }
            o += dx;
        }
        o_row += dy;
    }
    out
}

/// Where the line `o + t·dir` is inside the box `(lo, hi)`: its first and
/// last `t`, if it meets it.
#[inline]
fn through_box(o: Vec3, dir: Vec3, (lo, hi): (Vec3, Vec3)) -> Option<(f32, f32)> {
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    if dir.x.abs() < 1e-9 {
        if o.x < lo.x || o.x > hi.x {
            return None;
        }
    } else {
        let inv = 1.0 / dir.x;
        let (a, b) = ((lo.x - o.x) * inv, (hi.x - o.x) * inv);
        (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
    }
    if dir.y.abs() < 1e-9 {
        if o.y < lo.y || o.y > hi.y {
            return None;
        }
    } else {
        let inv = 1.0 / dir.y;
        let (a, b) = ((lo.y - o.y) * inv, (hi.y - o.y) * inv);
        (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
    }
    if dir.z.abs() < 1e-9 {
        if o.z < lo.z || o.z > hi.z {
            return None;
        }
    } else {
        let inv = 1.0 / dir.z;
        let (a, b) = ((lo.z - o.z) * inv, (hi.z - o.z) * inv);
        (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
    }
    (t0 <= t1).then_some((t0, t1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use voxphys::matter::{MaterialId, Voxel};

    fn cube(tone: u8) -> Object {
        let mut o = Object::new(1.0 / 32.0);
        for x in 0..4 {
            for y in 0..4 {
                for z in 0..4 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(1), tone)));
                }
            }
        }
        o
    }

    #[test]
    fn stationary_body_repaints_when_only_its_coat_changes() {
        let mut body = cube(0);
        let mut map = MovingMap::default();
        let mut draw = |body: &Object| {
            let item = Sampled {
                object: body,
                key: 1,
                pose: Pose::new(Vec3::ZERO, Quat::IDENTITY),
                group: None,
            };
            let region = Region { min: IVec2::ZERO, max: IVec2::ONE };
            map.build(&[item], (region, 32., 4));
            map.col_cache[&IVec2::ZERO].rec.clone()
        };
        let before = draw(&body);
        body.lay_coat(IVec3::ONE, MaterialId(2), 0.025);
        assert_ne!(draw(&body), before);
        assert_eq!(body.get(IVec3::ONE).unwrap().material, MaterialId(1));
    }

    #[test]
    fn replacing_a_model_retires_its_old_dense_voxels() {
        let mut map = MovingMap::default();
        let region = Region {
            min: IVec2::ZERO,
            max: IVec2::ONE,
        };
        for tone in 0..32 {
            let model = cube(tone);
            let item = Sampled {
                object: &model,
                key: 1,
                pose: Pose::new(Vec3::ZERO, Quat::IDENTITY),
                group: None,
            };
            map.build(&[item], (region, 32., 4));
            assert_eq!(map.dense.len(), 1, "replaced geometry still cached");
        }
    }

    #[test]
    fn transient_effect_does_not_invalidate_unrelated_painted_columns() {
        let body = cube(2);
        let flash = cube(5);
        let region = Region {
            min: IVec2::new(-2, -2),
            max: IVec2::new(2, 2),
        };
        let base_things = [Sampled {
            object: &body,
            pose: Pose::new(Vec3::new(0.1, 0.1, 0.0), Quat::IDENTITY),
            key: 1,
            group: Some(0),
        }];
        let mut map = MovingMap::default();
        map.build(&base_things, (region, 32.0, 4));
        let gen0 = map.generation();
        let rec_before = map.col_cache[&IVec2::ZERO].rec.clone();

        // Identical second frame keeps generation unchanged (no redundant upload).
        map.build(&base_things, (region, 32.0, 4));
        assert_eq!(map.generation(), gen0);

        // Adding a glow effect in a separate chunk column keeps the body's paint
        // index and cached column record intact.
        let with_flash = [
            Sampled {
                object: &body,
                pose: Pose::new(Vec3::new(0.1, 0.1, 0.0), Quat::IDENTITY),
                key: 1,
                group: Some(0),
            },
            Sampled {
                object: &flash,
                pose: Pose::new(Vec3::new(0.7, 0.1, 0.0), Quat::IDENTITY),
                key: 2,
                group: Some(1),
            },
        ];
        map.build(&with_flash, (region, 32.0, 4));
        assert_eq!(map.col_cache[&IVec2::ZERO].rec, rec_before);

        // Removing the flash trims the trailing paint slot without shifting group 0.
        map.build(&base_things, (region, 32.0, 4));
        assert_eq!(map.col_cache[&IVec2::ZERO].rec, rec_before);
        assert_eq!(map.paints.len(), 1);
    }

    #[test]
    fn region_culling_skips_offscreen_things_and_shares_dense_models() {
        let shared_model = cube(3);
        let region = Region {
            min: IVec2::new(0, 0),
            max: IVec2::new(2, 2),
        };
        let things = [
            Sampled {
                object: &shared_model,
                pose: Pose::new(Vec3::new(0.2, 0.2, 0.0), Quat::IDENTITY),
                key: 10,
                group: Some(0),
            },
            Sampled {
                object: &shared_model,
                pose: Pose::new(Vec3::new(0.8, 0.2, 0.0), Quat::IDENTITY),
                key: 11,
                group: Some(1),
            },
            Sampled {
                object: &shared_model,
                pose: Pose::new(Vec3::new(80.0, 80.0, 0.0), Quat::IDENTITY),
                key: 12,
                group: Some(2),
            },
        ];
        let mut map = MovingMap::default();
        map.build(&things, (region, 32.0, 4));
        assert_eq!(map.visible.len(), 2, "far off-screen thing culled");
        assert_eq!(
            map.dense.len(),
            1,
            "identical model objects share one Dense copy"
        );
        assert!(
            !map.paints.iter().any(|&(g, _)| g == 2),
            "off-screen thing must not populate paints"
        );
    }

    #[test]
    fn increasing_nz_invalidates_clipped_sampled_runs() {
        let mut tall = Object::new(1.0 / 32.0);
        tall.set(IVec3::new(1, 1, 20), Some(Voxel::new(MaterialId(1), 0)));
        let region = Region {
            min: IVec2::ZERO,
            max: IVec2::ZERO,
        };
        let things = [Sampled {
            object: &tall,
            pose: Pose::new(Vec3::ZERO, Quat::IDENTITY),
            key: 42,
            group: None,
        }];
        let mut map = MovingMap::default();
        // nz = 1 clips height to 16 voxels, so the voxel at z = 20 is clipped out.
        map.build(&things, (region, 32.0, 1));
        assert_eq!(map.tallest, 0);
        // Growing nz to 2 must resample rather than reusing the clipped Runs.
        map.build(&things, (region, 32.0, 2));
        assert_eq!(map.tallest, 21);
    }
}
