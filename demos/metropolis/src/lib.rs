//! METROPOLIS: a demoscene demo of four of the world's great cities built
//! from OpenStreetMap, alive with traffic and people through one day, to a
//! hand-written score.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod geom;
mod gfx;
mod logo;
mod music;
mod osm;
mod sim;
mod sun;
mod timeline;

use engine::clock::Clock;
use engine::music::Levels;
use engine::world::Camera;

/// METROPOLIS as the engine runs it: the cities (their traffic lives in
/// the scene).
pub struct Metropolis {
    world: timeline::World,
}

impl engine::Demo for Metropolis {
    const TITLE: &'static str = "METROPOLIS";
    const NAME: &'static str = "metropolis";
    const EXPLORE_KEYS: &'static str =
        "1-4 city, drag turn, wheel zoom, wasd move, t/T hour, v data view, space spin, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Metropolis, String> {
        let started = std::time::Instant::now();
        let cities = osm::load_all()?;
        eprintln!("cities built in {:.1}s", started.elapsed().as_secs_f32());
        Ok(Metropolis {
            world: timeline::World::new(cities.into()),
        })
    }

    fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<gfx::Gfx, String> {
        gfx::Gfx::new(gpu, self.world.cities.clone(), &logo::mesh())
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(&self.world, clock, size, levels)
    }

    fn explore(
        &mut self,
        e: &mut timeline::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::explore(e, &self.world, clock, song, size, levels)
    }
}

/// New York (Midtown Manhattan) at dusk, from any camera.
impl engine::Layer for Metropolis {
    fn layer(
        &mut self,
        camera: &Camera,
        clock: Clock,
        size: [u32; 2],
        _levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::layer(&self.world, camera, clock, size)
    }
}

/// Runs METROPOLIS with this process's command line (as `metropolis` would).
pub fn run() {
    engine::run::<Metropolis>();
}
