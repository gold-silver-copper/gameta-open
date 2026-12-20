//! FUTHARK — five studies in fire and ice.
mod gfx;
mod music;
mod runes;
mod timeline;

use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};
pub struct Futhark;
impl Demo for Futhark {
    const TITLE: &'static str = "FUTHARK";
    const NAME: &'static str = "futhark";
    const EXPLORE_KEYS: &'static str =
        "drag orbit, wheel zoom, 1-5 scenes, G glyph, M material, B bounces, R replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Tracer;
    type Explore = timeline::Explore;
    fn load() -> Result<Self, String> {
        Ok(Self)
    }
    fn scene(&mut self, gpu: &Gpu) -> Result<Self::Scene, String> {
        gfx::Tracer::new(gpu)
    }
    fn scene_starts() -> Vec<f64> {
        timeline::starts()
    }
    fn frame(&mut self, c: Clock, s: [u32; 2], l: &Levels) -> gfx::Picture {
        timeline::picture(c, s, l, None)
    }
    fn explore(
        &mut self,
        e: &mut Self::Explore,
        c: Clock,
        _song: Clock,
        s: [u32; 2],
        l: &Levels,
    ) -> gfx::Picture {
        timeline::picture(c, s, l, Some(e))
    }
}
pub fn run() {
    engine::run::<Futhark>();
}

#[test]
#[ignore = "requires Vulkan"]
fn smoke() {
    let errors = engine::smoke::smoke::<Futhark>([640, 400]).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
}
