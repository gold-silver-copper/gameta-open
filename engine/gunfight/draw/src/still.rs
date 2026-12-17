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
use voxphys_matter::{BRICK, Object, Voxel};

use crate::map::{Builder, Column, Entry, SIDE};

/// The drawing's voxels a metre (a voxel a world pixel).
pub const DENSITY: f32 = 32.0;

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
    pub fn follow(&mut self, still: &Object, changes: &gunfight_sim::world::Changes) {
        let stamp = still.stamp();
        let bounds = still.brick_bounds();
        let generation = changes.generation();
        let fresh = match self.seen {
            None => true,
            Some((_, was, g)) => was != bounds || generation < g,
        };
        if fresh {
            self.begin(still);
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
            self.build(still, dirty.into_iter().collect());
        }
        self.seen = Some((stamp, bounds, generation));
    }

    /// The map begun again over the still object's box, every chunk column
    /// laid.
    fn begin(&mut self, still: &Object) {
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
        self.log.clear();
        self.forgotten = self.gens;
        self.tallest = 0;
        self.id += 1;
        let all = (0..self.cols.len()).collect();
        self.build(still, all);
    }

    /// Chunk columns `todo` laid again from the still object, on as many
    /// threads as there are.
    fn build(&mut self, still: &Object, todo: Vec<usize>) {
        let nz = self.nz;
        let made: Vec<(usize, Column)> = todo
            .par_iter()
            .map_init(
                || Builder::new(nz),
                |b, &i| {
                    let mut map = Column::default();
                    build_col(still, (self.cell(i), nz), b, &mut map);
                    (i, map)
                },
            )
            // Keep newly emptied columns so their old GPU records are replaced.
            .filter(|(i, map)| map.top != 0 || self.cols.get(*i).is_some_and(Option::is_some))
            .collect();
        for (i, map) in made {
            self.tallest = self.tallest.max(map.top);
            let generation = self.stamp(i);
            let Some(col) = self.cols.get_mut(i) else {
                continue;
            };
            match col {
                Some(c) => {
                    c.map = map;
                    c.generation = generation;
                }
                c => *c = Some(Box::new(WCol { map, generation })),
            }
        }
    }
}

/// Chunk column `cc` laid from the still object into `out`: each of the
/// drawing's voxel columns takes the object's column under its middle, each
/// of its voxels from nought up spanning the drawing's voxels it covers.
fn build_col(still: &Object, (cc, nz): (IVec2, usize), b: &mut Builder, out: &mut Column) {
    let (d, s) = (DENSITY, still.voxel_m());
    b.begin(nz);
    // Fast 1:1 brick-direct path when drawing density matches simulation voxel
    // density (`s * d == 1.0`, `SIDE == 2 * BRICK`): skips empty ground chunk
    // columns in O(bricks) instead of 256 per-column HashMap scans.
    if (s * d - 1.0).abs() < 1e-6 && SIDE == 2 * BRICK {
        let Some((_, hi)) = still.brick_bounds() else {
            b.pack(out);
            return;
        };
        let max_z = b.height().min(hi.z);
        if max_z <= 0 {
            b.pack(out);
            return;
        }
        let max_bz = (max_z + BRICK - 1).div_euclid(BRICK);
        let bx0 = cc.x * 2;
        let by0 = cc.y * 2;
        for oy in 0..2 {
            for ox in 0..2 {
                let bx = bx0 + ox;
                let by = by0 + oy;
                for bz in 0..max_bz {
                    let Some(cells) = still.brick_cells(IVec3::new(bx, by, bz)) else {
                        continue;
                    };
                    let z_base = bz * BRICK;
                    let x_base = ox * BRICK;
                    let y_base = oy * BRICK;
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
                        }
                    }
                }
            }
        }
        b.pack(out);
        return;
    }
    let base = cc * SIDE;
    let mut runs: Vec<(i32, i32, Voxel)> = Vec::new();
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
            for &(lo, hi, voxel) in &runs {
                b.put(x, y, lo, hi, entry(0, voxel));
            }
        }
    }
    b.pack(out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gunfight_sim::world::Changes;
    use voxphys_matter::MaterialId;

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
}
