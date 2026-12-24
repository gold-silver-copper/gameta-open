//! The machine that plays a [`crate::song::Song`]. [`Host`] turns a song into a plan
//! in frames, off the audio thread, and lands it on the engine at an engine
//! frame: either continuing from the plan before ([`Host::continue_at`]) or
//! seeking to a song frame ([`Host::seek_at`]); it reserves garbage slots
//! first, injects typed events, writes live words and reads a coherent
//! [`Readout`]. [`Engine::step`] renders one quantum of [`Q`] frames from the
//! plan in force without allocating, freeing, locking or waiting. [`Render`]
//! is the offline caller of the same `step`.

mod engine;
mod host;
mod plan;
mod render;

pub use crate::song::Q;
pub use engine::{Engine, FADE, fault};
pub use host::{Bounced, Config, Credit, Ev, Host, LiveWord, Reader, Readout, Refusal};
pub use render::{Render, render};

#[cfg(test)]
mod tests;
