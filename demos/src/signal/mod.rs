//! SIGNAL: a demoscene demo on the hidden wiring of the world. It starts
//! on the seafloor off Bilbao, following MAREA from the beach down the
//! continental slope and across the abyssal plain, then pulls back to
//! every submarine cable on Earth lighting up in the year it came into
//! service; the internet's day washing round the planet with the evening;
//! the data centres; the Starlink sky; and last one packet's round trip
//! from London to Sydney, slowed down, then in real time, so you hear the
//! latency. To an electronic score in odd meters.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod data;
mod gfx;
mod music;
mod orbit;
mod route;
mod timeline;
mod world;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

/// SIGNAL as the engine runs it.
pub struct Signal {
    world: world::World,
}

impl Demo for Signal {
    const TITLE: &'static str = "SIGNAL";
    const NAME: &'static str = "signal";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom, a/d run the clock, 1-4 layers (cables, data centres, satellites, people), r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Signal, String> {
        let t0 = std::time::Instant::now();
        let (cables, landings, places, dcs, sats, floor) = std::thread::scope(|s| {
            let cables = s.spawn(data::cables);
            let landings = s.spawn(data::landings);
            let places = s.spawn(data::places);
            let dcs = s.spawn(data::data_centres);
            let sats = s.spawn(data::starlink);
            let floor = s.spawn(data::seafloor);
            let j = |what: &str| format!("{what} failed to load");
            (
                cables.join().map_err(|_| j("cables")),
                landings.join().map_err(|_| j("landing points")),
                places.join().map_err(|_| j("places")),
                dcs.join().map_err(|_| j("data centres")),
                sats.join().map_err(|_| j("satellites")),
                floor.join().map_err(|_| j("seafloor")),
            )
        });
        let world = world::World::new(cables??, landings??, places??, dcs??, sats??, floor??);
        music::set_rtt(world.route.one_way_s() * 2.0);
        eprintln!(
            "signal: data in {:.1}s; London-Sydney {:.0} km, {:.1} ms round trip",
            t0.elapsed().as_secs_f32(),
            world.route.km(),
            world.route.one_way_s() * 2000.0
        );
        Ok(Signal { world })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let w = &self.world;
        gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                cables: &w.segs,
                cable_count: w.cables.len(),
                floor_cable: &w.floor_cable.segs,
                route: &w.route_segs,
                floor: (&w.floor.heights, w.floor.size),
            },
        )
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(&self.world, clock, size, levels)
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, &self.world, clock, song, size, levels)
    }
}

/// Runs SIGNAL with this process's command line.
pub fn run() {
    engine::run::<Signal>();
}
