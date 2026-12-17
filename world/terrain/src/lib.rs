//! The ground the world generators and the games stand things on.
//!
//! - [`Ground`]: a height at every point of the plane (x, and z), with a
//!   normal taken over the ground's own span and a ray that finds it.
//! - [`Grid`]: a field baked on a lattice (on the process's share of the
//!   cores), answered between its points by bilinear interpolation.
//! - [`Patch`]: a lattice round something that moves, each point worked
//!   out the first time it is asked for, and kept when the window moves.
//! - [`Memo`] and [`Kept`]: what was worked out, kept by what it was asked
//!   for up to a number, forgetting the oldest first, never everything at
//!   once (a cache that clears itself makes the next questions all slow at
//!   once: a hitch). [`Kept`] is shared between threads, each thing worked
//!   out once.
//! - [`chunks`]: the ground drawn as squares of a quadtree, finer near the
//!   eye: which to draw, which to build next, built off the drawing thread.
//! - [`drain`]: water on a lattice: where each point drains (no two
//!   streams cross), and how much drains through it, the same however the
//!   world is pieced together.
//! - [`works`]: pads and ribbons (roads) graded into the ground: held to
//!   their level, returning to the land at a walkable grade.

pub mod chunks;
pub mod drain;
mod grid;
mod ground;
mod kept;
mod patch;
pub mod works;

pub use grid::Grid;
pub use ground::Ground;
pub use kept::{Kept, Memo};
pub use patch::Patch;

#[cfg(test)]
mod tests;
