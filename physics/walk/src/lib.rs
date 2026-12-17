//! Walking for any game: one [`Walker`] over the game's [`Ground`], and one grid of triangles
//! ([`Grid`], [`Solid`]) for games whose ground and walls are the triangles they draw.
//!
//! The walker keeps its feet on the ground found under them, climbs a step as the ground under the
//! feet rises, is stopped by walls as its body's balls are pushed out of them, refuses ground too
//! steep to stand on uphill and slides down it, jumps and falls. A game says how its walker is
//! built ([`Body`]) and what it walks on: a heightfield ([`Field`]), its triangles ([`Solid`]), or
//! its own ([`Ground`]).

mod grid;
mod walker;

pub use glam;
pub use grid::{Grid, Solid, Tri, nearest};
pub use walker::{Body, Field, Foot, Ground, Walker, Wish};

#[cfg(test)]
mod tests;
