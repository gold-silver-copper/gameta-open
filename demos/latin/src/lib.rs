//! Three studies of Roman craft. All coordinates, letters and music are local.
mod gfx;
mod music;
use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};
use glam::Vec2;
use music::Piece;

pub struct Explore {
    scene: u8,
    drag: Vec2,
    zoom: f32,
}
impl engine::Explore for Explore {
    fn new(_: f32) -> Self {
        Self {
            scene: 0,
            drag: Vec2::ZERO,
            zoom: 1.,
        }
    }
    fn key(&mut self, key: &str, t: f32) {
        if let Ok(n @ 1..=5) = key.parse::<u8>() {
            *self = Self {
                scene: n - 1,
                ..Self::new(t)
            };
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.drag += Vec2::new(-dx, dy) * (2. * self.zoom / h.max(1.));
    }
    fn wheel(&mut self, n: f32) {
        self.zoom = (self.zoom * 0.87f32.powf(n)).clamp(0.22, 2.);
    }
}

macro_rules! study {
    ($ty:ident,$name:literal,$title:literal) => {
        pub struct $ty;
        impl Demo for $ty {
            const TITLE: &'static str = $title;
            const NAME: &'static str = $name;
            const EXPLORE_KEYS: &'static str = "1-5 scenes, drag to look, wheel zoom, R replay";
            const SCORE: &'static dyn engine::music::Score = &Piece::$ty;
            type Scene = gfx::Workshop;
            type Explore = Explore;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Self::Scene, String> {
                Ok(gfx::Workshop::new(gpu, Self::NAME))
            }
            fn scene_starts() -> Vec<f64> {
                (0..5).map(|i| f64::from(i) * Piece::$ty.span()).collect()
            }
            fn frame(&mut self, c: Clock, s: [u32; 2], l: &Levels) -> gfx::Picture {
                gfx::picture(Piece::$ty, c, s, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Explore,
                c: Clock,
                _song: Clock,
                s: [u32; 2],
                l: &Levels,
            ) -> gfx::Picture {
                gfx::picture(Piece::$ty, c, s, l, Some(e))
            }
        }
    };
}
study!(Lapidaria, "lapidaria", "LAPIDARIA");
study!(Tessera, "tessera", "TESSERA");
study!(Oculus, "oculus", "OCULUS");

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{BAR, length, render_slice, rms};
    fn programme<D: Demo>(voices: usize) {
        let song = D::SCORE.song();
        let length = length(D::SCORE);
        assert!((150.0..=195.0).contains(&length));
        let starts = D::scene_starts();
        assert_eq!(starts.len(), 5);
        assert_eq!(starts[0], 0.);
        assert!(starts.windows(2).all(|s| s[0] < s[1] && s[1] < length));
        let (a, b) = D::SCORE.groove();
        assert!(0. <= a && a < b && b <= D::SCORE.bars());
        assert_eq!(song.tracks.len(), voices);
        let sample = render_slice(D::SCORE, starts[3], 0.6);
        assert!(sample.iter().all(|x| x.is_finite()) && rms(&sample) > 1e-5);
        for tr in song.tracks {
            let notes = tr.all_notes();
            assert!(!notes.is_empty(), "{}", tr.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= BAR * D::SCORE.bars() as u32);
                assert!(n.loud > 0. && n.loud <= 1.);
            }
        }
    }
    #[test]
    fn inscription() {
        programme::<Lapidaria>(5);
    }
    #[test]
    fn pavement() {
        programme::<Tessera>(6);
    }
    #[test]
    fn rotunda() {
        programme::<Oculus>(6);
    }
    fn smoke<D: Demo>() {
        let issues = engine::smoke::smoke::<D>([640, 400]).unwrap();
        assert!(issues.is_empty(), "{issues:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn marble_gpu() {
        smoke::<Lapidaria>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn mosaic_gpu() {
        smoke::<Tessera>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn dome_gpu() {
        smoke::<Oculus>();
    }
}
