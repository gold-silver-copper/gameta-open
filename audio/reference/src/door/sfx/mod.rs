//! A game's sound effects as [`synth::play::Source`]s, each driven by
//! [`synth::play::Knob`]s the game sets every frame: [`Wind`] (its speed, the
//! ground it blows over, its gusts), [`Engine`] (a piston engine as a
//! physical model: its revs, load and throttle) and [`steps`] (what a foot
//! breaks, by the ground). They add their sound to play's effects bus, under
//! which the music ducks as far as the game says ([`synth::play::Out::duck`]).
//!
//! Their filters retune once every [`BLOCK`] frames (a control rate, about
//! 0.7 ms) and run every sample: a knob glides far slower than that, and a
//! filter's coefficients cost a tangent each.

pub mod engine;
pub mod snow;
pub mod steps;
pub mod wind;

pub use engine::{Engine, EngineKnobs, EngineNote};
pub use wind::{Wind, WindKnobs};

/// Frames between two retunings of a source's filters.
pub const BLOCK: usize = 32;

#[cfg(test)]
mod tests;
