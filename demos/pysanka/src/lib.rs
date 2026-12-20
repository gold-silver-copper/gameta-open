//! PYSANKA — a spring song for beeswax and eggshell.
pub mod gfx;
mod motifs;
pub mod music;
pub mod timeline;

use engine::{Demo, clock::Clock, music::Levels};

pub struct Pysanka;
impl Demo for Pysanka {
    const NAME: &'static str = "pysanka";
    const TITLE: &'static str = "PYSANKA";
    const EXPLORE_KEYS: &'static str =
        "drag orbit, wheel zoom, 1-4 tradition, B bath, M melt, Space stop spin, R replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;
    fn load() -> Result<Self, String> {
        Ok(Self)
    }
    fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<gfx::Gfx, String> {
        Ok(gfx::Gfx::new(gpu))
    }
    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }
    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, levels, None)
    }
    fn explore(
        &mut self,
        e: &mut Self::Explore,
        clock: Clock,
        _song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::frame(clock, size, levels, Some(e))
    }
}

pub fn run() {
    engine::run::<Pysanka>();
}

#[test]
#[ignore = "needs a GPU"]
fn smoke() {
    let errors = engine::smoke::smoke::<Pysanka>([640, 400]).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
}
