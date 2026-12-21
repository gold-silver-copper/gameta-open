//! WATERSHED: where every raindrop goes. Every river on Earth as a glowing
//! tree draining to the sea, on HydroRIVERS: rain running down Nevado Mismi
//! into the farthest source of the Amazon, one drop's 5,900 km to the
//! Atlantic, the Nile, the Mississippi and the Ganges followed from source
//! to sea, the great basins lighting one by one, every river on Earth at
//! once, and the rivers that never reach the sea. To a hand-written score.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod data;
mod gfx;
mod music;
mod sim;
mod timeline;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

/// How much the close-up's heights are exaggerated.
const RELIEF: f64 = 1.4;
/// The close-up round Mismi: Terrarium zoom, tiles a side, drape zoom.
const CLOSE_UP: (u32, u32, u32) = (11, 4, 13);

/// WATERSHED as the engine runs it.
pub struct Watershed {
    world: timeline::World,
    data: Option<Loaded>,
}

/// The data the GPU side is built from (dropped once it is uploaded).
struct Loaded {
    rivers: data::Rivers,
    elevation: (Vec<f32>, [u32; 2]),
    region: data::Region,
    rain: Vec<data::Seg>,
}

/// A drop's way as segments: `dn` is the kilometre from its source.
fn path_segs(p: &[data::PathPoint]) -> Vec<data::Seg> {
    p.windows(2)
        .filter_map(|w| {
            let (a, b) = (w.first()?, w.get(1)?);
            Some(data::Seg {
                a: [a.lon, a.lat],
                b: [b.lon, b.lat],
                dn: [a.km, b.km],
                up: [0.0, 0.0],
                q: a.q.max(50.0),
                meta: 1 << 21,
            })
        })
        .collect()
}

impl Demo for Watershed {
    const TITLE: &'static str = "WATERSHED";
    const NAME: &'static str = "watershed";
    const EXPLORE_KEYS: &'static str =
        "drag turn, wheel zoom, 1-4 send a drop, b next basin, i inland, h hues, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Watershed, String> {
        let t0 = std::time::Instant::now();
        let (rivers, elevation, region) = std::thread::scope(|s| {
            let rivers = s.spawn(data::rivers);
            let elevation = s.spawn(data::elevation);
            let (lat, lon, _) = data::DETAIL;
            let (z, n, dz) = CLOSE_UP;
            let region = s.spawn(move || data::region(lat, lon, z, n, dz));
            let j = |what: &str| format!("{what} failed to load");
            (
                rivers.join().map_err(|_| j("HydroRIVERS")),
                elevation.join().map_err(|_| j("elevation")),
                region.join().map_err(|_| j("the close-up")),
            )
        });
        let (rivers, elevation, region) = (rivers??, elevation??, region??);
        let rain = sim::rain(&region);
        let world = timeline::World {
            names: timeline::name_basins(&rivers.basins),
            basins: rivers.basins.clone(),
            paths: rivers.paths.clone(),
            stats: rivers.stats,
            centre: region.centre,
            extent: [f64::from(region.extent_m[0]), f64::from(region.extent_m[1])],
            merc: region.merc,
            relief: RELIEF,
            heights: region.heights.clone(),
            side: region.size[0] as usize,
        };
        eprintln!(
            "watershed: {} world segments, {} rain segments, data in {:.1}s",
            rivers.world.len(),
            rain.len(),
            t0.elapsed().as_secs_f32()
        );
        Ok(Watershed {
            world,
            data: Some(Loaded {
                rivers,
                elevation,
                region,
                rain,
            }),
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let d = self.data.take().ok_or("the data is already on the GPU")?;
        let paths: Vec<Vec<data::Seg>> = d.rivers.paths.iter().map(|p| path_segs(p)).collect();
        gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                elevation: &d.elevation,
                world: &d.rivers.world,
                detail: &d.rivers.detail,
                rain: &d.rain,
                paths: &paths,
                region: &d.region,
                relief: RELIEF as f32,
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

/// Runs WATERSHED with this process's command line.
pub fn run() {
    engine::run::<Watershed>();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_score_is_as_long_as_the_scenes() {
        let last = super::timeline::scene_starts()
            .last()
            .copied()
            .unwrap_or(0.0);
        let len = engine::music::length(&super::music::Music);
        assert!(last < len && len - last > 10.0);
    }
}
