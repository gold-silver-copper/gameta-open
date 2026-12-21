//! Three studies of clay: writing, architecture and rolling relief.
mod music;
mod relief;
mod scene;
use engine::{
    Demo,
    clock::Clock,
    music::{Levels, Score, bar_seconds},
};
use glam::Vec2;
use scene::{Picture, Renderer};

#[derive(Clone, Copy)]
enum Work {
    Tablet,
    Temple,
    Seal,
}
fn starts() -> Vec<f64> {
    (0..4)
        .map(|i| f64::from(12 * i) * bar_seconds(music::BPM))
        .collect()
}

pub struct Lens {
    pan: Vec2,
    zoom: f32,
    offset: f32,
}
impl engine::Explore for Lens {
    fn new(t: f32) -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.,
            offset: if t >= music::BARS as f32 * 240. / music::BPM {
                -t
            } else {
                0.
            },
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.pan = (self.pan + Vec2::new(-dx, dy) * 2. / (h.max(1.) * self.zoom))
            .clamp(Vec2::splat(-1.), Vec2::ONE);
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.15_f32.powf(steps)).clamp(0.65, 4.);
    }
    fn key(&mut self, key: &str, t: f32) {
        if let Ok(i @ 1..=4) = key.parse::<u8>() {
            self.offset = (f32::from(i) - 1.) * 12. * 240. / music::BPM - t;
        }
    }
}
macro_rules! study {
    ($ty:ident,$work:ident,$name:literal,$title:literal,$smoke:ident) => {
        pub struct $ty;
        impl Demo for $ty {
            const NAME: &'static str = $name;
            const TITLE: &'static str = $title;
            const EXPLORE_KEYS: &'static str = "drag pan, wheel zoom, 1-4 scenes, R replay";
            const SCORE: &'static dyn Score = &Work::$work;
            type Scene = Renderer;
            type Explore = Lens;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &engine::gfx::Gpu) -> Result<Renderer, String> {
                scene::renderer(gpu, Work::$work)
            }
            fn scene_starts() -> Vec<f64> {
                starts()
            }
            fn frame(&mut self, c: Clock, size: [u32; 2], l: &Levels) -> Picture {
                scene::picture(Work::$work, c, size, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Lens,
                c: Clock,
                _: Clock,
                size: [u32; 2],
                l: &Levels,
            ) -> Picture {
                scene::picture(Work::$work, c, size, l, Some(e))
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
study!(Cuneiform, Tablet, "cuneiform", "CUNEIFORM", smoke_tablet);
study!(Ziggurat, Temple, "ziggurat", "ZIGGURAT", smoke_temple);
study!(UrukSeal, Seal, "uruk-seal", "URUK SEAL", smoke_seal);

#[test]
fn scenes_follow_the_score() {
    fn check<D: Demo>() {
        let times = D::scene_starts();
        let end = engine::music::length(D::SCORE);
        assert!((150.0..=195.).contains(&end));
        assert_eq!(times.first(), Some(&0.));
        assert!(times.windows(2).all(|w| w[0] < w[1] && w[1] < end));
        for (i, t) in times.into_iter().enumerate() {
            assert!((D::SCORE.tempo().bar_at(t) - 12. * i as f64).abs() < 1e-5);
        }
    }
    check::<Cuneiform>();
    check::<Ziggurat>();
    check::<UrukSeal>();
}
