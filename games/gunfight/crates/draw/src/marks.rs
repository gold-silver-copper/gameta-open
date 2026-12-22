//! What lies on the still matter, as the engine and the damage stage hold
//! it, laid out for the GPU: what coats a voxel (`voxphys::matter::Coat`:
//! blood where a drop landed), drawn in its material's tone, and the
//! strain a struck voxel has taken (`gunfight_sim::matter::Strain`), one that took a
//! quarter of what knocks it out drawn a step darker (cracked). What
//! stands from the ground up goes in a table a voxel is looked up in
//! (`tones.wesl`'s `marked`); what coats the ground's top (the voxels just
//! under nought) in the ground's paint (`paint.wesl`'s `paint_at`). Read
//! again once a step.

use std::collections::BTreeMap;

use glam::{IVec2, IVec3};
use gunfight_sim::World;
use voxphys::Owner;
use voxphys::matter::{MaterialId, Object};

use crate::look::{Ramp, Tone};
use crate::streetscape::{GroundChunk, Paint as StreetPaint};

/// What lies on a voxel, as the table's word: the coat's material + 1 (0
/// none) in its low byte, hairline crack in bit 8, deep fracture in bit 9.
const CRACK: u32 = 1 << 8;
const DEEP_CRACK: u32 = 1 << 9;
/// The ground's paint: a chunk's side (its pixels), its record's words,
/// none.
const SIDE: i32 = 16;
const RECORD: usize = 64;
const NONE: u32 = u32::MAX;
/// A ground pixel's byte's mark that blood lies there.
const BLOOD: u8 = 128;

/// The marks as the GPU reads them.
#[derive(Default)]
pub struct Marks {
    /// Cached versions for 3D voxel marks `(strain_version, coat_stamp)` and 2D ground
    /// paint `(coat_stamp, stride, glass, scorch, rubble)` so wall cracks do not trigger
    /// full ground-paint re-rasterization.
    seen_marks: Option<(u64, u64)>,
    seen_ground: Option<(u64, i32, usize, usize, usize)>,
    /// The still matter's grid the table is keyed by: its first voxel
    /// column and its columns across.
    pub lo: IVec2,
    pub across: u32,
    /// The table: its size (entries, a power of two) and its words, three
    /// an entry (the owner's slot + 1, then column << 8 | voxel up, then
    /// what lies there; 0 empty).
    pub words: Vec<u32>,
    pub size: u32,
    /// The ground's paint: its grid (first chunk, chunks across and along)
    /// and its words (a table of the chunks' records, then the records).
    pub paint_grid: (IVec2, IVec2),
    pub paint: Vec<u32>,
    /// Cached flat streetscape chunks for outbreak worlds.
    street: StreetPaint,
}

impl Marks {
    /// Read again if a step was taken, the stride changed, or streetscape
    /// changed since; whether they were. `code` gives a material's palette code.
    pub fn keep(
        &mut self,
        world: &World,
        (still, stride): (&Object, i32),
        code: impl Fn(MaterialId) -> Option<u8>,
    ) -> bool {
        let stride = stride.max(1);
        let street_changed = self.street.update_ground(world, stride);
        let now_marks = (world.strain.version(), still.coat_stamp());
        let now_ground = (
            still.coat_stamp(),
            stride,
            world.glass_patches.len(),
            world.scorch_marks.len(),
            world.rubble_marks.len(),
        );
        let marks_dirty = self.seen_marks != Some(now_marks) || self.words.is_empty();
        let ground_dirty = street_changed || self.seen_ground != Some(now_ground) || self.paint.is_empty();
        if !marks_dirty && !ground_dirty {
            return false;
        }
        // A new drop invalidates both layers. Sort only once, by height.
        let coats = still.coats();
        let split = coats.partition_point(|(v, _)| v.z < 0);
        if marks_dirty {
            self.seen_marks = Some(now_marks);
            let (lo, hi) = still.brick_bounds().unwrap_or((IVec3::ZERO, IVec3::ZERO));
            self.lo = lo.truncate();
            self.across = (hi.x - lo.x).max(1) as u32;
            let key = |v: IVec3| {
                let (x, y) = ((v.x - lo.x).max(0) as u32, (v.y - lo.y).max(0) as u32);
                (y * self.across + x, v.z.clamp(0, 255) as u32)
            };
            let mut marked: BTreeMap<(u32, u32), u32> = BTreeMap::new();
            for (owner, v, level) in world.strain.cracked_levels() {
                if owner == Owner::Still && v.z >= 0 && still.get(v).is_some() {
                    let bits = if level >= 2 { CRACK | DEEP_CRACK } else { CRACK };
                    *marked.entry(key(v)).or_insert(0) |= bits;
                }
            }
            for (v, coat) in coats.iter().skip(split) {
                if let Some((material, _)) = coat.laid {
                    let word = marked.entry(key(*v)).or_insert(0);
                    *word = (*word & !255) | (u32::from(material.0) + 1);
                }
            }
            self.table(&marked);
        }
        if ground_dirty {
            self.seen_ground = Some(now_ground);
            let mut ground: BTreeMap<(i32, i32), u8> = BTreeMap::new();
            paint_surface_marks(world, stride, &mut ground);
            let blood = world.content.materials.id("blood");
            for (v, coat) in coats.iter().take(split) {
                if v.z == -1
                    && let Some((material, _)) = coat.laid
                    && let Some(c) = code(material)
                {
                    ground.insert(
                        (v.x.div_euclid(stride), v.y.div_euclid(stride)),
                        (c + 1) | if Some(material) == blood { BLOOD } else { 0 },
                    );
                }
            }
            pack_ground(
                self.street.chunks(),
                &ground,
                &mut self.paint_grid,
                &mut self.paint,
            );
        }
        true
    }

    fn table(&mut self, marked: &BTreeMap<(u32, u32), u32>) {
        let size = (marked.len() * 2).next_power_of_two().max(64) as u32;
        self.size = size;
        self.words.clear();
        self.words.resize(size as usize * 3, 0);
        for (&(c, k), &what) in marked {
            let key = [1, (c << 8) | k];
            let mut i = mark_hash(key) & (size - 1);
            while self.words.get(i as usize * 3).is_some_and(|w| *w != 0) {
                i = (i + 1) & (size - 1);
            }
            if let Some(entry) = self.words.get_mut(i as usize * 3..i as usize * 3 + 3) {
                entry.copy_from_slice(&[key[0], key[1], what]);
            }
        }
    }
}

/// Paints bounded blast scorch soot rings and broken-glass floor shard glints
/// into the non-blood ground overlay before blood coats are applied.
fn paint_surface_marks(world: &World, stride: i32, ground: &mut BTreeMap<(i32, i32), u8>) {
    let d = crate::still::DENSITY;
    let soot = Tone(Ramp::Stone, 0).code() + 1;
    let soot_edge = Tone(Ramp::Stone, 1).code() + 1;
    for &(centre, radius_m) in &world.scorch_marks {
        let r_vox = (radius_m * d).ceil() as i32;
        let c_vox = (centre * d).round().as_ivec2();
        let step = stride.max(1);
        let r2 = (radius_m * d) * (radius_m * d);
        for dy in (-r_vox..=r_vox).step_by(step as usize) {
            for dx in (-r_vox..=r_vox).step_by(step as usize) {
                let dist2 = (dx * dx + dy * dy) as f32;
                if dist2 > r2 {
                    continue;
                }
                let vx = c_vox.x + dx;
                let vy = c_vox.y + dy;
                let h = seed::mix(vx as u64, vy as u64);
                let norm = dist2 / r2.max(1.0);
                if norm > 0.65 && (h & 3) != 0 {
                    continue;
                }
                let px = (vx.div_euclid(step), vy.div_euclid(step));
                ground.insert(px, if norm < 0.42 { soot } else { soot_edge });
            }
        }
    }
    let glint = Tone(Ramp::Steel, 5).code() + 1;
    let shard = Tone(Ramp::Stone, 4).code() + 1;
    for (idx, &centre) in world.glass_patches.iter().enumerate() {
        let c_vox = (centre * d).round().as_ivec2();
        let step = stride.max(1);
        for k in 0..22u64 {
            let h1 = seed::mix(idx as u64 ^ 0x61a5_5000, k * 7919 + 1);
            let h2 = seed::mix(idx as u64 ^ 0x61a5_5001, k * 104_729 + 3);
            let angle = seed::unit(h1) * std::f32::consts::TAU;
            let r = seed::unit(h2).sqrt() * (0.85 * d);
            let vx = c_vox.x + (angle.cos() * r).round() as i32;
            let vy = c_vox.y + (angle.sin() * r).round() as i32;
            let px = (vx.div_euclid(step), vy.div_euclid(step));
            ground.insert(px, if (k & 1) == 0 { glint } else { shard });
        }
    }
    // Masonry chips, drywall plaster dust, and timber splinters scattered beneath shot walls.
    let masonry_dark = Tone(Ramp::Stone, 1).code() + 1;
    let masonry_mid = Tone(Ramp::Stone, 2).code() + 1;
    let plaster_light = Tone(Ramp::Stone, 5).code() + 1;
    let plaster_mid = Tone(Ramp::Stone, 4).code() + 1;
    let timber_dark = Tone(Ramp::Earth, 2).code() + 1;
    let timber_mid = Tone(Ramp::Earth, 3).code() + 1;
    let brick_dark = Tone(Ramp::Brick, 1).code() + 1;
    let brick_mid = Tone(Ramp::Brick, 2).code() + 1;
    let mortar_dust = Tone(Ramp::Stone, 3).code() + 1;
    for (idx, &(centre, kind)) in world.rubble_marks.iter().enumerate() {
        let c_vox = (centre * d).round().as_ivec2();
        let step = stride.max(1);
        let (a, b, c) = match kind {
            1 => (plaster_light, plaster_mid, plaster_light),
            2 => (timber_dark, timber_mid, timber_dark),
            3 => (brick_dark, brick_mid, mortar_dust),
            _ => (masonry_dark, masonry_mid, mortar_dust),
        };
        for k in 0..18u64 {
            let h1 = seed::mix(idx as u64 ^ 0x4b55_bb1e, k * 7919 + 5);
            let h2 = seed::mix(idx as u64 ^ 0x4b55_bb1f, k * 104_729 + 7);
            let angle = seed::unit(h1) * std::f32::consts::TAU;
            let r = seed::unit(h2).sqrt() * (0.65 * d);
            let vx = c_vox.x + (angle.cos() * r).round() as i32;
            let vy = c_vox.y + (angle.sin() * r).round() as i32;
            let px = (vx.div_euclid(step), vy.div_euclid(step));
            let tone = match k % 3 {
                0 => a,
                1 => b,
                _ => c,
            };
            ground.insert(px, tone);
        }
    }
}

fn pack_ground(
    street_chunks: &[GroundChunk],
    blood: &BTreeMap<(i32, i32), u8>,
    paint_grid: &mut (IVec2, IVec2),
    paint: &mut Vec<u32>,
) {
    paint.clear();
    if street_chunks.is_empty() && blood.is_empty() {
        *paint_grid = (IVec2::ZERO, IVec2::ZERO);
        paint.push(NONE);
        return;
    }
    let chunk = |(x, y): (i32, i32)| IVec2::new(x.div_euclid(SIDE), y.div_euclid(SIDE));
    let (mut c0, mut c1) = (IVec2::MAX, IVec2::MIN);
    for g in street_chunks {
        c0 = c0.min(g.chunk);
        c1 = c1.max(g.chunk);
    }
    for p in blood.keys() {
        let c = chunk(*p);
        c0 = c0.min(c);
        c1 = c1.max(c);
    }
    let size = c1 - c0 + IVec2::ONE;
    *paint_grid = (c0, size);
    let cells = (size.x * size.y) as usize;
    paint.reserve(cells + street_chunks.len() * RECORD);
    paint.resize(cells, NONE);
    let mut records = 0u32;
    for g in street_chunks {
        let c = g.chunk - c0;
        let at = (c.y * size.x + c.x) as usize;
        let Some(slot) = paint.get_mut(at) else {
            continue;
        };
        *slot = records;
        records += 1;
        for four in g.bytes.as_chunks::<4>().0 {
            paint.push(u32::from_le_bytes(*four));
        }
    }
    for (&p, &byte) in blood {
        let c = chunk(p) - c0;
        let at = (c.y * size.x + c.x) as usize;
        let Some(slot) = paint.get(at).copied() else {
            continue;
        };
        let record = if slot == NONE {
            if let Some(s) = paint.get_mut(at) {
                *s = records;
            }
            records += 1;
            paint.resize(cells + records as usize * RECORD, 0);
            records - 1
        } else {
            slot
        };
        let n = (p.0.rem_euclid(SIDE) + SIDE * p.1.rem_euclid(SIDE)) as usize;
        let word = cells + record as usize * RECORD + n / 4;
        let shift = (n % 4) * 8;
        if let Some(w) = paint.get_mut(word) {
            *w = (*w & !(0xffu32 << shift)) | (u32::from(byte) << shift);
        }
    }
}

/// Where a mark's key starts its probe in the table (`tones.wesl`'s
/// `mark_hash`).
fn mark_hash([a, b]: [u32; 2]) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 12)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_overlay(paint_grid: (IVec2, IVec2), paint: &[u32], x: i32, y: i32) -> (u8, bool) {
        let (pt, size) = paint_grid;
        let i = x.div_euclid(SIDE) - pt.x;
        let j = y.div_euclid(SIDE) - pt.y;
        if i < 0 || j < 0 || i >= size.x || j >= size.y {
            return (0, false);
        }
        let slot = paint[(j * size.x + i) as usize];
        if slot == NONE {
            return (0, false);
        }
        let n = (x.rem_euclid(SIDE) + SIDE * y.rem_euclid(SIDE)) as usize;
        let at = (size.x * size.y) as usize + slot as usize * RECORD + n / 4;
        let v = ((paint[at] >> ((n % 4) * 8)) & 255) as u8;
        (v & 127, (v >> 7) != 0)
    }

    #[test]
    fn blood_overwrites_streetscape_byte_without_corrupting_neighbors() {
        let mut bytes = [0u8; 256];
        // Pixel (3, 2) and its word-neighbor (2, 2) in chunk (1, -1).
        bytes[2 + 16 * 2] = 17;
        bytes[3 + 16 * 2] = 43;
        let street = vec![GroundChunk {
            chunk: IVec2::new(1, -1),
            bytes,
        }];
        let mut blood = BTreeMap::new();
        let wx = SIDE + 3;
        let wy = -SIDE + 2;
        blood.insert((wx, wy), 5 | BLOOD);
        // Blood in a separate chunk without street paint.
        blood.insert((-5, 7), 9 | BLOOD);

        let mut grid = (IVec2::ZERO, IVec2::ZERO);
        let mut paint = Vec::new();
        pack_ground(&street, &blood, &mut grid, &mut paint);

        assert_eq!(sample_overlay(grid, &paint, wx - 1, wy), (17, false));
        assert_eq!(sample_overlay(grid, &paint, wx, wy), (5, true));
        assert_eq!(sample_overlay(grid, &paint, -5, 7), (9, true));
        assert_eq!(sample_overlay(grid, &paint, 0, 0), (0, false));
    }
}
