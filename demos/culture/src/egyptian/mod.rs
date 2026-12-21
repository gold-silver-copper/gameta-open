//! From the sign to the temple to the night sky. Four movements of twelve bars each.
mod music;
mod render;
use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};
use glam::Vec2;
use music::Rite;
use render::{Picture, Temple};

#[derive(Default)]
pub struct Explore {
    act: usize,
    pan: Vec2,
    stops: f32,
}
impl engine::Explore for Explore {
    fn new(_: f32) -> Self {
        Self::default()
    }
    fn key(&mut self, key: &str, _: f32) {
        if let Ok(n @ 1..=4) = key.parse::<usize>() {
            *self = Self {
                act: n - 1,
                ..Self::default()
            };
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.pan =
            (self.pan + Vec2::new(-dx, dy) * 2. / h.max(1.)).clamp(Vec2::splat(-1.), Vec2::ONE);
    }
    fn wheel(&mut self, steps: f32) {
        self.stops = (self.stops + steps * 0.12).clamp(-0.6, 1.6);
    }
}

macro_rules! journey {
    ($name:ident, $slug:literal, $title:literal, $smoke:ident) => {
        pub struct $name;
        impl Demo for $name {
            const NAME: &'static str = $slug;
            const TITLE: &'static str = $title;
            const SCORE: &'static dyn engine::music::Score = &Rite::$name;
            const EXPLORE_KEYS: &'static str = "1-4 movement, drag pan, wheel zoom, R replay";
            type Scene = Temple;
            type Explore = Explore;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Temple, String> {
                render::temple(gpu, Self::NAME)
            }
            fn scene_starts() -> Vec<f64> {
                (0..4).map(|i| f64::from(i) * Rite::$name.span()).collect()
            }
            fn frame(&mut self, c: Clock, size: [u32; 2], levels: &Levels) -> Picture {
                render::frame(Rite::$name, c, size, levels, None)
            }
            fn explore(
                &mut self,
                e: &mut Explore,
                c: Clock,
                _song: Clock,
                size: [u32; 2],
                levels: &Levels,
            ) -> Picture {
                render::frame(Rite::$name, c, size, levels, Some(e))
            }
        }
        #[test]
        #[ignore = "requires GPU"]
        fn $smoke() {
            let problems = engine::smoke::smoke::<$name>([640, 400]).unwrap();
            assert!(problems.is_empty(), "{problems:?}");
        }
    };
}
journey!(Cartouche, "cartouche", "CARTOUCHE", smoke_cartouche);
journey!(Karnak, "karnak", "KARNAK", smoke_karnak);
journey!(Duat, "duat", "DUAT", smoke_duat);

#[test]
fn movements_land_on_downbeats() {
    fn check<D: Demo>() {
        let starts = D::scene_starts();
        let map = D::SCORE.tempo();
        let duration = engine::music::length(D::SCORE);
        assert!((150.0..=195.).contains(&duration));
        assert_eq!(starts.len(), 4);
        assert!(starts.windows(2).all(|p| p[0] < p[1]));
        for (i, t) in starts.into_iter().enumerate() {
            assert!(t < duration);
            assert!((map.bar_at(t) - i as f64 * 12.).abs() < 1e-5);
        }
    }
    check::<Cartouche>();
    check::<Karnak>();
    check::<Duat>();
}
