//! The demo's script: sixteen scenes in four acts, a table of shots.
//! `frame(clock)` turns a moment of the song into everything the renderer
//! draws: each scene's function computes its cameras and settings for its
//! real place and date by `astro` (the cameras follow the sky, so they
//! are computed, not keyed), and the engine's cameras are made from them
//! in one place ([`Out::push_view`]). [`layer`] is the Earth and the Moon
//! alone, from any camera.

use crate::ephemeris::astro::{self, DEG, Planet, Site};
use crate::ephemeris::data::Data;
use crate::ephemeris::gfx::{Draw, FrameDesc, LookU, SegGpu, SphereGpu, StarGpu, ViewDesc};
use crate::ephemeris::music as audio;
use crate::ephemeris::sky::{
    self, Cam, G_ALTAZ, G_ECLIPTIC, G_FIGURES, G_GALACTIC, G_MARKS, G_ORBITS, G_PATH, G_PRECESSION, G_RADEC,
    M_HAMMER, M_MOLLWEIDE, M_STEREO, UNIT_KM,
};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud, Line};
use engine::layers::GlobeU;
use engine::music::Levels;
use engine::world::{Camera, Space, lerp, smooth};
use glam::{DMat3, DVec3};

// ---------------------------------------------------------------- the world

/// What the script needs to know about the data: named stars and the
/// constellations' label spots.
pub struct World {
    stars: Vec<(String, DVec3, f32)>,
    cons: Vec<(String, DVec3, u8)>,
    catalogue: u32,
    /// Orion's figure (parsecs) and its stars: position, name, magnitude.
    orion: Vec<(DVec3, DVec3)>,
    orion_stars: Vec<(DVec3, String, f32)>,
    /// The next double shadow transit on Jupiter after the demo's night:
    /// (the moons, the middle of the overlap).
    shadows: (Vec<usize>, f64),
}

impl World {
    pub fn new(d: &Data) -> World {
        let stars = d
            .stars
            .iter()
            .filter(|s| !s.name.is_empty() && s.mag < 2.6)
            .map(|s| {
                let p = DVec3::new(
                    f64::from(s.pos[0]),
                    f64::from(s.pos[1]),
                    f64::from(s.pos[2]),
                );
                (s.name.clone(), p, s.mag)
            })
            .collect();
        let cons = d
            .constellations
            .iter()
            .map(|c| {
                let p = DVec3::new(
                    f64::from(c.centre[0]),
                    f64::from(c.centre[1]),
                    f64::from(c.centre[2]),
                );
                (c.name.clone(), p, c.rank)
            })
            .collect();
        let v = |a: [f32; 3]| DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
        let orion: Vec<(DVec3, DVec3)> = d
            .constellations
            .iter()
            .filter(|c| c.id == "Ori")
            .flat_map(|c| c.segments.iter().map(|(a, b)| (v(*a), v(*b))))
            .collect();
        let mut orion_stars: Vec<(DVec3, String, f32)> = Vec::new();
        for p in orion.iter().flat_map(|(a, b)| [*a, *b]) {
            if orion_stars.iter().any(|s| (s.0 - p).length() < 1e-3) {
                continue;
            }
            let found = d.stars.iter().find(|s| (v(s.pos) - p).length() < 1e-3);
            if let Some(s) = found {
                orion_stars.push((p, s.name.clone(), s.mag));
            }
        }
        // Only lines between catalogued stars: a vertex with no star has
        // no distance to stand at.
        let known = |p: DVec3| orion_stars.iter().any(|s| (s.0 - p).length() < 1e-3);
        let orion: Vec<(DVec3, DVec3)> = orion
            .into_iter()
            .filter(|(a, b)| known(*a) && known(*b))
            .collect();
        World {
            stars,
            cons,
            catalogue: d.stars.len() as u32,
            orion,
            orion_stars,
            shadows: double_shadow(tonight(0.0)),
        }
    }

    fn star(&self, name: &str) -> DVec3 {
        self.stars
            .iter()
            .find(|s| s.0 == name)
            .map(|s| s.1)
            .unwrap_or(DVec3::X)
    }
}

/// The first time after `jd` when two moons' shadows lie on Jupiter
/// together (for at least half an hour): the moons and the middle of the
/// overlap. Falls back to the first single shadow if none in 60 days.
fn double_shadow(jd: f64) -> (Vec<usize>, f64) {
    let ev = astro::shadow_transits(jd, 60.0);
    for (i, a) in ev.iter().enumerate() {
        for b in ev.iter().skip(i + 1) {
            let (lo, hi) = (a.1.max(b.1), a.3.min(b.3));
            if a.0 != b.0 && hi - lo > 0.5 / 24.0 {
                return (vec![a.0, b.0], (lo + hi) / 2.0);
            }
        }
    }
    ev.first()
        .map(|e| (vec![e.0], e.2))
        .unwrap_or((vec![], jd + 1.0))
}

// ---------------------------------------------------------------- helpers

fn v3(v: DVec3) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, 0.0]
}

/// The site of the first act: the Roque de los Muchachos observatory, La
/// Palma, one of the darkest skies in Europe.
const LA_PALMA: Site = Site {
    lat: 28.7606 * DEG,
    lon: -17.8816 * DEG,
};
/// Burgos, Spain: inside the path of totality of 12 August 2026.
const BURGOS: Site = Site {
    lat: 42.3439 * DEG,
    lon: -3.6969 * DEG,
};

/// The night the demo is set: 14 November 2026 (UT hours may run past 24).
fn tonight(hour: f64) -> f64 {
    astro::julian(2026, 11, 14, 0.0) + hour / 24.0
}

fn clock(jd: f64) -> Line {
    let (y, m, d, h) = astro::calendar(jd);
    let mins = (h * 60.0).round() as i64;
    Line::of(format_args!(
        "{y}-{m:02}-{d:02} {:02}:{:02} UT",
        (mins / 60).min(23),
        mins % 60
    ))
}

fn date(jd: f64) -> Line {
    let (y, m, d, _) = astro::calendar(jd);
    Line::of(format_args!("{y}-{m:02}-{d:02}"))
}

/// How the sky's brightness limits what can be seen: the faintest
/// magnitude visible for a sun altitude (degrees).
fn limiting_mag(sun_alt: f64, light: f64) -> f64 {
    let night = 6.6;
    let s = sun_alt.max(-18.0);
    let lim = if s > -6.0 {
        -2.0 + (-s).max(0.0) * 0.45
    } else {
        0.7 + (-6.0 - s) / 12.0 * (night - 0.7)
    };
    // A darkened Sun (an eclipse) darkens the sky with it.
    let l = light.clamp(1e-4, 1.0);
    (lim - 2.5 * l.log10()).min(night)
}

/// Fraction of the Sun's disc left uncovered by the Moon (radii and
/// separation in the same angular units).
fn sun_uncovered(r_sun: f64, r_moon: f64, d: f64) -> f64 {
    if d >= r_sun + r_moon {
        return 1.0;
    }
    if d <= (r_moon - r_sun).max(0.0) {
        return 0.0;
    }
    if d <= r_sun - r_moon {
        return 1.0 - (r_moon * r_moon) / (r_sun * r_sun);
    }
    let a = r_sun
        * r_sun
        * ((d * d + r_sun * r_sun - r_moon * r_moon) / (2.0 * d * r_sun))
            .clamp(-1.0, 1.0)
            .acos()
        + r_moon
            * r_moon
            * ((d * d + r_moon * r_moon - r_sun * r_sun) / (2.0 * d * r_moon))
                .clamp(-1.0, 1.0)
                .acos()
        - 0.5
            * ((-d + r_sun + r_moon)
                * (d + r_sun - r_moon)
                * (d - r_sun + r_moon)
                * (d + r_sun + r_moon))
                .max(0.0)
                .sqrt();
    1.0 - a / (std::f64::consts::PI * r_sun * r_sun)
}

// ---------------------------------------------------------------- per frame

pub struct Ctx<'a> {
    t: f64,
    local: f64,
    u: f64,
    dur: f64,
    w: f32,
    h: f32,
    aspect: f32,
    p: audio::Pulse,
    world: &'a World,
}

/// A view's settings beyond its camera.
#[derive(Clone)]
struct Look {
    scam: DVec3,
    exposure: f32,
    /// Magnitude drawn at unit flux; stars show to about 4.8 fainter.
    mag_ref: f32,
    lcam: DVec3,
    horizon: Option<DMat3>,
    atmo: f32,
    ground: f32,
    twinkle: f32,
    sun: DVec3,
    sun_alt: f64,
    sun_light: f32,
    star_alpha: f32,
    trail: f32,
    /// Sprite size multiplier.
    sprite: f32,
    mw: f32,
    corona: f32,
    logo: f32,
    /// The microwave background behind the sky.
    cmb: f32,
    /// The galaxy model as a volume.
    volume: f32,
    hole: [f32; 4],
    axis: DVec3,
    groups: [[f32; 4]; 16],
    /// The engine camera's eye in its ecliptic space (Earth radii): the
    /// Earth's centre for views of the sky alone.
    eye: DVec3,
    /// The Earth's rotation angle of the camera's space.
    era: f64,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            scam: DVec3::ZERO,
            exposure: 1.0,
            mag_ref: 1.8,
            lcam: DVec3::ZERO,
            horizon: None,
            atmo: 0.0,
            ground: 0.0,
            twinkle: 0.0,
            sun: DVec3::new(1.0e8, 0.0, 0.0),
            sun_alt: -90.0,
            sun_light: 1.0,
            star_alpha: 1.0,
            trail: 0.0,
            sprite: 1.0,
            mw: 1.0,
            corona: 0.0,
            logo: 0.0,
            cmb: 0.0,
            volume: 0.0,
            hole: [0.0; 4],
            axis: DVec3::Z,
            groups: [[0.0, 0.0, 1.0, 1.0]; 16],
            eye: DVec3::ZERO,
            era: 0.0,
        }
    }
}

impl Look {
    fn group(&mut self, g: usize, alpha: f32, local: bool, width: f32, reveal: f32) {
        if let Some(s) = self.groups.get_mut(g) {
            *s = [alpha, if local { 1.0 } else { 0.0 }, width, reveal];
        }
    }

    /// Stand on the Earth at `site` at `jd`: horizon, sky glow, twinkling,
    /// and the stars the sky's brightness allows.
    fn on_earth(&mut self, site: Site, jd: f64, sun_light: f64) {
        let h = astro::horizon(site, jd);
        let sun = astro::sun_topocentric_km(site, jd);
        let alt = astro::altitude(site, jd, sun) / DEG;
        self.horizon = Some(h);
        self.atmo = 1.0;
        self.ground = 1.0;
        self.twinkle = 1.0;
        self.sun = sun;
        self.sun_alt = alt;
        self.sun_light = sun_light as f32;
        self.mag_ref = (limiting_mag(alt, sun_light) - 4.6) as f32;
        self.era = astro::gmst(jd);
        // The pole of date: what the sky turns about.
        self.axis = astro::precession((jd - astro::J2000) / 365.25).transpose() * DVec3::Z;
    }
}

impl Look {
    /// The engine's space the view's camera is in.
    fn space(&self) -> Space {
        Space::Ecliptic { era: self.era }
    }

    /// The uniform for `cam`'s lens.
    fn uniform(&self, cam: &Cam, k: &Ctx, spheres: &std::ops::Range<usize>) -> LookU {
        let hz = self.horizon.unwrap_or(DMat3::IDENTITY);
        let hcol = |i: usize| v3(hz.col(i));
        LookU {
            proj: [cam.mode[0], cam.mode[1], cam.mix, 0.0],
            scale: [cam.scale[0], cam.scale[1], cam.pan[0], cam.pan[1]],
            scam: [self.scam.x as f32, self.scam.y as f32, self.scam.z as f32, self.exposure],
            lcam: [self.lcam.x as f32, self.lcam.y as f32, self.lcam.z as f32, self.mag_ref],
            horizon: [hcol(0), hcol(1), hcol(2), [0.0, 0.0, 0.0, 1.0]],
            atmo: [self.atmo, (self.sun_alt * DEG) as f32, self.ground, self.twinkle],
            sun: [self.sun.x as f32, self.sun.y as f32, self.sun.z as f32, self.sun_light],
            hits: [k.p.kick, k.p.bell, k.p.crash, 0.0],
            stars: [self.star_alpha, self.trail, self.sprite, self.mw],
            fx: [self.corona, self.logo, self.cmb, self.volume],
            fx2: [spheres.start as f32, spheres.len() as f32, 0.0, 0.0],
            hole: self.hole,
            trail_axis: v3(self.axis),
            groups: self.groups,
        }
    }
}

/// Everything a scene adds to the frame.
struct Out {
    /// The engine's cameras, and each one's settings and draws.
    cams: Vec<View>,
    views: Vec<ViewDesc>,
    /// The Sun's direction from the Earth (in the globe's space) and its
    /// light, from the first view.
    sun: Option<(DVec3, f32)>,
    globe: Option<GlobeU>,
    dyn_stars: Vec<StarGpu>,
    dyn_segs: Vec<SegGpu>,
    spheres: Vec<SphereGpu>,
    glyphs: Vec<Glyph>,
    post: PostU,
    /// Where the Sun is on screen for the lens flare (uv, strength).
    flare: Option<[f32; 3]>,
}

impl Out {
    fn new(post: PostU) -> Out {
        Out {
            cams: Vec::new(),
            views: Vec::new(),
            sun: None,
            globe: None,
            dyn_stars: Vec::new(),
            dyn_segs: Vec::new(),
            spheres: Vec::new(),
            glyphs: Vec::new(),
            post,
            flare: None,
        }
    }

    /// A view through `cam` from the look's eye, in `rect`.
    fn push_view(&mut self, cam: &Cam, l: &Look, k: &Ctx, rect: [f32; 4], draw: Draw, spheres: std::ops::Range<usize>) {
        self.push(cam.camera(l.space(), l.eye), cam, l, k, rect, draw, spheres);
    }

    /// A view from the engine's `camera` through `cam`'s lens.
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        camera: Camera,
        cam: &Cam,
        l: &Look,
        k: &Ctx,
        rect: [f32; 4],
        draw: Draw,
        spheres: std::ops::Range<usize>,
    ) {
        if self.sun.is_none() {
            let dir = sky::to_space(l.sun.normalize_or(DVec3::X));
            self.sun = Some((Stage::sun_from(camera.space, dir), l.sun_light));
        }
        self.cams.push(View { camera, rect });
        self.views.push(ViewDesc {
            look: l.uniform(cam, k, &spheres),
            draw,
        });
    }

    /// The frame at `clock` with `glyphs` over it.
    fn finish(self, clock: Clock, mut glyphs: Vec<Glyph>) -> FrameDesc {
        let mut own = self.glyphs;
        glyphs.append(&mut own);
        FrameDesc {
            stage: Stage {
                clock,
                sun: self.sun.unwrap_or((DVec3::Z, 1.0)),
                views: self.cams,
            },
            views: self.views,
            glyphs,
            post: self.post,
            dyn_stars: self.dyn_stars,
            dyn_segs: self.dyn_segs,
            spheres: self.spheres,
            globe: self.globe,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sphere(
        &mut self,
        centre: DVec3,
        radius: f64,
        pole: DVec3,
        meridian: DVec3,
        kind: f32,
        tint: [f32; 3],
        rings: f32,
    ) {
        let m = (meridian - pole * meridian.dot(pole)).normalize_or_zero();
        self.spheres.push(SphereGpu {
            centre: [
                centre.x as f32,
                centre.y as f32,
                centre.z as f32,
                radius as f32,
            ],
            axis: [pole.x as f32, pole.y as f32, pole.z as f32, 0.0],
            meridian: [m.x as f32, m.y as f32, m.z as f32, kind],
            tint: [tint[0], tint[1], tint[2], rings],
        });
    }

    fn star(&mut self, pos: DVec3, mag: f64, d0: f64, rgb: [f32; 3]) {
        self.dyn_stars.push(StarGpu {
            pos: [pos.x as f32, pos.y as f32, pos.z as f32, mag as f32],
            col: [rgb[0], rgb[1], rgb[2], d0 as f32],
        });
    }

    fn seg(&mut self, a: DVec3, b: DVec3, group: usize, col: [f32; 4]) {
        self.dyn_segs.push(SegGpu {
            a: [a.x as f32, a.y as f32, a.z as f32, group as f32],
            b: [b.x as f32, b.y as f32, b.z as f32, 0.0],
            col,
        });
    }
}

// Sphere kinds (spheres.wgsl).
const K_MOON: f32 = 1.0;
const K_SUN: f32 = 3.0;
const K_JUPITER: f32 = 4.0;
const K_SATURN: f32 = 5.0;
const K_GALILEAN: f32 = 10.0;

/// The Moon's real orientation at `jd`, libration and all (IAU model).
fn moon_frame(jd: f64) -> (DVec3, DVec3) {
    astro::moon_orientation(jd)
}

// ---------------------------------------------------------------- text

/// EPHEMERIS's labels beside points on the sky.
trait Label {
    fn label(&mut self, s: &str, at: [f32; 2], size: f32, colour: [f32; 4], start: f32);
}

impl Label for Hud<'_> {
    /// A label beside a point on the sky.
    fn label(&mut self, s: &str, at: [f32; 2], size: f32, colour: [f32; 4], start: f32) {
        let u = self.unit;
        self.text_at(s, at[0] + 9.0 * u, at[1] - 3.5 * size * u, size, colour, start, 0.7);
    }
}

/// The analyser's blocks, blue to white.
fn starlight(f: f32) -> [f32; 3] {
    [0.4 + 1.2 * f, 0.9 + 0.3 * f, 1.5 - 0.9 * f]
}

// ---------------------------------------------------------------- scenes

struct Scene {
    bar: f64,
    bars: f64,
    title: &'static str,
    sub: &'static str,
    /// Enter through a hexagon wipe from the previous scene's last frame.
    wipe: bool,
    run: fn(&Ctx, &mut Out, &mut Hud),
}

const SCENES: &[Scene] = &[
    Scene {
        bar: 0.0,
        bars: 4.0,
        title: "",
        sub: "",
        wipe: false,
        run: s_logo,
    },
    Scene {
        bar: 4.0,
        bars: 8.0,
        title: "FIRST LIGHT",
        sub: "ROQUE DE LOS MUCHACHOS, LA PALMA / 28.76N 17.88W",
        wipe: false,
        run: s_first_light,
    },
    Scene {
        bar: 12.0,
        bars: 8.0,
        title: "CONSTELLATIONS",
        sub: "THE 88 FIGURES OF THE IAU, ON 48684 CATALOGUED STARS",
        wipe: true,
        run: s_constellations,
    },
    Scene {
        bar: 20.0,
        bars: 8.0,
        title: "PLANISPHERE",
        sub: "STEREOGRAPHIC, THEN HAMMER-AITOFF IN GALACTIC COORDINATES",
        wipe: false,
        run: s_allsky,
    },
    Scene {
        bar: 28.0,
        bars: 8.0,
        title: "THE WANDERERS",
        sub: "MARS AND JUPITER TOGETHER BEFORE DAWN, 15 NOVEMBER 2026",
        wipe: true,
        run: s_planets,
    },
    Scene {
        bar: 36.0,
        bars: 8.0,
        title: "RETROGRADE",
        sub: "MARS LOOPS BACKWARDS AS THE EARTH OVERTAKES IT",
        wipe: true,
        run: s_retrograde,
    },
    Scene {
        bar: 44.0,
        bars: 6.0,
        title: "TOTALITY",
        sub: "THE ECLIPSE OF 12 AUGUST 2026, SEEN FROM BURGOS",
        wipe: true,
        run: s_eclipse,
    },
    Scene {
        bar: 50.0,
        bars: 6.0,
        title: "PRECESSION",
        sub: "THE POLE WANDERS: 25772 YEARS AROUND THE ECLIPTIC POLE",
        wipe: true,
        run: s_precession,
    },
    Scene {
        bar: 56.0,
        bars: 6.0,
        title: "EARTHRISE",
        sub: "FROM LUNAR ORBIT, 110 KM UP, THIS EVENING",
        wipe: true,
        run: s_earthrise,
    },
    Scene {
        bar: 62.0,
        bars: 8.0,
        title: "ORRERY",
        sub: "ORBITS TO SCALE FROM JPL KEPLERIAN ELEMENTS",
        wipe: true,
        run: s_orrery,
    },
    Scene {
        bar: 70.0,
        bars: 6.0,
        title: "JUPITER",
        sub: "THE GALILEAN MOONS WHERE THEY WILL BE, AND THEIR SHADOWS",
        wipe: true,
        run: s_jupiter,
    },
    Scene {
        bar: 76.0,
        bars: 6.0,
        title: "SATURN",
        sub: "C RING / B RING / CASSINI DIVISION / A RING / ENCKE GAP / F RING",
        wipe: true,
        run: s_saturn,
    },
    Scene {
        bar: 82.0,
        bars: 4.0,
        title: "ONE STAR",
        sub: "",
        wipe: false,
        run: s_leaving,
    },
    Scene {
        bar: 86.0,
        bars: 8.0,
        title: "THE NEIGHBOURHOOD",
        sub: "ORION IN 3D, FROM HIPPARCOS PARALLAXES",
        wipe: false,
        run: s_neighbourhood,
    },
    Scene {
        bar: 94.0,
        bars: 6.0,
        title: "THE GALAXY",
        sub: "",
        wipe: true,
        run: s_galaxy,
    },
    Scene {
        bar: 100.0,
        bars: 6.0,
        title: "SAGITTARIUS A*",
        sub: "4.3 MILLION SUNS / 8.2 KPC / LIGHT BENT BY GENERAL RELATIVITY",
        wipe: true,
        run: s_hole,
    },
    Scene {
        bar: 106.0,
        bars: 6.0,
        title: "THE OLDEST LIGHT",
        sub: "THE MICROWAVE SKY, 380000 YEARS AFTER THE BIG BANG / WMAP",
        wipe: true,
        run: s_cmb,
    },
    Scene {
        bar: 112.0,
        bars: 6.0,
        title: "",
        sub: "",
        wipe: true,
        run: s_outro,
    },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * audio::BAR_SECONDS).collect()
}

pub fn length() -> f64 {
    audio::SONG_BARS * audio::BAR_SECONDS
}

fn scene_at(bar: f64) -> Option<(usize, &'static Scene)> {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    SCENES.get(i).map(|s| (i, s))
}

const GREETINGS: &str = "GREETINGS TO HIPPARCHUS, PTOLEMY, AL-SUFI, TYCHO, KEPLER, MESSIER, HENRIETTA LEAVITT, ANNIE JUMP CANNON, \
CECILIA PAYNE, JEAN MEEUS, MYLES STANDISH, THE HIPPARCOS AND GAIA TEAMS, CASSINI, WMAP, THE EVENT HORIZON TELESCOPE, JPL HORIZONS, DAVID NASH OF HYG, \
OLAF FROHN OF D3-CELESTIAL, ERNIE WRIGHT OF NASA SVS ... AND EVERYONE WHO EVER LOOKED UP  ***  ";

/// Everything to draw at `clock` into a `size` frame.
pub fn frame(clock: Clock, size: [u32; 2], world: &World, levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let mut glyphs = Vec::new();
    let mut out = Out::new(PostU::default());
    let Some((index, scene)) = scene_at(clock.bar) else {
        return out.finish(clock, glyphs);
    };
    let start = scene.bar * audio::BAR_SECONDS;
    let dur = scene.bars * audio::BAR_SECONDS;
    let local = t - start;
    let p = audio::pulse(t);
    let c = Ctx {
        t,
        local,
        u: (local / dur).clamp(0.0, 1.0),
        dur,
        w,
        h,
        aspect: w / h,
        p,
        world,
    };
    let tf = t as f32;
    out.post = PostU {
        a: [1.0, 0.0, 0.05 + p.kick * 0.25, 0.0],
        b: [tf, 0.3, 0.5, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    };
    // Hits: snares tear the picture a little, crashes flash it.
    out.post.c[2] += p.snare * 0.08;
    out.post.b[2] += p.crash * 0.25;
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    (scene.run)(&c, &mut out, &mut hud);

    let text_alpha = ((local / 0.3).min(1.0) * ((dur - local) / 0.4).clamp(0.0, 1.0)) as f32;
    if !scene.title.is_empty() {
        let u = hud.unit;
        let base = hud.h - 150.0 * u;
        let st = start as f32;
        hud.text_at(
            scene.title,
            60.0 * u,
            base,
            7.0,
            [1.5, 1.55, 1.6, text_alpha],
            st + 0.15,
            1.4,
        );
        hud.text_at(
            scene.sub,
            60.0 * u,
            base + 70.0 * u,
            2.4,
            [0.9, 1.1, 1.25, text_alpha * 0.9],
            st + 0.5,
            0.8,
        );
        let n = Line::of(format_args!("{:02}/{:02}", index, SCENES.len() - 2));
        let nw = hud.width(&n, 2.4);
        hud.text_at(
            &n,
            hud.w - nw - 60.0 * u,
            50.0 * u,
            2.4,
            [0.8, 0.85, 0.9, text_alpha],
            st,
            0.6,
        );
    }
    if index > 0 && index + 1 < SCENES.len() {
        hud.spectrum(levels, text_alpha.max(0.4), 60.0, starlight);
    }
    // Enter through a hexagon wipe; flare the Sun.
    if scene.wipe && local < 1.2 {
        out.post.d[0] = smooth(0.0, 1.2, local).max(0.001) as f32;
    }
    if let Some(f) = out.flare {
        out.post.d[1] = f[0];
        out.post.d[2] = f[1];
        out.post.d[3] = f[2];
    }
    let bass = levels.iter().take(3).sum::<f32>() / 3.0;
    out.post.b[2] += bass * 0.3;
    let total = length();
    let fade_in = (t / 2.5).min(1.0);
    let fade_out = ((total - t) / 4.0).clamp(0.0, 1.0);
    out.post.a[0] *= (fade_in * fade_out) as f32;
    if p.breath {
        out.post.a[0] *= 0.35;
        out.post.c[2] = out.post.c[2].max(0.4);
    }
    out.finish(clock, glyphs)
}

fn full() -> [f32; 4] {
    [0.0, 0.0, 1.0, 1.0]
}

fn sky_draw(n: u32) -> Draw {
    Draw {
        sky: true,
        stars: 0..n,
        static_segs: true,
        dyn_segs: true,
        dyn_stars: true,
        spheres: true,
        ..Draw::default()
    }
}

/// Star names near the screen, brightest first.
fn star_labels(k: &Ctx, cam: &Cam, hud: &mut Hud, max_mag: f32, alpha: f32, start: f32) {
    let mut n = 0;
    for (name, p, mag) in &k.world.stars {
        if *mag > max_mag || n > 14 {
            continue;
        }
        if let Some(px) = cam.px_of(*p, k.w, k.h)
            && px[0] > 40.0
            && px[0] < k.w - 200.0
            && px[1] > 80.0
            && px[1] < k.h - 220.0
        {
            hud.label(
                name,
                px,
                1.6,
                [0.9, 1.0, 1.15, alpha * 0.8],
                start + n as f32 * 0.07,
            );
            n += 1;
        }
    }
}

fn constellation_labels(k: &Ctx, cam: &Cam, hud: &mut Hud, max_rank: u8, alpha: f32, start: f32) {
    for (i, (name, p, rank)) in k.world.cons.iter().enumerate() {
        if *rank > max_rank {
            continue;
        }
        if let Some(px) = cam.px_of(*p, k.w, k.h)
            && px[0] > 40.0
            && px[0] < k.w - 240.0
            && px[1] > 80.0
            && px[1] < k.h - 220.0
        {
            let w = hud.width(name, 2.0);
            hud.text_at(
                name,
                px[0] - w * 0.5,
                px[1],
                2.0,
                [0.5, 0.8, 1.5, alpha * 0.75],
                start + (i % 9) as f32 * 0.12,
                0.9,
            );
        }
    }
}

/// The Sun's lens flare when it is on screen.
fn sun_flare(out: &mut Out, cam: &Cam, k: &Ctx, sun: DVec3, strength: f32) {
    if let Some(px) = cam.px_of(sun, k.w, k.h) {
        let (u, v) = (px[0] / k.w, px[1] / k.h);
        let fade = 1.0 - smooth(0.5, 0.75, f64::from((u - 0.5).abs().max((v - 0.5).abs()))) as f32;
        if fade > 0.0 {
            out.flare = Some([u, v, strength * fade]);
        }
    }
}

/// A view along the horizon at azimuth/altitude (degrees).
fn horizon_look(h: &DMat3, az: f64, alt: f64) -> DMat3 {
    let (a, e) = (az * DEG, alt * DEG);
    let local = DVec3::new(e.cos() * a.sin(), e.cos() * a.cos(), e.sin());
    let fwd = h.transpose() * local;
    let up = h.row(2);
    sky::look(fwd, up)
}

// ---------------------------------------------------------------- act I

fn s_logo(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(23.5);
    let mut l = Look::default();
    l.on_earth(LA_PALMA, jd, 1.0);
    l.atmo = 0.0;
    l.ground = 0.0;
    l.mag_ref = 2.4;
    l.exposure = 1.2;
    l.logo = smooth(0.3, 4.5, k.local) as f32;
    // Cygnus and the summer Milky Way, drifting.
    let fwd = astro::radec((305.0 + k.local * 0.8) * DEG, 38.0 * DEG);
    let cam = Cam::stereo(sky::look(fwd, DVec3::Z), 75.0, k.aspect);
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            logo: true,
            ..Draw::default()
        },
        0..0,
    );
    let a =
        (((k.local - 1.5) / 0.6).clamp(0.0, 1.0) * ((7.6 - k.local) / 0.5).clamp(0.0, 1.0)) as f32;
    let y = hud.h * 0.5 + 150.0 * hud.unit;
    let st = hud.t - k.local as f32;
    hud.centred(
        "THE NIGHT SKY, COMPUTED",
        y,
        3.2,
        [0.6, 1.0, 1.5, a],
        st + 2.4,
        1.0,
    );
    hud.centred(
        "48684 STARS / 8 PLANETS / 1 MOON / 1 SUN / 1 BLACK HOLE",
        y + 46.0 * hud.unit,
        2.2,
        [0.8, 0.9, 1.1, a * 0.9],
        st + 3.4,
        0.8,
    );
}

/// Dusk to deep night at La Palma: the Sun sets, the crescent Moon
/// follows it, stars come out in order of brightness, then the sky turns.
fn s_first_light(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    // 18:00 to 20:00 UT in the first half, then on to 05:00 with trails.
    let hour = if u < 0.5 {
        lerp(17.9, 20.2, smooth(0.0, 0.5, u))
    } else {
        lerp(20.2, 28.0, smooth(0.5, 1.0, u))
    };
    let jd = tonight(hour);
    let mut l = Look::default();
    l.on_earth(LA_PALMA, jd, 1.0);
    let h = astro::horizon(LA_PALMA, jd);
    // Look west-southwest at the sunset, then swing south-east.
    let az = lerp(232.0, 150.0, smooth(0.45, 0.75, u));
    let alt = lerp(12.0, 30.0, smooth(0.45, 0.75, u));
    let cam = Cam::stereo(horizon_look(&h, az, alt), 95.0, k.aspect);
    // Star trails grow in the second half (the sky turns 15 deg an hour).
    let trail_hours = (hour - 20.6).clamp(0.0, 2.5) * smooth(0.55, 0.65, u);
    l.trail = -(trail_hours * 15.04 * DEG) as f32;
    l.exposure = 1.0;
    // The crescent Moon, lit by the real Sun.
    let moon = astro::moon_topocentric_km(LA_PALMA, jd);
    let (pole, mer) = moon_frame(jd);
    out.sphere(
        moon,
        astro::MOON_RADIUS_KM,
        pole,
        mer,
        K_MOON,
        [1.0, 1.0, 1.0],
        0.0,
    );
    l.corona = 0.0;
    let mut draw = sky_draw(k.world.catalogue);
    draw.static_segs = false;
    draw.trails = if trail_hours > 0.0 { 1500 } else { 0 };
    out.push_view(&cam, &l, k, full(), draw, 0..1);
    sun_flare(
        out,
        &cam,
        k,
        l.sun,
        (smooth(-3.0, 3.0, l.sun_alt) * 0.8) as f32,
    );
    let u_ = hud.unit;
    let a = ((k.local / 0.5).min(1.0)) as f32;
    let lines = [
        clock(jd),
        Line::of(format_args!("SUN ALT {:+.1}", l.sun_alt)),
        Line::of(format_args!("LIMIT MAG {:.1}", limiting_mag(l.sun_alt, 1.0))),
    ];
    for (i, s) in lines.iter().enumerate() {
        let w = hud.width(s, 2.0);
        hud.text_at(
            s,
            hud.w - w - 60.0 * u_,
            (90.0 + i as f32 * 24.0) * u_,
            2.0,
            [0.75, 0.9, 1.0, a * 0.85],
            0.0,
            0.5,
        );
    }
    if let Some(px) = cam.px_of(moon, k.w, k.h) {
        let phase = (1.0 - astro::separation(moon, l.sun).cos()) * 50.0;
        hud.label(
            &Line::of(format_args!("MOON {phase:.0}% LIT")),
            px,
            1.6,
            [1.0, 1.0, 0.9, a * 0.8],
            (k.t - k.local) as f32 + 1.0,
        );
    }
}

fn s_constellations(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(25.6 + k.local * 0.01);
    let mut l = Look::default();
    l.on_earth(LA_PALMA, jd, 1.0);
    let h = astro::horizon(LA_PALMA, jd);
    // Pan from Orion and Taurus up through Auriga to Perseus.
    let az = lerp(150.0, 70.0, smooth(0.0, 1.0, k.u));
    let alt = lerp(38.0, 52.0, smooth(0.0, 1.0, k.u));
    let cam = Cam::stereo(horizon_look(&h, az, alt), 80.0, k.aspect);
    let reveal = smooth(0.05, 0.85, k.u) as f32;
    l.group(
        G_FIGURES,
        0.5 + k.p.kick * 0.2 + k.p.lead * 0.25,
        false,
        1.3,
        reveal,
    );
    l.group(
        G_ECLIPTIC,
        0.35 * smooth(0.5, 0.8, k.u) as f32,
        false,
        1.2,
        1.0,
    );
    let moon = astro::moon_topocentric_km(LA_PALMA, jd);
    let (pole, mer) = moon_frame(jd);
    out.sphere(
        moon,
        astro::MOON_RADIUS_KM,
        pole,
        mer,
        K_MOON,
        [1.0; 3],
        0.0,
    );
    out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..1);
    let st = (k.t - k.local) as f32;
    constellation_labels(
        k,
        &cam,
        hud,
        if k.u > 0.4 { 2 } else { 1 },
        smooth(0.1, 0.25, k.u) as f32,
        st + 2.0,
    );
    star_labels(k, &cam, hud, 1.6, smooth(0.15, 0.3, k.u) as f32, st + 3.0);
    planet_labels(k, &cam, hud, jd, 1.0, st + 4.0);
}

fn planet_labels(k: &Ctx, cam: &Cam, hud: &mut Hud, jd: f64, alpha: f32, start: f32) {
    for p in astro::PLANETS {
        if p == Planet::Earth {
            continue;
        }
        let g = astro::planet_geocentric(p, jd);
        let mag = astro::planet_magnitude(p, jd);
        if mag > 6.0 {
            continue;
        }
        if let Some(px) = cam.px_of(g, k.w, k.h)
            && px[0] > 40.0
            && px[0] < k.w - 300.0
            && px[1] > 80.0
            && px[1] < k.h - 220.0
        {
            let s = Line::of(format_args!("{} {:.1}AU", p.name(), g.length()));
            hud.label(&s, px, 1.8, [1.5, 1.2, 0.6, alpha], start);
        }
    }
}

/// The planets as points of light in the sky, at their real brightness.
fn planet_stars(out: &mut Out, jd: f64) {
    for p in astro::PLANETS {
        if p == Planet::Earth {
            continue;
        }
        let g = astro::planet_geocentric(p, jd).normalize() * sky::FAR;
        let (_, rgb) = p.look();
        out.star(g, astro::planet_magnitude(p, jd), sky::FAR, rgb);
    }
}

/// The sky flattens: a planisphere (the stereographic projection about the
/// zenith), then the whole sphere as a Hammer map in galactic coordinates.
fn s_allsky(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(25.6);
    let mut l = Look::default();
    l.on_earth(LA_PALMA, jd, 1.0);
    let h = astro::horizon(LA_PALMA, jd);
    let u = k.u;
    // 1: rise to the zenith and widen to the whole hemisphere.
    let a = smooth(0.0, 0.35, u);
    let zen_alt = lerp(52.0, 90.0, a);
    let fov = lerp(80.0, 185.0, a);
    let up_hint = h.row(1);
    let (e, n, z) = (h.row(0), h.row(1), h.row(2));
    let az = 70.0 * DEG * (1.0 - a);
    let alt = zen_alt * DEG;
    let fwd0 = (e * az.sin() + n * az.cos()) * alt.cos() + z * alt.sin();
    // 2: turn to the galactic centre and unroll into Hammer-Aitoff.
    let b = smooth(0.45, 0.85, u);
    let fwd1 = sky::galactic_centre();
    let fwd = (fwd0 * (1.0 - b) + fwd1 * b).normalize();
    let up0 = if a > 0.99 { up_hint } else { z };
    let up = (up0 * (1.0 - b) + sky::galactic_pole() * b).normalize();
    let mut cam = Cam::stereo(sky::look(fwd, up), fov, k.aspect);
    cam.mode = [M_STEREO, M_HAMMER];
    cam.mix = b as f32;
    cam.scale[1] = k.aspect * 0.96;
    l.atmo = (1.0 - smooth(0.3, 0.55, u)) as f32;
    l.ground = l.atmo;
    l.twinkle = l.atmo;
    l.mag_ref = lerp(f64::from(l.mag_ref), 2.2, smooth(0.3, 0.6, u)) as f32;
    l.mw = 1.0 + smooth(0.5, 0.9, u) as f32 * 1.2;
    l.group(
        G_FIGURES,
        0.5 * (1.0 - smooth(0.4, 0.6, u)) as f32,
        false,
        1.4,
        1.0,
    );
    l.group(G_RADEC, 0.5 * smooth(0.15, 0.3, u) as f32, false, 1.0, 1.0);
    l.group(
        G_ECLIPTIC,
        0.8 * smooth(0.6, 0.75, u) as f32,
        false,
        1.6,
        1.0,
    );
    l.group(
        G_GALACTIC,
        0.8 * smooth(0.7, 0.85, u) as f32,
        false,
        1.6,
        1.0,
    );
    planet_stars(out, jd);
    out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..0);
    let st = (k.t - k.local) as f32;
    let u_ = hud.unit;
    if u > 0.85 {
        for (name, ra, dec) in [
            ("GALACTIC CENTRE", 266.4, -28.9),
            ("LMC", 80.9, -69.8),
            ("SMC", 13.2, -72.8),
            ("ANDROMEDA M31", 10.7, 41.3),
        ] {
            if let Some(px) = cam.px_of(astro::radec(ra * DEG, dec * DEG), k.w, k.h) {
                hud.label(name, px, 1.6, [1.2, 1.0, 1.3, 0.85], st + 13.8);
            }
        }
        let s = "THE PLANE OF THE GALAXY RUNS ACROSS THE MIDDLE";
        let _ = u_;
        hud.centred(s, hud.h * 0.13, 2.0, [0.9, 0.9, 1.2, 0.8], st + 14.0, 0.7);
    }
}

// ---------------------------------------------------------------- act II

fn s_planets(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let st = (k.t - k.local) as f32;
    if u < 0.45 {
        // Pre-dawn: Mars and Jupiter rise together in the east, Regulus by them.
        let jd = tonight(29.2 + u * 0.8);
        let mut l = Look::default();
        l.on_earth(LA_PALMA, jd, 1.0);
        let h = astro::horizon(LA_PALMA, jd);
        let jup = astro::planet_geocentric(Planet::Jupiter, jd);
        let ah = h * jup.normalize();
        let az = ah.x.atan2(ah.y) / DEG;
        let alt = ah.z.asin() / DEG;
        let fov = lerp(60.0, 14.0, smooth(0.0, 0.4, u));
        let cam = Cam::stereo(
            horizon_look(&h, az, lerp(alt + 8.0, alt, smooth(0.0, 0.4, u))),
            fov,
            k.aspect,
        );
        l.group(G_ECLIPTIC, 0.6, false, 1.4, 1.0);
        l.group(G_FIGURES, 0.35, false, 1.2, 1.0);
        planet_stars(out, jd);
        out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..0);
        planet_labels(k, &cam, hud, jd, 1.0, st + 0.8);
        star_labels(k, &cam, hud, 1.5, 0.8, st + 1.2);
        let sep = astro::separation(jup, astro::planet_geocentric(Planet::Mars, jd)) / DEG;
        let s = Line::of(format_args!("{}  MARS-JUPITER {:.2} DEG", clock(jd), sep));
        let w = hud.width(&s, 2.0);
        hud.text_at(
            &s,
            hud.w - w - 60.0 * hud.unit,
            90.0 * hud.unit,
            2.0,
            [0.8, 0.9, 1.0, 0.85],
            st + 0.5,
            0.5,
        );
    } else {
        // A month in fifteen seconds: the Moon runs along the ecliptic
        // through all its phases; an inset follows it close up.
        let v = smooth(0.45, 1.0, u);
        let jd = tonight(29.0) + v * 29.5;
        let mut l = Look {
            mag_ref: 1.9,
            ..Look::default()
        };
        let moon = astro::moon_geocentric_km(jd);
        let sun = astro::sun_geocentric(jd) * astro::AU_KM;
        l.sun = sun;
        let ecl_pole = astro::ecl_to_eq(DVec3::Z);
        // Look along the ecliptic, at the point opposite the Sun's start.
        let centre = (-astro::sun_geocentric(tonight(29.0) + 15.0)).normalize();
        let cam = Cam::stereo(sky::look(centre, ecl_pole), 150.0, k.aspect);
        l.group(G_ECLIPTIC, 0.8, false, 1.6, 1.0);
        l.group(G_FIGURES, 0.25, false, 1.0, 1.0);
        l.group(G_RADEC, 0.15, false, 1.0, 1.0);
        planet_stars(out, jd);
        let (pole, mer) = moon_frame(jd);
        out.sphere(
            moon,
            astro::MOON_RADIUS_KM,
            pole,
            mer,
            K_MOON,
            [1.0; 3],
            0.0,
        );
        out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..1);
        // The inset: 1.6 degrees around the Moon.
        let inset = Cam::stereo(sky::look(moon, ecl_pole), 0.75, 1.0);
        let mut li = l.clone();
        li.mw = 0.0;
        li.groups = [[0.0; 4]; 16];
        let sz = 0.36;
        let rect = [0.97 - sz / k.aspect, 0.08, sz / k.aspect, sz];
        out.push_view(
            &inset,
            &li,
            k,
            rect,
            Draw {
                spheres: true,
                ..Draw::default()
            },
            0..1,
        );
        let lit = (1.0 - astro::separation(moon, sun).cos()) * 50.0;
        let x = rect[0] * k.w;
        let y = (rect[1] + rect[3]) * k.h + 12.0 * hud.unit;
        hud.text_at(
            &Line::of(format_args!("{}  {:.0}% LIT", date(jd), lit)),
            x,
            y,
            2.0,
            [1.0, 1.0, 0.9, 0.9],
            st + 7.5,
            0.6,
        );
        planet_labels(k, &cam, hud, jd, 0.9, st + 7.5);
    }
}

fn s_retrograde(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let j0 = astro::julian(2026, 11, 1, 0.0);
    let j1 = astro::julian(2027, 6, 20, 0.0);
    let v = smooth(0.0, 0.92, k.u);
    let jd = lerp(j0, j1, v);
    let mut l = Look {
        mag_ref: 2.4,
        exposure: 1.1,
        ..Look::default()
    };
    let centre = astro::radec(10.25 * 15.0 * DEG, 13.5 * DEG);
    let cam = Cam::stereo(sky::look(centre, DVec3::Z), lerp(34.0, 26.0, k.u), k.aspect);
    l.group(G_FIGURES, 0.4, false, 1.2, 1.0);
    l.group(G_ECLIPTIC, 0.5, false, 1.2, 1.0);
    l.group(G_RADEC, 0.2, false, 1.0, 1.0);
    l.group(G_PATH, 1.0, false, 2.4, 1.0);
    // The paths so far, a point a day; stationary points where RA turns.
    let st = (k.t - k.local) as f32;
    let mut turns = Vec::new();
    for (p, col) in [
        (Planet::Mars, [1.6, 0.55, 0.3, 1.0]),
        (Planet::Jupiter, [1.2, 1.0, 0.6, 0.7]),
    ] {
        let mut prev: Option<(DVec3, f64)> = None;
        let mut d = j0;
        while d <= jd {
            let g = astro::planet_geocentric(p, d).normalize();
            let (ra, _) = astro::to_radec(g);
            if let Some((pg, pra)) = prev {
                out.seg(pg * sky::FAR, g * sky::FAR, G_PATH, col);
                let dra = (ra - pra + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                if let Some(&(_, _, last)) = turns.last()
                    && p == Planet::Mars
                    && (dra > 0.0) != last
                {
                    turns.push((g, d, dra > 0.0));
                } else if turns.is_empty() && p == Planet::Mars {
                    turns.push((g, d, dra > 0.0));
                }
            }
            prev = Some((g, ra));
            d += 1.0;
        }
    }
    planet_stars(out, jd);
    out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..0);
    for (g, d, prograde) in turns.iter().skip(1) {
        if let Some(px) = cam.px_of(*g, k.w, k.h) {
            let s = Line::of(format_args!(
                "{} {}",
                if *prograde { "DIRECT" } else { "RETROGRADE" },
                date(*d)
            ));
            hud.label(
                &s,
                [px[0], px[1] + 26.0 * hud.unit],
                1.6,
                [1.4, 0.8, 0.5, 0.9],
                st + 1.0,
            );
        }
    }
    planet_labels(k, &cam, hud, jd, 1.0, st + 0.5);
    star_labels(k, &cam, hud, 1.5, 0.7, st + 1.0);
    let s = date(jd);
    let w = hud.width(&s, 4.0);
    hud.text_at(
        &s,
        hud.w - w - 60.0 * hud.unit,
        90.0 * hud.unit,
        4.0,
        [1.4, 1.2, 0.9, 0.9],
        st + 0.3,
        0.9,
    );
}

/// The total solar eclipse of 12 August 2026 from Burgos. The geometry is
/// computed; the timing is squeezed: an hour of partial phase, then
/// totality on the downbeat after the breath.
fn s_eclipse(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let guess = astro::julian(2026, 8, 12, 18.0 + 28.0 / 60.0);
    let (tmax, _) = astro::closest_approach(BURGOS, guess, 1.0);
    // Song time: bar 48 (local 8 s) is second contact.
    let moon_r =
        |jd: f64| (astro::MOON_RADIUS_KM / astro::moon_topocentric_km(BURGOS, jd).length()).asin();
    let sun_r =
        |jd: f64| (astro::SUN_RADIUS_KM / astro::sun_topocentric_km(BURGOS, jd).length()).asin();
    let sep = |jd: f64| {
        astro::separation(
            astro::moon_topocentric_km(BURGOS, jd),
            astro::sun_topocentric_km(BURGOS, jd),
        )
    };
    // Find second contact by bisection before the maximum.
    let (mut a, mut b) = (tmax - 0.05, tmax);
    for _ in 0..40 {
        let m = (a + b) / 2.0;
        if sep(m) > moon_r(m) - sun_r(m) {
            a = m;
        } else {
            b = m;
        }
    }
    let c2 = b;
    let loc = k.local;
    let jd = if loc < 8.0 {
        // Minutes to go, quickening: 70 min at the start to 0 at 8 s.
        c2 - (1.0 - loc / 8.0).powf(1.6) * 70.0 / 1440.0
    } else {
        c2 + (loc - 8.0) * 22.0 / 86400.0
    };
    let moon = astro::moon_topocentric_km(BURGOS, jd);
    let sun = astro::sun_topocentric_km(BURGOS, jd);
    let light = sun_uncovered(sun_r(jd), moon_r(jd), sep(jd));
    let mut l = Look::default();
    l.on_earth(BURGOS, jd, light.max(1e-5));
    l.exposure = 1.0;
    l.corona = (1.0 - smooth(0.0, 0.004, light)) as f32 * 1.0;
    let (pole, mer) = moon_frame(jd);
    let fov = lerp(9.0, 2.2, smooth(0.0, 6.0, loc));
    let cam = Cam::stereo(
        sky::look(sun, l.horizon.map(|h| h.row(2)).unwrap_or(DVec3::Z)),
        fov,
        k.aspect,
    );
    out.sphere(
        sun,
        astro::SUN_RADIUS_KM,
        DVec3::Z,
        DVec3::X,
        K_SUN,
        [3.0, 0.0, 0.0],
        0.0,
    );
    out.sphere(
        moon,
        astro::MOON_RADIUS_KM,
        pole,
        mer,
        K_MOON,
        [0.02; 3],
        0.0,
    );
    out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..2);
    // The diamond ring: the last bead of sunlight flares.
    let ring = ((light * 400.0).min(1.0) * (1.0 - smooth(0.0, 0.06, light))) as f32;
    sun_flare(out, &cam, k, sun, 0.08 * light as f32 + ring * 0.8);
    let st = (k.t - k.local) as f32;
    let lines = [
        clock(jd),
        Line::of(format_args!("SUN COVERED {:.1}%", (1.0 - light) * 100.0)),
        Line::of(format_args!(
            "MOON {:.2}' / SUN {:.2}'",
            moon_r(jd) / DEG * 60.0,
            sun_r(jd) / DEG * 60.0
        )),
        Line::of(format_args!("SUN ALT {:+.1}", l.sun_alt)),
    ];
    for (i, s) in lines.iter().enumerate() {
        let w = hud.width(s, 2.0);
        hud.text_at(
            s,
            hud.w - w - 60.0 * hud.unit,
            (90.0 + i as f32 * 24.0) * hud.unit,
            2.0,
            [0.8, 0.9, 1.0, 0.85],
            st + 0.4,
            0.5,
        );
    }
    if loc > 8.2 {
        hud.centred(
            "TOTALITY",
            hud.h * 0.16,
            5.0,
            [1.6, 1.5, 1.3, 1.0],
            st + 8.2,
            1.4,
        );
    }
}

fn s_precession(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    // From 2026 back to 3000 BC, then forward to AD 14000.
    let u = k.u;
    let year = if u < 0.35 {
        lerp(2026.0, -3000.0, smooth(0.0, 0.35, u))
    } else {
        lerp(-3000.0, 14000.0, smooth(0.35, 0.95, u))
    };
    let years = year - 2000.0;
    let pole = astro::precession(years).transpose() * DVec3::Z;
    let ecl_pole = astro::ecl_to_eq(DVec3::Z);
    let mut l = Look {
        mag_ref: 2.0,
        ..Look::default()
    };
    let cam = Cam::stereo(sky::look(ecl_pole, sky::galactic_centre()), 78.0, k.aspect);
    l.group(G_FIGURES, 0.45, false, 1.2, 1.0);
    l.group(G_PRECESSION, 0.9, false, 2.0, 1.0);
    l.group(G_MARKS, 1.0, false, 2.2, 1.0);
    // The equator grid of the date: circles about the moving pole.
    let e1 = pole.cross(ecl_pole).normalize_or_zero();
    let e2 = pole.cross(e1);
    for dec in [80.0f64, 70.0, 60.0, 50.0] {
        let r = (90.0 - dec) * DEG;
        let n = 96;
        for i in 0..n {
            let a0 = i as f64 / n as f64 * std::f64::consts::TAU;
            let a1 = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
            let p0 = pole * r.cos() + (e1 * a0.cos() + e2 * a0.sin()) * r.sin();
            let p1 = pole * r.cos() + (e1 * a1.cos() + e2 * a1.sin()) * r.sin();
            out.seg(p0 * sky::FAR, p1 * sky::FAR, G_MARKS, [0.3, 0.6, 1.2, 0.5]);
        }
    }
    for i in 0..12 {
        let a = f64::from(i) / 12.0 * std::f64::consts::TAU;
        let dir = e1 * a.cos() + e2 * a.sin();
        let p0 = (pole * (4.0 * DEG).cos() + dir * (4.0 * DEG).sin()) * sky::FAR;
        let p1 = (pole * (40.0 * DEG).cos() + dir * (40.0 * DEG).sin()) * sky::FAR;
        out.seg(p0, p1, G_MARKS, [0.3, 0.6, 1.2, 0.35]);
    }
    // The pole itself: a cross.
    for (a, b) in [(e1, -e1), (e2, -e2)] {
        let s = 1.2 * DEG;
        out.seg(
            (pole + a * s).normalize() * sky::FAR,
            (pole + b * s).normalize() * sky::FAR,
            G_MARKS,
            [1.8, 1.4, 0.6, 1.0],
        );
    }
    out.push_view(&cam, &l, k, full(), sky_draw(k.world.catalogue), 0..0);
    let st = (k.t - k.local) as f32;
    if let Some(px) = cam.px_of(pole, k.w, k.h) {
        hud.label(
            "NORTH CELESTIAL POLE",
            px,
            1.8,
            [1.6, 1.3, 0.6, 1.0],
            st + 0.5,
        );
    }
    // Which bright star is nearest the pole now?
    let near = k
        .world
        .stars
        .iter()
        .map(|(n, p, _)| (n, astro::separation(*p, pole)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    for name in ["POLARIS", "THUBAN", "VEGA", "DENEB", "ALDERAMIN"] {
        let p = k.world.star(name);
        if let Some(px) = cam.px_of(p, k.w, k.h) {
            let hot = near.is_some_and(|(n, d)| n.as_str() == name && d < 6.0 * DEG);
            let col = if hot {
                [1.8, 1.6, 0.8, 1.0]
            } else {
                [0.8, 0.9, 1.1, 0.7]
            };
            hud.label(name, px, if hot { 2.4 } else { 1.7 }, col, st + 0.8);
        }
    }
    let ys = if year < 0.0 {
        Line::of(format_args!("{} BC", (-year).round() as i64 + 1))
    } else {
        Line::of(format_args!("AD {}", year.round() as i64))
    };
    let w = hud.width(&ys, 5.0);
    hud.text_at(
        &ys,
        hud.w - w - 60.0 * hud.unit,
        80.0 * hud.unit,
        5.0,
        [1.5, 1.3, 0.8, 1.0],
        st + 0.2,
        1.0,
    );
}

// ---------------------------------------------------------------- act III

/// The look of the Earth and the Moon seen from `eye` (geocentric km) at
/// `jd`: lit by the real Sun, the stars behind.
fn earth_moon(eye: DVec3, jd: f64) -> Look {
    let sun = astro::sun_geocentric(jd) * astro::AU_KM;
    Look {
        lcam: eye,
        sun: sun - eye,
        mag_ref: 2.5,
        exposure: 0.5,
        mw: 0.6,
        eye: sky::to_space(eye) / UNIT_KM,
        era: astro::gmst(jd),
        ..Look::default()
    }
}

fn earth_moon_draw(stars: u32) -> Draw {
    Draw {
        sky: true,
        stars: 0..stars,
        globe: true,
        spheres: true,
        ..Draw::default()
    }
}

/// The Earth as the engine's globe, turned by the Earth rotation angle
/// `era` under the ecliptic space: Blue Marble, lit, with the glint and
/// the air of the demo's own Earth (no clouds or city lights).
fn earth(era: f64) -> GlobeU {
    let s = Space::Ecliptic { era };
    let axis = |v: DVec3| s.to_globe(v).as_vec3().extend(0.0);
    GlobeU {
        to_planet: glam::Mat4::from_cols(axis(DVec3::X), axis(DVec3::Y), axis(DVec3::Z), glam::Vec4::W).to_cols_array_2d(),
        look: [1.0, 0.0, 0.0, 1.0],
        ..GlobeU::default()
    }
}

/// Where the Moon and the Sun are at layer time `t` (the Earthrise's
/// evening, as [`layer`] draws them), on the engine's globe: the Moon's
/// centre in Earth radii, and the direction to the Sun.
pub fn moon_and_sun(t: f64) -> (DVec3, DVec3) {
    let jd = tonight(20.0) + t / 86400.0 * 60.0;
    let space = Space::Ecliptic { era: astro::gmst(jd) };
    let moon = space.to_globe(sky::to_space(astro::moon_geocentric_km(jd)) / UNIT_KM);
    let sun = astro::sun_geocentric(jd);
    let sun = (space.to_globe(sky::to_space(sun)) - space.to_globe(DVec3::ZERO)).normalize_or(DVec3::X);
    (moon, sun)
}

/// The Earth and the Moon alone (no titles), lit by the Sun of the
/// Earthrise's evening, from `camera` in any space: JOURNEY's opening.
pub fn layer(camera: &Camera, clock: Clock, size: [u32; 2], world: &World) -> FrameDesc {
    let jd = tonight(20.0) + clock.t / 86400.0 * 60.0;
    let era = match camera.space {
        Space::Ecliptic { era } => era,
        Space::Globe | Space::Local(_) => astro::gmst(jd),
    };
    let space = Space::Ecliptic { era };
    let camera = Camera {
        far: None,
        ..camera.to_space(space)
    };
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let k = Ctx {
        t: clock.t,
        local: clock.t,
        u: 0.0,
        dur: 1.0,
        w,
        h,
        aspect: w / h,
        p: audio::Pulse::default(),
        world,
    };
    let eye = sky::from_space(camera.eye) * UNIT_KM;
    let mut l = earth_moon(eye, jd);
    l.era = era;
    let fwd = sky::from_space(camera.target - camera.eye);
    let cam = Cam::persp(sky::look(fwd, sky::from_space(camera.up)), camera.fov, k.aspect);
    let mut out = Out::new(PostU {
        a: [1.0, 0.0, 0.0, 0.0],
        b: [clock.t as f32, 0.3, 0.5, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    });
    let (pole, mer) = moon_frame(jd);
    out.sphere(astro::moon_geocentric_km(jd) - eye, astro::MOON_RADIUS_KM, pole, mer, K_MOON, [1.0; 3], 0.0);
    out.globe = Some(earth(era));
    out.push(camera, &cam, &l, &k, full(), earth_moon_draw(world.catalogue), 0..1);
    out.finish(clock, Vec::new())
}

/// Over the Moon's limb, the Earth rises: both lit by the real Sun of
/// this evening, so the Earth is the crescent it really is.
fn s_earthrise(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(20.0) + k.local / 86400.0 * 60.0;
    let moon = astro::moon_geocentric_km(jd);
    let sun = astro::sun_geocentric(jd) * astro::AU_KM;
    let e = (-moon).normalize();
    let (pole, mer) = moon_frame(jd);
    let p = pole.cross(e).normalize();
    // Orbit 110 km up; the Earth climbs from behind the limb.
    let r = astro::MOON_RADIUS_KM + 110.0;
    let phi = lerp(114.0, 105.5, k.u) * DEG;
    let n = e * phi.cos() + p * phi.sin();
    let cam_pos = moon + n * r;
    let to_earth = (-cam_pos).normalize();
    let fwd_h = (to_earth - n * to_earth.dot(n)).normalize();
    let fwd = (fwd_h * (19.0 * DEG).cos() - n * (19.0 * DEG).sin()).normalize();
    // A pinhole lens (at 16 degrees the stereographic one is the same
    // picture): the engine's globe is traced through it.
    let cam = Cam::persp(sky::look(fwd, n), 16.0, k.aspect);
    let l = earth_moon(cam_pos, jd);
    out.sphere(moon - cam_pos, astro::MOON_RADIUS_KM, pole, mer, K_MOON, [1.0; 3], 0.0);
    out.globe = Some(earth(l.era));
    out.push_view(&cam, &l, k, full(), earth_moon_draw(k.world.catalogue), 0..1);
    let st = (k.t - k.local) as f32;
    // The Earth's phase angle is the Sun-Earth-Moon angle.
    let lit = (1.0 + astro::separation(sun, moon).cos()) * 50.0;
    // Where on the Moon the camera is: latitude and longitude of the
    // ground below, in the Moon's own frame (libration included).
    let east = pole.cross(mer);
    let below = (cam_pos - moon).normalize();
    let blat = below.dot(pole).clamp(-1.0, 1.0).asin() / DEG;
    let blon = below.dot(east).atan2(below.dot(mer)) / DEG;
    let lines = [
        Line::of(format_args!("EARTH {:.0}% LIT / {:.0} KM AWAY", lit, cam_pos.length())),
        Line::of(format_args!(
            "OVER {:.1}{} {:.1}{} / LRO LROC + LOLA RELIEF",
            blat.abs(),
            if blat >= 0.0 { "N" } else { "S" },
            blon.abs(),
            if blon >= 0.0 { "E" } else { "W" }
        )),
    ];
    for (i, s) in lines.iter().enumerate() {
        let w = hud.width(s, 2.0);
        hud.text_at(
            s,
            hud.w - w - 60.0 * hud.unit,
            (90.0 + 24.0 * i as f32) * hud.unit,
            2.0,
            [0.8, 0.9, 1.0, 0.85],
            st + 1.0,
            0.5,
        );
    }
}

/// The solar system to scale, from above the ecliptic, as time speeds up.
fn s_orrery(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    // Days per second rising from 4 to 900; integrate for the date.
    let days = 4.0 * k.local + (900.0 - 4.0) * (k.local.powi(3) / (3.0 * k.dur * k.dur));
    let jd = tonight(20.0) + days;
    let dist = 3.2 * (40.0f64 / 3.2).powf(smooth(0.1, 0.9, u));
    let ecl_pole = astro::ecl_to_eq(DVec3::Z);
    let x = astro::ecl_to_eq(DVec3::X);
    let spin = (200.0 + k.local * 3.0) * DEG;
    let elev = lerp(55.0, 35.0, u) * DEG;
    let dir =
        (x * spin.cos() + ecl_pole.cross(x) * spin.sin()) * elev.cos() + ecl_pole * elev.sin();
    let cam_pos = dir * dist;
    let cam = Cam::stereo(sky::look(-cam_pos, ecl_pole), 62.0, k.aspect);
    // Background: the real sky from here (directions only).
    let lb = Look {
        mag_ref: 1.9,
        mw: 0.8,
        ..Look::default()
    };
    out.push_view(
        &cam,
        &lb,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            ..Draw::default()
        },
        0..0,
    );
    // The system: orbits and planets in AU (the star camera sits at the
    // eye, so the planets' brightness falls with distance).
    let mut l = Look {
        scam: cam_pos,
        lcam: cam_pos,
        mag_ref: 1.0,
        mw: 0.0,
        ..Look::default()
    };
    l.group(G_ORBITS, 0.8, true, 1.6, 1.0);
    let first = out.spheres.len();
    let colours: [[f32; 4]; 8] = [
        [0.8, 0.8, 0.8, 1.0],
        [1.2, 1.0, 0.6, 1.0],
        [0.4, 0.8, 1.6, 1.0],
        [1.5, 0.5, 0.3, 1.0],
        [1.3, 1.0, 0.7, 1.0],
        [1.2, 1.1, 0.6, 1.0],
        [0.5, 1.2, 1.3, 1.0],
        [0.4, 0.6, 1.6, 1.0],
    ];
    let st = (k.t - k.local) as f32;
    for (i, (p, col)) in astro::PLANETS.iter().zip(colours).enumerate() {
        let period = p.period_years() * 365.25;
        let n = 360;
        let pulse = k.p.orbit.get(i).copied().unwrap_or(0.0);
        let c = [
            col[0] * (1.0 + pulse),
            col[1] * (1.0 + pulse),
            col[2] * (1.0 + pulse),
            0.5 + 0.5 * pulse,
        ];
        for s in 0..n {
            let a = p.helio(jd + period * s as f64 / n as f64);
            let b = p.helio(jd + period * (s + 1) as f64 / n as f64);
            // Fade the orbit behind the planet: the path ahead is brighter.
            let f = 1.0 - s as f32 / n as f32 * 0.7;
            out.seg(a, b, G_ORBITS, [c[0] * f, c[1] * f, c[2] * f, c[3]]);
        }
        let pos = p.helio(jd);
        let (_, rgb) = p.look();
        // Brightness as seen from the eye, plus the beat of its voice.
        let m = astro::planet_magnitude(*p, jd).min(1.0) - 2.5 * f64::from(pulse);
        out.star(pos, m - 1.8, (pos - cam_pos).length().max(1e-3), rgb);
        if let Some(px) = cam.px_of(pos - cam_pos, k.w, k.h) {
            let lab = Line::of(format_args!(
                "{} {:.1}{}",
                p.name(),
                if period < 1000.0 {
                    period
                } else {
                    period / 365.25
                },
                if period < 1000.0 { "D" } else { "Y" }
            ));
            hud.label(
                &lab,
                px,
                1.5,
                [col[0], col[1], col[2], 0.8 * (0.5 + pulse)],
                st + 0.6 + i as f32 * 0.2,
            );
        }
    }
    // The Sun.
    out.star(DVec3::ZERO, -24.5, 1.0, [1.0, 0.9, 0.75]);
    out.sphere(
        -cam_pos,
        astro::SUN_RADIUS_KM / astro::AU_KM,
        ecl_pole,
        x,
        K_SUN,
        [3.0, 0.0, 0.0],
        0.0,
    );
    let _ = first;
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            dyn_stars: true,
            dyn_segs: true,
            ..Draw::default()
        },
        0..0,
    );
    sun_flare(out, &cam, k, -cam_pos, 0.07);
    let s = date(jd);
    let w = hud.width(&s, 4.0);
    hud.text_at(
        &s,
        hud.w - w - 60.0 * hud.unit,
        90.0 * hud.unit,
        4.0,
        [1.3, 1.2, 0.9, 0.9],
        st + 0.2,
        0.9,
    );
    let s2 = "VENUS:EARTH 13:8   JUPITER:SATURN 5:2";
    hud.text_at(
        s2,
        60.0 * hud.unit,
        90.0 * hud.unit,
        2.0,
        [0.9, 1.0, 1.2, 0.8 * smooth(0.3, 0.4, u) as f32],
        st + 5.0,
        0.6,
    );
}

/// Saturn with the Sun where it really is, its pole where it really points.
fn s_saturn(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(20.0);
    let sat_h = Planet::Saturn.helio(jd);
    let sun_dir = (-sat_h).normalize();
    let pole = astro::radec(40.589 * DEG, 83.537 * DEG);
    let r = Planet::Saturn.radius_km();
    // Swing around and across the ring plane.
    let e1 = pole.cross(sun_dir).normalize();
    let e2 = pole.cross(e1);
    let az = lerp(-70.0, 40.0, k.u) * DEG;
    let el = lerp(28.0, -6.0, smooth(0.0, 1.0, k.u)) * DEG;
    let dist = lerp(5.5, 3.6, smooth(0.0, 1.0, k.u)) * r;
    let dir = (-e2 * az.cos() + e1 * az.sin()) * el.cos() + pole * el.sin();
    let cam_pos = dir * dist;
    let fwd = (-cam_pos).normalize();
    let cam = Cam::stereo(sky::look(fwd + e1 * 0.12, pole), 58.0, k.aspect);
    let l = Look {
        lcam: cam_pos,
        sun: sun_dir * astro::AU_KM * sat_h.length() - cam_pos,
        mag_ref: 2.2,
        exposure: 0.8,
        ..Look::default()
    };
    out.sphere(-cam_pos, r, pole, sun_dir, K_SATURN, [1.0; 3], 2.4);
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            spheres: true,
            ..Draw::default()
        },
        0..1,
    );
    let st = (k.t - k.local) as f32;
    let tilt = 90.0 - astro::separation(pole, -sun_dir) / DEG;
    let s = Line::of(format_args!("RINGS TILTED {:+.1} DEG TO THE SUN", tilt));
    let w = hud.width(&s, 2.0);
    hud.text_at(
        &s,
        hud.w - w - 60.0 * hud.unit,
        90.0 * hud.unit,
        2.0,
        [1.0, 0.95, 0.8, 0.85],
        st + 0.8,
        0.5,
    );
}

/// Pulling away from the Sun until it is one star among many.
fn s_leaving(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    const AU_PC: f64 = 4.848_137e-6;
    let dist_pc = 30.0 * AU_PC * (2.0 / (30.0 * AU_PC)).powf(smooth(0.0, 1.0, u));
    let ecl_pole = astro::ecl_to_eq(DVec3::Z);
    let dir = (astro::ecl_to_eq(DVec3::X) * 0.6 + ecl_pole * 0.8).normalize();
    let cam_pos = dir * dist_pc;
    let cam = Cam::stereo(sky::look(-cam_pos, ecl_pole), 60.0, k.aspect);
    let mut l = Look {
        scam: cam_pos,
        lcam: cam_pos / AU_PC,
        mag_ref: 1.7,
        ..Look::default()
    };
    l.group(
        G_ORBITS,
        0.8 * (1.0 - smooth(0.4, 0.8, u)) as f32,
        true,
        1.4,
        1.0,
    );
    let jd = tonight(20.0);
    for p in astro::PLANETS {
        let period = p.period_years() * 365.25;
        for s in 0..128 {
            let a = p.helio(jd + period * s as f64 / 128.0);
            let b = p.helio(jd + period * (s + 1) as f64 / 128.0);
            out.seg(a, b, G_ORBITS, [0.5, 0.8, 1.3, 0.6]);
        }
    }
    // The Sun: absolute magnitude 4.83 at 10 pc.
    out.star(DVec3::ZERO, 4.83, 10.0, crate::ephemeris::data::bv_to_rgb(0.65));
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            dyn_stars: true,
            dyn_segs: true,
            ..Draw::default()
        },
        0..0,
    );
    let st = (k.t - k.local) as f32;
    if let Some(px) = cam.px_of(-cam_pos, k.w, k.h) {
        let au = dist_pc / AU_PC;
        let s = if au < 2000.0 {
            Line::of(format_args!("THE SUN FROM {au:.0} AU"))
        } else {
            Line::of(format_args!(
                "THE SUN FROM {:.2} PC / {:.1} LIGHT YEARS",
                dist_pc,
                dist_pc * 3.2616
            ))
        };
        hud.label(&s, px, 2.0, [1.5, 1.3, 0.8, 1.0], st + 0.3);
    }
    let _ = hud.unit;
}

// ---------------------------------------------------------------- act IV

/// Orion from the side: the figure is a projection. Sight lines from the
/// Sun to each of its stars fan out as the camera moves away from the
/// line of sight, and each star's distance is labelled.
fn s_neighbourhood(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let w = k.world;
    let mid = w
        .orion_stars
        .iter()
        .fold(DVec3::ZERO, |a, s| a + s.0.normalize())
        .normalize_or(DVec3::X);
    let side = mid.cross(DVec3::Z).normalize();
    let up = side.cross(mid);
    // Out sideways and a little up, 300 pc, aimed at the figure's middle.
    let a = smooth(0.1, 0.9, u);
    let cam_pos = (side * 300.0 + up * 70.0 - mid * 40.0) * a;
    let target = mid * 330.0;
    let cam = Cam::stereo(
        sky::look(target - cam_pos, up),
        lerp(42.0, 78.0, a),
        k.aspect,
    );
    let mut l = Look {
        scam: cam_pos,
        lcam: cam_pos,
        mag_ref: 1.6,
        exposure: 1.2,
        ..Look::default()
    };
    // The figure, and the sight lines from the Sun (both in parsecs).
    let beat = k.p.kick * 0.3;
    l.group(G_PATH, 0.9 + beat, true, 1.8, 1.0);
    l.group(G_MARKS, 0.3 * smooth(0.12, 0.3, u) as f32, true, 0.8, 1.0);
    for (p, q) in &w.orion {
        out.seg(*p, *q, G_PATH, [0.45, 0.75, 1.5, 1.0]);
    }
    for (p, _, _) in &w.orion_stars {
        out.seg(DVec3::ZERO, *p, G_MARKS, [1.4, 0.7, 0.25, 0.8]);
    }
    out.star(DVec3::ZERO, 4.83, 10.0, crate::ephemeris::data::bv_to_rgb(0.65));
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..w.catalogue,
            dyn_stars: true,
            dyn_segs: true,
            ..Draw::default()
        },
        0..0,
    );
    let st = (k.t - k.local) as f32;
    let label_a = smooth(0.05, 0.15, u) as f32;
    for (i, (p, name, mag)) in w.orion_stars.iter().enumerate() {
        if *mag > 3.6 {
            continue;
        }
        if let Some(px) = cam.px_of(*p - cam_pos, k.w, k.h) {
            let ly = p.length() * 3.2616;
            let s = if name.is_empty() {
                Line::of(format_args!("{ly:.0} LY"))
            } else {
                Line::of(format_args!("{name} {ly:.0} LY"))
            };
            hud.label(
                &s,
                px,
                1.6,
                [0.9, 1.0, 1.2, 0.85 * label_a],
                st + 0.8 + i as f32 * 0.08,
            );
        }
    }
    if let Some(px) = cam.px_of(-cam_pos, k.w, k.h) {
        hud.label("SOL", px, 2.0, [1.6, 1.3, 0.6, 1.0], st + 2.0);
    }
    let (near, far) = w
        .orion_stars
        .iter()
        .filter(|s| s.2 <= 3.6)
        .map(|s| s.0.length() * 3.2616)
        .fold((f64::MAX, 0.0f64), |(a, b), d| (a.min(d), b.max(d)));
    let note = Line::of(format_args!(
        "ONE FIGURE ON THE SKY: ITS STARS LIE {near:.0} TO {far:.0} LIGHT YEARS AWAY"
    ));
    hud.text_at(
        &note,
        60.0 * hud.unit,
        90.0 * hud.unit,
        2.0,
        [0.9, 0.95, 1.1, 0.85 * smooth(0.35, 0.45, u) as f32],
        st + 6.0,
        0.6,
    );
}

fn s_galaxy(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let gnp = sky::galactic_pole();
    let gc = sky::galactic_centre();
    let centre = gc * sky::R_SUN_PC;
    // From just above the Sun, up and out until the spiral shows.
    let a = smooth(0.0, 1.0, u);
    let height = 300.0 * (42_000.0f64 / 300.0).powf(a);
    let toward = lerp(0.0, 0.85, a);
    let cam_pos = centre * toward + gnp * height + gc.cross(gnp) * (height * 0.25);
    let target = centre * lerp(0.3, 0.72, a);
    let cam = Cam::stereo(sky::look(target - cam_pos, -gc), 70.0, k.aspect);
    let mut l = Look {
        scam: cam_pos,
        mag_ref: 1.8,
        mw: (1.0 - smooth(0.0, 0.3, u)) as f32,
        exposure: 0.9,
        ..Look::default()
    };
    let local_stars = (1.0 - smooth(0.1, 0.35, u)) as f32;
    l.star_alpha = 1.0;
    let mut lg = l.clone();
    lg.mag_ref = (lerp(-10.0, -5.6, smooth(0.0, 0.6, u))) as f32;
    lg.volume = 0.0;
    lg.sprite = 0.7;
    lg.mw = 0.0;
    l.volume = smooth(0.15, 0.45, u) as f32;
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            sky: true,
            volume: true,
            stars: 0..((k.world.catalogue as f32 * local_stars) as u32),
            ..Draw::default()
        },
        0..0,
    );
    out.push_view(
        &cam,
        &lg,
        k,
        full(),
        Draw {
            galaxy: true,
            ..Draw::default()
        },
        0..0,
    );
    let st = (k.t - k.local) as f32;
    if let Some(px) = cam.px_of(-cam_pos, k.w, k.h) {
        hud.label(
            "YOU ARE HERE",
            px,
            2.2,
            [1.6, 1.4, 0.7, smooth(0.35, 0.5, u) as f32],
            st + 4.0,
        );
    }
    if let Some(px) = cam.px_of(centre - cam_pos, k.w, k.h) {
        hud.label(
            "SGR A*",
            px,
            2.0,
            [1.6, 0.8, 0.6, smooth(0.6, 0.75, u) as f32],
            st + 7.0,
        );
    }
    let s = Line::of(format_args!("{:.1} KPC ABOVE THE DISC", height / 1000.0));
    let w = hud.width(&s, 2.0);
    hud.text_at(
        &s,
        hud.w - w - 60.0 * hud.unit,
        90.0 * hud.unit,
        2.0,
        [0.8, 0.9, 1.0, 0.85],
        st + 0.5,
        0.5,
    );
    let note =
        "A MODEL: FOUR ARMS, A BAR, DUST LANES, H II REGIONS. NO ONE HAS SEEN IT FROM OUTSIDE";
    hud.text_at(
        note,
        60.0 * hud.unit,
        90.0 * hud.unit,
        1.8,
        [0.8, 0.85, 1.0, 0.7 * smooth(0.4, 0.5, u) as f32],
        st + 5.0,
        0.5,
    );
}

fn s_hole(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let axis = sky::galactic_pole();
    let gc = sky::galactic_centre();
    let e1 = axis.cross(gc).normalize();
    let ang = (lerp(-40.0, 40.0, u)) * DEG;
    let inc = lerp(14.0, 5.0, smooth(0.0, 1.0, u)) * DEG;
    let dist = lerp(32.0, 18.0, smooth(0.0, 1.0, u));
    let dir = (e1 * ang.cos() + gc * ang.sin()) * inc.cos() + axis * inc.sin();
    let cam_pos = dir * dist;
    let fwd = (-cam_pos).normalize();
    let cam = Cam::stereo(sky::look(fwd, axis), 60.0, k.aspect);
    let l = Look {
        lcam: cam_pos,
        axis,
        mw: 1.0,
        hole: [
            smooth(0.0, 0.6, k.local) as f32,
            1.0 + k.p.kick * 0.5,
            0.0,
            k.local as f32,
        ],
        ..Look::default()
    };
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            hole: true,
            ..Draw::default()
        },
        0..0,
    );
    let st = (k.t - k.local) as f32;
    // Which side of the disc comes towards us: the orbit runs about the
    // axis, so of two points across the line of sight one approaches.
    let across = axis.cross(fwd).normalize();
    for (sign, mut name) in [
        (1.0, "APPROACHING: BLUESHIFTED, BRIGHTER"),
        (-1.0, "RECEDING: REDSHIFTED, DIMMER"),
    ] {
        let q = across * 9.0 * sign;
        let v = axis.cross(q);
        let towards = v.dot(cam_pos - q) > 0.0;
        if !towards && sign > 0.0 {
            name = "RECEDING: REDSHIFTED, DIMMER";
        } else if towards && sign < 0.0 {
            name = "APPROACHING: BLUESHIFTED, BRIGHTER";
        }
        if let Some(px) = cam.px_of(q - cam_pos, k.w, k.h) {
            let w = hud.width(name, 1.6);
            let x = if px[0] < k.w * 0.5 {
                (px[0] - w * 0.5).max(60.0 * hud.unit)
            } else {
                (px[0] - w * 0.5).min(k.w - w - 60.0 * hud.unit)
            };
            hud.text_at(
                name,
                x,
                px[1] + 150.0 * hud.unit,
                1.6,
                [1.0, 0.9, 0.8, 0.8 * smooth(0.25, 0.4, u) as f32],
                st + 3.0,
                0.6,
            );
        }
    }
    let s = Line::of(format_args!(
        "{:.0} SCHWARZSCHILD RADII / ISCO 3 RS / PHOTON RING 1.5 RS / THIN DISC MODEL",
        dist
    ));
    let w = hud.width(&s, 1.8);
    hud.text_at(
        &s,
        hud.w - w - 60.0 * hud.unit,
        90.0 * hud.unit,
        1.8,
        [0.9, 0.8, 0.7, 0.8],
        st + 0.8,
        0.5,
    );
}

/// Jupiter and its four great moons, where the theory puts them, run on
/// to the next time two of their shadows lie on the clouds together.
fn s_jupiter(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let (who, t_ev) = (&k.world.shadows.0, k.world.shadows.1);
    // A day and a half before, slowing to the moment itself.
    let jd = t_ev - 1.5 * (1.0 - u).powf(2.6) - 0.05 * (1.0 - u);
    let (pole, mer) = astro::jupiter_orientation(jd);
    let jup = Planet::Jupiter.helio(jd) * astro::AU_KM;
    let to_earth = (astro::earth(jd) * astro::AU_KM - jup).normalize();
    let side = pole.cross(to_earth).normalize();
    let swing = lerp(-38.0, -3.0, smooth(0.0, 1.0, u)) * DEG;
    let elev = lerp(24.0, 2.0, smooth(0.0, 1.0, u)) * DEG;
    let dir = (to_earth * swing.cos() + side * swing.sin()) * elev.cos() + pole * elev.sin();
    let rj = astro::JUPITER_RADIUS_KM;
    // In to 14 radii (outside Europa's orbit, so the moons in transit are
    // in front of the camera), the lens narrowing as it comes.
    let close = smooth(0.05, 0.9, u);
    let dist = rj * 75.0 * (14.0f64 / 75.0).powf(close);
    let cam_pos = dir * dist;
    let cam = Cam::stereo(sky::look(-cam_pos, pole), lerp(40.0, 17.0, close), k.aspect);
    // The sky behind, by direction only.
    let lb = Look {
        mag_ref: 1.9,
        mw: 0.7,
        ..Look::default()
    };
    out.push_view(
        &cam,
        &lb,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            ..Draw::default()
        },
        0..0,
    );
    let mut l = Look {
        scam: cam_pos,
        lcam: cam_pos,
        sun: -jup - cam_pos,
        mag_ref: 1.0,
        mw: 0.0,
        exposure: 1.1,
        ..Look::default()
    };
    l.group(
        G_ORBITS,
        0.5 * (1.0 - smooth(0.6, 0.9, u)) as f32,
        true,
        1.3,
        1.0,
    );
    let first = out.spheres.len();
    out.sphere(-cam_pos, rj, pole, mer, K_JUPITER, [1.0; 3], 0.0);
    if let Some(j) = out.spheres.last_mut() {
        j.axis[3] = 0.064_87;
    }
    let tints = [
        [1.0, 0.82, 0.42],
        [0.95, 0.9, 0.8],
        [0.62, 0.58, 0.52],
        [0.42, 0.38, 0.33],
    ];
    let moons = astro::galilean_moons(jd);
    let st = (k.t - k.local) as f32;
    let periods = [1.769, 3.551, 7.155, 16.689];
    for (i, m) in moons.iter().enumerate() {
        let r = astro::GALILEAN_RADII_KM.get(i).copied().unwrap_or(2000.0);
        let tint = tints.get(i).copied().unwrap_or([1.0; 3]);
        let beat = k.p.moons.get(i).copied().unwrap_or(0.0);
        out.sphere(*m - cam_pos, r, pole, mer, K_GALILEAN, tint, 0.0);
        // A point of light while the disc is too small to see.
        let mag = 2.0 - 2.5 * f64::from(beat) * 0.6;
        out.star(
            *m,
            mag,
            2.0e6,
            [tint[0] * 1.2, tint[1] * 1.2, tint[2] * 1.2],
        );
        // Its orbit.
        let rad = m.length();
        let e1 = (*m - pole * m.dot(pole)).normalize_or_zero();
        let e2 = pole.cross(e1);
        let c = [
            0.5 + tint[0] * 0.6,
            0.5 + tint[1] * 0.6,
            0.6 + tint[2] * 0.6,
        ];
        for a in 0..128 {
            let a0 = f64::from(a) / 128.0 * std::f64::consts::TAU;
            let a1 = f64::from(a + 1) / 128.0 * std::f64::consts::TAU;
            let fade = 1.0 - a as f32 / 128.0 * 0.8;
            out.seg(
                (e1 * a0.cos() - e2 * a0.sin()) * rad,
                (e1 * a1.cos() - e2 * a1.sin()) * rad,
                G_ORBITS,
                [
                    c[0] * fade * (1.0 + beat),
                    c[1] * fade * (1.0 + beat),
                    c[2] * fade * (1.0 + beat),
                    0.8,
                ],
            );
        }
        if let Some(px) = cam.px_of(*m - cam_pos, k.w, k.h) {
            let name = astro::GALILEANS.get(i).copied().unwrap_or("");
            let period = periods.get(i).copied().unwrap_or(0.0);
            hud.label(
                &Line::of(format_args!("{name} {period:.2} D")),
                px,
                1.6,
                [
                    1.2 + beat,
                    1.1 + beat,
                    0.9 + beat,
                    0.85 * (1.0 - smooth(0.75, 0.9, u) as f32 * 0.6),
                ],
                st + 0.8 + i as f32 * 0.25,
            );
        }
    }
    let n_spheres = out.spheres.len() - first;
    out.push_view(
        &cam,
        &l,
        k,
        full(),
        Draw {
            dyn_stars: true,
            dyn_segs: true,
            spheres: true,
            ..Draw::default()
        },
        first..first + n_spheres,
    );
    let lines = [
        clock(jd),
        Line::of(format_args!("{:.0} JUPITER RADII OUT", dist / rj)),
        Line::from("CLOUDS: CASSINI MAP, DECEMBER 2000"),
    ];
    for (i, s) in lines.iter().enumerate() {
        let w = hud.width(s, 2.0);
        hud.text_at(
            s,
            hud.w - w - 60.0 * hud.unit,
            (90.0 + 24.0 * i as f32) * hud.unit,
            2.0,
            [0.8, 0.9, 1.0, 0.85],
            st + 0.4,
            0.5,
        );
    }
    hud.text_at(
        "IO : EUROPA : GANYMEDE = 1 : 2 : 4  (THE LAPLACE RESONANCE)",
        60.0 * hud.unit,
        90.0 * hud.unit,
        2.0,
        [
            0.9,
            1.0,
            1.2,
            0.8 * (smooth(0.15, 0.25, u) * (1.0 - smooth(0.6, 0.7, u))) as f32,
        ],
        st + 2.5,
        0.6,
    );
    if u > 0.62 {
        let mut names = who
            .iter()
            .filter_map(|&i| astro::GALILEANS.get(i).copied());
        let a = names.next().unwrap_or("");
        let s = match names.next() {
            Some(b) => Line::of(format_args!("{a} AND {b}: TWO SHADOWS ON JUPITER")),
            None => Line::of(format_args!("{a}'S SHADOW ON JUPITER")),
        };
        hud.centred(&s, hud.h * 0.12, 3.0, [1.5, 1.3, 0.9, 1.0], st + 7.6, 1.0);
    }
}

/// Past the galaxy, past everything: the microwave background, the light
/// of the young universe, measured by WMAP; the sky unrolls one last time.
fn s_cmb(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let u = k.u;
    let gc = sky::galactic_centre();
    let gnp = sky::galactic_pole();
    let mut cam = Cam::stereo(
        sky::look(gc, gnp),
        lerp(110.0, 160.0, smooth(0.0, 0.45, u)),
        k.aspect,
    );
    cam.mode = [M_STEREO, M_MOLLWEIDE];
    cam.mix = smooth(0.42, 0.85, u) as f32;
    cam.scale[1] = k.aspect * 0.96;
    let gone = smooth(0.08, 0.38, u) as f32;
    let mut l = Look {
        mag_ref: 2.2,
        star_alpha: 1.0 - gone,
        mw: 1.4 * (1.0 - gone),
        cmb: smooth(0.12, 0.42, u) as f32 * (1.0 + 0.15 * k.p.bell),
        ..Look::default()
    };
    l.group(
        G_GALACTIC,
        0.6 * (1.0 - smooth(0.2, 0.5, u)) as f32,
        false,
        1.4,
        1.0,
    );
    let mut draw = sky_draw(k.world.catalogue);
    draw.spheres = false;
    draw.static_segs = true;
    out.push_view(&cam, &l, k, full(), draw, 0..0);
    let st = (k.t - k.local) as f32;
    let u_ = hud.unit;
    let a = smooth(0.35, 0.5, u) as f32;
    hud.text_at(
        "2.725 K, EVERYWHERE / DIPOLE AND GALAXY REMOVED (ILC)",
        60.0 * u_,
        90.0 * u_,
        2.0,
        [0.9, 0.95, 1.1, 0.85 * a],
        st + 4.5,
        0.6,
    );
    let b = smooth(0.6, 0.75, u) as f32;
    hud.text_at(
        "-0.3 MK COLDER",
        60.0 * u_,
        120.0 * u_,
        2.0,
        [0.4, 0.8, 1.8, 0.9 * b],
        st + 7.3,
        0.8,
    );
    hud.text_at(
        "+0.3 MK WARMER",
        60.0 * u_ + hud.width("-0.3 MK COLDER   ", 2.0),
        120.0 * u_,
        2.0,
        [1.8, 0.6, 0.3, 0.9 * b],
        st + 7.5,
        0.8,
    );
    let s = "THIS LIGHT LEFT 13.8 BILLION YEARS AGO, FROM WHAT IS NOW 46 BILLION LIGHT YEARS AWAY";
    let w = hud.width(s, 1.8);
    hud.text_at(
        s,
        hud.w - w - 60.0 * u_,
        hud.h - 60.0 * u_,
        1.8,
        [1.0, 0.95, 0.9, 0.85 * smooth(0.7, 0.8, u) as f32],
        st + 8.6,
        0.6,
    );
}

fn s_outro(k: &Ctx, out: &mut Out, hud: &mut Hud) {
    let jd = tonight(23.5);
    let mut l = Look::default();
    l.on_earth(LA_PALMA, jd, 1.0);
    l.atmo = 0.0;
    l.ground = 0.0;
    l.mag_ref = 2.4;
    l.logo = smooth(0.0, 2.5, k.local) as f32;
    let fwd = astro::radec((83.0 + k.local * 0.6) * DEG, 2.0 * DEG);
    let cam = Cam::stereo(sky::look(fwd, DVec3::Z), 80.0, k.aspect);
    let mut l2 = l.clone();
    l2.group(G_FIGURES, 0.5, false, 1.4, 1.0);
    out.push_view(
        &cam,
        &l2,
        k,
        full(),
        Draw {
            sky: true,
            stars: 0..k.world.catalogue,
            static_segs: true,
            logo: true,
            ..Draw::default()
        },
        0..0,
    );
    let a = ((k.local - 1.0) / 0.6).clamp(0.0, 1.0) as f32;
    let st = hud.t - k.local as f32;
    let lines: [(&str, f32, [f32; 4]); 5] = [
        (
            "CODE  SHADERS  SYNTH  IN RUST  /  WGPU  WINIT  GAMETA AUDIO",
            2.2,
            [1.1, 1.2, 1.3, a],
        ),
        (
            "STARS: HYG 4.1 (HIPPARCOS, YALE, GLIESE) CC BY-SA 4.0 / FIGURES: D3-CELESTIAL BSD",
            1.6,
            [0.8, 0.9, 1.0, a],
        ),
        (
            "MILKY WAY: NASA SVS DEEP STAR MAPS, GAIA DR2 ESA/GAIA/DPAC / MOON: NASA LRO / EARTH: NASA",
            1.6,
            [0.8, 0.9, 1.0, a],
        ),
        (
            "JUPITER: NASA/JPL/SSI CASSINI / MICROWAVE SKY: NASA/WMAP SCIENCE TEAM",
            1.6,
            [0.8, 0.9, 1.0, a],
        ),
        (
            "EPHEMERIS: JPL KEPLERIAN ELEMENTS (STANDISH) / MEEUS / IAU WGCCRE ROTATION",
            1.6,
            [0.8, 0.9, 1.0, a],
        ),
    ];
    let mut y = hud.h * 0.62;
    for (i, (s, size, col)) in lines.iter().enumerate() {
        hud.centred(s, y, *size, *col, st + 1.0 + i as f32 * 0.6, 1.0);
        y += (size * 7.0 + 18.0) * hud.unit;
    }
    hud.scroller(GREETINGS, hud.h * 0.87, 4.0, st + 2.0, 300.0, hud::rainbow);
    let _ = jd;
}

// ---------------------------------------------------------------- explore

/// The free mode after the demo: the real sky over La Palma, now, with
/// the mouse to look around and keys for lines, grid, projection and the
/// speed of time.
pub struct Explore {
    az: f64,
    alt: f64,
    fov: f64,
    lines: bool,
    grid: bool,
    map: bool,
    warp: f64,
    jd: f64,
    last: f64,
    started: f64,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            az: 160.0,
            alt: 35.0,
            fov: 90.0,
            lines: true,
            grid: false,
            map: false,
            warp: 120.0,
            jd: tonight(22.0),
            last: f64::from(t),
            started: f64::from(t),
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key.to_ascii_lowercase().as_str() {
            "l" => self.lines = !self.lines,
            "g" => self.grid = !self.grid,
            "p" => self.map = !self.map,
            "t" => {
                self.warp = if self.warp >= 3600.0 {
                    1.0
                } else {
                    self.warp * 6.0
                }
            }
            " " => self.warp = if self.warp == 0.0 { 120.0 } else { 0.0 },
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = self.fov / f64::from(h.max(1.0));
        self.az = (self.az - f64::from(dx) * k).rem_euclid(360.0);
        self.alt = (self.alt + f64::from(dy) * k).clamp(-10.0, 90.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.fov = (self.fov * (0.9f64).powf(f64::from(steps))).clamp(2.0, 200.0);
    }
}

pub fn explore(e: &mut Explore, now: Clock, song: Clock, size: [u32; 2], world: &World, levels: &Levels) -> FrameDesc {
    let (t, song_t) = (now.t, song.t);
    let dt = (t - e.last).clamp(0.0, 0.25);
    e.last = t;
    e.jd += dt * e.warp / 86400.0;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let k = Ctx {
        t: song_t,
        local: t - e.started,
        u: 0.0,
        dur: 1.0,
        w,
        h,
        aspect: w / h,
        p: audio::pulse(song_t),
        world,
    };
    let mut glyphs = Vec::new();
    let mut out = Out::new(PostU {
        a: [1.0, 0.0, 0.04 + k.p.kick * 0.15, 0.0],
        b: [t as f32, 0.3, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    });
    let mut l = Look::default();
    l.on_earth(LA_PALMA, e.jd, 1.0);
    let hz = astro::horizon(LA_PALMA, e.jd);
    let mut cam = Cam::stereo(horizon_look(&hz, e.az, e.alt), e.fov, k.aspect);
    if e.map {
        cam = Cam::stereo(
            sky::look(sky::galactic_centre(), sky::galactic_pole()),
            90.0,
            k.aspect,
        );
        cam.mode = [M_HAMMER, M_HAMMER];
        cam.scale = [k.aspect * 0.96; 2];
        l.atmo = 0.0;
        l.ground = 0.0;
        l.twinkle = 0.0;
        l.mag_ref = 2.2;
    }
    l.group(G_FIGURES, if e.lines { 0.8 } else { 0.0 }, false, 1.5, 1.0);
    l.group(G_RADEC, if e.grid { 0.45 } else { 0.0 }, false, 1.0, 1.0);
    l.group(G_ECLIPTIC, if e.grid { 0.7 } else { 0.0 }, false, 1.4, 1.0);
    l.group(G_GALACTIC, if e.grid { 0.6 } else { 0.0 }, false, 1.4, 1.0);
    l.group(G_ALTAZ, 0.0, false, 1.0, 1.0);
    let moon = astro::moon_topocentric_km(LA_PALMA, e.jd);
    let (pole, mer) = moon_frame(e.jd);
    out.sphere(
        moon,
        astro::MOON_RADIUS_KM,
        pole,
        mer,
        K_MOON,
        [1.0; 3],
        0.0,
    );
    out.sphere(
        l.sun,
        astro::SUN_RADIUS_KM,
        DVec3::Z,
        DVec3::X,
        K_SUN,
        [3.0, 0.0, 0.0],
        0.0,
    );
    planet_stars(&mut out, e.jd);
    // The ray-traced Sun and Moon need the lens; the map shows them as points.
    let mut draw = sky_draw(world.catalogue);
    draw.spheres = !e.map;
    out.push_view(&cam, &l, &k, full(), draw, 0..2);
    sun_flare(
        &mut out,
        &cam,
        &k,
        l.sun,
        (smooth(-3.0, 3.0, l.sun_alt) * 0.8) as f32,
    );
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: t as f32,
        w,
        h,
    };
    if e.lines {
        constellation_labels(&k, &cam, &mut hud, 2, 0.8, -100.0);
    }
    star_labels(&k, &cam, &mut hud, 1.5, 0.8, -100.0);
    planet_labels(&k, &cam, &mut hud, e.jd, 1.0, -100.0);
    let u = hud.unit;
    let help = "DRAG LOOK / WHEEL ZOOM / L LINES / G GRID / P MAP / T TIME x6 / SPACE STOP TIME / R REPLAY";
    hud.text_at(
        help,
        60.0 * u,
        h - 60.0 * u,
        1.6,
        [0.7, 0.8, 0.9, 0.8],
        -100.0,
        0.5,
    );
    let s = Line::of(format_args!(
        "{}  x{:.0}  AZ {:03.0} ALT {:+03.0} FOV {:.0}",
        clock(e.jd),
        e.warp,
        e.az,
        e.alt,
        e.fov
    ));
    hud.text_at(
        &s,
        60.0 * u,
        50.0 * u,
        2.0,
        [0.9, 1.0, 1.1, 0.9],
        -100.0,
        0.6,
    );
    hud.spectrum(levels, 0.6, 60.0, starlight);
    let _ = G_ALTAZ;
    // The shaders' clock is the looping groove's, as the pictures' pulses are.
    out.finish(song, glyphs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The eclipse's light curve: full Sun apart, none when the Moon is
    /// centred and larger, half-ish at half overlap.
    #[test]
    fn uncovered_fraction() {
        assert!((sun_uncovered(1.0, 1.05, 3.0) - 1.0).abs() < 1e-12);
        assert!(sun_uncovered(1.0, 1.05, 0.01).abs() < 1e-12);
        let half = sun_uncovered(1.0, 1.0, 0.8);
        assert!(half > 0.3 && half < 0.7, "{half}");
    }

    /// The scenes tile the song, in order, without gaps.
    #[test]
    fn scenes_tile_the_song() {
        let mut end = 0.0;
        for s in SCENES {
            assert!((s.bar - end).abs() < 1e-9, "gap before bar {}", s.bar);
            end = s.bar + s.bars;
        }
        assert!((end - audio::SONG_BARS).abs() < 1e-9);
    }
}
