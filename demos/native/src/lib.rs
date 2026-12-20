//! Three original studies, not facsimiles of belts, family crests or ceremonial songs.
mod design;
mod gfx;
mod music;
mod timeline;

use engine::{Demo, clock::Clock, music::Levels};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Study {
    Stone,
    Shell,
    Cedar,
}

macro_rules! study {
    ($ty:ident, $name:literal, $title:literal, $study:ident, $smoke:ident) => {
        pub struct $ty;
        impl Demo for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const EXPLORE_KEYS: &'static str = "drag pan, wheel zoom, 1-5 scenes, R replay";
            const SCORE: &'static dyn engine::music::Score = &Study::$study;
            type Scene = gfx::Panel;
            type Explore = timeline::Explore;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<Self::Scene, String> {
                Ok(gfx::Panel::new(gpu, Study::$study, Self::NAME))
            }
            fn scene_starts() -> Vec<f64> {
                Study::$study.starts()
            }
            fn frame(&mut self, c: Clock, size: [u32; 2], levels: &Levels) -> gfx::Frame {
                Study::$study.frame(c, size, levels, None, Self::TITLE)
            }
            fn explore(
                &mut self,
                e: &mut Self::Explore,
                c: Clock,
                _: Clock,
                size: [u32; 2],
                levels: &Levels,
            ) -> gfx::Frame {
                Study::$study.frame(c, size, levels, Some(e), Self::TITLE)
            }
        }
        #[test]
        #[ignore = "requires GPU"]
        fn $smoke() {
            let errors = engine::smoke::smoke::<$ty>([640, 400]).unwrap();
            assert!(errors.is_empty(), "{errors:?}");
        }
    };
}
study!(Petroglyph, "petroglyph", "SUN DAGGER", Stone, stone_smoke);
study!(Wampum, "wampum", "WAMPUM", Shell, shell_smoke);
study!(Formline, "formline", "FORMLINE", Cedar, cedar_smoke);
