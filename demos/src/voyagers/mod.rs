//! VOYAGERS: a demoscene demo of how we left home, on the real routes.
//! Lapita canoes out of the Bismarcks and the long crossings to Hawai'i,
//! Rapa Nui and Aotearoa; Magellan and Elcano round the world, Cook from
//! ice to ice, and 1,973 ships' logbooks drawing the trade winds; Apollo
//! 11's computed path to the real Moon; the Voyagers past Jupiter and
//! Saturn and out of the solar system, and the Pale Blue Dot from 40 AU.
//! To a score whose instruments change with the era.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod apollo;
mod data;
mod gfx;
mod history;
mod music;
mod solar;
mod sqlite;
mod timeline;

use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

/// VOYAGERS as the engine runs it.
pub struct Voyagers {
    world: timeline::World,
    maps: Option<(data::Map, data::Map)>,
}

impl engine::Demo for Voyagers {
    const TITLE: &'static str = "VOYAGERS";
    const NAME: &'static str = "voyagers";
    const EXPLORE_KEYS: &'static str =
        "drag turn, wheel zoom, a/d scrub time, s earth or space, 1-4 eras, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Voyagers, String> {
        let t0 = std::time::Instant::now();
        let (solar, moon, logs, moon_map, jupiter_map) = std::thread::scope(|s| {
            let solar = s.spawn(solar::load);
            let moon = s.spawn(|| data::horizons(&apollo::MOON));
            let logs = s.spawn(data::logbooks);
            let mm = s.spawn(data::moon_map);
            let jm = s.spawn(data::jupiter_map);
            let j = |what: &str| format!("{what} failed to load");
            (
                solar.join().map_err(|_| j("Horizons")),
                moon.join().map_err(|_| j("the Moon")),
                logs.join().map_err(|_| j("CLIWOC")),
                mm.join().map_err(|_| j("the Moon's map")),
                jm.join().map_err(|_| j("Jupiter's map")),
            )
        });
        let (solar, moon, logs, moon_map, jupiter_map) =
            (solar??, moon??, logs??, moon_map??, jupiter_map??);
        let path = apollo::path(&moon)?;
        let world = timeline::World::new(solar, moon, path, &logs);
        eprintln!("voyagers: data in {:.1}s", t0.elapsed().as_secs_f32());
        Ok(Voyagers {
            world,
            maps: Some((moon_map, jupiter_map)),
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let (moon, jupiter) = self.maps.take().ok_or("the maps are already on the GPU")?;
        gfx::Gfx::new(
            gpu,
            &timeline::groups(&self.world),
            &gfx::Maps {
                moon: &moon,
                jupiter: &jupiter,
            },
        )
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

/// Runs VOYAGERS with this process's command line.
pub fn run() {
    engine::run::<Voyagers>();
}
