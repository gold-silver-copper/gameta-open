//! Three studies in line: an interlocking diagram, a moving pen and the ecliptic.
mod geometry;
mod gfx;
mod music;
use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};

#[derive(Clone, Copy, PartialEq)]
enum Art {
    Bronze,
    Leaf,
    Sky,
}

pub struct Explore {
    scene: u8,
    pan: glam::Vec2,
    zoom: f32,
}
impl engine::Explore for Explore {
    fn new(_: f32) -> Self {
        Self {
            scene: 0,
            pan: glam::Vec2::ZERO,
            zoom: 1.,
        }
    }
    fn key(&mut self, k: &str, _: f32) {
        if let Ok(i @ 1..=5) = k.parse::<u8>() {
            self.scene = i - 1;
            self.pan = glam::Vec2::ZERO;
            self.zoom = 1.;
        }
    }
    fn drag(&mut self, x: f32, y: f32, h: f32) {
        self.pan -= glam::vec2(x, -y) * 2. / (h.max(1.) * self.zoom);
    }
    fn wheel(&mut self, n: f32) {
        self.zoom = (self.zoom * 1.15_f32.powf(n)).clamp(0.6, 6.);
    }
}
macro_rules! film {
    ($name:ident,$id:literal,$title:literal,$art:ident) => {
        pub struct $name;
        impl Demo for $name {
            const NAME: &'static str = $id;
            const TITLE: &'static str = $title;
            const EXPLORE_KEYS: &'static str = "1-5 movements, drag pan, wheel zoom, R replay";
            const SCORE: &'static dyn engine::music::Score = &Art::$art;
            type Scene = gfx::Renderer;
            type Explore = Explore;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Self::Scene, String> {
                Ok(gfx::Renderer::new(gpu, Art::$art))
            }
            fn scene_starts() -> Vec<f64> {
                (0..5).map(|i| f64::from(i) * Art::$art.span()).collect()
            }
            fn frame(&mut self, c: Clock, _: [u32; 2], l: &Levels) -> gfx::Picture {
                gfx::frame(Art::$art, c, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Explore,
                c: Clock,
                _: Clock,
                _: [u32; 2],
                l: &Levels,
            ) -> gfx::Picture {
                gfx::frame(Art::$art, c, l, Some(e))
            }
        }
    };
}
film!(SriYantra, "sri-yantra", "SRI YANTRA", Bronze);
film!(Akshara, "akshara", "AKSHARA", Leaf);
film!(Nakshatra, "nakshatra", "NAKSHATRA", Sky);

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{BAR, length, render_slice, rms};
    fn check<D: Demo>() {
        let end = length(D::SCORE);
        assert!((150.0..=195.0).contains(&end));
        let starts = D::scene_starts();
        assert_eq!(starts.len(), 5);
        assert_eq!(starts.first(), Some(&0.));
        assert!(starts.windows(2).all(|w| w[0] < w[1] && w[1] < end));
        let song = D::SCORE.song();
        assert_eq!(song.tracks.len(), 6);
        for track in song.tracks {
            let notes = track.all_notes();
            assert!(!notes.is_empty(), "{}", track.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= 60 * BAR && (0.0..=1.).contains(&n.loud));
            }
        }
        for t in starts {
            let buf = render_slice(D::SCORE, t, 1.25);
            assert!(buf.iter().all(|x| x.is_finite()) && rms(&buf) > 0.0001);
        }
    }
    #[test]
    fn yantra_movements() {
        check::<SriYantra>();
    }
    #[test]
    fn akshara_movements() {
        check::<Akshara>();
    }
    #[test]
    fn nakshatra_movements() {
        check::<Nakshatra>();
    }
    fn smoke<D: Demo>() {
        let errors = engine::smoke::smoke::<D>([640, 400]).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_yantra() {
        smoke::<SriYantra>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_akshara() {
        smoke::<Akshara>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke_nakshatra() {
        smoke::<Nakshatra>();
    }
}
