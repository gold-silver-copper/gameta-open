//! What is solid: the same triangles that are drawn, in `walk`'s grid. The world comes and goes in
//! parts (a cell of the town, a church), each sorted into its own grid as it is built (on a worker,
//! for the town) and added and taken away whole.

use glam::Vec3;

/// One part of the world.
pub type Part = walk::Grid;
/// Everything solid just now: the parts there, each under the cell or place it was added for.
pub type Solid = walk::Solid<[i32; 3]>;

/// A cell's side, metres.
const CELL: f32 = 2.0;
/// A face this upright or more can be stood on (its normal's y): the walker's
/// [`crate::sets::cathedra::walk::BODY`] steepest.
pub const WALKABLE: f32 = 0.62;

/// The part of `triangles`.
pub fn part(triangles: impl Iterator<Item = [Vec3; 3]>) -> Part {
    walk::Grid::new(triangles.map(|t| (t, ())), CELL)
}

/// `triangles` alone as all that is solid.
#[cfg(test)]
pub fn of(triangles: impl Iterator<Item = [Vec3; 3]>) -> Solid {
    let mut solid = Solid::default();
    solid.add([0; 3], part(triangles));
    solid
}

/// The highest ground under `(x, z)` between the heights `low` and `top`: only faces flat
/// enough to stand on.
#[cfg(test)]
pub fn ground(solid: &Solid, x: f32, z: f32, top: f32, low: f32) -> Option<f32> {
    solid
        .surface_where(x, z, low, top, |n| n.y >= WALKABLE)
        .map(|(y, _)| y)
}
