//! The world generator: one infinite world of fractal regions (`explore`),
//! built from the worlds' fields and looks (`build`, `content`).
//!
//! It has no dependency on Bevy: the game turns the chunks' meshes into
//! entities.

// Generation is the same bits on every platform (`crate::num::Portable`).
#![deny(clippy::disallowed_methods)]

pub mod art;
pub mod num;

// First: the world list's macro is in scope for every module after it.
#[macro_use]
mod worlds;

pub mod build;
mod cache;
pub mod content;
pub mod explore;
mod rng;
