//! ABYSS: a demoscene descent through the ocean, from a sunlit swell to
//! the bottom of the Mariana Trench, over real bathymetry and real ocean
//! data, to a hand-written soundtrack.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod gfx;
mod music;
mod ocean;
mod timeline;

use engine::clock::Clock;
use engine::music::Levels;
use engine::world::Camera;

/// ABYSS as the engine runs it.
pub struct Abyss {
    ocean: ocean::Ocean,
}

impl engine::Demo for Abyss {
    const TITLE: &'static str = "ABYSS";
    const NAME: &'static str = "abyss";
    const EXPLORE_KEYS: &'static str = "drag look, w/s or wheel speed, 1 trench 2 ridge 3 vents 4 surface, space sonar ping, r replay";
    const LOOK: engine::gfx::Look = engine::gfx::Look {
        flare_rays: [40.0, 7.0, 0.6],
        water: true,
        flash_lifts: true,
    };
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Abyss, String> {
        Ok(Abyss { ocean: ocean::load()? })
    }

    fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<gfx::Gfx, String> {
        Ok(gfx::Gfx::new(gpu, &self.ocean))
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, &self.ocean, levels)
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, clock, song, size, &self.ocean, levels)
    }
}

/// The sea alone, from any camera: the swell and the sky above it, the
/// breach, the sunlit zone below.
impl engine::Layer for Abyss {
    fn layer(&mut self, camera: &Camera, clock: Clock, size: [u32; 2], _levels: &Levels) -> gfx::FrameDesc {
        timeline::layer(camera, clock, size)
    }
}

/// Runs ABYSS with this process's command line (as `abyss` would).
pub fn run() {
    engine::run::<Abyss>();
}
