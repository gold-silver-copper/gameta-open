//! SOLSTICE: a GPU Monte Carlo path-traced demoscene sanctuary uniting
//! seven techniques into one world — Song Dynasty Shan Shui karst mist &
//! mirror water, mossy Ogham standing stones, carved Elder Futhark runes
//! & aurora, nail-less Carpathian tserkva timber & gilded motes, Newgrange
//! corbelled triple-spiral masonry & roof-box solstice sunbeam, Cauchy
//! dispersive Bifrost prism caustics, and 3D Voronoi Kintsugi vessels
//! mended in molten 24k gold urushi.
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

/// SOLSTICE as the engine runs it.
pub struct Solstice;

impl Demo for Solstice {
    const TITLE: &'static str = "SOLSTICE";
    const NAME: &'static str = "solstice";
    const EXPLORE_KEYS: &'static str = "drag orbit, wheel zoom (hold still to converge), 1-5 scenes, b 1/4 bounces, d prism dispersion, k kintsugi mend phase, space time, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Solstice, String> {
        Ok(Solstice)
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

/// Runs SOLSTICE with this process's command line.
pub fn run() {
    engine::run::<Solstice>();
}

#[cfg(test)]
mod tests {
    /// Every scene renders headless without a GPU error and not black
    /// (`cargo test -p solstice -- --ignored`).
    #[test]
    #[ignore = "requires GPU"]
    fn smoke() {
        let problems = engine::smoke::smoke::<super::Solstice>([640, 400]).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }
}
