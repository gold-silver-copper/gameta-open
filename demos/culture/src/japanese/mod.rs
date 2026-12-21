//! Three studies in lacquer, cedar and ink. Each movement lasts ten bars.
mod music;
mod picture;
use engine::{
    Demo,
    clock::Clock,
    gfx::Gpu,
    music::{Levels, Score},
};
use picture::{Camera, Print, Studio};

pub struct Kintsugi;
pub struct Kumiko;
pub struct Ukiyo;

macro_rules! demo {
    ($kind:ident,$name:literal,$title:literal,$bpm:literal) => {
        impl Demo for $kind {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const EXPLORE_KEYS: &'static str = "1-5 movements, drag view, wheel zoom, R replay";
            const SCORE: &'static dyn Score = &music::Suite::$kind;
            type Scene = Studio;
            type Explore = Camera;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Studio, String> {
                picture::studio(gpu, Self::NAME)
            }
            fn scene_starts() -> Vec<f64> {
                (0..5)
                    .map(|i| i as f64 * 10. * engine::music::bar_seconds($bpm))
                    .collect()
            }
            fn frame(&mut self, c: Clock, size: [u32; 2], l: &Levels) -> Print {
                picture::frame(c, size, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Camera,
                c: Clock,
                _: Clock,
                size: [u32; 2],
                l: &Levels,
            ) -> Print {
                picture::frame(c, size, l, Some(e))
            }
        }
        impl $kind {
            const BPM: f32 = $bpm;
        }
    };
}
demo!(Kintsugi, "kintsugi", "KINTSUGI", 64.);
demo!(Kumiko, "kumiko", "KUMIKO", 70.);
demo!(Ukiyo, "ukiyo", "UKIYO", 76.);

#[cfg(test)]
mod tests {
    use super::*;
    fn check<D: Demo>() {
        let starts = D::scene_starts();
        assert_eq!(starts.len(), 5);
        assert_eq!(starts[0], 0.);
        assert!(starts.windows(2).all(|w| w[1] > w[0]));
        let duration = engine::music::length(D::SCORE);
        assert!((150.0..=195.).contains(&duration));
        let map = D::SCORE.tempo();
        for (i, t) in starts.into_iter().enumerate() {
            assert!(t < duration);
            assert!((map.clock(t).bar - i as f64 * 10.).abs() < 1e-5);
        }
    }
    #[test]
    fn movements_follow_the_score() {
        check::<Kintsugi>();
        check::<Kumiko>();
        check::<Ukiyo>();
    }
    fn smoke<D: Demo>() {
        let errors = engine::smoke::smoke::<D>([640, 400]).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn lacquer() {
        smoke::<Kintsugi>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn cedar() {
        smoke::<Kumiko>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn ink() {
        smoke::<Ukiyo>();
    }
}
