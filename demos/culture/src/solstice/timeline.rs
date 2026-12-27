//! Five-act timeline, camera choreography, lighting, HUD titles, and
//! interactive Explore mode for SOLSTICE.

use crate::solstice::gfx::{FrameDesc, LogoU, TraceU};
use crate::solstice::music::{self, BAR_SECONDS, BARS, Pulse, SCENE_BARS};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud, Line};
use engine::music::Levels;
use engine::world::{Camera, Space, smooth};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MistOgham,
    TimberShrine,
    SolsticeChamber,
    KintsugiHeart,
    EclipseSanctuary,
}

pub struct SceneDef {
    pub kind: Kind,
    pub title: &'static str,
    pub sub: &'static str,
    pub act: &'static str,
    pub note: &'static str,
}

pub const SCENES: [SceneDef; 5] = [
    SceneDef {
        kind: Kind::MistOgham,
        title: "MIST & OGHAM",
        sub: "SHAN SHUI / OGHAM / FUTHARK",
        act: "I / V",
        note: "KARST MIST, MIRROR LAKE, MOSSY OGHAM MONOLITHS & GLOWING ELDER RUNES",
    },
    SceneDef {
        kind: Kind::TimberShrine,
        title: "TIMBER SHRINE",
        sub: "TSERKVA / GALDR / SHAN SHUI",
        act: "II / V",
        note: "NAIL-LESS CARPATHIAN LOG SANCTUARY & FLOATING OBSIDIAN VEGVISIR DISC",
    },
    SceneDef {
        kind: Kind::SolsticeChamber,
        title: "SOLSTICE CHAMBER",
        sub: "NEWGRANGE / BIFROST PRISMS",
        act: "III / V",
        note: "CORBELLED TRIPLE-SPIRAL MASONRY, ROOF-BOX SUNBEAM & CAUCHY DISPERSION",
    },
    SceneDef {
        kind: Kind::KintsugiHeart,
        title: "KINTSUGI HEART",
        sub: "VORONOI GOLD / ICE & TIMBER",
        act: "IV / V",
        note: "3D VORONOI RAKU FRACTURE, MOLTEN 24K URUSHI SEAMS & BEER-LAMBERT CRYSTALS",
    },
    SceneDef {
        kind: Kind::EclipseSanctuary,
        title: "ECLIPSE SANCTUARY",
        sub: "ALL SEVEN TECHNIQUES UNITED",
        act: "V / V",
        note: "TOTALITY CORONA, AURORA CURTAINS, KINTSUGI MONOLITH, TSERKVA & MIRROR LAKE",
    },
];

const CREDITS: &[&str] = &[
    "SOLSTICE",
    "",
    "SEVEN CRAFT TRADITIONS IN ONE PATH-TRACED SANCTUARY",
    "OGHAM / NEWGRANGE / SHAN SHUI / KINTSUGI / GALDR / FUTHARK / TSERKVA",
    "",
    "4-BOUNCE GPU COMPUTE PATH TRACER / CAUCHY PRISM CAUSTICS / 3D VORONOI GOLD",
    "RUST / WGPU / GAMETA PROCEDURAL AUDIO",
];

const GREETINGS: &str = "SOLSTICE   ///   OGHAM STONE   *   NEWGRANGE SUNBEAM   *   SHAN SHUI MIST   *   KINTSUGI 24K GOLD   *   GALDR CAUSTICS   *   FUTHARK AURORA   *   TSERKVA TIMBER   ///   HOLD STILL IN EXPLORE MODE TO CONVERGE";

pub fn scene_starts() -> Vec<f64> {
    (0..SCENES.len())
        .map(|i| i as f64 * SCENE_BARS * BAR_SECONDS)
        .collect()
}

pub fn length() -> f64 {
    BARS * BAR_SECONDS
}

pub fn totality() -> f64 {
    43.0 * BAR_SECONDS
}

pub fn outro() -> f64 {
    46.5 * BAR_SECONDS
}

fn scene_at(t: f64) -> (usize, &'static SceneDef) {
    let i = music::scene_of(t / BAR_SECONDS);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

fn lerp3(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    a + (b - a) * u
}

fn ease(u: f64) -> f32 {
    smooth(0.0, 1.0, u) as f32
}

fn bands(levels: &Levels) -> (f32, f32) {
    let low = levels.iter().take(3).sum::<f32>() / 3.0;
    let high = levels.iter().skip(8).sum::<f32>() / 4.0;
    (low.clamp(0.0, 2.0), high.clamp(0.0, 2.0))
}

fn sun_dir(azimuth_deg: f32, elevation_deg: f32) -> Vec3 {
    let (a, e) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
}

fn set_sun(u: &mut TraceU, dir: Vec3, irradiance: f32, colour: [f32; 3], radius_deg: f32) {
    let d = dir.normalize_or(Vec3::Y);
    u.sun = [d.x, d.y, d.z, irradiance];
    u.sun2 = [
        colour[0],
        colour[1],
        colour[2],
        radius_deg.to_radians().cos(),
    ];
}

pub struct Shot {
    pub trace: TraceU,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

pub fn scene_light(
    kind: Kind,
    local: f64,
    t: f64,
    pulse: Pulse,
    levels: &Levels,
) -> TraceU {
    let Pulse { drum, bell, horn } = pulse;
    let (low, high) = bands(levels);
    let tf = t as f32;
    let mut u = TraceU {
        scene: [kind as u8 as f32, tf, -1.0, drum],
        look: [4.0, 1.0, 1.0, 7.0],
        frame: [0.0, 0.0, 0.0, 1.15],
        ..TraceU::default()
    };

    match kind {
        Kind::MistOgham => {
            set_sun(&mut u, sun_dir(-28.0, 18.0), 0.75, [0.76, 0.86, 1.0], 1.2);
            let ignite = smooth(1.5, 9.0, local) as f32;
            u.glow = [
                (0.15 + 0.95 * ignite) * (1.0 + 0.30 * bell + 0.25 * horn + 0.15 * high),
                0.2,
                0.28,
                0.48,
            ];
            u.anim = [0.0, 0.0, 0.42, 0.95];
            u.anim2 = [
                0.0,
                smooth(4.0, 12.0, local) as f32 * (0.85 + 0.25 * bell),
                tf * 0.15,
                0.0,
            ];
            u.frame[3] = 1.25;
        }
        Kind::TimberShrine => {
            set_sun(&mut u, sun_dir(36.0, 13.0), 2.8, [1.0, 0.68, 0.36], 1.6);
            let ignite = smooth(1.0, 8.0, local) as f32;
            u.glow = [
                (0.25 + 0.90 * ignite) * (1.0 + 0.35 * bell + 0.25 * drum + 0.2 * high),
                0.85 + 0.25 * low,
                0.0,
                0.65,
            ];
            u.anim = [0.0, 0.0, 0.36, 0.65];
            u.anim2 = [bell, 0.0, 0.0, 0.0];
            u.frame[3] = 1.12;
        }
        Kind::SolsticeChamber => {
            // Sun aligned straight down the Newgrange roof-box axis (+Z), matching solstice_beam slope.
            let dawn = smooth(1.5, 22.0, local) as f32;
            set_sun(
                &mut u,
                Vec3::new(0.06 * (1.0 - dawn), 0.06 + 0.085 * dawn, 1.0),
                0.45 + 3.8 * dawn,
                [1.0, 0.80, 0.42],
                1.4,
            );
            u.glow = [
                0.45 + 0.70 * dawn + 0.30 * bell + 0.20 * horn,
                0.35 + 0.35 * dawn,
                0.0,
                0.85,
            ];
            u.anim = [dawn, 0.0, 0.0, 0.0];
            u.anim2 = [bell, 0.0, 0.0, 0.0];
            u.look[3] = 9.0;
            u.frame[3] = 0.78;
        }
        Kind::KintsugiHeart => {
            set_sun(&mut u, Vec3::new(-0.22, 0.92, 0.28), 1.65, [1.0, 0.80, 0.50], 4.2);
            // Smooth Kintsugi choreography over 40s:
            // 0..7s intact -> 7..17s fracture apart -> 17..24s reassemble -> 20..38s molten 24k gold surge!
            let frac = smooth(6.0, 14.5, local) as f32 * (1.0 - smooth(17.5, 24.5, local) as f32);
            let gap = 0.27 * frac;
            let melt_u = smooth(15.0, 36.0, local) as f32;
            let front = -0.85 + melt_u * 2.15;
            let flicker = 0.08 * (tf * 7.1).sin() + 0.05 * (tf * 12.7).sin();
            u.glow = [
                0.45,
                (0.75 + 0.75 * melt_u + 0.35 * drum + 0.25 * bell + 0.18 * low + flicker)
                    .max(0.2),
                0.0,
                0.78,
            ];
            u.anim = [gap, front, 0.0, 0.0];
            u.anim2 = [bell, 0.0, 0.0, 0.0];
            u.look[3] = 9.0;
            u.frame[3] = 1.22;
        }
        Kind::EclipseSanctuary => {
            set_sun(&mut u, sun_dir(4.0, 15.5), 0.42, [1.0, 0.74, 0.44], 1.1);
            let tot = smooth(2.0, 11.0, local) as f32;
            let bead = (1.0 - smooth(7.0, 14.0, local) as f32) * smooth(1.0, 7.0, local) as f32
                + smooth(28.0, 35.0, local) as f32 * (1.0 - smooth(35.0, 39.5, local) as f32);
            let melt_u = smooth(3.0, 26.0, local) as f32;
            u.glow = [
                (0.65 + 0.65 * tot) * (1.0 + 0.3 * bell + 0.25 * horn),
                (0.85 + 0.55 * melt_u) * (1.0 + 0.35 * drum + 0.2 * low),
                0.65 + 0.85 * tot + 0.25 * high,
                0.92,
            ];
            u.anim = [0.02, -0.7 + melt_u * 2.1, 0.45, 0.52];
            u.anim2 = [bead, 0.0, tf * 0.2, 0.0];
            u.look[3] = 9.0;
            u.frame[3] = 0.92;
        }
    }
    u
}

fn shot(kind: Kind, local: f64, u: f64, t: f64, pulse: Pulse, levels: &Levels) -> Shot {
    let trace = scene_light(kind, local, t, pulse, levels);
    let e = ease(u);
    let (eye, target, fov) = match kind {
        Kind::MistOgham => {
            let ang = -0.34 + 0.72 * e;
            let r = 7.4 - 1.3 * e;
            (
                Vec3::new(ang.sin() * r, 1.35 + 0.85 * e, -0.5 + ang.cos() * r),
                Vec3::new(0.0, 1.45, -1.6),
                46.0,
            )
        }
        Kind::TimberShrine => {
            let ang = -0.52 + 1.08 * e;
            let r = 8.4 - 0.8 * e;
            (
                Vec3::new(ang.sin() * r, 1.55 + 1.45 * e, -0.6 + ang.cos() * r),
                Vec3::new(0.0, 2.05, -2.4),
                45.0,
            )
        }
        Kind::SolsticeChamber => {
            let eye = lerp3(
                Vec3::new(-0.76, 1.66, 2.95),
                Vec3::new(0.68, 1.30, 1.85),
                e,
            );
            let target = lerp3(
                Vec3::new(0.0, 1.24, -2.2),
                Vec3::new(0.0, 1.08, -2.8),
                e,
            );
            (eye, target, 48.0)
        }
        Kind::KintsugiHeart => {
            let ang = -0.45 + 1.65 * e;
            let r = 3.35 - 0.65 * (e * std::f32::consts::PI).sin();
            (
                Vec3::new(
                    ang.sin() * r,
                    1.75 + 0.35 * (e * std::f32::consts::PI).sin(),
                    ang.cos() * r,
                ),
                Vec3::new(0.0, 1.38, 0.0),
                44.0,
            )
        }
        Kind::EclipseSanctuary => {
            let eye = lerp3(
                Vec3::new(-2.15, 1.60, 5.45),
                Vec3::new(2.10, 2.45, 7.85),
                e,
            );
            let target = lerp3(
                Vec3::new(0.0, 1.95, -2.2),
                Vec3::new(0.0, 2.65, -4.5),
                e,
            );
            (eye, target, 47.0)
        }
    };
    Shot {
        trace,
        eye,
        target,
        fov,
    }
}

fn stage(clock: Clock, eye: Vec3, target: Vec3, fov: f32) -> Stage {
    let camera = Camera::look(
        Space::Globe,
        eye.as_dvec3(),
        target.as_dvec3(),
        glam::DVec3::Y,
        f64::from(fov),
        0.05,
        None,
    );
    Stage {
        clock,
        sun: (glam::DVec3::Y, 1.0),
        views: vec![View::full(camera)],
    }
}

pub fn frame(clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let (index, sc) = scene_at(t);
    let start = index as f64 * SCENE_BARS * BAR_SECONDS;
    let dur = SCENE_BARS * BAR_SECONDS;
    let local = t - start;
    let u = (local / dur).clamp(0.0, 1.0);
    let p = music::pulse(t);
    let s = shot(sc.kind, local, u, t, p, levels);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut trace = s.trace;
    trace.look_at(s.eye, s.target, s.fov, w / h);

    let fade = (t / 2.2).min(1.0) * ((length() - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if index > 0 && local < 0.85 {
        (local / 0.85) as f32
    } else {
        0.0
    };
    let tot = t - totality();
    let flash = if (0.0..3.0).contains(&tot) {
        0.75 * (-tot * 2.1).exp()
    } else {
        0.0
    };
    let post = PostU {
        a: [
            fade as f32,
            flash as f32 + p.drum * 0.035,
            0.028 + p.drum * 0.035,
            0.055,
        ],
        b: [t as f32, 0.22, 0.52, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };

    let mut glyphs = Vec::new();
    titles(&mut glyphs, sc, t as f32, local as f32, dur as f32, size);

    let logo = if index == 0 && local < 10.5 {
        Some(LogoU {
            a: [
                smooth(0.3, 5.5, local) as f32 * (1.0 - smooth(8.5, 10.5, local) as f32),
                p.drum,
                (0.22 * (local * 0.3).sin()) as f32,
                1.08,
            ],
            b: [4.0, 0.35 + 0.65 * p.bell, 0.0, 0.0],
        })
    } else if t > length() - 12.0 {
        let k = t - (length() - 12.0);
        Some(LogoU {
            a: [
                smooth(0.0, 3.8, k) as f32,
                p.drum,
                (0.2 * (k * 0.3).sin()) as f32,
                1.0,
            ],
            b: [12.0, 0.5 + 0.5 * p.bell, 0.0, 0.0],
        })
    } else {
        None
    };

    FrameDesc {
        stage: stage(clock, s.eye, s.target, s.fov),
        trace,
        logo,
        glyphs,
        post,
    }
}

fn titles(
    glyphs: &mut Vec<Glyph>,
    sc: &SceneDef,
    t: f32,
    local: f32,
    dur: f32,
    size: [u32; 2],
) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let gold = [1.0, 0.78, 0.38, out];
    let pale = [0.80, 0.86, 0.94, 0.85 * out];
    let dim = [0.58, 0.64, 0.72, 0.72 * out];

    if f64::from(t) >= outro() {
        let o = outro() as f32;
        let mut y = hud.h * 0.16;
        for (i, line) in CREDITS.iter().enumerate() {
            if !line.is_empty() {
                let colour = if i == 0 || i >= 5 {
                    [1.0, 0.74, 0.34, 1.0]
                } else {
                    [0.86, 0.90, 0.95, 1.0]
                };
                hud.centred(
                    line,
                    y,
                    if i == 0 { 2.4 } else { 1.45 },
                    colour,
                    o + 0.4 + i as f32 * 0.35,
                    0.6,
                );
            }
            y += 27.0 * u;
        }
        hud.scroller(GREETINGS, hud.h - 68.0 * u, 2.8, o + 0.9, 290.0, hud::rainbow);
        return;
    }

    hud.text_at(sc.act, 60.0 * u, 48.0 * u, 1.6, dim, st + 0.4, 0.5);
    hud.text_at(sc.title, 60.0 * u, 72.0 * u, 3.8, gold, st + 0.6, 0.8);
    hud.text_at(sc.sub, 62.0 * u, 114.0 * u, 1.5, pale, st + 1.0, 0.6);
    hud.text_at(
        sc.note,
        60.0 * u,
        hud.h - 46.0 * u,
        1.35,
        dim,
        st + 1.5,
        0.7,
    );
}

// ---------------------------------------------------------------- Explore

pub struct Explore {
    pub scene: usize,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub dispersion: bool,
    pub four_bounces: bool,
    /// -1 = timeline auto, 0 = intact, 1 = fractured shards, 2 = molten 24k mend
    pub kintsugi_mode: i32,
    pub running: bool,
    pub time: f32,
    last: f32,
}

const FOCUS: [([f32; 3], f32); 5] = [
    ([0.0, 1.45, -1.2], 6.8),
    ([0.0, 2.0, -2.0], 8.2),
    ([0.0, 1.25, -1.5], 3.8),
    ([0.0, 1.38, 0.0], 3.2),
    ([0.0, 2.2, -2.5], 8.5),
];

impl Explore {
    fn focus(&self) -> (Vec3, f32) {
        let (c, d) = FOCUS
            .get(self.scene)
            .copied()
            .unwrap_or(([0.0, 1.5, 0.0], 6.0));
        (Vec3::from_array(c), d)
    }
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        let scene = music::scene_of(f64::from(t) / BAR_SECONDS);
        Explore {
            scene,
            yaw: 0.28,
            pitch: 0.14,
            dist: 1.0,
            dispersion: true,
            four_bounces: true,
            kintsugi_mode: -1,
            running: false,
            time: t.min(length() as f32 - 1.0),
            last: t,
        }
    }

    fn key(&mut self, key: &str, t: f32) {
        match key {
            "d" | "D" => self.dispersion = !self.dispersion,
            "b" | "B" => self.four_bounces = !self.four_bounces,
            "k" | "K" => {
                self.kintsugi_mode = match self.kintsugi_mode {
                    -1 => 1,
                    1 => 2,
                    2 => 0,
                    _ => -1,
                };
            }
            " " => {
                self.running = !self.running;
                self.last = t;
            }
            _ => {
                if let Some(v) = key.parse::<usize>().ok().filter(|v| (1..=5).contains(v)) {
                    self.scene = v - 1;
                    let start = (v - 1) as f64 * SCENE_BARS * BAR_SECONDS;
                    self.time = (start + SCENE_BARS * BAR_SECONDS * 0.65) as f32;
                }
            }
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 3.0 / h.max(1.0);
        self.yaw -= dx * k;
        self.pitch = (self.pitch + dy * k).clamp(-0.12, 1.15);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.9f32.powf(steps)).clamp(0.35, 2.0);
    }
}

pub fn explore(
    e: &mut Explore,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let now = clock.t as f32;
    if e.running {
        e.time += now - e.last;
        let start = e.scene as f32 * (SCENE_BARS * BAR_SECONDS) as f32;
        let end = start + (SCENE_BARS * BAR_SECONDS) as f32;
        if e.time >= end - 0.5 || e.time < start {
            e.time = start + 0.5;
        }
    }
    e.last = now;
    let kind = SCENES.get(e.scene).map_or(Kind::MistOgham, |s| s.kind);
    let start = e.scene as f64 * SCENE_BARS * BAR_SECONDS;
    let t = f64::from(e.time).clamp(start, start + SCENE_BARS * BAR_SECONDS - 0.01);
    let local = t - start;

    let (p, quiet) = if e.running {
        (music::pulse(song.t), *levels)
    } else {
        (Pulse::default(), [0.0; engine::music::BANDS])
    };
    let mut trace = scene_light(kind, local, t, p, &quiet);
    trace.scene[2] = e.kintsugi_mode as f32;
    trace.look[0] = if e.four_bounces { 4.0 } else { 1.0 };
    trace.look[2] = if e.dispersion { 1.0 } else { 0.0 };

    let (focus, base) = e.focus();
    let d = base * e.dist;
    let mut eye = focus
        + Vec3::new(
            e.yaw.sin() * e.pitch.cos(),
            e.pitch.sin(),
            e.yaw.cos() * e.pitch.cos(),
        ) * d;
    if kind == Kind::SolsticeChamber {
        eye = eye.clamp(Vec3::new(-0.85, 0.45, -1.8), Vec3::new(0.85, 2.15, 4.2));
    } else if kind == Kind::KintsugiHeart {
        eye = eye.clamp(Vec3::new(-4.8, 0.35, -4.8), Vec3::new(4.8, 4.2, 4.8));
    }
    eye.y = eye.y.max(0.28);

    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    trace.look_at(eye, focus, 45.0, w / h);

    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, now, size);
        let u = hud.unit;
        let name = SCENES.get(e.scene).map_or("", |s| s.title);
        let dw = hud.width(name, 3.6);
        hud.text_at(
            name,
            hud.w - dw - 60.0 * u,
            50.0 * u,
            3.6,
            [1.0, 0.78, 0.38, 1.0],
            -100.0,
            0.9,
        );
        let km = match e.kintsugi_mode {
            0 => "INTACT",
            1 => "FRACTURED",
            2 => "GOLD MEND",
            _ => "AUTO",
        };
        let mut line = Line::new();
        hud.right(
            line.fmt(format_args!(
                "KINTSUGI {km} / {} / {} / {}",
                if e.dispersion { "PRISM ON" } else { "PRISM OFF" },
                if e.four_bounces { "4 BOUNCES" } else { "1 BOUNCE" },
                if e.running { "TIME RUNS" } else { "STILL: CONVERGING" },
            )),
            104.0 * u,
            1.5,
            [0.78, 0.85, 0.92, 0.85],
            -100.0,
        );
        hud.text_at(
            "EXPLORE",
            60.0 * u,
            hud.h - 142.0 * u,
            2.8,
            [0.95, 0.93, 0.88, 1.0],
            -100.0,
            0.8,
        );
        hud.text_at(
            "DRAG ORBIT / WHEEL ZOOM / 1-5 SCENES / K KINTSUGI / D PRISM / B BOUNCES / SPACE TIME / R REPLAY",
            62.0 * u,
            hud.h - 104.0 * u,
            1.35,
            [0.72, 0.82, 0.90, 0.8],
            -100.0,
            0.4,
        );
    }

    FrameDesc {
        stage: stage(clock, eye, focus, 45.0),
        trace,
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.025, 0.055],
            b: [now, 0.22, 0.52, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Explore as _;

    #[test]
    fn five_scenes_tile_the_song_monotonically() {
        let starts = scene_starts();
        assert_eq!(starts.len(), 5);
        assert_eq!(starts.first().copied(), Some(0.0));
        assert!(starts.windows(2).all(|w| w[1] > w[0]));
        assert!(starts.last().is_some_and(|s| *s < length()));
        assert!((engine::music::length(&music::Music) - length()).abs() < 1e-6);
        for (i, s) in starts.iter().enumerate() {
            assert_eq!(scene_at(*s + 0.01).0, i);
        }
        assert!(totality() > starts[4] && totality() < outro() && outro() < length());
    }

    #[test]
    fn frames_are_finite_and_deterministic() {
        let levels = [0.25; engine::music::BANDS];
        for step in 0..40 {
            let t = step as f64 * 5.0;
            let clock = Clock {
                t,
                bar: t / BAR_SECONDS,
                beat: 0.0,
                pulse: 0.0,
            };
            let a = frame(clock, [640, 400], &levels);
            let b = frame(clock, [640, 400], &levels);
            assert_eq!(a.trace, b.trace);
            let vals: Vec<f32> = bytemuck::cast_slice(&[a.trace]).to_vec();
            assert!(vals.iter().all(|x| x.is_finite()), "non-finite at {t}");
        }
    }

    #[test]
    fn explore_controls_cycle_cleanly() {
        let mut e = Explore::new(10.0);
        assert_eq!(e.scene, 0);
        e.key("4", 10.0);
        assert_eq!(e.scene, 3);
        e.key("k", 10.0);
        assert_eq!(e.kintsugi_mode, 1);
        e.key("b", 10.0);
        assert!(!e.four_bounces);
        e.key("d", 10.0);
        assert!(!e.dispersion);
        e.drag(40.0, -20.0, 400.0);
        e.wheel(2.0);
        let clock = Clock {
            t: 11.0,
            bar: 2.75,
            beat: 0.0,
            pulse: 0.0,
        };
        let f = explore(&mut e, clock, clock, [640, 400], &[0.1; engine::music::BANDS]);
        let vals: Vec<f32> = bytemuck::cast_slice(&[f.trace]).to_vec();
        assert!(vals.iter().all(|x| x.is_finite()));
    }
}
