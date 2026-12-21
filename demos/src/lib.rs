//! Unified demoscene tech demos on `engine/stage`.
//!
//! Consolidates 11 formerly separate demoscene crates plus `journey` and
//! `atlas` onto shared cache/archive, GPU bind-group/frame, and timeline
//! primitives (`shared`).

pub mod shared;

pub mod abyss;
pub mod atlas;
pub mod deeptime;
pub mod ephemeris;
pub mod inside;
pub mod journey;
pub mod live;
pub mod mapdemo;
pub mod metropolis;
pub mod signal;
pub mod voyagers;
pub mod watershed;
pub mod weather;
