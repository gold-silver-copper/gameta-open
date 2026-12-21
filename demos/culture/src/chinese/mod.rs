//! Six independently moving planes per scroll. All timings, including the
//! staggered joinery, are functions of musical time so seeking is lossless.
mod music;
mod paint;
use engine::{
    Demo,
    clock::Clock,
    gfx::Gpu,
    music::{Levels, Score},
};
use glam::Vec2;
use music::Music;
use paint::{Picture, Scroll};

fn starts(score: &dyn Score) -> Vec<f64> {
    let tempo = score.tempo();
    (0..5)
        .map(|n| tempo.seconds_at(f64::from(n * 12)))
        .collect()
}

pub struct Lens {
    pan: Vec2,
    zoom: f32,
    panel: Option<u8>,
}
impl engine::Explore for Lens {
    fn new(_: f32) -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.,
            panel: None,
        }
    }
    fn key(&mut self, key: &str, _: f32) {
        if let Ok(n @ 1..=5) = key.parse::<u8>() {
            self.panel = Some(n - 1);
            self.pan = Vec2::ZERO;
            self.zoom = 1.;
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.pan -= Vec2::new(dx, dy) * 400. / h.max(1.) / self.zoom;
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.16_f32.powf(steps)).clamp(1., 4.);
    }
}

// Camera keys in the same 640 x 400 coordinate system as the cutting plates.
fn camera(work: &Music, panel: u8) -> [f32; 3] {
    match (work, panel) {
        (Music::Ink, 1) => [210., 135., 1.65],
        (Music::Ink, 2) => [465., 290., 2.],
        (Music::Ink, 3) => [145., 225., 2.3],
        (Music::Bronze, 1) => [176., 186., 1.95],
        (Music::Bronze, 2) => [440., 212., 1.65],
        (Music::Bronze, 3) => [340., 236., 2.6],
        (Music::Timber, 1) => [320., 275., 1.6],
        (Music::Timber, 2) => [323., 198., 1.9],
        (Music::Timber, 3) => [162., 162., 2.1],
        _ => [320., 200., 1.],
    }
}

fn settle(phase: f32, course: u8) -> f32 {
    let u = ((phase - 0.38 - f32::from(course) * 0.45) / 0.46).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn picture(
    work: &Music,
    clock: Clock,
    size: [u32; 2],
    levels: &Levels,
    lens: Option<&Lens>,
) -> Picture {
    let t = clock.t as f32;
    let mut phase = clock.bar as f32 / 12.;
    if let Some(n) = lens.and_then(|e| e.panel) {
        phase = f32::from(n) + (t / 32.).fract();
    }
    let panel = phase.floor().min(4.) as u8;
    let u = phase.fract();
    let [x, y, z] = camera(work, panel);
    let [nx, ny, nz] = camera(work, panel + 1);
    let blend = ((u - 0.7) / 0.3).clamp(0., 1.);
    let k = blend * blend * (3. - 2. * blend);
    let zoom =
        (z + (nz - z) * k + 0.11 * (u * std::f32::consts::PI).sin()) * lens.map_or(1., |e| e.zoom);
    let center = Vec2::new(x, y).lerp(Vec2::new(nx, ny), k)
        + lens.map_or(Vec2::ZERO, |e| e.pan)
        + Vec2::new(12. * (t * 0.17).sin(), 5. * (t * 0.24).cos());
    let bounds = Vec2::new(320., 200.);
    let margin = bounds / zoom;
    let center = center.clamp(margin, 2. * bounds - margin);
    let [w, h] = size.map(|n| n.max(1) as f32);
    let pulse = clock.pulse + levels.iter().copied().fold(0., f32::max).min(1.);
    let fade = if lens.is_some() {
        1.
    } else {
        t.min((5. - phase) * 14.).clamp(0., 1.)
    };
    Picture {
        stage: engine::gfx::Stage {
            clock,
            ..Default::default()
        },
        post: engine::gfx::PostU {
            a: [fade, 0., 0.009, 0.],
            b: [t, 0.2, 0.53, 0.],
            c: [1. / w, 1. / h, 0., 0.],
            d: [0.; 4],
        },
        glyphs: Vec::new(),
        uniform: [
            [center.x, center.y, zoom, t],
            [w, h, phase, pulse],
            std::array::from_fn(|i| settle(phase, i as u8)),
        ],
        sky: None,
    }
}

macro_rules! scroll {
    ($demo:ident,$name:literal,$title:literal,$work:ident) => {
        pub struct $demo;
        impl Demo for $demo {
            const TITLE: &'static str = $title;
            const NAME: &'static str = $name;
            const EXPLORE_KEYS: &'static str = "drag pan, wheel zoom, 1-5 panels, R replay";
            const SCORE: &'static dyn Score = &Music::$work;
            type Scene = Scroll;
            type Explore = Lens;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Scroll, String> {
                paint::scroll(gpu, &Music::$work)
            }
            fn scene_starts() -> Vec<f64> {
                starts(Self::SCORE)
            }
            fn frame(&mut self, c: Clock, s: [u32; 2], l: &Levels) -> Picture {
                picture(&Music::$work, c, s, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Lens,
                c: Clock,
                _: Clock,
                s: [u32; 2],
                l: &Levels,
            ) -> Picture {
                picture(&Music::$work, c, s, l, Some(e))
            }
        }
    };
}
scroll!(ShanShui, "shanshui", "SHAN SHUI", Ink);
scroll!(Oracle, "oracle", "ORACLE BONE", Bronze);
scroll!(Dougong, "dougong", "DOUGONG", Timber);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panels_cover_the_score() {
        for score in [ShanShui::SCORE, Oracle::SCORE, Dougong::SCORE] {
            let s = starts(score);
            let length = engine::music::length(score);
            assert!((150.0..=195.0).contains(&length));
            assert_eq!(s.first(), Some(&0.));
            assert!(s.windows(2).all(|a| a[0] < a[1] && a[1] < length));
        }
    }
    #[test]
    fn lower_courses_always_lead() {
        for i in 0..=500 {
            let phase = i as f32 * 0.01;
            for j in 0..4 {
                let u = settle(phase, j);
                assert!((0.0..=1.0).contains(&u) && u >= settle(phase - 0.01, j));
                if j > 0 {
                    assert!(u <= settle(phase, j - 1));
                }
            }
        }
        assert_eq!(settle(3., 3), 1.);
    }
    #[test]
    #[ignore = "requires GPU"]
    fn smoke() {
        use engine::smoke::smoke;
        let size = [640, 400];
        for result in [
            smoke::<ShanShui>(size),
            smoke::<Oracle>(size),
            smoke::<Dougong>(size),
        ] {
            let errors = result.unwrap();
            assert!(errors.is_empty(), "{errors:?}");
        }
    }
}
