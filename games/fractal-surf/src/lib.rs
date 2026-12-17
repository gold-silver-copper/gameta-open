//! Shared fractal-surf rendering, world, field and simulation modules.

pub use surf::{body, hook};

pub mod app;
mod binds;
pub mod bot;
pub mod chunkpass;
mod collide;
pub mod field;
mod game;
pub mod life;
pub mod look;
pub mod measure;
mod menu;
pub mod mesh;
mod place;
pub mod prof;
pub mod render;
pub mod skypass;
mod sound;
mod tether;
mod ui;

pub fn config() -> window::Config {
    window::Config {
        pace: window::Pace::Continuous,
        ..window::Config::new("fractal surf")
    }
}
