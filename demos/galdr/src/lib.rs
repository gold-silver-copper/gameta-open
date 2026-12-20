//! GALDR: a GPU Monte Carlo path-traced demoscene demo of Old Norse and
//! Icelandic staves. Vegvísir in obsidian and gold over a fjord, the helm
//! of awe on nested rings of gold, copper and steel, sunlight split into
//! the Bifrost by flint prisms across carved runes, a mead hall lit by its
//! hearth alone, and a ring of runestones under Ragnarök's eclipse; to a
//! ritual score of drums, horn, strings and choir.
//!
//! Every picture is path traced in a compute shader: four bounces a path
//! over signed distance fields, cosine and GGX sampling with multiple
//! importance sampling of the sun and the hearth, three-wavelength
//! dispersion, Fresnel water, emissive channels, gathered over frames.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

pub mod gfx;
pub mod music;
pub mod staves;
pub mod timeline;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

/// GALDR as the engine runs it.
pub struct Galdr;

impl Demo for Galdr {
    const TITLE: &'static str = "GALDR";
    const NAME: &'static str = "galdr";
    const EXPLORE_KEYS: &'static str = "drag orbit, wheel zoom (a still picture converges), 1-5 scenes, s focal stave (Vegvisir / Aegishjalmur / Valknut / Futhark ring), d spectral dispersion, b 1 or 4 bounces, space time, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Galdr, String> {
        Ok(Galdr)
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        gfx::Gfx::new(gpu)
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, levels)
    }

    fn explore(
        &mut self,
        e: &mut timeline::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::explore(e, clock, song, size, levels)
    }
}

/// Runs GALDR with this process's command line.
pub fn run() {
    engine::run::<Galdr>();
}

#[cfg(test)]
mod tests {
    /// Every scene renders headless without a GPU error and not black
    /// (needs a GPU: `cargo test -p galdr -- --ignored`).
    #[test]
    #[ignore]
    fn smoke() {
        let problems = engine::smoke::smoke::<super::Galdr>([640, 400]).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }
}
