//! Three illuminated reliefs. No network, catalogue or font data required.
mod gfx;
mod music;
mod timeline;

use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};

#[derive(Clone, Copy)]
enum Panel {
    Law,
    Way,
    Sky,
}

macro_rules! demo {
    ($ty:ident,$name:literal,$title:literal,$panel:expr) => {
        pub struct $ty;
        impl Demo for $ty {
            const TITLE: &'static str = $title;
            const NAME: &'static str = $name;
            const EXPLORE_KEYS: &'static str = "drag pan, wheel zoom, 1-5 chapters, R replay";
            const SCORE: &'static dyn engine::music::Score = &$panel;
            type Scene = gfx::Gallery;
            type Explore = timeline::Explore;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Self::Scene, String> {
                gfx::Gallery::new(gpu, $panel)
            }
            fn scene_starts() -> Vec<f64> {
                let tempo = Self::SCORE.tempo();
                (0..5)
                    .map(|i| tempo.seconds_at(f64::from(i * 12)))
                    .collect()
            }
            fn frame(&mut self, c: Clock, size: [u32; 2], bands: &Levels) -> gfx::Picture {
                $panel.picture(c, size, bands, None)
            }
            fn explore(
                &mut self,
                e: &mut Self::Explore,
                c: Clock,
                _: Clock,
                size: [u32; 2],
                bands: &Levels,
            ) -> gfx::Picture {
                $panel.picture(c, size, bands, Some(e))
            }
        }
    };
}
demo!(Stele, "stele", "HAMMURABI", Panel::Law);
demo!(Ishtar, "ishtar", "ISHTAR GATE", Panel::Way);
demo!(MulApin, "mulapin", "MUL.APIN", Panel::Sky);

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{BANDS, length, render_slice, rms};
    fn check<D: Demo<Scene = gfx::Gallery>>() {
        let score = D::SCORE;
        let starts = D::scene_starts();
        assert_eq!(starts.first(), Some(&0.));
        assert_eq!(starts.len(), 5);
        assert!(starts.windows(2).all(|w| w[0] < w[1]));
        assert!((150.0..=195.0).contains(&length(score)));
        let tempo = score.tempo();
        let mut demo = D::load().unwrap();
        for (i, t) in starts.into_iter().enumerate() {
            assert!(t < length(score));
            let frame = demo.frame(tempo.clock(t + 0.01), [640, 400], &[0.; BANDS]);
            assert_eq!(frame.lighting.cue[1], i as f32);
            // The star layer expects a wide, degree-valued field of view.
            let camera = &frame.stage.views.first().unwrap().camera;
            assert!((40.0..=100.0).contains(&camera.fov));
            assert!(camera.view_proj(1.6).inverse().is_finite());
            let audio = render_slice(score, t, 1.2);
            assert!(
                audio.iter().all(|s| s.is_finite()) && rms(&audio) > 0.0001,
                "silent at {t}"
            );
        }
    }
    #[test]
    fn law() {
        check::<Stele>()
    }
    #[test]
    fn procession() {
        check::<Ishtar>()
    }
    #[test]
    fn watches() {
        check::<MulApin>()
    }
    fn smoke<D: Demo>() {
        let errors = engine::smoke::smoke::<D>([640, 400]).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_stele() {
        smoke::<Stele>()
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_ishtar() {
        smoke::<Ishtar>()
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_mulapin() {
        smoke::<MulApin>()
    }
}
