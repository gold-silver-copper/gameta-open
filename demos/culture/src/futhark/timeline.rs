use crate::futhark::{gfx::Picture, music, runes};
use engine::{
    clock::Clock,
    gfx::{LogoU, PostU, Stage, View},
    hud::Hud,
    music::Levels,
    world::{Camera, Space},
};
use glam::DVec3;

const TITLES: [&str; 5] = [
    "THE RUNESTONES   /   FEHU TO OTHALA",
    "VALKNUT AND BRONZE   /   THE FORGE",
    "ICE AND AMBER   /   NIFLHEIM",
    "YGGDRASIL   /   NINE REALMS",
    "AURORA OVER JELLING",
];
const SPAN: f64 = 240. / music::BPM as f64 * (music::BARS / TITLES.len()) as f64;
pub fn starts() -> Vec<f64> {
    (0..TITLES.len()).map(|i| i as f64 * SPAN).collect()
}
fn chapter(t: f64) -> usize {
    ((t / SPAN) as usize).min(TITLES.len() - 1)
}

pub struct Explore {
    scene: usize,
    yaw: f64,
    pitch: f64,
    zoom: f64,
    glyph: usize,
    material: usize,
    bounces: u8,
}
impl engine::Explore for Explore {
    fn new(_t: f32) -> Self {
        Self {
            scene: 0,
            yaw: 0.,
            pitch: 0.,
            zoom: 1.,
            glyph: 0,
            material: 0,
            bounces: 3,
        }
    }
    fn key(&mut self, k: &str, _: f32) {
        match k {
            "g" => {
                self.glyph = (self.glyph + 1) % 24;
                if self.scene == 0 {
                    self.yaw = -std::f64::consts::TAU * self.glyph as f64 / 24.;
                }
            }
            "m" => self.material = self.material % 4 + 1,
            "b" => self.bounces = 4 - self.bounces,
            _ => {
                if let Ok(n @ 1..=5) = k.parse::<usize>() {
                    self.scene = n - 1;
                    self.zoom = 1.;
                    self.yaw = if n == 1 {
                        -std::f64::consts::TAU * self.glyph as f64 / 24.
                    } else {
                        0.
                    };
                    self.pitch = 0.;
                }
            }
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let scale = 3.0 / f64::from(h.max(1.));
        self.yaw -= f64::from(dx) * scale;
        self.pitch = (self.pitch + f64::from(dy) * scale).clamp(-1.5, 1.5);
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 0.9_f64.powf(f64::from(steps))).clamp(0.35, 2.);
    }
}
fn camera(i: usize, u: f64, e: Option<&Explore>) -> Camera {
    let wave = (u * 5.4).sin();
    let (h, d, yaw, pitch, fov) = match i {
        0 => (
            0.93,
            5.18 + wave * 0.42,
            -std::f64::consts::TAU * (u * 1.12 - 0.08).min(1.),
            0.016 + 0.072 * wave,
            49.,
        ),
        1 => (
            0.62,
            6.45 + wave * 0.73,
            (u - 0.5) * 1.45,
            0.96 + 0.2 * wave,
            42.,
        ),
        2 => (
            1.48,
            6.65 + wave * 0.7,
            (u - 0.5) * 1.4,
            0.1 + 0.11 * wave,
            42.,
        ),
        3 => (1.85, 11.55 + wave * 0.75, u * 3.8, 0.39 + 0.2 * wave, 42.),
        _ => (
            1.96,
            7.2 + wave * 0.8,
            (u - 0.5) * 1.27,
            -0.09 + wave * 0.08,
            44.,
        ),
    };
    let (yaw, pitch, d) = e.map_or((yaw, pitch, d), |v| {
        (v.yaw, (pitch + v.pitch).clamp(-1.45, 1.52), d * v.zoom)
    });
    let dir = DVec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    );
    let mut aim = DVec3::Y * h;
    if i == 0 {
        aim -= DVec3::new(yaw.sin(), 0., yaw.cos()) * 5.5;
    }
    let mut eye = aim + d * dir;
    eye.y = eye.y.max(0.15);
    Camera::look(Space::Globe, eye, aim, DVec3::Y, fov, 0.01, None)
}
pub fn picture(clock: Clock, size: [u32; 2], levels: &Levels, e: Option<&Explore>) -> Picture {
    let i = e.map_or(chapter(clock.t), |v| v.scene);
    let u = if e.is_some() {
        0.65
    } else {
        (clock.t / SPAN - i as f64).clamp(0., 1.)
    };
    let t = (u * SPAN) as f32;
    let energy = e.map_or_else(|| levels.iter().copied().fold(0., f32::max), |_| 0.45);
    let mut glyphs = Vec::new();
    let mut hud = Hud::new(&mut glyphs, t, size);
    let gold = [1., 0.64, 0.29, 0.96];
    let foot = hud.h - 75. * hud.unit;
    if let Some(v) = e {
        let mat = ["NATIVE", "BASALT", "BRONZE", "ICE", "AMBER"]
            .get(v.material)
            .copied()
            .unwrap_or("");
        hud.centred(
            &format!(
                "{}   /   {mat}   /   {} BOUNCE   /   G M B   1-5   R REPLAY",
                runes::name(v.glyph),
                v.bounces
            ),
            foot,
            2.1,
            gold,
            -10.,
            0.25,
        );
    } else if i == 4 && t > 32. {
        hud.centred(
            "ELDER FUTHARK   /   24 RUNES   /   GAMETA",
            foot,
            2.9,
            gold,
            32.,
            0.6,
        );
    } else if t < 7. {
        hud.centred(
            TITLES.get(i).copied().unwrap_or(""),
            foot,
            2.8,
            [1., 0.75, 0.42, (7. - t).min(1.)],
            0.,
            0.45,
        );
    }
    let logo = (i == 0 && t < 6.).then_some(LogoU {
        a: [(t * 0.7).min(6. - t).min(1.), energy, 0.12 * t.sin(), 1.12],
        b: [1., 0., 0., 0.],
    });
    let fade = if e.is_some() {
        1.
    } else {
        (t * 1.8).min((SPAN as f32 - t) * 1.4).clamp(0., 1.)
    };
    Picture {
        stage: Stage {
            clock,
            views: vec![View::full(camera(i, u, e))],
            ..Stage::default()
        },
        glyphs,
        logo,
        post: PostU {
            a: [fade, 0., 0.01, 0.],
            b: [t, 0.015, 0.72, 0.],
            c: [0.; 4],
            d: [0.; 4],
        },
        world: [i as f32, t, energy, e.map_or(-1., |v| v.glyph as f32)],
        style: e.map_or([0., 3.], |v| [v.material as f32, f32::from(v.bounces)]),
    }
}
#[test]
fn scene_boundaries() {
    let starts = starts();
    assert_eq!(starts.len(), 5);
    assert!(starts.windows(2).all(|x| x[0] < x[1]));
    for (i, t) in starts.into_iter().enumerate() {
        assert_eq!(chapter(t), i);
        assert_eq!(chapter(t + SPAN - 0.001), i);
    }
    assert_eq!(SPAN * 5., engine::music::length(&music::Music));
}
