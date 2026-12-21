//! The timeline: five scenes of twelve bars, what each shows at each
//! moment (the camera, the light, the staves and the music's pulse on
//! them), the titles, the outro, and the explore mode after the end.

use crate::galdr::gfx::{FrameDesc, LogoU, TraceU};
use crate::galdr::music::{self, BAR_SECONDS, BARS, SCENE_BARS, TOTALITY_BAR};
use crate::galdr::staves;
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud, Line};
use engine::music::Levels;
use engine::world::{Camera, Space, smooth};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wayfinder,
    Helm,
    Bifrost,
    Hall,
    Ragnarok,
}

pub struct SceneDef {
    pub kind: Kind,
    pub title: &'static str,
    pub sub: &'static str,
    pub act: &'static str,
    /// What the picture is made of, along the bottom.
    pub note: &'static str,
}

pub const SCENES: [SceneDef; 5] = [
    SceneDef {
        kind: Kind::Wayfinder,
        title: "VEGVISIR",
        sub: "THE WAYFINDER",
        act: "I / V",
        note: "OBSIDIAN, GOLD AND FJORD WATER, PATH TRACED: GI FROM THE GLOWING CHANNELS",
    },
    SceneDef {
        kind: Kind::Helm,
        title: "AEGISHJALMUR",
        sub: "THE HELM OF AWE",
        act: "II / V",
        note: "GOLD, HAMMERED COPPER, FORGED STEEL: GGX INTER-REFLECTIONS BETWEEN THE RINGS",
    },
    SceneDef {
        kind: Kind::Bifrost,
        title: "BIFROST PRISM",
        sub: "SPECTRAL LIGHT",
        act: "III / V",
        note: "THREE WAVELENGTHS, CAUCHY DISPERSION: THE SUN SPLIT ACROSS TIWAZ ANSUZ RAIDO DAGAZ",
    },
    SceneDef {
        kind: Kind::Hall,
        title: "SKALDIC HALL",
        sub: "THE MEAD HALL HEARTH",
        act: "IV / V",
        note: "ONE FIRE LIGHTS THE HALL: MULTI-BOUNCE GI OVER OAK, IRON AND PAINTED SHIELDS",
    },
    SceneDef {
        kind: Kind::Ragnarok,
        title: "RAGNAROK ECLIPSE",
        sub: "THE WOLF SWALLOWS THE SUN",
        act: "V / V",
        note: "TOTALITY: UMBRA SHADOWS FROM THE CORONA, A RING OF IGNITED RUNESTONES",
    },
];

/// When each scene starts, seconds.
pub fn scene_starts() -> Vec<f64> {
    (0..SCENES.len())
        .map(|i| i as f64 * SCENE_BARS * BAR_SECONDS)
        .collect()
}

/// The demo's length, seconds.
pub fn length() -> f64 {
    BARS * BAR_SECONDS
}

fn scene_at(t: f64) -> (usize, &'static SceneDef) {
    let i = music::scene_of(t / BAR_SECONDS);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

/// Totality, seconds into the song.
pub fn totality() -> f64 {
    TOTALITY_BAR * BAR_SECONDS
}

/// The outro's start, seconds.
pub fn outro() -> f64 {
    55.0 * BAR_SECONDS
}

fn lerp3(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    a + (b - a) * u
}

fn ease(u: f64) -> f32 {
    smooth(0.0, 1.0, u) as f32
}

/// Cauchy's IOR of the prisms' flint at `um` micrometres (`ior_at` in
/// trace.wgsl).
pub fn cauchy(um: f64) -> f64 {
    1.6 + 0.0165 / (um * um)
}

/// What a scene's light does with the music: the bands' lows and highs.
fn bands(levels: &Levels) -> (f32, f32) {
    let low = levels.iter().take(3).sum::<f32>() / 3.0;
    let high = levels.iter().skip(8).sum::<f32>() / 4.0;
    (low.clamp(0.0, 2.0), high.clamp(0.0, 2.0))
}

/// The world of scene `kind` at scene time `local` (seconds), `u` of the
/// way through, song time `t`: the tracer's settings without the camera,
/// and the camera (eye, target, fov).
pub struct Shot {
    pub trace: TraceU,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

fn sun_dir(azimuth_deg: f32, elevation_deg: f32) -> Vec3 {
    let (a, e) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
}

fn set_sun(u: &mut TraceU, dir: Vec3, irradiance: f32, colour: [f32; 3], radius_deg: f32) {
    let d = dir.normalize_or(Vec3::Y);
    u.sun = [d.x, d.y, d.z, irradiance];
    u.sun2 = [colour[0], colour[1], colour[2], radius_deg.to_radians().cos()];
}

/// The light (and stave) of each scene, at scene time `local` and song
/// time `t`, with the music's pulse.
pub fn scene_light(kind: Kind, local: f64, t: f64, p: &music::Pulse, levels: &Levels) -> TraceU {
    let (low, high) = bands(levels);
    let tf = t as f32;
    let mut u = TraceU {
        scene: [kind as u8 as f32, tf, staves::VEGVISIR as f32, p.kick],
        look: [4.0, 1.0, 1.0, 6.0],
        frame: [0.0, 0.0, 0.0, 1.0],
        ..TraceU::default()
    };
    match kind {
        Kind::Wayfinder => {
            set_sun(&mut u, sun_dir(-35.0, 21.0), 0.6, [0.75, 0.85, 1.0], 0.8);
            let ignite = smooth(1.5, 9.0, local) as f32;
            u.glow[0] = (0.05 + 0.95 * ignite) * (1.0 + 0.35 * p.bell + 0.2 * high + 0.15 * p.lead);
            u.anim = [0.28 * (tf * 0.13).sin(), 0.07 * (tf * 0.6).sin(), 0.004, 0.0];
        }
        Kind::Helm => {
            u.scene[2] = staves::AEGISHJALMUR as f32;
            set_sun(&mut u, Vec3::new(-0.45, 0.8, 0.5), 3.0, [1.0, 0.86, 0.66], 5.0);
            u.glow[0] = 0.8 * (1.0 + 0.4 * p.kick + 0.25 * p.bell + 0.2 * high);
            u.anim = [tf * 0.31, -tf * 0.23 + 1.0, tf * 0.17 + 2.0, tf * 0.1];
        }
        Kind::Bifrost => {
            set_sun(&mut u, sun_dir(-143.0, 6.0), 9.0, [1.0, 0.94, 0.84], 0.8);
            u.glow[0] = 0.5 + 0.4 * p.bell + 0.2 * high;
            let base = (-161.5f32).to_radians();
            let sway = |i: f32| base + (6.0f32).to_radians() * (tf * 0.21 + i * 2.1).sin();
            u.anim = [sway(0.0), sway(1.0), sway(2.0), 0.0];
            u.look[3] = 10.0;
            u.frame[3] = 1.4;
        }
        Kind::Hall => {
            set_sun(&mut u, Vec3::new(0.12, 1.0, 0.08), 0.35, [0.6, 0.7, 1.0], 1.2);
            let flicker = 0.08 * (tf * 7.3).sin() + 0.05 * (tf * 13.1).sin();
            u.glow = [0.6, 1.0 + 0.35 * p.kick + 0.15 * low + flicker, 0.0, 1.0];
            u.anim = [0.0, 0.02, -3.0, 0.5];
            u.look[3] = 8.0;
            u.frame[3] = 2.0;
        }
        Kind::Ragnarok => {
            u.scene[2] = staves::VALKNUT as f32;
            set_sun(&mut u, sun_dir(0.0, 16.0), 1.5, [1.0, 0.76, 0.45], 4.0);
            let to_totality = t - totality();
            let ignite = smooth(2.0, 12.0, local) as f32;
            u.glow = [
                ignite * (1.0 + 0.4 * p.kick + 0.2 * p.drone),
                0.0,
                0.55 + 0.45 * smooth(-4.0, 0.5, to_totality) as f32 + 0.2 * p.drone,
                0.4 + 0.6 * ignite,
            ];
            // The diamond ring: the last bead of sun before totality.
            u.anim2[0] = (1.0 - smooth(-1.5, 0.3, to_totality)) as f32 * smooth(-12.0, -6.0, to_totality) as f32;
            u.frame[3] = 1.15;
        }
    }
    u
}

/// The camera of each scene, `u` of the way through (and song time `t`).
pub fn scene_camera(kind: Kind, u: f64, t: f64) -> (Vec3, Vec3, f32) {
    let e = ease(u);
    let tf = t as f32;
    match kind {
        Kind::Wayfinder => (
            lerp3(Vec3::new(0.7, 0.7, 13.5), Vec3::new(1.8, 1.25, 7.4), e),
            Vec3::new(0.0, 1.75, 0.0),
            42.0,
        ),
        Kind::Helm => {
            let th = -0.7 + 1.2 * e;
            let r = 6.4 - 0.9 * e;
            (
                Vec3::new(th.sin() * r, 2.6 + 0.4 * (tf * 0.2).sin(), th.cos() * r),
                Vec3::new(0.0, 2.15, 0.0),
                40.0,
            )
        }
        Kind::Bifrost => (
            lerp3(Vec3::new(3.2, 2.9, 4.6), Vec3::new(1.7, 2.3, 3.0), e),
            lerp3(Vec3::new(-0.5, 0.9, -2.4), Vec3::new(-0.3, 1.0, -3.0), e),
            46.0,
        ),
        Kind::Hall => (
            lerp3(Vec3::new(1.5, 1.8, 7.8), Vec3::new(1.1, 1.45, 1.0), e),
            lerp3(Vec3::new(0.0, 1.0, -3.0), Vec3::new(-0.8, 1.3, -6.5), e),
            50.0,
        ),
        Kind::Ragnarok => {
            let rise = smooth(outro(), length(), t) as f32;
            let eye = lerp3(Vec3::new(0.6, 1.3, 13.5), Vec3::new(0.0, 1.9, 9.2), ease((u * 1.4).min(1.0)));
            (
                eye + Vec3::new(0.0, 3.5 * rise, 5.0 * rise),
                Vec3::new(0.0, 1.7 + 1.2 * rise, 0.0),
                44.0,
            )
        }
    }
}

pub fn shot(kind: Kind, local: f64, u: f64, t: f64, p: &music::Pulse, levels: &Levels) -> Shot {
    let (eye, target, fov) = scene_camera(kind, u, t);
    Shot {
        trace: scene_light(kind, local, t, p, levels),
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

const CREDITS: [&str; 8] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO, A GPU PATH TRACER",
    "VEGVISIR AFTER THE HULD MANUSCRIPT, ICELAND 1860",
    "AEGISHJALMUR, THE HELM OF AWE: ICELANDIC GALDRASTAFUR",
    "THE ELDER FUTHARK: 24 RUNES IN THREE AETTIR, C. 150-750 AD",
    "",
    "VEIT EK AT EK HEKK VINDGA MEIDI A",
    "NAETR ALLAR NIU ... NAM EK UPP RUNAR",
    "HAVAMAL 138-139: ODINN WINS THE RUNES",
];

const GREETINGS: &str = "GALDR IS OLD NORSE FOR A SPELL SUNG ALOUD ...   GREETINGS TO THE SKALDS, THE CARVERS OF THE ROK AND JELLING STONES, THE KEEPERS OF THE HULD MANUSCRIPT, AND EVERY RAY THAT FOUND ITS WAY HOME ...      ";

/// The frame at `clock`.
pub fn frame(clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let (index, sc) = scene_at(t);
    let start = index as f64 * SCENE_BARS * BAR_SECONDS;
    let dur = SCENE_BARS * BAR_SECONDS;
    let local = t - start;
    let u = (local / dur).clamp(0.0, 1.0);
    let p = music::pulse(t);
    let s = shot(sc.kind, local, u, t, &p, levels);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut trace = s.trace;
    trace.look_at(s.eye, s.target, s.fov, w / h);
    let fade = (t / 2.0).min(1.0) * ((length() - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if index > 0 && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    let tot = t - totality();
    let flash = if (0.0..3.0).contains(&tot) { 0.8 * (-tot * 2.2).exp() } else { 0.0 };
    let post = PostU {
        a: [fade as f32, flash as f32 + p.kick * 0.04, 0.025 + p.kick * 0.04, 0.06],
        b: [t as f32, 0.2, 0.5, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, sc, index, t as f32, local as f32, dur as f32, size, levels);
    let logo = if index == 0 && local < 11.0 {
        Some(LogoU {
            a: [
                smooth(0.3, 6.0, local) as f32 * (1.0 - smooth(9.0, 11.0, local) as f32),
                p.kick,
                (0.25 * (local * 0.3).sin()) as f32,
                1.1,
            ],
            b: [4.0, 0.3 + 0.7 * p.bell, 0.0, 0.0],
        })
    } else if t > length() - 13.0 {
        let k = t - (length() - 13.0);
        Some(LogoU {
            a: [smooth(0.0, 4.0, k) as f32, p.kick, (0.2 * (k * 0.3).sin()) as f32, 1.0],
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

/// The titles, the numbers and the credit; the credits and greetings at
/// the end.
#[allow(clippy::too_many_arguments)]
fn titles(
    glyphs: &mut Vec<Glyph>,
    sc: &SceneDef,
    index: usize,
    t: f32,
    local: f32,
    dur: f32,
    size: [u32; 2],
    levels: &Levels,
) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let gold = [1.0, 0.78, 0.4, out];
    let pale = [0.78, 0.84, 0.92, 0.85 * out];
    let dim = [0.55, 0.6, 0.66, 0.7 * out];
    let in_outro = f64::from(t) >= outro();
    if in_outro {
        let o = outro() as f32;
        let mut y = hud.h * 0.16;
        for (i, line) in CREDITS.iter().enumerate() {
            if !line.is_empty() {
                let colour = if i >= 5 { [1.0, 0.7, 0.35, 1.0] } else { [0.85, 0.88, 0.92, 1.0] };
                hud.centred(line, y, if i >= 5 { 1.8 } else { 1.4 }, colour, o + 0.5 + i as f32 * 0.4, 0.6);
            }
            y += 26.0 * u;
        }
        hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, o + 1.0, 300.0, hud::rainbow);
    } else if index > 0 || local > 10.0 {
        hud.text_at(sc.title, 60.0 * u, hud.h - 190.0 * u, 5.0, gold, st + 0.3, 1.0);
        hud.text_at(sc.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + 0.8, 0.5);
        hud.text_at(sc.act, 60.0 * u, 50.0 * u, 2.0, dim, st + 0.2, 0.4);
        hud.text_at(sc.note, 62.0 * u, hud.h - 60.0 * u, 1.3, dim, st + 1.5, 0.2);
        let mut line = Line::new();
        let numbers: Vec<String> = match sc.kind {
            Kind::Wayfinder => vec!["8 STAVES".into(), "4 BOUNCES A PATH".into()],
            Kind::Helm => vec!["8-FOLD HELM".into(), "24 RUNES ROUND THE STEEL".into()],
            Kind::Bifrost => [(0.7, 0.59, "R 590-700"), (0.59, 0.49, "G 490-590"), (0.49, 0.4, "B 400-490")]
                .iter()
                .map(|(a, b, name)| format!("{name} NM  N {:.3}-{:.3}", cauchy(*a), cauchy(*b)))
                .collect(),
            Kind::Hall => vec!["ONE FIRE".into(), "EVERY OTHER LIGHT IS BOUNCED".into()],
            Kind::Ragnarok => vec!["SKOLL CATCHES SOL".into()],
        };
        for (i, n) in numbers.iter().enumerate() {
            hud.right(line.fmt(format_args!("{n}")), (60.0 + 30.0 * i as f32) * u, 2.0, pale, st + 1.0 + i as f32 * 0.3);
        }
    } else {
        hud.centred("A PATH-TRACED SPELL IN FIVE STAVES", hud.h * 0.74, 2.4, [1.0, 0.75, 0.4, 1.0 - smooth32(9.0, 10.5, local)], 5.0, 0.8);
    }
    hud.spectrum(levels, 0.7, 60.0, hud::heat);
}

fn smooth32(a: f32, b: f32, x: f32) -> f32 {
    smooth(f64::from(a), f64::from(b), f64::from(x)) as f32
}

// ---------------------------------------------------------------- explore

/// The free mode: drag to orbit, wheel to zoom (the picture converges
/// while nothing moves), 1-5 scenes, S the focal stave, D dispersion, B
/// one bounce or four, space sets time going or stops it.
pub struct Explore {
    pub scene: usize,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub stave: usize,
    pub dispersion: bool,
    pub four_bounces: bool,
    pub running: bool,
    pub time: f32,
    last: f32,
}

const FOCUS: [([f32; 3], f32); 5] = [
    ([0.0, 2.4, 0.0], 7.5),
    ([0.0, 2.2, 0.0], 6.5),
    ([-0.2, 1.1, -1.6], 6.5),
    ([0.0, 1.2, -3.0], 5.5),
    ([0.0, 1.3, 0.0], 12.0),
];

impl Explore {
    fn focus(&self) -> (Vec3, f32) {
        let (c, d) = FOCUS.get(self.scene).copied().unwrap_or(([0.0, 2.0, 0.0], 7.0));
        (Vec3::from_array(c), d)
    }
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        let scene = music::scene_of(f64::from(t) / BAR_SECONDS);
        Explore {
            scene,
            yaw: 0.35,
            pitch: 0.12,
            dist: 1.0,
            stave: 0,
            dispersion: true,
            four_bounces: true,
            running: false,
            time: t.min(length() as f32 - 1.0),
            last: t,
        }
    }

    fn key(&mut self, key: &str, t: f32) {
        match key {
            "s" | "S" => self.stave = (self.stave + 1) % staves::FOCAL.len(),
            "d" | "D" => self.dispersion = !self.dispersion,
            "b" | "B" => self.four_bounces = !self.four_bounces,
            " " => {
                self.running = !self.running;
                self.last = t;
            }
            _ => {
                if let Some(v) = key.parse::<usize>().ok().filter(|v| (1..=5).contains(v)) {
                    self.scene = v - 1;
                    let start = (v - 1) as f64 * SCENE_BARS * BAR_SECONDS;
                    self.time = (start + SCENE_BARS * BAR_SECONDS * 0.6) as f32;
                }
            }
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 3.0 / h.max(1.0);
        self.yaw -= dx * k;
        self.pitch = (self.pitch + dy * k).clamp(-0.15, 1.2);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.9f32.powf(steps)).clamp(0.3, 2.0);
    }
}

pub fn explore(e: &mut Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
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
    let kind = SCENES.get(e.scene).map_or(Kind::Wayfinder, |s| s.kind);
    let start = e.scene as f64 * SCENE_BARS * BAR_SECONDS;
    let t = f64::from(e.time).clamp(start, start + SCENE_BARS * BAR_SECONDS - 0.01);
    let local = t - start;
    // A still picture must stay the same to converge: the music moves the
    // light only while time runs.
    let (p, quiet) = if e.running {
        (music::pulse(song.t), *levels)
    } else {
        (music::Pulse::default(), [0.0; engine::music::BANDS])
    };
    let mut trace = scene_light(kind, local, t, &p, &quiet);
    if matches!(kind, Kind::Wayfinder | Kind::Helm) {
        trace.scene[2] = staves::FOCAL.get(e.stave).map_or(0.0, |f| f.1 as f32);
    }
    trace.look[0] = if e.four_bounces { 4.0 } else { 1.0 };
    trace.look[2] = if e.dispersion { 1.0 } else { 0.0 };
    let (focus, base) = e.focus();
    let d = base * e.dist;
    let mut eye = focus + Vec3::new(e.yaw.sin() * e.pitch.cos(), e.pitch.sin(), e.yaw.cos() * e.pitch.cos()) * d;
    if kind == Kind::Hall {
        eye = eye.clamp(Vec3::new(-4.2, 0.3, -14.5), Vec3::new(4.2, 3.0, 9.0));
    }
    eye.y = eye.y.max(0.25);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    trace.look_at(eye, focus, 45.0, w / h);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, now, size);
        let u = hud.unit;
        let name = SCENES.get(e.scene).map_or("", |s| s.title);
        let dw = hud.width(name, 4.0);
        hud.text_at(name, hud.w - dw - 60.0 * u, 50.0 * u, 4.0, [1.0, 0.78, 0.4, 1.0], -100.0, 0.9);
        let mut line = Line::new();
        let stave = staves::FOCAL.get(e.stave).map_or("", |f| f.0);
        hud.right(
            line.fmt(format_args!(
                "STAVE {stave} / {} / {} / {}",
                if e.dispersion { "DISPERSION ON" } else { "DISPERSION OFF" },
                if e.four_bounces { "4 BOUNCES" } else { "1 BOUNCE" },
                if e.running { "TIME RUNS" } else { "STILL: CONVERGING" },
            )),
            110.0 * u,
            1.6,
            [0.75, 0.82, 0.9, 0.85],
            -100.0,
        );
        hud.text_at("EXPLORE", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.95, 0.93, 0.88, 1.0], -100.0, 0.8);
        hud.text_at(
            "DRAG ORBIT / WHEEL ZOOM / 1-5 SCENES / S STAVE / D DISPERSION / B BOUNCES / SPACE TIME / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.4,
            [0.7, 0.8, 0.9, 0.8],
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
            a: [1.0, 0.0, 0.025, 0.06],
            b: [now, 0.2, 0.5, 0.0],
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
    fn five_scenes_tile_the_song() {
        let starts = scene_starts();
        assert_eq!(starts.len(), 5);
        assert!(starts.windows(2).all(|w| w[1] > w[0]), "monotone");
        assert_eq!(starts.first().copied(), Some(0.0));
        assert!(starts.last().is_some_and(|s| *s < length()));
        assert!((engine::music::length(&music::Music) - length()).abs() < 1e-6);
        assert!((180.0..=210.0).contains(&length()));
        for (i, s) in starts.iter().enumerate() {
            assert_eq!(scene_at(*s + 0.01).0, i);
        }
        assert!(totality() > starts[4] && totality() < outro() && outro() < length());
    }

    /// Every moment's frame is finite, its camera unit and level, and
    /// the same twice.
    #[test]
    fn frames_are_finite_and_pure() {
        let levels = [0.3; engine::music::BANDS];
        let mut t = 0.0;
        while t < length() {
            let clock = Clock { t, bar: t / BAR_SECONDS, beat: 0.0, pulse: 0.0 };
            let f = frame(clock, [640, 400], &levels);
            let g = frame(clock, [640, 400], &levels);
            assert_eq!(f.trace, g.trace, "pure at {t}");
            let all: Vec<f32> = bytemuck::cast_slice::<_, f32>(&[f.trace]).to_vec();
            assert!(all.iter().all(|x| x.is_finite()), "finite at {t}");
            let fwd = Vec3::new(f.trace.fwd[0], f.trace.fwd[1], f.trace.fwd[2]);
            assert!((fwd.length() - 1.0).abs() < 1e-4);
            assert!(f.trace.eye[1] > 0.2, "above ground at {t}");
            assert!(f.trace.look[0] >= 1.0 && f.trace.look[3] > 0.0);
            let sun = Vec3::new(f.trace.sun[0], f.trace.sun[1], f.trace.sun[2]);
            assert!((sun.length() - 1.0).abs() < 1e-4 && sun.y > 0.0);
            t += 1.7;
        }
    }

    /// The prisms: the spectrum's order and spread, and the explore keys.
    #[test]
    fn dispersion_and_keys() {
        assert!(cauchy(0.45) > cauchy(0.532) && cauchy(0.532) > cauchy(0.65));
        assert!(cauchy(0.45) - cauchy(0.65) > 0.03);
        let mut e = Explore::new(10.0);
        assert_eq!(e.scene, 0);
        e.key("3", 0.0);
        assert_eq!(e.scene, 2);
        e.key("d", 0.0);
        e.key("b", 0.0);
        e.key("s", 0.0);
        assert!(!e.dispersion && !e.four_bounces && e.stave == 1);
        let clock = Clock { t: 100.0, ..Clock::default() };
        let f = explore(&mut e, clock, clock, [640, 400], &[0.5; engine::music::BANDS]);
        assert_eq!(f.trace.look[0], 1.0);
        assert_eq!(f.trace.look[2], 0.0);
        assert_eq!(f.trace.scene[0], 2.0);
        // Held still, two frames are the same picture (so it converges).
        let g = explore(&mut e, clock, Clock { t: 101.0, ..clock }, [640, 400], &[0.9; engine::music::BANDS]);
        assert_eq!(f.trace, g.trace);
    }
}
