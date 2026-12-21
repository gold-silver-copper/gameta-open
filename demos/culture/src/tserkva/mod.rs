//! TSERKVA: *Timber and Gold*, a demoscene demo of the wooden churches
//! (*derev'iani tserkvy*) of the Carpathians: the Lemko, Boyko and Hutsul
//! villages' log churches, raymarched from nothing but their numbers. A
//! Boyko church rises log by log at dawn to the axe, its three stepped
//! towers of shingle catch the alpenglow under their sun-crosses, the
//! nave's gilded iconostasis glows in candlelight to *prostopinije*, the
//! bells swing in the belfry and send their rings over the valley, and
//! the church stands in the snow under the winter stars for the carol.
//! Nothing is downloaded: the architecture, the light, the mountains and
//! the score are all made here.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

pub mod church;
pub mod gfx;
pub mod music;
pub mod timeline;

use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

/// TSERKVA as the engine runs it.
pub struct Tserkva;

impl engine::Demo for Tserkva {
    const TITLE: &'static str = "TSERKVA";
    const NAME: &'static str = "tserkva";
    const EXPLORE_KEYS: &'static str = "drag orbit, wheel dolly, 1-3 Lemko / Boyko / Hutsul, i inside, t time of day, s snow, space stop, r replay";
    const LOOK: engine::gfx::Look = engine::gfx::Look {
        flare_rays: [48.0, 6.0, 0.5],
        water: false,
        flash_lifts: true,
    };
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Tserkva, String> {
        Ok(Tserkva)
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        Ok(gfx::Gfx::new(gpu))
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

/// Runs TSERKVA with this process's command line.
pub fn run() {
    engine::run::<Tserkva>();
}

#[cfg(test)]
mod tests {
    /// Renders every scene headless on a GPU: no GPU error, no black
    /// frame. Needs a GPU; set `TSERKVA_GPU=1` to run it.
    #[test]
    fn every_scene_renders_on_a_gpu() {
        if std::env::var_os("TSERKVA_GPU").is_none() {
            return;
        }
        let problems = engine::smoke::smoke::<super::Tserkva>([640, 400]);
        assert_eq!(problems, Ok(Vec::new()));
    }
}
