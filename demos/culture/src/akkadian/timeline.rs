use crate::akkadian::{
    Panel,
    gfx::{Lighting, Picture},
};
use engine::{
    clock::Clock,
    gfx::{PostU, Stage, View},
    hud::Hud,
    music::Levels,
    world::{Camera, Space},
};
use glam::{DVec3, Vec2, Vec3};
use std::f32::consts::TAU;

pub struct Explore {
    offset: Vec2,
    zoom: f32,
    chapter: usize,
}
impl engine::Explore for Explore {
    fn new(_: f32) -> Self {
        Self {
            offset: Vec2::ZERO,
            zoom: 1.,
            chapter: 0,
        }
    }
    fn key(&mut self, key: &str, t: f32) {
        if let Ok(n @ 1..=5) = key.parse::<usize>() {
            *self = Self::new(t);
            self.chapter = n - 1;
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.offset -= Vec2::new(dx, dy) * 500. / (h.max(1.) * self.zoom);
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.12_f32.powf(steps)).clamp(0.65, 4.);
    }
}

fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

// Twelve months, three paths. The 60 divisions put a month boundary at
// every fifth notch. Bodies detach in order, leaving the impressions behind.
fn paths(chapter: f32) -> [[f32; 4]; 36] {
    std::array::from_fn(|i| {
        let ring = (i / 12) as f32;
        let month = (i % 12) as f32;
        let angle = TAU * (5. * month + 2.5) / 60.;
        let origin = Vec2::new(400., 250.) + Vec2::from_angle(angle) * (50. + 50. * ring);
        let rise = ease((chapter - ring - 1. - month / 24.) * 1.8);
        let zenith = Vec2::new(
            97. + 55. * month,
            53. + ring * 58. + 21. * (angle * 2. + ring).cos(),
        );
        let p = origin.lerp(zenith, rise);
        [p.x, p.y, rise, 0.]
    })
}

impl Panel {
    fn shots(self) -> [(&'static str, [f32; 3]); 6] {
        match self {
            Self::Law => [
                ("HAMMURABI", [400., 250., 0.94]),
                ("THE ROD AND RING", [397., 92., 3.12]),
                ("THE LAWS", [353., 234., 4.9]),
                ("WEDGES OF STONE", [438., 425., 3.9]),
                ("SHAMASH", [427., 75., 3.4]),
                ("", [400., 250., 0.92]),
            ],
            Self::Way => [
                ("ISHTAR GATE", [400., 250., 0.98]),
                ("THE LIONS", [195., 214., 3.42]),
                ("SIXTEEN PETALS", [398., 104., 4.4]),
                ("MUSHUSHSHU", [605., 272., 3.3]),
                ("PROCESSIONAL WAY", [400., 346., 1.68]),
                ("", [400., 226., 0.92]),
            ],
            Self::Sky => [
                ("MUL.APIN", [400., 250., 1.]),
                ("PATH OF ENLIL", [400., 250., 2.46]),
                ("PATH OF ANU", [400., 246., 1.82]),
                ("PATH OF EA", [400., 239., 1.29]),
                ("THE NIGHT WATCH", [400., 188., 0.99]),
                ("", [400., 80., 0.89]),
            ],
        }
    }
    pub fn picture(
        self,
        clock: Clock,
        [w, h]: [u32; 2],
        bands: &Levels,
        e: Option<&Explore>,
    ) -> Picture {
        let time = clock.t as f32;
        let chapter = e.map_or((clock.bar as f32 / 12.).clamp(0., 4.99999), |x| {
            x.chapter as f32 + 0.75
        });
        let phase = chapter.fract();
        let shots = self.shots();
        let mut it = shots.iter().skip(chapter as usize).copied();
        let (caption, start) = it.next().unwrap_or_default();
        let (_, end) = it.next().unwrap_or_default();
        let mut pos =
            Vec3::from(start).lerp(end.into(), if e.is_some() { 0. } else { ease(phase) });
        if let Some(x) = e {
            pos.x = (pos.x + x.offset.x / pos.z).clamp(0., 800.);
            pos.y = (pos.y + x.offset.y / pos.z).clamp(0., 500.);
            pos.z *= x.zoom;
        }
        let mut glyphs = Vec::new();
        let mut hud = Hud::new(&mut glyphs, time, [w, h]);
        let a = if e.is_some() {
            1.
        } else {
            ease(phase * 14.) * ease((0.32 - phase) * 10.)
        };
        hud.centred(
            caption,
            948. * hud.unit,
            4.7,
            [1., 0.83, 0.47, a],
            -2.,
            0.21,
        );
        let theta = clock.t * 0.008;
        let camera = Camera::look(
            Space::Globe,
            DVec3::ZERO,
            DVec3::new(theta.sin(), 0.39, -theta.cos()),
            DVec3::Y,
            68.,
            0.1,
            None,
        );
        let pulse = bands.iter().copied().fold(0., f32::max);
        let fade = if e.is_some() {
            1.
        } else {
            ease(time) * ease((60. - clock.bar as f32) * 1.3)
        };
        Picture {
            stage: Stage {
                clock,
                views: vec![View::full(camera)],
                ..Default::default()
            },
            glyphs,
            uniform: Lighting {
                lens: [pos.x, pos.y, pos.z, self as u8 as f32],
                cue: [pulse, chapter.floor(), phase, 0.058 * (time * 0.19).sin()],
                paths: paths(chapter),
            },
            post: PostU {
                a: [fade, 0., 0.012, 0.],
                b: [time, 0.18, 0.53, 0.],
                c: [1. / w.max(1) as f32, 1. / h.max(1) as f32, 0., 0.],
                d: [0.; 4],
            },
            sky: None,
        }
    }
}

#[test]
fn equal_months_and_ordered_ascents() {
    let origin = Vec2::new(400., 250.);
    for (ring, group) in paths(0.).as_chunks::<12>().0.iter().enumerate() {
        let mut last = None;
        for &[x, y, energy, _] in group {
            let p = Vec2::new(x, y) - origin;
            assert!((p.length() - 50. * (ring + 1) as f32).abs() < 0.001);
            assert_eq!(energy, 0.);
            if let Some(prev) = last {
                assert!((p.angle_to(prev).abs() - TAU / 12.).abs() < 0.0001);
            }
            last = Some(p);
        }
    }
    let mut previous = paths(0.);
    for step in 1..=500 {
        let current = paths(step as f32 / 100.);
        for (p, q) in previous.iter().zip(current) {
            assert!(p[2] <= q[2] && q[2] <= 1.);
        }
        assert!(current.windows(2).all(|pair| pair[0][2] >= pair[1][2]));
        previous = current;
    }
    assert!(previous.iter().all(|p| p[2] == 1.));
}
#[test]
fn explore_limits_and_recentres() {
    use engine::Explore as _;
    let mut e = Explore::new(0.);
    e.wheel(400.);
    e.drag(10., 20., 0.);
    assert!(e.offset.is_finite() && e.zoom <= 4.);
    e.key("5", 1.);
    assert_eq!(e.offset, Vec2::ZERO);
    assert_eq!(e.chapter, 4);
}
