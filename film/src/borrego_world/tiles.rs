//! Heightfield patches of [`World::surface`], for meshing and collision.
//!
//! Tiles sit on a grid of their own for each spacing, so a tile is named by
//! its column, row and spacing, and the same tile always holds the same
//! samples: neighbours share their edge samples exactly, and a tile can be
//! cached and reused. Tiles of different spacings do not meet exactly: a
//! coarse tile's samples carry less detail, and a fine edge has samples the
//! coarse one lacks, so a renderer joining levels of detail hides the seam
//! itself (skirts hanging below each tile's edge, or blending the fine heights
//! towards the coarse ones near the border).

use crate::borrego_world::World;
use glam::Vec2;

/// Cells along a tile's edge: it holds one more sample than this each way.
pub const TILE_CELLS: usize = 64;
const SAMPLES: usize = TILE_CELLS + 1;

/// A square of ground heights, `TILE_CELLS` cells of `spacing` metres each
/// way from `origin`.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// The tile's column and row on its spacing's grid.
    pub x: i32,
    pub z: i32,
    pub spacing: f32,
    /// The corner of the first sample, at the lowest x and z.
    pub origin: Vec2,
    /// Heights row by row along x, `TILE_CELLS + 1` to a row.
    pub heights: Vec<f32>,
}

impl Tile {
    /// The height at sample `i` along x and `j` along z, or `None` outside the
    /// tile.
    pub fn height(&self, i: usize, j: usize) -> Option<f32> {
        if i >= SAMPLES || j >= SAMPLES {
            return None;
        }
        self.heights.get(j * SAMPLES + i).copied()
    }
}

/// Where sample `i` of tile `t` lies along one axis. Counted in whole samples
/// first, so two tiles sharing an edge compute the same coordinate.
fn coordinate(t: i32, i: usize, spacing: f32) -> f32 {
    (i64::from(t) * TILE_CELLS as i64 + i as i64) as f32 * spacing
}

impl World {
    /// The tile at column `x` and row `z` of the grid of tiles at `spacing`
    /// metres, with detail finer than the spacing faded out (see
    /// [`World::surface`]). At [`crate::borrego_world::FINEST`] spacing or finer its samples are
    /// [`World::height`]'s. `None` if `spacing` is not a positive number.
    pub fn tile(&self, x: i32, z: i32, spacing: f32) -> Option<Tile> {
        if !(spacing.is_finite() && spacing > 0.0) {
            return None;
        }
        let mut heights = Vec::with_capacity(SAMPLES * SAMPLES);
        for j in 0..SAMPLES {
            let wz = coordinate(z, j, spacing);
            for i in 0..SAMPLES {
                heights.push(self.surface(coordinate(x, i, spacing), wz, spacing));
            }
        }
        Some(Tile {
            x,
            z,
            spacing,
            origin: Vec2::new(coordinate(x, 0, spacing), coordinate(z, 0, spacing)),
            heights,
        })
    }

    /// The column and row of every tile at `spacing` that overlaps the square
    /// `reach` metres out from `centre`; build each with [`World::tile`].
    pub fn tiles_around(
        &self,
        centre: Vec2,
        spacing: f32,
        reach: f32,
    ) -> impl Iterator<Item = (i32, i32)> + use<> {
        let size = TILE_CELLS as f32 * spacing;
        let valid = spacing.is_finite() && spacing > 0.0 && reach.is_finite() && centre.is_finite();
        let (low, high) = if valid {
            // As far out as the ground goes on (see `surface::within`), so
            // there are tiles wherever there is ground to collide with.
            let edge = Vec2::splat(crate::borrego_world::WORLD_SIZE);
            (
                ((centre - reach).clamp(-edge, edge) / size).floor(),
                ((centre + reach).clamp(-edge, edge) / size).floor(),
            )
        } else {
            (Vec2::ONE, Vec2::ZERO)
        };
        let (x0, z0, x1, z1) = (low.x as i32, low.y as i32, high.x as i32, high.y as i32);
        (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borrego_world::FINEST;
    use crate::borrego_world::surface::tests::rough_world;

    /// Neighbouring tiles share their edge samples exactly on every side, at
    /// any spacing, and at the finest spacing a tile holds the height itself.
    #[test]
    fn tiles_meet_exactly_and_hold_the_height() {
        let world = rough_world();
        for spacing in [0.5, 2.0] {
            let around: Vec<_> = world
                .tiles_around(Vec2::new(-9_000.0, 4_000.0), spacing, 40.0)
                .collect();
            assert!(around.len() >= 4);
            let (x, z) = around[0];
            let tile = |dx: i32, dz: i32| world.tile(x + dx, z + dz, spacing).unwrap();
            let here = tile(0, 0);
            let (left, right, below, above) = (tile(-1, 0), tile(1, 0), tile(0, -1), tile(0, 1));
            let last = TILE_CELLS;
            for k in 0..SAMPLES {
                assert_eq!(here.height(last, k), right.height(0, k));
                assert_eq!(here.height(0, k), left.height(last, k));
                assert_eq!(here.height(k, last), above.height(k, 0));
                assert_eq!(here.height(k, 0), below.height(k, last));
            }
        }
        let (x, z) = (-141, 62);
        let fine = world.tile(x, z, FINEST).unwrap();
        for (i, j) in [(0, 0), (3, 17), (64, 64), (40, 2)] {
            let (px, pz) = (
                fine.origin.x + i as f32 * FINEST,
                fine.origin.y + j as f32 * FINEST,
            );
            assert_eq!(fine.height(i, j), Some(world.height(px, pz)));
        }
        assert!(world.tile(0, 0, 0.0).is_none());
        assert_eq!(world.tiles_around(Vec2::ZERO, -1.0, 10.0).count(), 0);
        assert_eq!(world.tiles_around(Vec2::ZERO, 1.0, f32::NAN).count(), 0);
        // At and past the map's edge there is still ground, and tiles of it.
        for x in [crate::borrego_world::WORLD_SIZE * 0.5, crate::borrego_world::WORLD_SIZE, 1.0e7] {
            assert!(
                world.tiles_around(Vec2::new(x, 0.0), 1.0, 10.0).count() > 0,
                "{x}"
            );
        }
    }
}
