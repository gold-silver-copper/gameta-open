//! The GPU's map of the still matter: the engine's one still object laid
//! into the brick map's chunk columns (`map`) at the drawing's density,
//! each voxel's entry naming its owner (the still matter, slot 0), its
//! material and its tone. Built whole when the world comes; after, only the
//! chunk columns about each change the world logs (`World::changes`) are
//! laid again, and all of them if the still matter changed and the log
//! says nowhere (or no longer reaches back). Each chunk column keeps a
//! generation, so the GPU's copy knows which to take again. Only what
//! stands from nought up is laid: the ground under it is drawn from its
//! recipe (`tables::ground_map`).

use std::collections::{BTreeSet, VecDeque};

use glam::{IVec2, IVec3, Vec2};
use rayon::prelude::*;
use voxphys::matter::{BRICK, Object, Voxel};

use crate::map::{Builder, Column, Entry, SIDE};

/// The drawing's voxels a metre (a voxel a world pixel).
pub const DENSITY: f32 = 32.0;

/// Sky occlusion lattice spacing in voxels (8 voxels = 0.25 m, 2×2 points/chunk).
pub const SKY_CELL: u32 = 8;
/// Vertical layers baked per occluded column (10 × 0.25 m = 2.5 m).
const SKY_LAYERS: usize = 10;
/// Chunk-column search radius for sky occlusion (~3.5 m).
const SKY_RADIUS_CHUNKS: i32 = 7;
/// Minimum baked sky share in deep enclosed corners (keeps sight reach sane).
const SKY_FLOOR: f32 = 0.36;

/// How many chunk columns' new generations the map's log keeps.
const LOG: usize = 1 << 16;

/// A still voxel's entry: its owner's slot, its material and its tone.
pub fn entry(slot: u32, voxel: Voxel) -> Entry {
    ((slot + 1) << 16) | (u32::from(voxel.material.0) << 8) | u32::from(voxel.tone)
}

/// What the map was last laid from: the still object's stamp, its bricks' box,
/// and the world's change log's generation.
type Seen = (u64, Option<(glam::IVec3, glam::IVec3)>, u64);

/// A chunk column of the map, and its generation.
#[derive(Debug, Clone, Default)]
pub struct WCol {
    pub map: Column,
    pub generation: u32,
}

/// The still matter's voxels at the drawing's density (empty, no chunk
/// tall, until the first `follow` lays it).
#[derive(Default)]
pub struct StillMap {
    /// Chunks a chunk column holds up.
    pub nz: usize,
    origin: IVec2,
    size: IVec2,
    cols: Vec<Option<Box<WCol>>>,
    /// Coarse 0.25 m opaque bitmasks per chunk column (2×2 sub-columns, 16 height layers).
    occ: Vec<[u16; 4]>,
    /// Persistent flattened `(size.x*2) × (size.y*2)` occupancy grid updated in O(1) per dirty chunk.
    flat_occ: Vec<u16>,
    /// The highest voxel + 1 laid.
    pub tallest: u8,
    gens: u32,
    log: VecDeque<(u32, usize)>,
    forgotten: u32,
    /// The still object's stamp, its box and the world's change log's
    /// generation last laid from.
    seen: Option<Seen>,
    /// Bumped when the map is laid anew (a new world): the GPU's copy is
    /// emptied.
    pub id: u64,
}

impl StillMap {
    pub fn generation(&self) -> u32 {
        self.gens
    }

    /// Its grid of chunk columns: the first and how many across and along.
    pub fn grid(&self) -> (IVec2, IVec2) {
        (self.origin, self.size)
    }

    fn index(&self, cc: IVec2) -> Option<usize> {
        let p = cc - self.origin;
        (p.x >= 0 && p.y >= 0 && p.x < self.size.x && p.y < self.size.y)
            .then(|| (p.y * self.size.x + p.x) as usize)
    }

    fn cell(&self, i: usize) -> IVec2 {
        let w = self.size.x.max(1);
        self.origin + IVec2::new(i as i32 % w, i as i32 / w)
    }

    /// The chunk columns that took a new generation after `generation`, if
    /// the log still reaches back that far.
    pub fn changed_since(&self, generation: u32) -> Option<Vec<(IVec2, &WCol)>> {
        if self.forgotten > generation {
            return None;
        }
        let first = self.log.partition_point(|&(g, _)| g <= generation);
        let cols = self
            .log
            .range(first..)
            .filter_map(|&(_, i)| self.cols.get(i)?.as_deref().map(|c| (self.cell(i), c)));
        Some(cols.collect())
    }

    /// Every chunk column built: where, and it.
    #[cfg(test)]
    pub fn cols(&self) -> impl Iterator<Item = (IVec2, &WCol)> {
        self.cols
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.as_deref().map(|c| (self.cell(i), c)))
    }

    /// Every chunk column built within `region`: where, and it.
    pub fn cols_in(&self, region: crate::moving::Region) -> impl Iterator<Item = (IVec2, &WCol)> {
        let lo = region.min.max(self.origin);
        let hi = region.max.min(self.origin + self.size - IVec2::ONE);
        let w = self.size.x;
        let origin = self.origin;
        let cols = &self.cols;
        (lo.y..=hi.y).flat_map(move |y| {
            let row = ((y - origin.y) * w) as usize;
            (lo.x..=hi.x).filter_map(move |x| {
                let i = row + (x - origin.x) as usize;
                cols.get(i)?.as_deref().map(|c| (IVec2::new(x, y), c))
            })
        })
    }

    fn stamp(&mut self, i: usize) -> u32 {
        self.gens += 1;
        self.log.push_back((self.gens, i));
        if self.log.len() > LOG
            && let Some((g, _)) = self.log.pop_front()
        {
            self.forgotten = g;
        }
        self.gens
    }

    /// The map follows the still object: laid whole for a new world (or
    /// when it grows past the map's box), else the chunk columns about the
    /// world's logged changes since it last looked.
    #[cfg(test)]
    pub fn follow(&mut self, still: &Object, changes: &gunfight_sim::world::Changes) {
        self.follow_with_clear(still, changes, &[false; 256]);
    }

    /// Follows the still object, treating materials flagged in `clear_mat` as
    /// transparent to baked sky occlusion.
    pub fn follow_with_clear(
        &mut self,
        still: &Object,
        changes: &gunfight_sim::world::Changes,
        clear_mat: &[bool; 256],
    ) {
        let stamp = still.stamp();
        let bounds = still.brick_bounds();
        let generation = changes.generation();
        let fresh = match self.seen {
            None => true,
            Some((seen_stamp, _, g)) => {
                stamp < seen_stamp || generation < g || !self.fits(still, bounds)
            }
        };
        if fresh {
            self.begin(still, clear_mat);
        } else if let Some((seen_stamp, _, g)) = self.seen {
            if seen_stamp == stamp {
                return;
            }
            let d = DENSITY;
            let mut dirty = BTreeSet::new();
            match changes.since(g) {
                Some(boxes) => {
                    for (lo, hi) in boxes {
                        let m = IVec2::splat(2);
                        let (lo, hi) = (
                            (lo * d).floor().as_ivec2() - m,
                            (hi * d).ceil().as_ivec2() + m,
                        );
                        for cy in (lo.y >> 4)..=(hi.y >> 4) {
                            for cx in (lo.x >> 4)..=(hi.x >> 4) {
                                dirty.extend(self.index(IVec2::new(cx, cy)));
                            }
                        }
                    }
                }
                None => dirty.extend(0..self.cols.len()),
            }
            // The matter changed and the log says nowhere: all of it.
            if dirty.is_empty() {
                dirty.extend(0..self.cols.len());
            }
            let todo: Vec<usize> = dirty.into_iter().collect();
            self.build(still, &todo, clear_mat, false);
        }
        self.seen = Some((stamp, bounds, generation));
    }

    /// True when `bounds` lies entirely within the already-allocated `(origin, size, nz)` grid.
    /// Destruction that shrinks `still.brick_bounds()` therefore stays on the fast incremental path.
    fn fits(&self, still: &Object, bounds: Option<(glam::IVec3, glam::IVec3)>) -> bool {
        let Some((lo, hi)) = bounds else {
            return true;
        };
        let s = still.voxel_m();
        let chunk = |v: glam::IVec3| v.truncate().as_vec2() * s * DENSITY / 16.0;
        let (c0, c1) = (chunk(lo).floor().as_ivec2(), chunk(hi).ceil().as_ivec2());
        let top = (hi.z as f32 * s * DENSITY).max(0.0);
        let need_nz = ((top / 16.0).ceil() as usize).clamp(1, 16);
        c0.x >= self.origin.x
            && c0.y >= self.origin.y
            && c1.x <= self.origin.x + self.size.x
            && c1.y <= self.origin.y + self.size.y
            && need_nz <= self.nz
    }

    /// The map begun again over the still object's box, every chunk column
    /// laid.
    fn begin(&mut self, still: &Object, clear_mat: &[bool; 256]) {
        let s = still.voxel_m();
        let (lo, hi) = still.brick_bounds().unwrap_or_default();
        let chunk = |v: glam::IVec3| v.truncate().as_vec2() * s * DENSITY / 16.0;
        let (c0, c1) = (chunk(lo).floor().as_ivec2(), chunk(hi).ceil().as_ivec2());
        self.origin = c0;
        self.size =
            IVec2::new(c1.x.saturating_sub(c0.x), c1.y.saturating_sub(c0.y)).max(IVec2::ZERO);
        let top = (hi.z as f32 * s * DENSITY).max(0.0);
        self.nz = ((top / 16.0).ceil() as usize).clamp(1, 16);
        // Pool slots and shader lookups address the entire row-major grid.
        // Leave empty columns unbuilt, but never truncate the later rows.
        let count = (self.size.x as usize).saturating_mul(self.size.y as usize);
        self.cols = (0..count).map(|_| None).collect();
        self.occ = vec![[0u16; 4]; count];
        let gw = (self.size.x.max(0) as usize) * 2;
        let gh = (self.size.y.max(0) as usize) * 2;
        self.flat_occ = vec![0u16; gw * gh];
        self.log.clear();
        self.forgotten = self.gens;
        self.tallest = 0;
        self.id += 1;
        // On 1:1 brick grids, discover only chunk columns that actually hold
        // bricks at z >= 0 instead of probing every empty ground column.
        let todo: Vec<usize> = if (s * DENSITY - 1.0).abs() < 1e-6 && SIDE == 2 * BRICK {
            let mut present = vec![false; count];
            for key in still.brick_keys() {
                if key.z < 0 {
                    continue;
                }
                let cc = IVec2::new(key.x.div_euclid(2), key.y.div_euclid(2));
                if let Some(i) = self.index(cc)
                    && let Some(slot) = present.get_mut(i)
                {
                    *slot = true;
                }
            }
            present
                .into_iter()
                .enumerate()
                .filter_map(|(i, p)| p.then_some(i))
                .collect()
        } else {
            (0..self.cols.len()).collect()
        };
        self.build(still, &todo, clear_mat, true);
    }

    /// Chunk columns `todo` laid again from the still object, on as many
    /// threads as there are, followed by parallel baked directional sky
    /// occlusion over affected columns and their neighbourhood.
    fn build(&mut self, still: &Object, todo: &[usize], clear_mat: &[bool; 256], whole: bool) {
        let nz = self.nz;
        let made: Vec<(usize, Column, [u16; 4])> = todo
            .par_iter()
            .map_init(
                || Builder::new(nz),
                |b, &i| {
                    let mut map = Column::default();
                    let occ = build_col(still, (self.cell(i), nz), clear_mat, b, &mut map);
                    (i, map, occ)
                },
            )
            .collect();
        let mut occ_changed: Vec<usize> = Vec::new();
        let mut updated_geom: Vec<usize> = Vec::new();
        for (i, map, occ) in made {
            let prev_occ = self.occ.get(i).copied().unwrap_or([0; 4]);
            if prev_occ != occ {
                if let Some(slot) = self.occ.get_mut(i) {
                    *slot = occ;
                }
                let w = self.size.x.max(1) as usize;
                let gw = w * 2;
                let px = i % w;
                let py = i / w;
                let gx0 = px * 2;
                let gy0 = py * 2;
                if let Some(s) = self.flat_occ.get_mut(gy0 * gw + gx0) {
                    *s = occ[0];
                }
                if let Some(s) = self.flat_occ.get_mut(gy0 * gw + gx0 + 1) {
                    *s = occ[1];
                }
                if let Some(s) = self.flat_occ.get_mut((gy0 + 1) * gw + gx0) {
                    *s = occ[2];
                }
                if let Some(s) = self.flat_occ.get_mut((gy0 + 1) * gw + gx0 + 1) {
                    *s = occ[3];
                }
                occ_changed.push(i);
            }
            if map.top == 0 && self.cols.get(i).is_none_or(Option::is_none) {
                continue;
            }
            self.tallest = self.tallest.max(map.top);
            let generation = self.stamp(i);
            updated_geom.push(i);
            if let Some(col) = self.cols.get_mut(i) {
                match col {
                    Some(c) => {
                        c.map = map;
                        c.generation = generation;
                    }
                    c => *c = Some(Box::new(WCol { map, generation })),
                }
            }
        }
        // Re-bake sky occlusion for affected chunks (whole map on initial load,
        // or ±SKY_RADIUS_CHUNKS around any chunk whose opaque mask changed).
        let sky_todo: Vec<usize> = if whole {
            if self.occ.iter().any(|o| *o != [0; 4]) {
                (0..self.cols.len()).collect()
            } else {
                Vec::new()
            }
        } else if occ_changed.is_empty() {
            updated_geom
        } else {
            let mut set = BTreeSet::new();
            for &i in &updated_geom {
                set.insert(i);
            }
            for &i in &occ_changed {
                let c = self.cell(i);
                for dy in -SKY_RADIUS_CHUNKS..=SKY_RADIUS_CHUNKS {
                    for dx in -SKY_RADIUS_CHUNKS..=SKY_RADIUS_CHUNKS {
                        set.extend(self.index(c + IVec2::new(dx, dy)));
                    }
                }
            }
            set.into_iter().collect()
        };
        if sky_todo.is_empty() {
            return;
        }
        let origin = self.origin;
        let size = self.size;
        let occ_ref = &self.occ;
        let near_occ = if whole {
            Some(dilate_occ_presence(occ_ref, size, SKY_RADIUS_CHUNKS))
        } else {
            None
        };
        let flat_occ = &self.flat_occ;
        let baked: Vec<(usize, u8, Vec<u8>)> = sky_todo
            .par_iter()
            .filter_map(|&i| {
                if let Some(mask) = near_occ.as_ref()
                    && !mask.get(i).copied().unwrap_or(false)
                {
                    return None;
                }
                let cc = origin + IVec2::new(i as i32 % size.x.max(1), i as i32 / size.x.max(1));
                let sky = bake_col_sky_flat(flat_occ, occ_ref, origin, size, cc, whole);
                Some((i, if sky.is_empty() { 0 } else { SKY_LAYERS as u8 }, sky))
            })
            .collect();
        for (i, layers, sky) in baked {
            let existing = self.cols.get(i).and_then(Option::as_deref);
            let same = existing.is_some_and(|c| c.map.sky_layers == layers && c.map.sky == sky);
            if same || (layers == 0 && existing.is_none()) {
                continue;
            }
            let generation = self.stamp(i);
            if let Some(col) = self.cols.get_mut(i) {
                match col {
                    Some(c) => {
                        c.map.sky_layers = layers;
                        c.map.sky = sky;
                        c.generation = generation;
                    }
                    c => {
                        let mut map = Column::default();
                        map.vtop.resize(crate::map::COLUMNS, 0);
                        map.sky_layers = layers;
                        map.sky = sky;
                        *c = Some(Box::new(WCol { map, generation }));
                    }
                }
            }
        }
    }
}

/// Chunk column `cc` laid from the still object into `out`: each of the
/// drawing's voxel columns takes the object's column under its middle, each
/// of its voxels from nought up spanning the drawing's voxels it covers.
fn build_col(
    still: &Object,
    (cc, nz): (IVec2, usize),
    clear_mat: &[bool; 256],
    b: &mut Builder,
    out: &mut Column,
) -> [u16; 4] {
    let (d, s) = (DENSITY, still.voxel_m());
    b.begin(nz);
    let mut occ = [0u16; 4];
    // Fast 1:1 brick-direct path when drawing density matches simulation voxel
    // density (`s * d == 1.0`, `SIDE == 2 * BRICK`): skips empty ground chunk
    // columns in O(bricks) instead of 256 per-column HashMap scans.
    if (s * d - 1.0).abs() < 1e-6 && SIDE == 2 * BRICK {
        let Some((_, hi)) = still.brick_bounds() else {
            return occ;
        };
        let max_z = b.height().min(hi.z);
        if max_z <= 0 {
            return occ;
        }
        let max_bz = (max_z + BRICK - 1).div_euclid(BRICK);
        let bx0 = cc.x * 2;
        let by0 = cc.y * 2;
        let mut wrote_any = false;
        for oy in 0..2 {
            for ox in 0..2 {
                let bx = bx0 + ox;
                let by = by0 + oy;
                let sub = (oy * 2 + ox) as usize;
                for bz in 0..max_bz {
                    let key = IVec3::new(bx, by, bz);
                    let Some(reader) = still.brick_reader(key) else {
                        continue;
                    };
                    let z_base = bz * BRICK;
                    let x_base = ox * BRICK;
                    let y_base = oy * BRICK;
                    let mut opaque = 0u16;
                    if let Some(v) = reader.uniform() {
                        let z_hi = (z_base + BRICK).min(max_z);
                        if z_base < z_hi {
                            let e = entry(0, v);
                            for ly in 0..BRICK {
                                for lx in 0..BRICK {
                                    b.put(x_base + lx, y_base + ly, z_base, z_hi, e);
                                }
                            }
                            wrote_any = true;
                            if !clear_mat.get(usize::from(v.material.0)).copied().unwrap_or(false) {
                                opaque = (64 * (z_hi - z_base)) as u16;
                            }
                        }
                    } else if let Some(cells) = still.brick_cells(key) {
                        for (i, voxel) in cells.enumerate() {
                            let Some(v) = voxel else {
                                continue;
                            };
                            let i = i as i32;
                            let lx = i & (BRICK - 1);
                            let ly = (i >> 3) & (BRICK - 1);
                            let lz = i >> 6;
                            let z = z_base + lz;
                            if z < max_z {
                                b.put(x_base + lx, y_base + ly, z, z + 1, entry(0, v));
                                wrote_any = true;
                                if !clear_mat.get(usize::from(v.material.0)).copied().unwrap_or(false) {
                                    opaque = opaque.saturating_add(1);
                                }
                            }
                        }
                    }
                    if opaque >= 16
                        && (0..16).contains(&bz)
                        && let Some(mask) = occ.get_mut(sub)
                    {
                        *mask |= 1u16 << (bz as u32);
                    }
                }
            }
        }
        if wrote_any {
            b.pack(out);
        }
        return occ;
    }
    let base = cc * SIDE;
    let mut runs: Vec<(i32, i32, Voxel)> = Vec::new();
    let mut bins = [[0u16; 16]; 4];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p = (Vec2::new((base.x + x) as f32, (base.y + y) as f32) + 0.5) / d;
            let c = (p / s).floor().as_ivec2();
            runs.clear();
            for (k, voxel) in still.column_within(c.x, c.y, (0, i32::MAX)) {
                let (lo, hi) = (
                    (k as f32 * s * d).round() as i32,
                    ((k + 1) as f32 * s * d).round() as i32,
                );
                let hi = hi.max(lo + 1);
                match runs.last_mut() {
                    Some(r) if r.1 == lo && r.2 == voxel => r.1 = hi,
                    _ => runs.push((lo, hi, voxel)),
                }
            }
            let sub = (((y >> 3) * 2) + (x >> 3)) as usize;
            for &(lo, hi, voxel) in &runs {
                b.put(x, y, lo, hi, entry(0, voxel));
                if !clear_mat.get(usize::from(voxel.material.0)).copied().unwrap_or(false) {
                    for z in lo.max(0)..hi.min(128) {
                        let l = (z >> 3) as usize;
                        if let Some(cell) = bins.get_mut(sub).and_then(|r| r.get_mut(l)) {
                            *cell = cell.saturating_add(1);
                        }
                    }
                }
            }
        }
    }
    for (sub, row) in bins.iter().enumerate() {
        for (l, &count) in row.iter().enumerate() {
            if count >= 16
                && let Some(mask) = occ.get_mut(sub)
            {
                *mask |= 1u16 << (l as u32);
            }
        }
    }
    b.pack(out);
    occ
}

/// Separable O(W*H) 2D box dilation of chunk occupancy so open outdoor columns
/// skip sky occlusion baking in O(1) during `StillMap::begin`.
fn dilate_occ_presence(occ: &[[u16; 4]], size: IVec2, radius: i32) -> Vec<bool> {
    let w = size.x.max(0) as usize;
    let h = size.y.max(0) as usize;
    let r = radius.max(0) as usize;
    let n = w * h;
    if n == 0 {
        return Vec::new();
    }
    let mut horiz = vec![false; n];
    for y in 0..h {
        let row = y * w;
        let mut count = 0usize;
        for x in 0..w.min(r + 1) {
            if occ.get(row + x).is_some_and(|o| *o != [0; 4]) {
                count += 1;
            }
        }
        for x in 0..w {
            if let Some(slot) = horiz.get_mut(row + x) {
                *slot = count > 0;
            }
            if x >= r
                && occ.get(row + x - r).is_some_and(|o| *o != [0; 4])
            {
                count = count.saturating_sub(1);
            }
            if x + r + 1 < w
                && occ.get(row + x + r + 1).is_some_and(|o| *o != [0; 4])
            {
                count += 1;
            }
        }
    }
    let mut out = vec![false; n];
    for x in 0..w {
        let mut count = 0usize;
        for y in 0..h.min(r + 1) {
            if horiz.get(y * w + x).copied().unwrap_or(false) {
                count += 1;
            }
        }
        for y in 0..h {
            if let Some(slot) = out.get_mut(y * w + x) {
                *slot = count > 0;
            }
            if y >= r && horiz.get((y - r) * w + x).copied().unwrap_or(false) {
                count = count.saturating_sub(1);
            }
            if y + r + 1 < h && horiz.get((y + r + 1) * w + x).copied().unwrap_or(false) {
                count += 1;
            }
        }
    }
    out
}

/// Flattens per-chunk 2×2 occupancy masks into a contiguous `(size.x*2) × (size.y*2)`
/// grid for cache-friendly, division-free sky ray marching.
#[cfg(test)]
fn flatten_occ(occ: &[[u16; 4]], size: IVec2) -> Vec<u16> {
    let w = size.x.max(0) as usize;
    let h = size.y.max(0) as usize;
    let gw = w * 2;
    let gh = h * 2;
    let mut flat = vec![0u16; gw * gh];
    for py in 0..h {
        let row = py * w;
        let gy0 = py * 2;
        for px in 0..w {
            let o = occ.get(row + px).copied().unwrap_or([0; 4]);
            if o == [0; 4] {
                continue;
            }
            let gx0 = px * 2;
            if let Some(s) = flat.get_mut(gy0 * gw + gx0) {
                *s = o[0];
            }
            if let Some(s) = flat.get_mut(gy0 * gw + gx0 + 1) {
                *s = o[1];
            }
            if let Some(s) = flat.get_mut((gy0 + 1) * gw + gx0) {
                *s = o[2];
            }
            if let Some(s) = flat.get_mut((gy0 + 1) * gw + gx0 + 1) {
                *s = o[3];
            }
        }
    }
    flat
}

/// Bit-parallel 5-face directional sky occlusion bake (`F_TOP, F_XPOS, F_XNEG,
/// F_YPOS, F_YNEG`) computing all `SKY_LAYERS` simultaneously per azimuth via
/// `u16` horizon shifts over `flat_occ`.
fn bake_col_sky_flat(
    flat_occ: &[u16],
    occ: &[[u16; 4]],
    origin: IVec2,
    size: IVec2,
    cc: IVec2,
    skip_scan: bool,
) -> Vec<u8> {
    if !skip_scan {
        let mut any_near = false;
        let lo_c = (cc - IVec2::splat(SKY_RADIUS_CHUNKS)).max(origin);
        let hi_c = (cc + IVec2::splat(SKY_RADIUS_CHUNKS)).min(origin + size - IVec2::ONE);
        'scan: for cy in lo_c.y..=hi_c.y {
            let row = ((cy - origin.y) * size.x) as usize;
            for cx in lo_c.x..=hi_c.x {
                let idx = row + (cx - origin.x) as usize;
                if occ.get(idx).is_some_and(|o| *o != [0; 4]) {
                    any_near = true;
                    break 'scan;
                }
            }
        }
        if !any_near {
            return Vec::new();
        }
    }
    use std::f32::consts::{FRAC_1_SQRT_2 as D, SQRT_2 as S2};
    const DIRS: [(i32, i32, f32, f32, f32, i32); 8] = [
        (1, 0, 1.0, 0.0, 1.0, 14),
        (-1, 0, -1.0, 0.0, 1.0, 14),
        (0, 1, 0.0, 1.0, 1.0, 14),
        (0, -1, 0.0, -1.0, 1.0, 14),
        (1, 1, D, D, S2, 10),
        (-1, 1, -D, D, S2, 10),
        (1, -1, D, -D, S2, 10),
        (-1, -1, -D, -D, S2, 10),
    ];
    const SLOPES: [(f32, f32, f32); 2] = [
        (0.45, 0.911_921_5, 0.410_364_7),
        (1.15, 0.656_178_7, 0.754_605_5),
    ];
    const ZENITH_W: f32 = 0.45;
    const ALL_LAYERS: u16 = (1u16 << SKY_LAYERS) - 1;
    let gw = size.x.max(0) * 2;
    let gh = size.y.max(0) * 2;
    let gw_u = gw as usize;
    // Precompute per-direction, per-slope weights and constant face totals.
    let mut dir_w = [[[0.0f32; 5]; 2]; 8];
    let mut total = [0.0f32; 5];
    total[0] = ZENITH_W;
    for (d, &(_, _, ux0, uy0, _, _)) in DIRS.iter().enumerate() {
        for (si, &(_, cos_e, sin_e)) in SLOPES.iter().enumerate() {
            let ux = ux0 * cos_e;
            let uy = uy0 * cos_e;
            let w = [sin_e, ux.max(0.0), (-ux).max(0.0), uy.max(0.0), (-uy).max(0.0)];
            if let Some(slot) = dir_w.get_mut(d).and_then(|r| r.get_mut(si)) {
                *slot = w;
            }
            for (t, &wv) in total.iter_mut().zip(&w) {
                *t += wv;
            }
        }
    }
    let inv_total = total.map(|t| 1.0 / t.max(1e-6));
    let mut out = vec![255u8; SKY_LAYERS * 4 * 5];
    let mut occluded_any = false;
    let base_gx = (cc.x - origin.x) * 2;
    let base_gy = (cc.y - origin.y) * 2;
    for sy in 0..2 {
        for sx in 0..2 {
            let gx = base_gx + sx;
            let gy = base_gy + sy;
            let here = if gx >= 0 && gy >= 0 && gx < gw && gy < gh {
                flat_occ.get(gy as usize * gw_u + gx as usize).copied().unwrap_or(0)
            } else {
                0
            };
            let mut b_lo = [0u16; 8];
            let mut b_hi = [0u16; 8];
            for (d, &(dx, dy, _, _, step_len, max_s)) in DIRS.iter().enumerate() {
                let mut lo_mask = 0u16;
                let mut hi_mask = 0u16;
                for s in 1..=max_s {
                    let nx = gx + dx * s;
                    let ny = gy + dy * s;
                    if nx < 0 || ny < 0 || nx >= gw || ny >= gh {
                        break;
                    }
                    let m = flat_occ.get(ny as usize * gw_u + nx as usize).copied().unwrap_or(0);
                    if m == 0 {
                        continue;
                    }
                    let dist = s as f32 * step_len;
                    let dz0 = (dist * SLOPES[0].0).round() as u32;
                    if dz0 < 16 {
                        lo_mask |= m >> dz0;
                    }
                    let dz1 = (dist * SLOPES[1].0).round() as u32;
                    if dz1 < 16 {
                        hi_mask |= m >> dz1;
                        if dz1 >= 1 {
                            let valid = ((1u32 << (16 - dz1)) - 1) as u16;
                            hi_mask |= (m >> (dz1 - 1)) & valid;
                        }
                    }
                    if (lo_mask & hi_mask & ALL_LAYERS) == ALL_LAYERS {
                        break;
                    }
                }
                if let Some(slot) = b_lo.get_mut(d) {
                    *slot = lo_mask;
                }
                if let Some(slot) = b_hi.get_mut(d) {
                    *slot = hi_mask;
                }
            }
            for gl in 0..SKY_LAYERS {
                let bit = 1u16 << (gl as u32);
                let mut open = [0.0f32; 5];
                if (here >> (gl as u32 + 1)) == 0 {
                    open[0] += ZENITH_W;
                }
                for d in 0..8 {
                    if let Some(w_pair) = dir_w.get(d) {
                        if (b_lo.get(d).copied().unwrap_or(0) & bit) == 0 {
                            for (o, &w) in open.iter_mut().zip(&w_pair[0]) {
                                *o += w;
                            }
                        }
                        if (b_hi.get(d).copied().unwrap_or(0) & bit) == 0 {
                            for (o, &w) in open.iter_mut().zip(&w_pair[1]) {
                                *o += w;
                            }
                        }
                    }
                }
                let p = (gl * 2 + sy as usize) * 2 + sx as usize;
                for (face, (&o, &inv_t)) in open.iter().zip(&inv_total).enumerate() {
                    let frac = (o * inv_t).clamp(0.0, 1.0);
                    let mapped = SKY_FLOOR + (1.0 - SKY_FLOOR) * frac;
                    let byte = (mapped * 255.0).round().clamp(0.0, 255.0) as u8;
                    if byte < 254 {
                        occluded_any = true;
                    }
                    if let Some(slot) = out.get_mut(p * 5 + face) {
                        *slot = byte;
                    }
                }
            }
        }
    }
    if occluded_any {
        out
    } else {
        Vec::new()
    }
}

/// Reference scalar 5-face directional sky occlusion bake kept under `#[cfg(test)]`
/// to verify bit-for-bit equivalence of `bake_col_sky_flat`.
#[cfg(test)]
fn bake_col_sky(occ: &[[u16; 4]], origin: IVec2, size: IVec2, cc: IVec2) -> Vec<u8> {
    // Fast skip: if no opaque matter stands within SKY_RADIUS_CHUNKS, open sky.
    let mut any_near = false;
    let lo_c = (cc - IVec2::splat(SKY_RADIUS_CHUNKS)).max(origin);
    let hi_c = (cc + IVec2::splat(SKY_RADIUS_CHUNKS)).min(origin + size - IVec2::ONE);
    'scan: for cy in lo_c.y..=hi_c.y {
        let row = ((cy - origin.y) * size.x) as usize;
        for cx in lo_c.x..=hi_c.x {
            let idx = row + (cx - origin.x) as usize;
            if occ.get(idx).is_some_and(|o| *o != [0; 4]) {
                any_near = true;
                break 'scan;
            }
        }
    }
    if !any_near {
        return Vec::new();
    }
    let cell_mask = |gx: i32, gy: i32| -> u16 {
        let cx = gx.div_euclid(2);
        let cy = gy.div_euclid(2);
        let px = cx - origin.x;
        let py = cy - origin.y;
        if px < 0 || py < 0 || px >= size.x || py >= size.y {
            return 0;
        }
        let idx = (py * size.x + px) as usize;
        let sub = ((gy.rem_euclid(2) * 2) + gx.rem_euclid(2)) as usize;
        occ.get(idx).and_then(|o| o.get(sub)).copied().unwrap_or(0)
    };
    // 8 azimuths × 2 elevations (low ~24°, high ~49°), precomputed unit vectors.
    use std::f32::consts::{FRAC_1_SQRT_2 as D, SQRT_2 as S2};
    const DIRS: [(i32, i32, f32, f32, f32, i32); 8] = [
        (1, 0, 1.0, 0.0, 1.0, 14),
        (-1, 0, -1.0, 0.0, 1.0, 14),
        (0, 1, 0.0, 1.0, 1.0, 14),
        (0, -1, 0.0, -1.0, 1.0, 14),
        (1, 1, D, D, S2, 10),
        (-1, 1, -D, D, S2, 10),
        (1, -1, D, -D, S2, 10),
        (-1, -1, -D, -D, S2, 10),
    ];
    const SLOPES: [(f32, f32, f32); 2] = [
        // (tan_elev, cos_elev, sin_elev)
        (0.45, 0.911_921_5, 0.410_364_7),
        (1.15, 0.656_178_7, 0.754_605_5),
    ];
    const ZENITH_W: f32 = 0.45;
    let mut out = vec![255u8; SKY_LAYERS * 4 * 5];
    let mut occluded_any = false;
    for gl in 0..SKY_LAYERS {
        let gl_i = gl as i32;
        for sy in 0..2 {
            for sx in 0..2 {
                let gx = cc.x * 2 + sx;
                let gy = cc.y * 2 + sy;
                let here = cell_mask(gx, gy);
                let zenith_open = (here >> (gl as u32 + 1)) == 0;
                let mut open = [0.0f32; 5];
                let mut total = [0.0f32; 5];
                total[0] += ZENITH_W;
                if zenith_open {
                    open[0] += ZENITH_W;
                }
                for &(dx, dy, ux0, uy0, step_len, max_s) in &DIRS {
                    let mut b_lo = false;
                    let mut b_hi = false;
                    for s in 1..=max_s {
                        let m = cell_mask(gx + dx * s, gy + dy * s);
                        if m == 0 {
                            continue;
                        }
                        let dist = s as f32 * step_len;
                        if !b_lo {
                            let z = gl_i + (dist * SLOPES[0].0).round() as i32;
                            if (0..16).contains(&z) && (m & (1u16 << (z as u32))) != 0 {
                                b_lo = true;
                            }
                        }
                        if !b_hi {
                            let z = gl_i + (dist * SLOPES[1].0).round() as i32;
                            let hit_cur = (0..16).contains(&z) && (m & (1u16 << (z as u32))) != 0;
                            let hit_below = (1..16).contains(&z) && (m & (1u16 << ((z - 1) as u32))) != 0;
                            if hit_cur || hit_below {
                                b_hi = true;
                            }
                        }
                        if b_lo && b_hi {
                            break;
                        }
                    }
                    for (is_blocked, &(_, cos_e, sin_e)) in [b_lo, b_hi].into_iter().zip(&SLOPES) {
                        let ux = ux0 * cos_e;
                        let uy = uy0 * cos_e;
                        let weights = [sin_e, ux.max(0.0), (-ux).max(0.0), uy.max(0.0), (-uy).max(0.0)];
                        for ((&w, t), o) in weights.iter().zip(&mut total).zip(&mut open) {
                            *t += w;
                            if !is_blocked {
                                *o += w;
                            }
                        }
                    }
                }
                let p = (gl * 2 + sy as usize) * 2 + sx as usize;
                for (face, (&o, &t)) in open.iter().zip(&total).enumerate() {
                    let frac = (o / t.max(1e-6)).clamp(0.0, 1.0);
                    let mapped = SKY_FLOOR + (1.0 - SKY_FLOOR) * frac;
                    let byte = (mapped * 255.0).round().clamp(0.0, 255.0) as u8;
                    if byte < 254 {
                        occluded_any = true;
                    }
                    if let Some(slot) = out.get_mut(p * 5 + face) {
                        *slot = byte;
                    }
                }
            }
        }
    }
    if occluded_any {
        out
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gunfight_sim::world::Changes;
    use voxphys::matter::MaterialId;

    #[test]
    fn wide_grid_keeps_and_updates_western_columns_past_the_middle_row() {
        let mut still = Object::new(1.0 / DENSITY);
        let voxel = Voxel::new(MaterialId(0), 0);
        // Ground corners bound a 192 × 64 m field even after the raised voxel goes.
        for p in [IVec3::new(-3072, -1024, -1), IVec3::new(3071, 1023, -1)] {
            still.set(p, Some(voxel));
        }
        // Keep the vertical bounds fixed too, so removal uses the incremental path.
        still.set(IVec3::ZERO, Some(voxel));
        let p = IVec3::new(-2785, 16, 2);
        still.set(p, Some(voxel));
        let mut changes = Changes::default();
        let mut map = StillMap::default();
        map.follow(&still, &changes);
        let cc = IVec2::new(p.x.div_euclid(SIDE), p.y.div_euclid(SIDE));
        assert!(map.cols().any(|(cell, col)| cell == cc && col.map.top == 3));

        let mut pool = crate::pool::Pool::default();
        let view = |cell| crate::moving::Region {
            min: cell,
            max: cell,
        };
        let slot = |pool: &crate::pool::Pool, cell| pool.slots[map.index(cell).unwrap()];
        pool.keep(&map, view(cc));
        assert_ne!(slot(&pool, cc), 0);
        assert_eq!(slot(&pool, IVec2::ZERO), 0);
        pool.keep(&map, view(IVec2::ZERO));
        assert_eq!(slot(&pool, cc), 0);
        assert_ne!(slot(&pool, IVec2::ZERO), 0);
        pool.keep(&map, view(cc));
        assert_ne!(slot(&pool, cc), 0);

        let generation = map.generation();
        still.set(p, None);
        let lo = p.truncate().as_vec2() / DENSITY;
        changes.log(lo, lo + Vec2::splat(1.0 / DENSITY));
        map.follow(&still, &changes);
        let changed = map.changed_since(generation).expect("one logged edit");
        assert!(
            changed
                .iter()
                .any(|(cell, col)| *cell == cc && col.map.top == 0)
        );
    }

    #[test]
    fn bit_parallel_sky_bake_matches_scalar_reference_bit_for_bit() {
        let origin = IVec2::new(-4, -3);
        let size = IVec2::new(12, 10);
        let mut occ = vec![[0u16; 4]; (size.x * size.y) as usize];
        for py in 0..size.y {
            for px in 0..size.x {
                let idx = (py * size.x + px) as usize;
                let h = seed::mix(px as u64 ^ 0x51a7, py as u64 ^ 0x9931);
                if h.is_multiple_of(5) {
                    occ[idx] = [
                        (h & 0x03ff) as u16,
                        ((h >> 10) & 0x03ff) as u16,
                        ((h >> 20) & 0x03ff) as u16,
                        ((h >> 30) & 0x03ff) as u16,
                    ];
                }
            }
        }
        let flat = flatten_occ(&occ, size);
        for py in 0..size.y {
            for px in 0..size.x {
                let cc = origin + IVec2::new(px, py);
                let fast = bake_col_sky_flat(&flat, &occ, origin, size, cc, false);
                let naive = bake_col_sky(&occ, origin, size, cc);
                assert_eq!(fast, naive, "mismatch at chunk {cc:?}");
            }
        }
    }

    #[test]
    fn shrinking_bounds_after_destruction_stays_incremental_without_full_rebuild() {
        let voxel = Voxel::new(MaterialId(0), 0);
        let mut still = Object::new(1.0 / DENSITY);
        still.set(IVec3::new(0, 0, 0), Some(voxel));
        // Outermost and tallest wall voxel at (64, 32, 48): removing it shrinks `brick_bounds`.
        let tip = IVec3::new(64, 32, 48);
        still.set(tip, Some(voxel));
        let mut changes = Changes::default();
        let mut map = StillMap::default();
        map.follow(&still, &changes);
        let id_before = map.id;
        let gen_before = map.generation();

        still.set(tip, None);
        let lo = tip.truncate().as_vec2() / DENSITY;
        changes.log(lo, lo + Vec2::splat(1.0 / DENSITY));
        map.follow(&still, &changes);

        assert_eq!(
            map.id, id_before,
            "shrinking brick_bounds after wall destruction must stay incremental without rebuilding whole map"
        );
        assert_eq!(
            map.flat_occ,
            flatten_occ(&map.occ, map.size),
            "incremental flat_occ must stay bit-identical to full flatten_occ"
        );
        let cc = IVec2::new(tip.x.div_euclid(SIDE), tip.y.div_euclid(SIDE));
        let changed = map.changed_since(gen_before).expect("incremental change logged");
        assert!(
            changed.iter().any(|(cell, col)| *cell == cc && col.map.top == 0),
            "knocked outer chunk must update cleanly to top=0"
        );
    }
}
