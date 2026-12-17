//! EYRIE: a realistic bird flight sim with aerial bird combat. Choose a
//! faction and a bird, and fly a season-long territory war over a coastal
//! valley grown from your prompt, against rivals whose mind learns how you fly.

mod aces;
mod ai;
mod assist;
mod birdmesh;
mod brain;
mod camera;
mod campaign;
mod territory;
mod chip;
mod colour;
mod encounters;
mod flight;
mod flock;
mod game;
pub mod gfx;
mod hud;
mod intro;
mod layer;
mod mind;
mod moves;
mod music;
mod raster;
mod scene;
mod sky;
mod sortie;
mod species;
mod trials;
mod view;
pub mod world;

pub use camera::Cam;

#[cfg(test)]
mod tests;

/// Tests count allocations inside `assert_no_alloc` scopes (the chip's
/// render path); everywhere else this passes straight to the system.
#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

use crate::chip::Audio;
use game::{DEFAULT_PROMPT, Game};
use std::process::ExitCode;
use window::{Config, Pace, SIXTY_HZ, data_dir};

/// The window eyrie runs in: updated 60 times a second, hidden or not, so
/// the war and the music go on while it is out of sight.
pub(crate) fn config() -> Config {
    Config {
        size: [960.0, 540.0],
        pace: Pace::Timer(SIXTY_HZ),
        title: "EYRIE".into(),
        ..Config::new("eyrie")
    }
}

pub fn run() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("eyrie: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `eyrie [WORDS...] [--script WxH]`: the valley grown from the words (the
/// default prompt without any); with `--script`, no window and no sound,
/// commands on stdin (see window::script), and no progress read or kept.
fn start() -> Result<(), String> {
    // The valley is grown from the prompt's words: there is no --seed.
    let launch = window::Launch::from_env(window::Seeded::No)?;
    if matches!(
        launch.args.as_slice(),
        [flag] if flag == "-h" || flag == "--help"
    ) {
        println!(
            "eyrie [WORDS...] [--script WxH]\nWORDS: prompt to grow the valley from (default prompt without any).\n--script WxH: no window and no sound; commands on stdin, frames drawn offscreen (see window::script), and no progress read or kept."
        );
        return Ok(());
    }
    let prompt = if launch.args.is_empty() {
        DEFAULT_PROMPT.to_string()
    } else {
        launch.args.join(" ")
    };
    window::launch(config(), &launch, || {
        if window::scripted() {
            return Ok(Game::new(prompt, None, Audio::silent()));
        }
        let dir = data_dir("eyrie").ok_or("nowhere to keep progress: set XDG_DATA_HOME or HOME")?;
        Ok(Game::new(
            prompt,
            Some(dir),
            Audio::start(&play::Out::start()),
        ))
    })
}
