//! MERIDIAN: a GIS demoscene demo. Every map projection and overlay we
//! could fit, on the real Earth, to a score played on gameta's instruments.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod city;
mod earth;
mod gfx;
mod hexgrid;
mod music;
mod poly;
mod timeline;

use engine::clock::Clock;
use engine::music::Levels;
use engine::world::Camera;

/// MERIDIAN as the engine runs it: the Earth and the city until the GPU
/// has them, then what the timeline reads.
pub struct Meridian {
    data: Option<(earth::Earth, city::City)>,
    geo: earth::Geo,
}

impl engine::Demo for Meridian {
    const TITLE: &'static str = "MERIDIAN";
    const NAME: &'static str = "mapdemo";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom, p projection, s style, o overlay, w swipe, space spin, r replay";
    const WINDOW: [f64; 2] = [1600.0, 900.0];
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Meridian, String> {
        Ok(Meridian {
            data: Some((earth::load()?, city::load())),
            geo: earth::Geo::default(),
        })
    }

    fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<gfx::Gfx, String> {
        let (earth, city) = self.data.take().ok_or("the Earth was already used")?;
        let scene = gfx::Gfx::new(gpu, &earth, city);
        self.geo = earth::Geo::from(earth);
        Ok(scene)
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, &self.geo, levels)
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, clock, song, size, levels)
    }
}

impl engine::Layer for Meridian {
    fn layer(&mut self, camera: &Camera, clock: Clock, size: [u32; 2], _levels: &Levels) -> gfx::FrameDesc {
        timeline::layer(camera, clock, size)
    }
}

/// Runs MERIDIAN with this process's command line (as `mapdemo` would).
pub fn run() {
    engine::run::<Meridian>();
}
