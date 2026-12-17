//! Shapes on the ground plane, for the world generators and the games that
//! lay out towns, roads and lots: a point is a [`Vec2`] of x and z (z as
//! `y`).
//!
//! - [`Rect`]: a box along the axes.
//! - [`Turned`]: a box turned to face any way (a lot, a town's frame).
//! - [`near`], [`along`], [`crossing`]: a stretch between two points.
//! - [`inside`], [`stretch_to_polygon`], [`polygons_meet`]: polygons.
//! - [`Bins`]: things filed by the ground they touch, so a question looks
//!   only at those near it.

mod bins;
mod rect;
mod stretch;
mod turned;

pub use bins::Bins;
pub use glam::Vec2;
pub use rect::Rect;
pub use stretch::{along, crossing, inside, near, polygons_meet, stretch_to_polygon};
pub use turned::Turned;

#[cfg(test)]
mod tests;
