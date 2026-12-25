//! The engine the demos share. The [`shell`] owns the one window, GPU
//! device and music output; the menu, each demo and JOURNEY are screens in it. A demo implements [`Demo`] (its data, its
//! scenes and timeline, its score) and [`gfx::Scene`] (its own pipelines
//! and passes); the engine runs the rest: the command line and window,
//! dynamic resolution, the headless shots and WAV, the HDR renderer with
//! bloom, the composite and the text, the HUD, music playback and the
//! data downloads.

pub mod app;
pub mod assets;
pub mod clock;
pub mod data;
pub mod font;
pub mod geo;
pub mod gfx;
pub mod hud;
pub mod layers;
pub mod music;
pub mod shader;
pub mod shell;
pub mod smoke;
pub mod wgsl;
pub mod world;

pub use app::{AtEnd, Demo, Explore, Layer, Play, run, run_args, screen};
pub use gpu;
pub use window::args;
