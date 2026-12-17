//! The desert: a static heightfield with ground types and plants, baked once
//! from a seed. See docs/architecture.md.
//!
//! The bake (`bake.rs`) runs the land's history on a 32 m grid: rock pushed up
//! by the story in `geology.rs`, carved by rivers under the climate it makes
//! (`climate.rs`), with lakes, dry lakes, washes, dunes and plants settled on
//! the result. Everything finer than the grid comes from one function,
//! [`World::height`], which adds detail that follows the rock, soil and water
//! there. The renderer meshes it and the physics collides with it, so both
//! see the same ground.

// Tests may index and unwrap: a failed test is a panic anyway.
mod bake;
mod climate;
mod file;
mod geology;
mod ground;
mod plants;
mod river;
mod rocks;
mod surface;
mod tiles;
mod town;

use bake::Grid;
use climate::Cover;
use river::RiverMap;

pub use bake::{BAKE_SIZE, WORLD_SIZE};
pub use file::LoadError;
pub use ground::{Ground, Shares, Surface};
pub use plants::{Collider, Form, Plant, PlantKey, Stem, leaning};
pub use rocks::{Bed, Rock, SHAPES, shape_points, size as rock_size};
pub use surface::FINEST;
pub use tiles::{TILE_CELLS, Tile};
pub use town::{
    Block, Building, CURB, Covering, DRUM_ROOF, Fence, Finish, Pad, Prop, Shape, Sign, Street,
    Town, Use,
};

/// Fractal value noise as the bake layers it: `octaves` layers, each 2.03
/// times finer at half the weight, in -1..=1.
pub(crate) fn layered(seed: u64, salt: u64, octaves: u32, x: f32, z: f32) -> f32 {
    let (lacunarity, gain) = (2.03, 0.5);
    let layers = seed::Fractal {
        octaves,
        lacunarity,
        gain,
    };
    layers.fbm(&seed::Noise::value(seed, salt), x, z)
}

/// Edge of one bake cell, metres.
pub const CELL: f32 = WORLD_SIZE / BAKE_SIZE as f32;

/// The baked desert, centred on the origin: x and z run from `-WORLD_SIZE / 2`
/// to `WORLD_SIZE / 2`, y is up, the sea lies at height 0.
pub struct World {
    seed: u32,
    /// Ground height per cell, metres, river beds and lakes laid in.
    height: Grid,
    /// Height of the water above the ground. Negative on dry land near water,
    /// so the shore falls exactly where this crosses zero between cells.
    water: Grid,
    /// The surface rock's height through its own layering, metres.
    strata: Grid,
    /// The surface rock's `material * 64 + bed thickness`.
    fabric: Grid,
    /// Plants, climate and desert ground per cell; see `climate::Cover`.
    cover: Cover,
    rivers: RiverMap,
    /// The town, once founded by [`World::with_town`]; not part of the bake.
    town: Option<town::Town>,
}

impl World {
    /// Bakes the world for `seed`. About a minute; see [`World::open`] to keep
    /// it on disk.
    pub fn bake(seed: u32) -> Self {
        bake::generate(seed)
    }

    /// The seed this world was baked from.
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// The unit vector the prevailing wind blows towards, in x and z: the way
    /// the dunes' slip faces look.
    pub fn wind(&self) -> glam::Vec2 {
        glam::Vec2::from_array(self.cover.wind)
    }
}
