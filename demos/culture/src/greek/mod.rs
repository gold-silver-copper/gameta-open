//! Three material studies: fired slip, astronomical bronze and Pentelic marble.
mod music;
mod render;
use engine::{Demo, clock::Clock, gfx::Gpu, music::Levels};
use glam::DVec3;
use render::{Gallery, Picture};

#[derive(Clone, Copy, PartialEq)]
enum Study {
    Clay,
    Bronze,
    Marble,
}
use Study::*;
const SPAN: f64 = 36.;
fn chapter(t: f64) -> usize {
    ((t / SPAN) as usize).min(4)
}

pub struct Orbit {
    act: usize,
    yaw: f64,
    pitch: f64,
    zoom: f64,
}
impl engine::Explore for Orbit {
    fn new(t: f32) -> Self {
        Self {
            act: chapter(t.into()),
            yaw: 0.,
            pitch: 0.,
            zoom: 1.,
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 3. / f64::from(h.max(1.));
        self.yaw -= k * f64::from(dx);
        self.pitch = (self.pitch + k * f64::from(dy)).clamp(-1.2, 1.2);
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 0.9_f64.powf(steps.into())).clamp(0.25, 2.);
    }
    fn key(&mut self, k: &str, _: f32) {
        if let Ok(i @ 1..=5) = k.parse::<usize>() {
            *self = Self::new((i - 1) as f32 * SPAN as f32);
        }
    }
}

impl Study {
    fn shot(self, i: usize, u: f64) -> (&'static str, DVec3, f64, f64, f64) {
        let arc = u - 0.5;
        let wave = (u * std::f64::consts::TAU).sin();
        let y = DVec3::Y;
        match (self, i) {
            (Clay, 0) => (
                "MEANDER   /   THE POTTER'S WHEEL",
                y * 0.12,
                4.6 - 0.6 * u,
                arc * 2.,
                0.15,
            ),
            (Clay, 1) => (
                "BLACK FIGURE   /   THE RACE",
                y * 0.1,
                2.1 + wave * 0.15,
                u * 4.,
                0.,
            ),
            (Clay, 2) => (
                "PALMETTES   /   OLIVE AND CLAY",
                y * 0.73,
                2.35,
                arc * 3.,
                0.45 + wave * 0.16,
            ),
            (Clay, 3) => ("RED FIGURE   /   KALOS", y * 0.3, 2.45 + u, -3. * u, -0.17),
            (Clay, _) => (
                "ATTICA   /   FIRE AND SLIP",
                y * 0.12,
                4.25 + u * 0.8,
                arc * 6.,
                0.3 + wave * 0.2,
            ),
            (Bronze, 0) => (
                "ANTIKYTHERA   /   THE WRECK",
                DVec3::ZERO,
                4.5 - u,
                arc * 0.8,
                0.25,
            ),
            (Bronze, 1) => (
                "LUNATIONS   /   THE TRAIN",
                DVec3::new(0.18 + arc * 1.9, 0., 0.1),
                1.3,
                0.52 * wave,
                0.48,
            ),
            (Bronze, 2) => (
                "METON   /   235 MONTHS IN 19 YEARS",
                -DVec3::X * 0.89,
                2.25,
                -0.32 * wave,
                arc,
            ),
            (Bronze, 3) => (
                "SAROS   /   223 LUNATIONS",
                DVec3::X * 0.85,
                2.1,
                0.45 * wave,
                -0.22,
            ),
            (Bronze, _) => (
                "THE ZODIAC   /   RESTORED",
                DVec3::ZERO,
                3.3 + u,
                arc * 1.4,
                0.18 * wave,
            ),
            (Marble, 0) => (
                "ACROPOLIS   /   DAWN",
                y * 2.4,
                21.,
                arc * 0.81,
                0.01 + u * 0.19,
            ),
            (Marble, 1) => (
                "ENTASIS   /   TWENTY FLUTES",
                DVec3::new(3.5, 1.95, arc * 12.),
                3.1,
                1.24,
                0.1 * wave,
            ),
            (Marble, 2) => (
                "THE FRIEZE   /   TRIGLYPH AND METOPE",
                DVec3::new(arc * 6., 3.55, 8.),
                2.9,
                0.31 * wave,
                -0.21,
            ),
            (Marble, 3) => (
                "PENTELIC MARBLE   /   LAST LIGHT",
                y * 2.,
                25.,
                0.5 + u * 1.25,
                0.32 + wave * 0.2,
            ),
            (Marble, _) => ("ATHENA   /   NIGHT", y * 2.8, 20., arc * 0.97, -0.085),
        }
    }
}

macro_rules! demo {
    ($name:ident,$slug:literal,$title:literal,$study:ident) => {
        pub struct $name;
        impl Demo for $name {
            const NAME: &'static str = $slug;
            const TITLE: &'static str = $title;
            const EXPLORE_KEYS: &'static str = "drag orbit, wheel zoom, 1-5 scenes, R replay";
            const SCORE: &'static dyn engine::music::Score = &music::Ode($study);
            type Scene = Gallery;
            type Explore = Orbit;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, gpu: &Gpu) -> Result<Gallery, String> {
                render::gallery(gpu, $study)
            }
            fn scene_starts() -> Vec<f64> {
                (0..5).map(|i| f64::from(i) * SPAN).collect()
            }
            fn frame(&mut self, c: Clock, s: [u32; 2], l: &Levels) -> Picture {
                render::picture($study, c, s, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Orbit,
                c: Clock,
                _: Clock,
                s: [u32; 2],
                l: &Levels,
            ) -> Picture {
                render::picture($study, c, s, l, Some(e))
            }
        }
    };
}
demo!(Meander, "meander", "MEANDER", Clay);
demo!(Antikythera, "antikythera", "ANTIKYTHERA", Bronze);
demo!(Parthenon, "parthenon", "ACROPOLIS", Marble);

#[cfg(test)]
mod tests {
    use super::*;
    fn timeline<D: Demo>() {
        let starts = D::scene_starts();
        let end = engine::music::length(D::SCORE);
        assert!((150.0..=195.).contains(&end));
        assert_eq!(starts.len(), 5);
        let mut d = D::load().unwrap();
        for (i, (&a, b)) in starts
            .iter()
            .zip(starts.iter().copied().skip(1).chain([end]))
            .enumerate()
        {
            assert!(a < b);
            assert_eq!(chapter(a), i);
            assert_eq!(chapter(b - 0.001), i);
            let _ = d.frame(D::SCORE.tempo().clock(a), [640, 400], &Levels::default());
        }
    }
    #[test]
    fn score_and_camera_agree() {
        timeline::<Meander>();
        timeline::<Antikythera>();
        timeline::<Parthenon>();
    }
    fn smoke<D: Demo>() {
        let errors = engine::smoke::smoke::<D>([320, 200]).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn pottery() {
        smoke::<Meander>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn machine() {
        smoke::<Antikythera>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn temple() {
        smoke::<Parthenon>();
    }
}
