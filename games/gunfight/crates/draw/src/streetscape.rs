//! Weathered evacuation lane. Flat ground paint rasterized into the ground
//! overlay (`marks`), never in the physics scene or moving-brick pass, so open
//! road tiles stay on the fast `ground_pass`.
use std::collections::BTreeMap;

use glam::{IVec2, IVec3, Vec2};
use gunfight_sim::{
    World,
    map::{Corner, Settlement},
};
use seed::Rng;
use voxphys::matter::{MaterialId, Object, Voxel};

use crate::look::{Ramp::*, Tone};

const GOLD: Tone = Tone(Accent, 4);
const TAR: Tone = Tone(Steel, 0);
const CHALK: Tone = Tone(Stone, 4);
const CHUNK_SIDE: i32 = 16;

/// One 16×16 chunk of ground paint at the current picture stride (each byte is
/// `palette_code + 1` in `1..=127`, 0 unpainted).
pub(crate) struct GroundChunk {
    pub chunk: IVec2,
    pub bytes: [u8; 256],
}

#[derive(Default)]
pub struct Paint {
    seed: u32,
    streets: Vec<(Vec2, Option<Corner>)>,
    patches: Vec<(Vec2, Object)>,
    outbreak: bool,
    stride: i32,
    chunks: Vec<GroundChunk>,
}

impl Paint {
    /// Updates the cached ground-overlay chunks for `world` at picture `stride`.
    /// Returns whether the chunks changed since the previous call.
    pub(crate) fn update_ground(&mut self, world: &World, stride: i32) -> bool {
        if !gunfight_sim::residents::outbreak(world) {
            if self.outbreak || !self.chunks.is_empty() {
                self.outbreak = false;
                self.chunks.clear();
                return true;
            }
            return false;
        }
        let stride = stride.max(1);
        if self.outbreak
            && self.stride == stride
            && self.seed == world.seed
            && self
                .streets
                .iter()
                .copied()
                .eq(world.settlement.approaches())
        {
            return false;
        }
        self.prepare(&world.settlement, world.seed);
        self.outbreak = true;
        self.stride = stride;
        self.chunks = rasterize_ground(&self.patches, stride);
        true
    }

    pub(crate) fn chunks(&self) -> &[GroundChunk] {
        &self.chunks
    }

    fn prepare(&mut self, town: &Settlement, seed: u32) {
        if self.seed == seed && self.streets.iter().copied().eq(town.approaches()) {
            return;
        }
        self.seed = seed;
        self.streets.clear();
        self.patches.clear();
        for (d, (at, corner)) in town.approaches().enumerate() {
            self.streets.push((at, corner));
            let wear = seed::mix(seed.into(), d as u64);
            self.street(at, wear);
            if let Some(shop) = corner {
                // The apron between kerb (3 m) and storefront (6 m).
                // Centre on the public hall, west of the depot's office.
                let x = if shop == Corner::Depot { 73.5 } else { 75.5 };
                self.patches
                    .push((at + Vec2::new(x, 4.5), mosaic(shop, wear)));
            }
        }
    }

    fn street(&mut self, at: Vec2, seed: u64) {
        let mut rng = Rng::new(seed);
        let mut patch = |x, y, draw: &dyn Fn(&mut Patch, &mut Rng)| {
            let mut p = Patch(Object::new(1. / 32.));
            draw(&mut p, &mut rng);
            self.patches.push((at + Vec2::new(x, y), p.0));
        };
        for x in [-2.75, 84.75] {
            patch(x, 0., &|p, rng| {
                for y in -94..94 {
                    for i in 0..16 {
                        let color = if (i + y + 96) % 24 < 12 { GOLD } else { TAR };
                        p.paint(i, y, color, rng);
                    }
                }
            });
        }
        // Crossing at the intake and on either side of the cross street.
        for x in [6., 61., 70.] {
            patch(x, 0., &|p, rng| {
                for j in -4..4 {
                    for y in 23 * j + 5..23 * j + 17 {
                        for i in 0..48 {
                            if !(12..16).contains(&i) && !(34..37).contains(&i) {
                                p.paint(i, y, Tone(Stone, 3), rng);
                            }
                        }
                    }
                }
            });
        }
        let digit = match seed % 4 {
            0 => [2, 6, 2, 2, 7],
            1 => [7, 1, 7, 4, 7],
            2 => [7, 1, 7, 1, 7],
            _ => [5, 5, 7, 1, 1],
        };
        for x in [-1., 32., 76.] {
            patch(x, 1.5, &|p, rng| {
                // EVAC, a lane number, and a broken double chevron.
                let glyphs = [
                    [7, 4, 6, 4, 7],
                    [5, 5, 5, 5, 2],
                    [2, 5, 7, 5, 5],
                    [7, 4, 4, 4, 7],
                    digit,
                ];
                for (i, glyph) in glyphs.into_iter().enumerate() {
                    for (row, bits) in glyph.into_iter().enumerate() {
                        for col in 0..3 {
                            if bits & (4 >> col) == 0 {
                                continue;
                            }
                            for u in 0..5 {
                                for v in 0..6 {
                                    p.paint(
                                        20 * i as i32 + col * 5 + u,
                                        24 - 6 * row as i32 + v,
                                        if i == 4 { GOLD } else { CHALK },
                                        rng,
                                    );
                                }
                            }
                        }
                    }
                }
                for y in -15i32..15 {
                    for i in 0..7 {
                        for dx in [102, 117] {
                            p.paint(dx + i - y.abs() / 2, y + 15, GOLD, rng);
                        }
                    }
                }
            });
        }
        for x in (2..84).step_by(6) {
            if x == 62 || x == 68 {
                continue;
            }
            patch(x as f32, 0., &|p, rng| {
                for y in -2..2 {
                    for i in 0..52 {
                        p.paint(i, y, Tone(Olive, 4), rng);
                    }
                }
            });
            // Flattened, torn scraps in the gutter. Reserve bright,
            // regular shapes for things the player can actually take.
            patch(x as f32, -2.85, &|p, rng| {
                for _ in 0..3 {
                    let (a, b) = (rng.below(64) as i32, rng.below(26) as i32);
                    for y in 0..6 {
                        for i in 0..(6 - y % 3) {
                            let tone = match y {
                                0 => TAR,
                                3 => Tone(Steel, 1),
                                _ => Tone(Stone, 2),
                            };
                            p.dot(a + i + y / 3, b + y, tone);
                        }
                    }
                }
            });
        }
    }
}

// Broad glazed tiles with chipped edges. Keep the motif readable even
// when several drawing voxels resolve to a single sample.
fn mosaic(shop: Corner, seed: u64) -> Object {
    let (bed, glaze, rows) = match shop {
        Corner::Clinic => (
            Tone(Brick, 2),
            Tone(Stone, 5),
            [
                "  .........  ",
                " ........... ",
                ".....###.....",
                ".....###.....",
                ".....###.....",
                "..#########..",
                "..#########..",
                "..#########..",
                ".....###.....",
                ".....###.....",
                ".....###.....",
                " ........... ",
                "  .........  ",
            ],
        ),
        Corner::Grocer => (
            Tone(Green, 2),
            Tone(Olive, 5),
            [
                "    .....    ",
                "  .....###.  ",
                " ....#.##... ",
                ".....##......",
                "...###.###...",
                "..#########..",
                "..##.######..",
                "..#########..",
                "..#########..",
                "...#######...",
                " ...##.##... ",
                "  .........  ",
                "    .....    ",
            ],
        ),
        Corner::Depot => (
            Tone(Earth, 2),
            Tone(Earth, 5),
            [
                ".............",
                "......#......",
                "....#####....",
                "..###...###..",
                ".##.....#.##.",
                ".####.###.##.",
                ".##.#####.##.",
                ".##...#...##.",
                ".##...#...##.",
                "..###.#.###..",
                "....#####....",
                "......#......",
                ".............",
            ],
        ),
        Corner::Exchange => (
            Tone(Steel, 1),
            Tone(Accent, 2),
            [
                "  .........  ",
                " ........... ",
                "..##...####..",
                "..###.....##.",
                "..###..##..#.",
                "..##....#..#.",
                "..###........",
                "...###.......",
                "....###.##...",
                ".....######..",
                "......#####..",
                " ........... ",
                "  .........  ",
            ],
        ),
    };
    let mut patch = Patch(Object::new(1. / 32.));
    let mut rng = Rng::new(seed);
    for (row, tiles) in rows.iter().enumerate() {
        for (col, tile) in tiles.bytes().enumerate() {
            let tone = match tile {
                b'#' => glaze,
                b'.' => bed,
                _ => continue,
            };
            for y in 0..6 {
                for x in 0..6 {
                    let wear = if x == 0 || y == 0 { 8 } else { 2 };
                    if rng.below(32) < wear {
                        continue;
                    }
                    patch.dot(6 * col as i32 + x - 39, 33 - 6 * row as i32 + y, tone);
                }
            }
        }
    }
    patch.0
}

struct Patch(Object);

impl Patch {
    fn paint(&mut self, x: i32, y: i32, tone: Tone, rng: &mut Rng) {
        match rng.below(16) {
            0 | 1 => (),
            2..=4 => self.dot(x, y, Tone(Stone, 2)),
            _ => self.dot(x, y, tone),
        }
    }

    fn dot(&mut self, x: i32, y: i32, tone: Tone) {
        self.0.set(
            IVec3::new(x, y, 0),
            Some(Voxel::new(MaterialId(0), tone.code())),
        );
    }
}

/// Rasterizes `patches` into sorted 16×16 ground-overlay chunks at picture
/// `stride`, matching `MovingMap`'s voxel placement and later-patch priority.
fn rasterize_ground(patches: &[(Vec2, Object)], stride: i32) -> Vec<GroundChunk> {
    let stride = stride.max(1);
    let mut chunks: BTreeMap<[i32; 2], [u8; 256]> = BTreeMap::new();
    for (at, object) in patches {
        let off_x = (at.x * crate::still::DENSITY - 0.5).ceil() as i32;
        let off_y = (at.y * crate::still::DENSITY - 0.5).ceil() as i32;
        if stride == 1 {
            for (p, v) in object.voxels() {
                let wx = p.x + off_x;
                let wy = p.y + off_y;
                let c = IVec2::new(wx.div_euclid(CHUNK_SIDE), wy.div_euclid(CHUNK_SIDE));
                let n =
                    (wx.rem_euclid(CHUNK_SIDE) + CHUNK_SIDE * wy.rem_euclid(CHUNK_SIDE)) as usize;
                let byte = v.tone.min(126) + 1;
                let entry = chunks.entry(c.to_array()).or_insert([0u8; 256]);
                if let Some(slot) = entry.get_mut(n) {
                    *slot = byte;
                }
            }
        } else {
            let mut pixels: BTreeMap<(i32, i32), (bool, u8)> = BTreeMap::new();
            for (p, v) in object.voxels() {
                let wx = p.x + off_x;
                let wy = p.y + off_y;
                let sx = wx.div_euclid(stride);
                let sy = wy.div_euclid(stride);
                let exact = wx.rem_euclid(stride) == 0 && wy.rem_euclid(stride) == 0;
                let byte = v.tone.min(126) + 1;
                pixels
                    .entry((sx, sy))
                    .and_modify(|(was_exact, cur)| {
                        if exact || (!*was_exact && byte > *cur) {
                            *was_exact = exact;
                            *cur = byte;
                        }
                    })
                    .or_insert((exact, byte));
            }
            for ((sx, sy), (_, byte)) in pixels {
                let c = IVec2::new(sx.div_euclid(CHUNK_SIDE), sy.div_euclid(CHUNK_SIDE));
                let n =
                    (sx.rem_euclid(CHUNK_SIDE) + CHUNK_SIDE * sy.rem_euclid(CHUNK_SIDE)) as usize;
                let entry = chunks.entry(c.to_array()).or_insert([0u8; 256]);
                if let Some(slot) = entry.get_mut(n) {
                    *slot = byte;
                }
            }
        }
    }
    chunks
        .into_iter()
        .map(|(chunk, bytes)| GroundChunk {
            chunk: IVec2::from_array(chunk),
            bytes,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_address_at_the_same_approach_replaces_the_apron_tile() {
        let mut town = Settlement::default();
        town.places.resize(6, (Vec2::ZERO, String::new()));
        let mut paint = Paint::default();
        let mut palettes = std::collections::BTreeSet::new();
        for label in ["Grocer", "Clinic", "Depot", "Exchange", "Unknown"] {
            town.places.push((Vec2::ZERO, format!("{label}, High St")));
            paint.prepare(&town, 1);
            let mut tiles = paint.patches.iter().filter(|(at, _)| at.y > 3.);
            if label == "Unknown" {
                assert!(tiles.next().is_none());
            } else {
                let (at, tile) = tiles.next().unwrap();
                assert!(tiles.next().is_none());
                let mut tones = std::collections::BTreeSet::new();
                for (p, v) in tile.voxels() {
                    let q = *at + p.truncate().as_vec2() / 32.;
                    assert!((70.0..81.0).contains(&q.x) && (3.0..6.0).contains(&q.y));
                    assert_eq!(p.z, 0);
                    tones.insert(v.tone);
                }
                assert_eq!(tones.len(), 2);
                assert!(palettes.insert(tones));
            }
            town.places.pop();
        }
    }

    #[test]
    fn road_paint_is_repeatable_flat_and_between_kerbs() {
        let marks = |seed| {
            let mut paint = Paint::default();
            paint.street(Vec2::ZERO, seed);
            let mut dots = Vec::new();
            for (at, patch) in paint.patches {
                for (p, v) in patch.voxels() {
                    assert_eq!(p.z, 0);
                    let q = (at * 32.).as_ivec2() + p.truncate();
                    assert!((-96..96).contains(&q.y));
                    dots.push((q.x, q.y, v.tone));
                }
            }
            dots.sort_unstable();
            dots
        };
        let a = marks(1);
        assert!(a == marks(1));
        assert!(a != marks(2));
    }

    #[test]
    fn ground_rasterization_is_deterministic_and_preserves_non_blood_codes() {
        let mut paint = Paint::default();
        paint.street(Vec2::ZERO, 7);
        for stride in [1, 2] {
            let a = rasterize_ground(&paint.patches, stride);
            let b = rasterize_ground(&paint.patches, stride);
            assert!(!a.is_empty());
            assert_eq!(a.len(), b.len());
            for (ca, cb) in a.iter().zip(&b) {
                assert_eq!(ca.chunk, cb.chunk);
                assert_eq!(ca.bytes, cb.bytes);
                for &byte in &ca.bytes {
                    assert!(
                        byte <= 48,
                        "non-blood code+1 must fit below 128, got {byte}"
                    );
                }
            }
        }
    }
}
