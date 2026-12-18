//! JOURNEY: one camera path down through the scales of the world, from
//! over the Moon's limb to under the water of the Hudson, through the
//! demos' worlds as layers: EPHEMERIS's Earth and Moon, MERIDIAN's globe
//! and its Sentinel-2 Manhattan, METROPOLIS's Midtown, ABYSS's sea.
//!
//! One camera falls at a steady rate of scale; every layer renders the
//! world from that same camera (each in its own space) under one Sun, the
//! real one of the evening EPHEMERIS shows (mid-afternoon in New York).
//! At a hand-off both layers are drawn in the same frame and the engine's
//! compositor blends them live: the Earth fades from EPHEMERIS's into
//! MERIDIAN's, the city rises out of the globe by depth, and over the river
//! the sea's surface meets the city by depth. The music is the four scores'
//! own sections laid end to end on one tempo map, each under its layer.

use abyss::Abyss;
use engine::clock::Clock;
use engine::gfx::{Card, Frame, Glyph, Gpu, Mix, PostU, Renderer, Scene, Stage, View, Views};
use engine::hud::{self, Hud};
use engine::music::{Levels, Score, Section, Sections};
use engine::world::{self, Camera, Geodetic, Space};
use engine::{Demo, Layer as _};
use ephemeris::Ephemeris;
use glam::DVec3;
use mapdemo::Meridian;
use metropolis::Metropolis;

/// Seconds the journey lasts.
const LENGTH: f64 = 70.0;
/// Where the journey comes down: Midtown Manhattan (the cities of MERIDIAN
/// and METROPOLIS), then west out over the Hudson and into the water.
const MIDTOWN: Geodetic = Geodetic::new(40.756, -73.985, 0.0);
/// The Moon's radius, Earth radii.
const MOON_R: f64 = 1737.4 / 6371.0;

/// The camera's altitude (metres) at journey times: down at a steady rate
/// of scale between them (signed: below zero is under the water). The
/// first keys are the start's altitude (`NAN`), then shares of it fallen
/// (negative fractions), as it slips past the Moon.
const ALTITUDE: [(f64, f64); 16] = [
    (0.0, f64::NAN),
    (5.0, -0.004),
    (8.0, -0.1),
    (10.0, 3.0e7),
    (13.0, 1.2e7),
    (20.0, 1.2e6),
    (26.0, 6.0e4),
    (31.0, 3.0e3),
    (35.0, 900.0),
    (40.0, 380.0),
    (44.0, 140.0),
    (48.0, 30.0),
    (51.0, 3.0),
    (53.0, -2.5),
    (58.0, -6.0),
    (70.0, -9.0),
];

/// How the frame is made at each time: which layers, and how far into a
/// hand-off.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Sky,
    SkyGlobe(f32),
    Globe,
    GlobeCity(f32),
    City,
    CitySea(f32),
    Sea,
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// The act at journey time `t`: the Moon's sky fades into MERIDIAN's globe,
/// METROPOLIS's Manhattan rises out of it by depth, and over the Hudson the
/// sea of ABYSS comes in by depth (its surface meets the city), then holds
/// the frame alone under the water.
fn act(t: f64) -> Act {
    let k = |a: f64, b: f64| smooth(a, b, t) as f32;
    match t {
        t if t < 10.5 => Act::Sky,
        t if t < 13.0 => Act::SkyGlobe(k(10.5, 13.0)),
        t if t < 31.0 => Act::Globe,
        t if t < 35.0 => Act::GlobeCity(k(31.0, 35.0)),
        t if t < 40.0 => Act::City,
        t if t < 54.0 => Act::CitySea(k(40.0, 43.0)),
        _ => Act::Sea,
    }
}

/// Where the camera starts at time `t`: just over the Moon's limb, looking
/// at the Earth, the Moon filling the bottom of a long lens (globe space).
/// It follows the Moon: on the Earth-fixed globe the Moon swings round as
/// the Earth turns (EPHEMERIS's clock runs a minute a second).
fn start(t: f64) -> (DVec3, DVec3) {
    let (moon, _) = ephemeris::moon_and_sun(t.min(12.0));
    let to_earth = (-moon).normalize_or(DVec3::NEG_Z);
    let right = to_earth.cross(DVec3::Y).normalize_or(DVec3::X);
    let up = right.cross(to_earth);
    // The Moon 12 degrees in radius, its centre 14.5 degrees below the
    // Earth: its limb across the bottom of the frame.
    let (rho, theta) = (12f64.to_radians(), 14.5f64.to_radians());
    let m = to_earth * theta.cos() - up * theta.sin();
    (moon - m * (MOON_R / rho.sin()), up)
}

/// A signed log of an altitude, so altitudes interpolate by ratio high up
/// and run on through zero at the water.
fn slog(a: f64) -> f64 {
    a.signum() * (a.abs() / 10.0 + 1.0).ln()
}

fn unslog(v: f64) -> f64 {
    v.signum() * (v.abs().exp() - 1.0) * 10.0
}

/// The camera's altitude at journey time `t`, metres.
fn altitude(t: f64) -> f64 {
    let a0 = (start(0.0).0.length() - 1.0) * world::EARTH_RADIUS_M;
    let key = |i: usize| {
        ALTITUDE.get(i).map(|&(kt, a)| {
            (
                kt,
                match a {
                    a if a.is_nan() => a0,
                    a if (-1.0..0.0).contains(&a) => a0 * (1.0 + a),
                    a => a,
                },
            )
        })
    };
    for i in 0..ALTITUDE.len() {
        if let (Some((t0, a)), Some((t1, b))) = (key(i), key(i + 1))
            && t <= t1
        {
            let u = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return unslog(lerp(slog(a), slog(b), u));
        }
    }
    ALTITUDE.last().map(|k| k.1).unwrap_or(0.0)
}

/// The one camera at journey time `t`, on the globe. From over the Moon's
/// limb it looks at the Earth and falls towards it, swinging round to
/// look straight down on Midtown for the dive; low over the city it tilts
/// up and flies west, out over the Hudson and down into the water.
fn camera(t: f64) -> Camera {
    let (cam0, up0) = start(t);
    let h = altitude(t);
    let local = Space::Local(MIDTOWN);
    // Over the Earth: from the start's direction round to Midtown.
    let w = smooth(5.0, 21.0, t);
    let d0 = cam0.normalize_or(DVec3::Z);
    let d1 = DVec3::from_array(MIDTOWN.to_globe()).normalize_or(DVec3::Z);
    let dir = slerp(d0, d1, w);
    let over = Geodetic::from_globe(dir.to_array());
    let base = DVec3::from_array(Geodetic::new(over.lat, over.lon, h).to_globe());
    // Low down: west over the city to the river, and on under the water.
    let west = -2400.0 * smooth(33.0, 50.0, t) - 30.0 * smooth(50.0, 70.0, t);
    let eye_l = local.from_globe(base) + DVec3::new(west, 0.0, 0.0);
    let eye = local.to_globe(eye_l);
    // Looking down at the Earth's centre (straight down, once over it),
    // then tilting up to look west ahead, and under the water up a little,
    // at the school against the light.
    let pitch = (90.0
        - 50.0 * smooth(31.0, 36.0, t)
        - 18.0 * smooth(36.0, 42.0, t)
        - 10.0 * smooth(42.0, 48.0, t)
        - 22.0 * smooth(52.0, 58.0, t))
    .to_radians();
    let heading = DVec3::NEG_X;
    let fwd_l = heading * pitch.cos() - DVec3::Y * pitch.sin();
    let up_l = heading * pitch.sin() + DVec3::Y * pitch.cos();
    let low_target = local.to_globe(eye_l + fwd_l * h.abs().max(20.0));
    let low_up = (local.to_globe(eye_l + up_l) - eye).normalize_or(DVec3::Y);
    let near_ground = smooth(26.0, 30.0, t);
    let target = DVec3::ZERO.lerp(low_target, near_ground);
    // Up: the start's up, turning to west-at-the-top over Manhattan.
    let up = up0
        .lerp(low_up, smooth(4.0, 26.0, t))
        .normalize_or(DVec3::Y);
    let fov = lerp(
        lerp(14.0, 42.0, smooth(4.5, 10.0, t)),
        55.0,
        smooth(31.0, 36.0, t),
    );
    Camera::look(
        Space::Globe,
        eye,
        target,
        up,
        fov,
        (h.abs() * 0.002).clamp(0.05, 5e5) / world::EARTH_RADIUS_M,
        None,
    )
}

/// The great-circle blend of unit vectors `a` and `b`.
fn slerp(a: DVec3, b: DVec3, u: f64) -> DVec3 {
    let cos = a.dot(b).clamp(-1.0, 1.0);
    let th = cos.acos();
    if th < 1e-6 {
        return b;
    }
    ((a * ((1.0 - u) * th).sin() + b * (u * th).sin()) / th.sin()).normalize_or(b)
}

/// The four scores, each under its layer, on MERIDIAN's 120 BPM: from the
/// bar each demo's own scene of that world starts.
const PARTS: [Section; 4] = [
    Section {
        score: <Ephemeris as Demo>::SCORE,
        from: 56.0,
        to: 62.0,
        at: 0.0,
        gain: 1.0,
    },
    Section {
        score: <Meridian as Demo>::SCORE,
        from: 58.0,
        to: 68.0,
        at: 6.0,
        gain: 1.0,
    },
    Section {
        score: <Metropolis as Demo>::SCORE,
        from: 60.0,
        to: 69.0,
        at: 16.0,
        gain: 1.0,
    },
    Section {
        score: <Abyss as Demo>::SCORE,
        from: 8.0,
        to: 18.0,
        at: 25.0,
        gain: 1.0,
    },
];

const MUSIC: Sections = Sections {
    bpm: 120.0,
    parts: &PARTS,
    blend: 0.5,
    groove: (6.0, 14.0),
};

pub struct Journey {
    sky: Ephemeris,
    globe: Meridian,
    city: Metropolis,
    sea: Abyss,
}

pub struct Layers {
    sky: <Ephemeris as Demo>::Scene,
    globe: <Meridian as Demo>::Scene,
    city: <Metropolis as Demo>::Scene,
    sea: <Abyss as Demo>::Scene,
}

type F<D> = <<D as Demo>::Scene as Scene>::Frame;

/// What the frame draws: one layer, or two in a hand-off with how far
/// into it.
pub enum Shot {
    Sky(Box<F<Ephemeris>>),
    Globe(Box<F<Meridian>>),
    City(Box<F<Metropolis>>),
    Sea(Box<F<Abyss>>),
    SkyGlobe(Box<F<Ephemeris>>, Box<F<Meridian>>, f32),
    GlobeCity(Box<F<Meridian>>, Box<F<Metropolis>>, f32),
    CitySea(Box<F<Metropolis>>, Box<F<Abyss>>, f32),
}

/// A journey frame: its layers, and the journey's own titles and settings.
pub struct JFrame {
    shot: Shot,
    hud: Card,
}

impl Frame for JFrame {
    fn post(&mut self) -> &mut PostU {
        &mut self.hud.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.hud.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.hud.stage
    }
}

/// One layer's frame with the journey's titles and settings over it.
struct Over<'a, F> {
    frame: &'a F,
    hud: &'a mut Card,
}

impl<F: Frame> Frame for Over<'_, F> {
    fn post(&mut self) -> &mut PostU {
        &mut self.hud.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.hud.glyphs
    }
    fn stage(&self) -> &Stage {
        self.frame.stage()
    }
    fn depth_clear(&self) -> f32 {
        self.frame.depth_clear()
    }
}

/// A layer's scene drawing an [`Over`] frame.
struct Lone<'s, 'a, S: Scene>(&'s mut S, std::marker::PhantomData<&'a S::Frame>);

impl<'a, S: Scene> Scene for Lone<'_, 'a, S> {
    type Frame = Over<'a, S::Frame>;
    fn warmup(&self) -> f64 {
        self.0.warmup()
    }
    fn seek(&mut self, t: f64) {
        self.0.seek(t);
    }
    fn advance(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &Self::Frame,
        dt: f32,
    ) {
        self.0.advance(gpu, enc, views, frame.frame, dt);
    }
    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &Self::Frame,
        size: [u32; 2],
    ) {
        self.0.prepare(gpu, enc, views, frame.frame, size);
    }
    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &Self::Frame,
        size: [u32; 2],
    ) {
        self.0.draw(pass, views, frame.frame, size);
    }
}

/// The journey draws its layers itself ([`Journey::render`]): as a scene
/// of its own it only gathers their simulations' needs.
impl Scene for Layers {
    type Frame = JFrame;
    fn warmup(&self) -> f64 {
        [
            self.sky.warmup(),
            self.globe.warmup(),
            self.city.warmup(),
            self.sea.warmup(),
        ]
        .into_iter()
        .fold(0.0, f64::max)
    }
    fn seek(&mut self, t: f64) {
        self.sky.seek(t);
        self.globe.seek(t);
        self.city.seek(t);
        self.sea.seek(t);
    }
    fn prepare(
        &mut self,
        _: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        _: &JFrame,
        _: [u32; 2],
    ) {
    }
    fn draw(&self, _: &mut wgpu::RenderPass<'_>, _: &Views, _: &JFrame, _: [u32; 2]) {}
}

fn render_one<S: Scene>(
    r: &mut Renderer,
    scene: &mut S,
    frame: &S::Frame,
    hud: &mut Card,
    size: [u32; 2],
    out: &wgpu::TextureView,
) {
    let mut over = Over { frame, hud };
    r.render(
        &mut Lone(scene, std::marker::PhantomData),
        &mut over,
        size,
        out,
    );
}

/// The journey's titles: the name, then the altitude and which world.
fn hud(t: f64, size: [u32; 2], levels: &Levels, clock: Clock, view: View) -> Card {
    let w = size[0] as f32;
    let h = size[1] as f32;
    let fade = (t / 2.5).min(1.0) * ((LENGTH - t) / 4.0).clamp(0.0, 1.0);
    let kick = levels.first().copied().unwrap_or(0.0);
    let mut card = Card {
        post: PostU {
            a: [fade as f32, 0.0, 0.05 + kick * 0.15, 0.0],
            b: [t as f32, 0.3, 0.85, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
        glyphs: Vec::new(),
        stage: Stage {
            clock,
            views: vec![view],
            ..Stage::default()
        },
    };
    let mut hud = Hud::new(&mut card.glyphs, t as f32, size);
    let tf = t as f32;
    let title = (1.0 - ((tf - 5.0) / 1.5).clamp(0.0, 1.0)).min((tf / 1.0).min(1.0));
    hud.centred(
        "JOURNEY",
        hud.h * 0.42,
        9.0,
        [0.92, 0.96, 1.0, title],
        0.6,
        1.4,
    );
    let alt = altitude(t);
    let readout = if alt < 0.0 {
        format!("DEPTH    {:>9.0} M", -alt)
    } else if alt >= 1e4 {
        format!("ALTITUDE {:>9.0} KM", alt / 1000.0)
    } else {
        format!("ALTITUDE {alt:>9.0} M")
    };
    let a = ((tf - 3.0) / 1.0).clamp(0.0, 1.0) * fade as f32;
    hud.text_at(
        &readout,
        60.0 * hud.unit,
        hud.h - 110.0 * hud.unit,
        2.0,
        [0.6, 0.85, 1.0, a],
        3.0,
        0.6,
    );
    hud.spectrum(levels, a, 60.0, hud::heat);
    card
}

impl Demo for Journey {
    const TITLE: &'static str = "JOURNEY";
    const NAME: &'static str = "journey";
    const EXPLORE_KEYS: &'static str =
        "MERIDIAN's: drag turn, wheel zoom, p projection, s style, o overlay, r replay";
    const SCORE: &'static dyn Score = &MUSIC;
    type Scene = Layers;
    type Explore = <Meridian as Demo>::Explore;

    fn load() -> Result<Journey, String> {
        // The four worlds load side by side.
        let (sky, globe, city, sea) = std::thread::scope(|s| {
            let sky = s.spawn(Ephemeris::load);
            let globe = s.spawn(Meridian::load);
            let city = s.spawn(Metropolis::load);
            let sea = s.spawn(Abyss::load);
            let join = |e: &str| format!("{e} failed to load");
            (
                sky.join().map_err(|_| join("EPHEMERIS")),
                globe.join().map_err(|_| join("MERIDIAN")),
                city.join().map_err(|_| join("METROPOLIS")),
                sea.join().map_err(|_| join("ABYSS")),
            )
        });
        Ok(Journey {
            sky: sky??,
            globe: globe??,
            city: city??,
            sea: sea??,
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<Layers, String> {
        Ok(Layers {
            sky: self.sky.scene(gpu)?,
            globe: self.globe.scene(gpu)?,
            city: self.city.scene(gpu)?,
            sea: self.sea.scene(gpu)?,
        })
    }

    fn scene_starts() -> Vec<f64> {
        vec![0.0, 13.0, 35.0, 54.0]
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> JFrame {
        let t = clock.t;
        let cam = camera(t);
        let shot = match act(t) {
            Act::Sky => Shot::Sky(Box::new(self.sky.layer(&cam, clock, size, levels))),
            Act::SkyGlobe(k) => Shot::SkyGlobe(
                Box::new(self.sky.layer(&cam, clock, size, levels)),
                Box::new(self.globe.layer(&cam, clock, size, levels)),
                k,
            ),
            Act::Globe => Shot::Globe(Box::new(self.globe.layer(&cam, clock, size, levels))),
            Act::GlobeCity(k) => Shot::GlobeCity(
                Box::new(self.globe.layer(&cam, clock, size, levels)),
                Box::new(self.city.layer(&cam, clock, size, levels)),
                k,
            ),
            Act::City => Shot::City(Box::new(self.city.layer(&cam, clock, size, levels))),
            Act::CitySea(k) => Shot::CitySea(
                Box::new(self.city.layer(&cam, clock, size, levels)),
                Box::new(self.sea.layer(&cam, clock, size, levels)),
                k,
            ),
            Act::Sea => Shot::Sea(Box::new(self.sea.layer(&cam, clock, size, levels))),
        };
        JFrame {
            shot,
            hud: hud(t, size, levels, clock, View::full(cam)),
        }
    }

    fn explore(
        &mut self,
        e: &mut Self::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> JFrame {
        let mut globe = self.globe.explore(e, clock, song, size, levels);
        let hud = Card {
            post: *globe.post(),
            glyphs: globe.glyphs().to_vec(),
            stage: globe.stage().clone(),
        };
        JFrame {
            shot: Shot::Globe(Box::new(globe)),
            hud,
        }
    }

    fn render(
        r: &mut Renderer,
        scene: &mut Layers,
        frame: &mut JFrame,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        let hud = &mut frame.hud;
        match &frame.shot {
            Shot::Sky(f) => render_one(r, &mut scene.sky, f.as_ref(), hud, size, out),
            Shot::Globe(f) => render_one(r, &mut scene.globe, f.as_ref(), hud, size, out),
            Shot::City(f) => render_one(r, &mut scene.city, f.as_ref(), hud, size, out),
            Shot::Sea(f) => render_one(r, &mut scene.sea, f.as_ref(), hud, size, out),
            Shot::SkyGlobe(a, b, k) => r.render_mix(
                (&mut scene.sky, a.as_ref()),
                (&mut scene.globe, b.as_ref()),
                Mix::Fade(*k),
                hud,
                size,
                out,
            ),
            Shot::GlobeCity(a, b, k) => r.render_mix(
                (&mut scene.globe, a.as_ref()),
                (&mut scene.city, b.as_ref()),
                Mix::Depth(*k),
                hud,
                size,
                out,
            ),
            Shot::CitySea(a, b, k) => r.render_mix(
                (&mut scene.city, a.as_ref()),
                (&mut scene.sea, b.as_ref()),
                Mix::Depth(*k),
                hud,
                size,
                out,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera starts over the Moon's limb, falls all the way, comes
    /// down over Midtown and ends under the water west of it, in the
    /// Hudson; the acts hand over in order.
    #[test]
    fn the_camera_dives_to_manhattan() {
        let alts: Vec<f64> = (0..=140)
            .map(|i| camera(f64::from(i) * 0.5).place().alt_m)
            .collect();
        assert!(
            alts.windows(2).all(|w| matches!(w, [a, b] if b <= a)),
            "always down"
        );
        assert!(
            alts.first().is_some_and(|a| *a > 3.5e8),
            "from the Moon's distance"
        );
        let over = camera(33.0).place();
        assert!((over.lat - MIDTOWN.lat).abs() < 0.01 && (over.lon - MIDTOWN.lon).abs() < 0.01);
        let end = camera(69.9).place();
        assert!(end.alt_m < 0.0, "it ends under the water");
        assert!(
            (-74.03..-74.005).contains(&end.lon),
            "in the Hudson: {}",
            end.lon
        );
        let order = |a: Act| match a {
            Act::Sky => 0,
            Act::SkyGlobe(_) => 1,
            Act::Globe => 2,
            Act::GlobeCity(_) => 3,
            Act::City => 4,
            Act::CitySea(_) => 5,
            Act::Sea => 6,
        };
        let acts: Vec<i32> = (0..=140).map(|i| order(act(f64::from(i) * 0.5))).collect();
        assert!(acts.windows(2).all(|w| matches!(w, [a, b] if b >= a)));
        assert_eq!(acts.last(), Some(&6));
    }

    /// The sections fill the journey, one after another.
    #[test]
    fn the_music_follows_the_layers() {
        assert!((engine::music::length(&MUSIC) - LENGTH).abs() < 2.1);
        assert!(
            PARTS
                .windows(2)
                .all(|w| matches!(w, [a, b] if (a.at + a.to - a.from - b.at).abs() < 1e-9))
        );
    }
}
