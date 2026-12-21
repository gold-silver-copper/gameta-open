//! EPHEMERIS: the night sky, computed. Every star where it really is,
//! every planet where it really will be, then outward until the Milky
//! Way is one galaxy among many. A demoscene demo.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore, F
//! fullscreen, Esc or Q quit.

mod astro;
mod data;
mod gfx;
mod music;
mod sky;
mod timeline;

use engine::clock::Clock;
use engine::music::Levels;
use engine::world::Camera;

/// EPHEMERIS as the engine runs it.
pub struct Ephemeris {
    data: data::Data,
    world: timeline::World,
}

impl engine::Demo for Ephemeris {
    const TITLE: &'static str = "EPHEMERIS";
    const NAME: &'static str = "ephemeris";
    const EXPLORE_KEYS: &'static str = "drag look, wheel zoom, l lines, g grid, p projection, t time warp, space stop time, r replay";
    const LOOK: engine::gfx::Look = engine::gfx::Look {
        flare_rays: [60.0, 12.0, 0.45],
        water: false,
        flash_lifts: false,
    };
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Ephemeris, String> {
        let data = data::load()?;
        let world = timeline::World::new(&data);
        Ok(Ephemeris { data, world })
    }

    fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<gfx::Gfx, String> {
        gfx::Gfx::new(gpu, &self.data, &sky::build(&self.data))
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, &self.world, levels)
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, clock, song, size, &self.world, levels)
    }
}

/// The Earth and the Moon, lit by the Sun of the Earthrise's evening, the
/// stars behind, from any camera (JOURNEY's opening, down to where the
/// globe of MERIDIAN takes over). Both write their depth.
impl engine::Layer for Ephemeris {
    fn layer(&mut self, camera: &Camera, clock: Clock, size: [u32; 2], _levels: &Levels) -> gfx::FrameDesc {
        timeline::layer(camera, clock, size, &self.world)
    }
}

pub use timeline::moon_and_sun;

/// Runs EPHEMERIS with this process's command line (as `ephemeris` would).
pub fn run() {
    engine::run::<Ephemeris>();
}
