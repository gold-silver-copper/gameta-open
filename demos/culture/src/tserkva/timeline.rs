//! The timeline: five scenes on the score's bars, each a camera move and
//! the world's settings (time of day, how far the church is built, snow,
//! the bells' swing, the motes), the titles and the HUD; and the explore
//! mode after the end.

use crate::tserkva::church::{BELFRY, Church, Region};
use crate::tserkva::gfx::{FrameDesc, LogoU, Params};
use crate::tserkva::music::{
    self, BAR_SECONDS, BARS, DZVINYTSIA, KOLIADA, MAKIVKY, Pulse, ZOLOTO, ZRUB,
};
use engine::clock::Clock;
use engine::gfx::{PostU, Stage, View};
use engine::hud::{self, Hud, Line};
use engine::layers::SkyU;
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space, smooth};
use glam::DVec3;
use std::f64::consts::PI;

/// Where the church stands: the Uzh valley, under the Uzhok pass, where
/// the Boyko church of St Michael (1745) is.
pub const PLACE: Geodetic = Geodetic::new(48.98, 22.85, 790.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zrub,
    Makivky,
    Zoloto,
    Dzvinytsia,
    Koliada,
}

pub struct SceneDef {
    pub bar: f64,
    pub bars: f64,
    pub kind: Kind,
    pub title: &'static str,
    pub sub: &'static str,
    pub act: &'static str,
}

pub const SCENES: [SceneDef; 5] = [
    SceneDef {
        bar: ZRUB,
        bars: MAKIVKY - ZRUB,
        kind: Kind::Zrub,
        title: "CARPATHIAN DAWN",
        sub: "ZRUB: SPRUCE LOGS NOTCHED AT THE CORNERS, NOT ONE NAIL",
        act: "I / ZRUB",
    },
    SceneDef {
        bar: MAKIVKY,
        bars: ZOLOTO - MAKIVKY,
        kind: Kind::Makivky,
        title: "THREE CUPOLAS",
        sub: "MAKIVKY AND SUN-CROSSES IN THE ALPENGLOW",
        act: "II / MAKIVKY",
    },
    SceneDef {
        bar: ZOLOTO,
        bars: DZVINYTSIA - ZOLOTO,
        kind: Kind::Zoloto,
        title: "ICONOSTASIS",
        sub: "GOLD LEAF, BEESWAX AND PROSTOPINIJE",
        act: "III / ZOLOTO",
    },
    SceneDef {
        bar: DZVINYTSIA,
        bars: KOLIADA - DZVINYTSIA,
        kind: Kind::Dzvinytsia,
        title: "THE BELL TOWER",
        sub: "DZVINYTSIA: BRONZE OVER THE TWILIGHT VALLEY",
        act: "IV / DZVINYTSIA",
    },
    SceneDef {
        bar: KOLIADA,
        bars: BARS - KOLIADA,
        kind: Kind::Koliada,
        title: "WINTER NIGHT",
        sub: "KOLIADA UNDER THE CARPATHIAN STARS",
        act: "V / KOLIADA",
    },
];

/// When each scene starts, seconds.
pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * BAR_SECONDS).collect()
}

/// The demo's length, seconds.
pub fn length() -> f64 {
    BARS * BAR_SECONDS
}

fn scene_at(bar: f64) -> (usize, &'static SceneDef) {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

/// The church the demo shows.
pub fn church() -> &'static Church {
    static C: std::sync::OnceLock<Church> = std::sync::OnceLock::new();
    C.get_or_init(|| Church::of(Region::Boyko))
}

// ---------------------------------------------------------------- the light

fn space() -> Space {
    Space::Local(PLACE)
}

/// The Sun's (at night the Moon's) direction by time of day: 0 low in
/// the east at dawn, 1 low in the west at alpenglow, 2 the winter Moon
/// high in the south.
pub fn sun_dir(tod: f64) -> DVec3 {
    let dawn = DVec3::new(0.95, 0.09, 0.3);
    let alpen = DVec3::new(-0.9, 0.07, 0.42);
    let moon = DVec3::new(0.3, 0.5, 0.8);
    if tod <= 1.0 {
        // Round by the south, low.
        let a = tod.clamp(0.0, 1.0) * PI;
        let low = DVec3::new(a.cos(), 0.0, a.sin()).normalize_or(DVec3::X);
        let edge = dawn.lerp(alpen, tod.clamp(0.0, 1.0));
        (low * 0.6 + edge.normalize_or(DVec3::X) * 0.4 + DVec3::Y * (0.08 + 0.25 * (a.sin())))
            .normalize_or(DVec3::Y)
    } else {
        alpen.lerp(moon, (tod - 1.0).clamp(0.0, 1.0)).normalize_or(DVec3::Y)
    }
}

fn cam(eye: DVec3, target: DVec3, fov: f64) -> Camera {
    Camera::look(space(), eye, target, DVec3::Y, fov, 0.08, Some(4000.0))
}

/// A point `dist` from `target` at `angle` round it (0 east, towards the
/// south) and `height` above it.
fn around(target: DVec3, angle: f64, dist: f64, height: f64) -> DVec3 {
    target + DVec3::new(angle.cos() * dist, height, angle.sin() * dist)
}

// ---------------------------------------------------------------- shots

/// What a moment shows.
pub struct Shot {
    pub camera: Camera,
    pub tod: f64,
    pub params: Params,
    pub logo: Option<LogoU>,
    pub numbers: Vec<Line>,
}

/// The world's settings common to every shot.
fn base(c: &Church, tod: f64, t: f64, p: &Pulse) -> Params {
    let (frames, head) = c.uniform();
    let night = (tod - 1.0).clamp(0.0, 1.0) as f32;
    Params {
        scene: [0.0, 0.0, 1.0, 1.0],
        look: [tod as f32, 0.0, 0.6, night],
        pulse: [p.bell, p.ring, p.voice, p.knock],
        swing: [0.0, 0.0, 0.0, p.drone],
        rings: music::bell_ages::<4>(t),
        church: head,
        frames,
        motes: [0.0, 0.0, 0.0, 1.0],
        extra: [0.0, 0.0, p.bell, 1.0 - night * 0.6],
    }
}

/// The bells' swing at bar `bar`: the great bell at the end of its arc
/// on each stroke (the bar line), the small ones swinging twice as fast.
pub fn swing(bar: f64) -> [f32; 3] {
    let on = smooth(DZVINYTSIA - 0.6, DZVINYTSIA, bar) * (1.0 - smooth(KOLIADA - 0.5, KOLIADA + 0.5, bar));
    let ph = (bar - DZVINYTSIA) * PI;
    [
        (0.55 * on * ph.cos()) as f32,
        (0.7 * on * (2.0 * ph + 0.6).cos()) as f32,
        (0.75 * on * (2.0 * ph + 2.1).cos()) as f32,
    ]
}

fn shot(kind: Kind, u: f64, local: f64, t: f64, bar: f64, p: &Pulse) -> Shot {
    let c = church();
    let mut numbers = Vec::new();
    let belfry = DVec3::new(f64::from(BELFRY[0]), f64::from(BELFRY[2]), f64::from(BELFRY[1]));
    match kind {
        Kind::Zrub => {
            let tod = 0.0;
            let mut prm = base(c, tod, t, p);
            let built = music::walls_built(t);
            let raised = music::roofs_raised(t);
            prm.scene = [0.0, local as f32, built as f32, raised as f32];
            prm.look[2] = 0.5;
            prm.extra[1] = 0.5 * raised as f32;
            // From the meadow below, in towards the rising walls.
            let a = 1.05 - 0.35 * u;
            let target = DVec3::new(0.0, 3.0 + 6.0 * raised, 0.0);
            let eye = around(target, a, 44.0 - 16.0 * u, 2.2 + 1.5 * u - 6.0 * raised + 0.3 * raised);
            let eye = DVec3::new(eye.x, eye.y.max(2.0), eye.z);
            let laid = (built * f64::from(c.courses())).floor() as i64;
            numbers.push(Line::of(format_args!("COURSES {laid} / {}", c.courses())));
            numbers.push(Line::of(format_args!("{} LOG FRAMES, {}", c.frames.len(), c.region.name())));
            if raised > 0.0 {
                numbers.push(Line::of(format_args!("ROOFS {:.0}%", raised * 100.0)));
            }
            let logo = (local < 11.0).then(|| LogoU {
                a: [
                    (smooth(0.3, 5.0, local) * (1.0 - smooth(8.5, 10.5, local))) as f32,
                    p.voice * 0.5,
                    (0.25 * (local * 0.3).sin()) as f32,
                    1.2,
                ],
                b: [2.0, 0.6, 0.0, 0.0],
            });
            Shot {
                camera: cam(eye, target, 42.0),
                tod,
                params: prm,
                logo,
                numbers,
            }
        }
        Kind::Makivky => {
            let tod = smooth(0.0, 2.5, local);
            let mut prm = base(c, tod, t, p);
            prm.look[2] = 0.8;
            prm.extra[1] = 1.0;
            // A crane round the three towers, rising into the crosses.
            let a = 0.7 + 2.9 * smooth(0.0, 1.0, u);
            let rise = smooth(0.0, 1.0, u);
            let target = DVec3::new(0.0, 9.0 + 7.0 * rise, 0.0);
            let eye = around(target, a, 30.0 - 10.0 * rise, -6.0 + 9.0 * rise);
            let nave = c.nave().map_or(0.0, |f| f.top());
            numbers.push(Line::of(format_args!("NAVE CROSS {nave:.1} M")));
            numbers.push(Line::of(format_args!(
                "TIERS {}",
                c.frames.iter().map(|f| f.tiers.to_string()).collect::<Vec<_>>().join(" + ")
            )));
            numbers.push(Line::from("GONT: HAND-SPLIT SPRUCE SHINGLE"));
            Shot {
                camera: cam(eye, target, 46.0),
                tod,
                params: prm,
                logo: None,
                numbers,
            }
        }
        Kind::Zoloto => {
            let tod = 1.0;
            let mut prm = base(c, tod, t, p);
            prm.scene[0] = 1.0;
            prm.scene[1] = local as f32;
            prm.extra[0] = 1.0;
            prm.motes = [0.0, 0.0, 1.0, 1.0];
            let n = c.nave().copied();
            let (cx, cz, hx) = n.map_or((0.0, 0.0, 3.6), |f| {
                (f64::from(f.centre[0]), f64::from(f.centre[1]), f64::from(f.half[0]))
            });
            let wall = n.map_or(6.0, |f| f64::from(f.wall));
            // Over the threshold and up the nave to the screen; at the end
            // the eye lifts to the painted heaven.
            let go = smooth(0.0, 0.8, u);
            let eye = DVec3::new(cx - hx + 0.5 + (2.0 * hx - 3.6) * go, 1.55 + 0.3 * go, cz + 0.4 * (u * 3.0).sin());
            let look_up = smooth(0.78, 1.0, u);
            let target = DVec3::new(cx + hx, 2.4 + 0.4 * go, cz)
                .lerp(DVec3::new(cx + 0.3, wall, cz + 0.2), look_up);
            numbers.push(Line::from("PROSTOPINIJE, D DORIAN"));
            numbers.push(Line::from("ISON ON D, RECITING ON A"));
            numbers.push(Line::from("10 BEESWAX CANDLES"));
            Shot {
                camera: cam(eye, target, 58.0),
                tod,
                params: prm,
                logo: None,
                numbers,
            }
        }
        Kind::Dzvinytsia => {
            let tod = 1.45 + 0.2 * u;
            let mut prm = base(c, tod, t, p);
            prm.look[1] = 0.3;
            prm.look[2] = 1.2;
            prm.look[3] = 0.55;
            prm.motes = [0.25, 1.0, 0.0, 1.0];
            prm.extra[1] = 0.3;
            let s = swing(bar);
            prm.swing = [s[0], s[1], s[2], p.drone];
            // Up the belfry to the bells, round them, then out over the
            // valley with the rings.
            let up = smooth(0.0, 0.33, u);
            let round = smooth(0.33, 0.7, u);
            let out = smooth(0.7, 1.0, u);
            let a = 0.7 + 1.6 * round;
            let near = around(belfry, a, 4.6, 0.3 - 5.0 * (1.0 - up));
            let far = belfry + DVec3::new(34.0, 12.0, 26.0);
            let eye = near.lerp(far, out);
            let target = belfry.lerp(DVec3::new(-6.0, 7.0, 4.0), out) + DVec3::new(0.0, -0.4 * (1.0 - out), 0.0);
            let strokes = music::great_bell_bars().iter().filter(|b| **b <= bar && **b < KOLIADA).count();
            numbers.push(Line::of(format_args!("GREAT BELL: STROKE {strokes} / 9")));
            numbers.push(Line::from("D3 / TIMPANI D2 A1"));
            Shot {
                camera: cam(eye, target, 50.0),
                tod,
                params: prm,
                logo: None,
                numbers,
            }
        }
        Kind::Koliada => {
            let tod = 2.0;
            let mut prm = base(c, tod, t, p);
            prm.look[1] = 1.0;
            prm.look[2] = 0.7;
            prm.look[3] = 1.0;
            prm.motes = [1.0, 0.0, 0.0, 1.0];
            let a = 1.25 - 0.4 * u;
            let target = DVec3::new(-2.0, 7.0 + 3.0 * u, 2.0);
            let eye = around(target, a, 40.0 - 8.0 * u, -4.0 + 5.0 * u);
            numbers.push(Line::from("UNESCO 2013: 16 TSERKVAS"));
            numbers.push(Line::from("POLAND AND UKRAINE"));
            let logo = (local > 22.0).then(|| LogoU {
                a: [smooth(22.0, 26.0, local) as f32, p.bell * 0.5, (0.2 * (local * 0.25).sin()) as f32, 1.1],
                b: [11.0, 0.4, 0.0, 0.0],
            });
            Shot {
                camera: cam(eye, target, 48.0),
                tod,
                params: prm,
                logo,
                numbers,
            }
        }
    }
}

// ---------------------------------------------------------------- frames

const CREDITS: [&str; 7] = [
    "TSERKVA: TIMBER AND GOLD",
    "THE WOODEN CHURCHES OF THE CARPATHIANS: LEMKO, BOYKO AND HUTSUL",
    "AFTER UZHOK 1745, MATKIV 1838, KWIATON, POWROZNIK AND YASINIA 1824",
    "UNESCO WORLD HERITAGE 2013: SIXTEEN TSERKVAS IN POLAND AND UKRAINE",
    "SCORE: PROSTOPINIJE, TREMBITA, DZVONY AND KOLIADA, NEWLY WRITTEN",
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO. NOTHING DOWNLOADED",
    "BUILT LOG BY LOG, WITHOUT A NAIL",
];

const GREETINGS: &str = "KHRYSTOS RAZHDAIETSIA!  GREETINGS TO THE CARPENTERS OF THE BOYKO, LEMKO AND HUTSUL VILLAGES, THE CANTORS (DIAKY) WHO KEPT THE PROSTOPINIJE, THE TREMBITA PLAYERS OF THE CHORNOHORA, THE BELL RINGERS, THE ICON PAINTERS, AND EVERY VILLAGE THAT STILL MENDS ITS SHINGLES ...      ";

fn post(t: f64, size: [u32; 2], wipe: f32, p: &Pulse, flare: [f32; 3]) -> PostU {
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((length() - t) / 3.0).clamp(0.0, 1.0);
    PostU {
        a: [fade as f32, p.bell * 0.06, 0.02 + p.bell * 0.04, 0.05],
        b: [t as f32, 0.22, 0.75, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, flare[0], flare[1], flare[2]],
    }
}

/// Where the Sun is on the frame (uv) and how strong a flare it makes.
fn flare(camera: &Camera, tod: f64, size: [u32; 2]) -> [f32; 3] {
    if tod > 1.2 {
        return [0.0; 3];
    }
    let sun = camera.eye + sun_dir(tod) * 2000.0;
    match camera.project_inset(sun, size, 1.1) {
        Some((x, y)) => [
            x / size[0].max(1) as f32,
            y / size[1].max(1) as f32,
            0.35 * (1.0 - (tod as f32 - 1.0).max(0.0) * 5.0),
        ],
        None => [0.0; 3],
    }
}

fn stars_for(tod: f64) -> Option<SkyU> {
    let b = smooth(1.2, 2.0, tod) as f32;
    (b > 0.0).then(|| SkyU {
        look: [b * 0.55, 0.9, 0.9, 1.0],
        ..SkyU::default()
    })
}

/// The pulse, with the incense breathing on the music's middle bands.
fn pulse_at(t: f64, levels: &Levels) -> Pulse {
    let mut p = music::pulse(t);
    let mids = levels.get(3..8).map_or(0.0, |l| l.iter().sum::<f32>() / 5.0);
    p.voice = p.voice.max(mids);
    p
}

/// The frame at `clock`.
pub fn frame(clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let bar = t / BAR_SECONDS;
    let (index, sc) = scene_at(bar);
    let u = ((bar - sc.bar) / sc.bars).clamp(0.0, 1.0);
    let local = t - sc.bar * BAR_SECONDS;
    let dur = sc.bars * BAR_SECONDS;
    let p = pulse_at(t, levels);
    let s = shot(sc.kind, u, local, t, bar, &p);
    let wipe = if index > 0 && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, sc, index, &s, t as f32, local as f32, dur as f32, size, levels);
    FrameDesc {
        stage: Stage {
            clock,
            sun: (Stage::sun_from(space(), sun_dir(s.tod)), 1.0),
            views: vec![View::full(s.camera)],
        },
        params: s.params,
        stars: stars_for(s.tod),
        logo: s.logo,
        glyphs,
        post: post(t, size, wipe, &p, flare(&s.camera, s.tod, size)),
    }
}

/// The titles, the head numbers, the analyser; the credits at the end.
#[allow(clippy::too_many_arguments)]
fn titles(
    glyphs: &mut Vec<engine::gfx::Glyph>,
    sc: &SceneDef,
    index: usize,
    s: &Shot,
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
    let gold = [1.0, 0.78, 0.42, out];
    let pale = [0.9, 0.84, 0.74, 0.85 * out];
    let dim = [0.62, 0.56, 0.5, 0.75 * out];
    // The first scene's title waits for the logo to clear.
    let delay = if sc.kind == Kind::Zrub { 10.5 } else { 0.3 };
    let credits = sc.kind == Kind::Koliada && local > 22.0;
    if !credits {
        hud.text_at(sc.title, 60.0 * u, hud.h - 190.0 * u, 5.0, gold, st + delay, 1.0);
        hud.text_at(sc.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + delay + 0.5, 0.5);
        hud.text_at(sc.act, 60.0 * u, 50.0 * u, 2.0, dim, st + 0.2, 0.4);
        let mut line = Line::new();
        hud.text_at(
            line.fmt(format_args!("{:02}/{:02}", index + 1, SCENES.len())),
            60.0 * u,
            80.0 * u,
            1.6,
            dim,
            -100.0,
            0.3,
        );
        for (i, n) in s.numbers.iter().enumerate() {
            hud.right(n.as_str(), (60.0 + 30.0 * i as f32) * u, 2.0, pale, st + delay + 1.0 + i as f32 * 0.3);
        }
    } else {
        let mut y = hud.h * 0.5;
        for (i, line) in CREDITS.iter().enumerate() {
            let big = i == 0;
            hud.centred(
                line,
                y,
                if big { 2.6 } else { 1.5 },
                if big { [1.0, 0.8, 0.45, 1.0] } else { [0.88, 0.86, 0.82, 1.0] },
                st + 22.3 + i as f32 * 0.35,
                if big { 0.9 } else { 0.5 },
            );
            y += if big { 42.0 } else { 26.0 } * u;
        }
        hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, st + 23.0, 300.0, hud::rainbow);
    }
    hud.spectrum(levels, 0.7 * out, 60.0, warm);
}

/// The analyser in candle colours: wax to flame.
fn warm(f: f32) -> [f32; 3] {
    [1.2 + 0.6 * f, 0.7 + 0.2 * f, 0.25 - 0.15 * f]
}

// ---------------------------------------------------------------- explore

/// The free mode: drag to orbit, wheel to dolly, 1-3 the regional plans,
/// I inside or out, T the time of day, S snow, space to stop the clock.
pub struct Explore {
    yaw: f64,
    pitch: f64,
    dist: f64,
    region: Region,
    inside: bool,
    tod: u8,
    snow: bool,
    paused: bool,
    /// Animation time and the demo time it was last advanced at.
    anim: f64,
    last: f64,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            yaw: 0.9,
            pitch: 0.2,
            dist: 34.0,
            region: Region::Boyko,
            inside: false,
            tod: 1,
            snow: false,
            paused: false,
            anim: f64::from(t),
            last: f64::from(t),
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "1" => self.region = Region::Lemko,
            "2" => self.region = Region::Boyko,
            "3" => self.region = Region::Hutsul,
            "i" | "I" => {
                self.inside = !self.inside;
                self.yaw = 0.0;
                self.pitch = 0.05;
            }
            "t" | "T" => self.tod = (self.tod + 1) % 3,
            "s" | "S" => self.snow = !self.snow,
            " " => self.paused = !self.paused,
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = PI / f64::from(h.max(1.0));
        self.yaw += f64::from(dx) * k;
        self.pitch = (self.pitch + f64::from(dy) * k * 0.6).clamp(-0.4, 1.35);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.9f64.powf(f64::from(steps))).clamp(4.0, 140.0);
    }
}

impl Explore {
    /// The camera: an orbit outside, a turning look from the nave's west
    /// end inside (the wheel walks up the nave).
    fn camera(&self, c: &Church) -> Camera {
        if self.inside {
            let n = c.nave().copied();
            let (cx, cz, hx) = n.map_or((0.0, 0.0, 3.6), |f| {
                (f64::from(f.centre[0]), f64::from(f.centre[1]), f64::from(f.half[0]))
            });
            let walk = ((140.0 - self.dist) / 136.0).clamp(0.0, 1.0);
            let eye = DVec3::new(cx - hx + 0.6 + (2.0 * hx - 3.0) * walk, 1.6, cz);
            let dir = DVec3::new(self.yaw.cos() * self.pitch.cos(), self.pitch.sin(), self.yaw.sin() * self.pitch.cos());
            cam(eye, eye + dir, 62.0)
        } else {
            let target = DVec3::new(0.0, f64::from(c.height()) * 0.42, 0.0);
            let eye = target
                + DVec3::new(
                    self.yaw.cos() * self.pitch.cos(),
                    self.pitch.sin(),
                    self.yaw.sin() * self.pitch.cos(),
                ) * self.dist;
            let eye = DVec3::new(eye.x, eye.y.max(0.6), eye.z);
            cam(eye, target, 46.0)
        }
    }
}

pub fn explore(e: &mut Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let dt = (clock.t - e.last).clamp(0.0, 0.25);
    e.last = clock.t;
    if !e.paused {
        e.anim += dt;
    }
    let c = Church::of(e.region);
    let tod = f64::from(e.tod) * 0.92;
    let p = pulse_at(song.t, levels);
    let mut prm = base(&c, tod, e.anim, &p);
    let bar = e.anim / BAR_SECONDS;
    // The bells swing on and on, a stroke and a ring each bar.
    let ph = bar * PI;
    prm.swing = [(0.5 * ph.cos()) as f32, (0.65 * (2.0 * ph + 0.6).cos()) as f32, (0.7 * (2.0 * ph + 2.1).cos()) as f32, p.drone];
    prm.rings = std::array::from_fn(|k| ((bar.fract() + k as f64) * BAR_SECONDS) as f32);
    prm.scene[1] = e.anim as f32;
    prm.look[1] = if e.snow { 1.0 } else { 0.0 };
    prm.look[2] = 0.8;
    prm.motes[0] = if e.snow { 1.0 } else { 0.0 };
    if e.inside {
        prm.scene[0] = 1.0;
        prm.extra[0] = 1.0;
        prm.motes = [0.0, 0.0, 1.0, 1.0];
    } else {
        prm.extra[1] = if e.tod < 2 { 0.7 } else { 0.0 };
        prm.motes[1] = 0.5;
    }
    let camera = e.camera(&c);
    let anim_clock = Clock { t: e.anim, ..clock };
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, clock.t as f32, size);
        let u = hud.unit;
        let name = c.region.name();
        let dw = hud.width(name, 4.0);
        hud.text_at(name, hud.w - dw - 60.0 * u, 50.0 * u, 4.0, [1.0, 0.78, 0.42, 1.0], -100.0, 0.9);
        hud.right(c.region.note(), 110.0 * u, 1.6, [0.9, 0.84, 0.74, 0.85], -100.0);
        let tod_name = ["DAWN", "ALPENGLOW", "WINTER NIGHT"].get(usize::from(e.tod)).copied().unwrap_or("");
        let mut line = Line::new();
        hud.right(
            line.fmt(format_args!(
                "{} / {}{}{}",
                if e.inside { "INSIDE" } else { "OUTSIDE" },
                tod_name,
                if e.snow { " / SNOW" } else { "" },
                if e.paused { " / STOPPED" } else { "" }
            )),
            140.0 * u,
            1.6,
            [0.75, 0.7, 0.62, 0.85],
            -100.0,
        );
        hud.text_at("EXPLORE", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.95, 0.9, 0.8, 1.0], -100.0, 0.8);
        hud.text_at(
            "DRAG ORBIT / WHEEL DOLLY / 1-3 LEMKO BOYKO HUTSUL / I INSIDE / T TIME / S SNOW / SPACE STOP / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.4,
            [0.8, 0.74, 0.64, 0.8],
            -100.0,
            0.4,
        );
        hud.spectrum(levels, 0.7, 60.0, warm);
    }
    FrameDesc {
        stage: Stage {
            clock: anim_clock,
            sun: (Stage::sun_from(space(), sun_dir(tod)), 1.0),
            views: vec![View::full(camera)],
        },
        params: prm,
        stars: stars_for(tod),
        logo: None,
        glyphs,
        post: post(length() * 0.5, size, 0.0, &p, flare(&camera, tod, size)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Explore as _;
    use engine::music::Score as _;

    fn clock(t: f64) -> Clock {
        music::Music.tempo().clock(t)
    }

    /// The scenes tile the song in order, start where the music's
    /// sections do, and each lasts between half a minute and a minute.
    #[test]
    fn scenes_tile_the_song() {
        let mut end = 0.0;
        for s in &SCENES {
            assert_eq!(s.bar, end, "{:?} starts where the last ended", s.kind);
            let secs = s.bars * BAR_SECONDS;
            assert!((30.0..=60.0).contains(&secs), "{:?}: {secs} s", s.kind);
            end = s.bar + s.bars;
        }
        assert_eq!(end, BARS);
        assert!((engine::music::length(&music::Music) - length()).abs() < 1e-9);
        let starts = scene_starts();
        assert_eq!(starts.len(), 5);
        assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
        assert_eq!(starts.first().copied(), Some(0.0));
        assert!((180.0..=210.0).contains(&length()));
    }

    /// Every moment's camera is finite and looks somewhere; the build is
    /// done by the cupolas, and the nave shot stays inside the nave.
    #[test]
    fn shots_are_sane_all_the_way() {
        let c = church();
        let nave = c.nave().copied();
        let mut t = 0.0;
        while t < length() {
            let f = frame(clock(t), [640, 400], &[0.0; 12]);
            let cam = f.stage.views.first().map(|v| v.camera);
            let Some(cam) = cam else {
                panic!("a view at {t}");
            };
            assert!(cam.eye.is_finite() && cam.target.is_finite(), "{t}");
            assert!((cam.target - cam.eye).length() > 0.5, "{t}");
            assert!(f.params.frames.iter().flatten().all(|v| v.is_finite()));
            let bar = t / BAR_SECONDS;
            if bar >= MAKIVKY {
                assert_eq!(f.params.scene[2], 1.0, "walls whole at {t}");
                assert_eq!(f.params.scene[3], 1.0, "roofs up at {t}");
            }
            if (ZOLOTO..DZVINYTSIA).contains(&bar) {
                assert_eq!(f.params.scene[0], 1.0);
                let n = nave.unwrap_or(c.frames[0]);
                let (x, z) = (cam.eye.x as f32 - n.centre[0], cam.eye.z as f32 - n.centre[1]);
                assert!(x.abs() < n.half[0] - 0.2 && z.abs() < n.half[1] - 0.2, "inside the nave at {t}");
                assert!(cam.eye.y > 0.5 && (cam.eye.y as f32) < n.wall, "{t}");
            } else {
                assert!(cam.eye.y > 1.0, "above the meadow at {t}");
            }
            t += 0.5;
        }
    }

    /// The bells are at the ends of their arc on the strokes, and still
    /// outside their scene.
    #[test]
    fn the_great_bell_strikes_at_the_end_of_its_swing() {
        for b in (DZVINYTSIA as u32 + 1)..(KOLIADA as u32) {
            let s = swing(f64::from(b));
            let quarter = swing(f64::from(b) + 0.5);
            assert!(s[0].abs() > 0.5 && quarter[0].abs() < 0.01, "bar {b}: {s:?} {quarter:?}");
        }
        assert_eq!(swing(ZOLOTO + 1.0), [0.0; 3]);
        assert_eq!(swing(KOLIADA + 2.0), [0.0; 3]);
    }

    /// The light: low in the east at dawn, low in the west at alpenglow,
    /// the moon up at night.
    #[test]
    fn the_sun_goes_round_by_the_south() {
        let dawn = sun_dir(0.0);
        let alpen = sun_dir(1.0);
        let night = sun_dir(2.0);
        assert!(dawn.x > 0.6 && (0.0..0.35).contains(&dawn.y), "{dawn}");
        assert!(alpen.x < -0.6 && (0.0..0.35).contains(&alpen.y), "{alpen}");
        assert!(night.y > 0.4);
        for k in 0..=40 {
            let d = sun_dir(f64::from(k) / 20.0);
            assert!((d.length() - 1.0).abs() < 1e-9 && d.y > 0.0, "{k}: {d}");
        }
    }

    /// The explore keys do what the help says, and the camera stays sane
    /// for every plan, inside and out.
    #[test]
    fn explore_keys() {
        let mut e = Explore::new(200.0);
        for (k, r) in [("1", Region::Lemko), ("3", Region::Hutsul), ("2", Region::Boyko)] {
            e.key(k, 0.0);
            assert_eq!(e.region, r);
        }
        e.key("t", 0.0);
        assert_eq!(e.tod, 2);
        e.key("s", 0.0);
        assert!(e.snow);
        let now = clock(200.0);
        let a = explore(&mut e, now, now, [640, 400], &[0.0; 12]).params.scene[1];
        e.key(" ", 0.0);
        let later = clock(201.0);
        let b = explore(&mut e, later, later, [640, 400], &[0.0; 12]).params.scene[1];
        assert_eq!(a, b, "space stops the clock");
        for r in ["1", "2", "3"] {
            e.key(r, 0.0);
            for inside in [false, true] {
                if e.inside != inside {
                    e.key("i", 0.0);
                }
                e.drag(300.0, 120.0, 800.0);
                e.wheel(5.0);
                let f = explore(&mut e, later, later, [640, 400], &[0.0; 12]);
                let cam = f.stage.views.first().map(|v| v.camera);
                assert!(cam.is_some_and(|c| c.eye.is_finite() && c.eye.y > 0.0));
                assert_eq!(f.params.scene[0], if inside { 1.0 } else { 0.0 });
            }
        }
    }
}
