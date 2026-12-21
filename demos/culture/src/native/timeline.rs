use crate::native::{Study, gfx::Frame, music::BARS};
use engine::{
    clock::Clock,
    gfx::{PostU, Stage, View},
    hud::Hud,
    music::{Levels, bar_seconds},
    world::{Camera, Space},
};
use glam::{DVec3, Vec2, vec2};

pub struct Explore {
    pan: Vec2,
    zoom: f32,
    scene: usize,
}
impl engine::Explore for Explore {
    fn new(_: f32) -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.,
            scene: 2,
        }
    }
    fn key(&mut self, key: &str, _: f32) {
        if let Ok(n @ 1..=5) = key.parse::<usize>() {
            self.scene = n - 1;
            self.pan = Vec2::ZERO;
            self.zoom = 1.;
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.pan = (self.pan + vec2(-dx, dy) * 2. / (h.max(1.) * self.zoom))
            .clamp(vec2(-1.5, -0.8), vec2(1.5, 0.8));
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.13_f32.powf(steps)).clamp(0.6, 4.);
    }
}
impl Study {
    pub fn starts(self) -> Vec<f64> {
        (0..5)
            .map(|n| f64::from(10 * n) * bar_seconds(self.bpm()))
            .collect()
    }
    fn shot(self, scene: usize, u: f32) -> (&'static str, Vec2, f32) {
        let slide = u * 2. - 1.;
        let (name, x, y, zoom) = match (self, scene) {
            (Self::Stone, 0) => ("CHACO CANYON", -0.31 + 0.16 * u, 0., 0.83 + 0.27 * u),
            (Self::Stone, 1) => (
                "TWO SPIRALS",
                -0.98 + 0.61 * u,
                0.32 - 0.23 * u,
                2.75 - 1.3 * u,
            ),
            (Self::Stone, 2) => ("SUMMER SOLSTICE", 0., 0., 1.1 + 0.16 * (1. - slide * slide)),
            (Self::Stone, 3) => ("AFTERGLOW", 0.4 * slide, -0.15, 1.7 - 0.7 * u),
            (Self::Stone, _) => ("DESERT NIGHT", 0., 0.27 * u, 0.95 - 0.21 * u),
            (Self::Shell, 0) => ("QUAHOG", 0.41 * slide, 0.21, 5. - 2. * u),
            (Self::Shell, 1) => ("TWO ROW", 0.46 * slide, 0., 1.5 - 0.38 * u),
            (Self::Shell, 2) => ("FIVE NATIONS", 0., 0., 1.03 + 0.75 * u * u),
            (Self::Shell, 3) => ("STEPPED PINES", 0.55 * slide, -0.18, 2.45),
            (Self::Shell, _) => ("THE LINK", 0., 0., 2.8 - 1.85 * u),
            (Self::Cedar, 0) => ("RED CEDAR", -0.67, 0.29, 3.3 - 1.8 * u),
            (Self::Cedar, 1) => ("OVOIDS", 0.64, 0.23, 1.6 + 0.26 * slide),
            (Self::Cedar, 2) => ("U FORMS", 0.45 * slide, -0.42, 2.15),
            (Self::Cedar, 3) => ("S FORMS", 1.27 - 0.54 * u, -0.15, 1.93),
            (Self::Cedar, _) => ("SEA MIST", 0., 0., 1.22 - 0.34 * u),
        };
        (name, vec2(x, y), zoom)
    }
    pub fn frame(
        self,
        clock: Clock,
        size: [u32; 2],
        levels: &Levels,
        explore: Option<&Explore>,
        title: &str,
    ) -> Frame {
        let t = clock.t as f32;
        let phase = clock.bar as f32 / 10.;
        let (scene, u) = explore.map_or(((phase as usize).min(4), phase.fract()), |e| {
            (e.scene, 0.5 + 0.5 * (t * 0.14).sin())
        });
        let (name, mut pan, mut zoom) = self.shot(scene, u);
        let mut glyphs = Vec::new();
        let mut hud = Hud::new(&mut glyphs, t, size);
        let unit = hud.unit;
        let fade = if let Some(e) = explore {
            pan = e.pan;
            zoom = e.zoom;
            hud.text_at(
                name,
                38. * unit,
                38. * unit,
                4.,
                [1., 0.84, 0.62, 0.92],
                -2.,
                0.2,
            );
            1.
        } else {
            let into = u * 10.;
            if into < 2. {
                hud.centred(
                    if scene == 0 { title } else { name },
                    928. * unit,
                    6.,
                    [1., 0.88, 0.68, (2. - into).min(1.)],
                    -1.,
                    0.2,
                );
            }
            (into.min(10. - into) * 4.).clamp(0., 1.)
                * (BARS as f32 - clock.bar as f32).clamp(0., 1.)
        };
        let camera = Camera::look(
            Space::Globe,
            DVec3::Z * 2.,
            DVec3::ZERO,
            DVec3::Y,
            1.02,
            0.01,
            None,
        );
        let [w, h] = size.map(|n| n.max(1) as f32);
        let energy = levels.iter().copied().fold(0., f32::max).min(1.);
        let sky = (self == Study::Stone && scene == 4).then(|| {
            let rot = glam::Mat4::from_rotation_z(0.52)
                * glam::Mat4::from_rotation_y(t * 0.009);
            engine::layers::SkyU {
                to_sky: rot.to_cols_array_2d(),
                look: [1.2, 0.94, 1.6, 0.7],
            }
        });
        Frame {
            stage: Stage {
                clock,
                views: vec![View::full(camera)],
                ..Stage::default()
            },
            glyphs,
            uniform: [[pan.x, pan.y, zoom, scene as f32], [u, energy, 0., 0.]],
            post: PostU {
                a: [fade, 0., 0.014, 0.],
                b: [t, 0.17, 0.54, 0.],
                c: [1. / w, 1. / h, 0., 0.],
                d: [0.; 4],
            },
            sky,
        }
    }
}
#[test]
fn five_ordered_shots_follow_the_score() {
    use engine::music::Score;
    for s in [Study::Stone, Study::Shell, Study::Cedar] {
        let times = s.starts();
        assert_eq!(times.first(), Some(&0.));
        assert_eq!(times.len(), 5);
        assert!(times.windows(2).all(|p| p[0] < p[1]));
        for (i, t) in times.into_iter().enumerate() {
            assert!(t < engine::music::length(&s));
            let c = s.tempo().clock(t + 0.5);
            let f = s.frame(c, [640, 400], &[0.; engine::music::BANDS], None, "TEST");
            assert_eq!(f.uniform[0][3], i as f32);
            assert!(f.uniform[0][2] > 0. && f.uniform.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
