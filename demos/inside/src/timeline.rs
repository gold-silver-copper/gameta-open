//! The timeline: what each scene shows at each moment (the camera, the
//! cut, the glass, the rays and lines), its titles and numbers, the depth
//! gauge, the credits, and the explore mode after the end.
//!
//! Everything shown as real comes from the data or the models (PREM,
//! TX2019slab, CRUST1.0, IGRF-14, OVATION, the USGS catalogue); what is
//! modelled or estimated is labelled on screen (the temperatures, the
//! core's flow, the colours of the deep rock, the glow).

use crate::gfx::{DotsU, FrameDesc, LinesU, LogoU, PlanetU, SetU};
use crate::music::{
    self, BAR_SECONDS, BARS, KEY_BAR, MOHO_BAR, Pulse, QUAKE_BAR, QUAKE_BARS, QUAKE_SECONDS,
};
use crate::prem;
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::SkyU;
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::DVec3;

/// The Tohoku earthquake's depth (km), as the USGS gives it: the rays
/// and the score are traced from it (a test checks it against the
/// download).
pub const QUAKE_DEPTH: f64 = 29.0;
/// Where the cut through Tibet stands: the meridian, and the spot on it
/// the Moho scene looks at, and CRUST1.0's Moho there (km below sea
/// level; a test checks it against the download).
pub const CUT_LON: f64 = 88.5;
pub const TIBET: (f64, f64) = (31.5, 88.5);
pub const LOCAL_MOHO_KM: f64 = 69.18;

const RC: f64 = prem::R_CMB / prem::R_EARTH;
/// The tomography's surfaces: how many standard deviations fast (slabs)
/// or slow (plumes) for their depth, and between which radii.
const SLAB_Z: f32 = 2.0;
const SLAB_BAND: [f32; 4] = [0.0, 0.0, 1.0 - 1300.0 / 6371.0, 1.0 - 350.0 / 6371.0];
const PLUME_Z: f32 = 1.3;
const PLUME_BAND: [f32; 4] = [0.5463, 1.0 - 1300.0 / 6371.0, 0.0, 0.0];
const RI: f64 = prem::R_ICB / prem::R_EARTH;

/// Line sets in [`LinesU`]: the P and S rays, the field lines from the
/// surface, from the core, and from the aurora.
pub const SET_P: usize = 0;
pub const SET_S: usize = 1;
pub const SET_FIELD: usize = 2;
pub const SET_CORE: usize = 3;
pub const SET_AURORA: usize = 4;

/// What the timeline needs to know of the data.
pub struct World {
    pub profile: prem::Profile,
    /// CRUST1.0: thickest cell (km, lat, lon), thinnest, mean under the
    /// oceans and the continents.
    pub crust_max: (f64, f64, f64),
    pub crust_min: (f64, f64, f64),
    pub crust_ocean: f64,
    pub crust_land: f64,
    /// TX2019slab: its quakes, the deepest (km), its largest slow and
    /// fast anomalies (percent) in the lower mantle.
    pub quakes: usize,
    pub deepest: f64,
    pub slowest: f64,
    pub fastest: f64,
    /// IGRF: the dipole's tilt and north pole, the weakest and strongest
    /// surface field (nT, lat, lon), the strongest at the top of the core.
    pub tilt: f64,
    pub pole: (f64, f64),
    pub weakest: (f64, f64, f64),
    pub strongest: (f64, f64, f64),
    pub core_max: f64,
    pub epoch: f64,
    /// OVATION's time and largest chance (percent).
    pub aurora_time: String,
    pub aurora_peak: f64,
    /// The quake.
    pub quake: crate::data::Quake,
    /// The ray fan's arrivals.
    pub arrivals: Vec<(prem::Wave, f64, f64)>,
    pub p_shadow: (f64, f64),
    pub s_reach: f64,
}

// ---------------------------------------------------------------- scenes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Title,
    Skin,
    Cut,
    Moho,
    Descent,
    Slabs,
    Plumes,
    Quake,
    Dynamo,
    Inner,
    Field,
    Anomaly,
    Aurora,
    Outro,
}

struct SceneDef {
    bar: f64,
    bars: f64,
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
}

const SCENES: [SceneDef; 14] = [
    SceneDef {
        bar: 0.0,
        bars: 3.0,
        kind: Kind::Title,
        title: "",
        sub: "",
        act: "",
    },
    SceneDef {
        bar: 3.0,
        bars: 3.0,
        kind: Kind::Skin,
        title: "THE CRUST",
        sub: "A SKIN OF ROCK FROM 4 TO 80 KM THICK",
        act: "I / THE CRUST",
    },
    SceneDef {
        bar: 6.0,
        bars: 3.0,
        kind: Kind::Cut,
        title: "THE CUT",
        sub: "THE LAYERS AT THEIR REAL DEPTHS",
        act: "I / THE CRUST",
    },
    SceneDef {
        bar: 9.0,
        bars: 3.0,
        kind: Kind::Moho,
        title: "THE MOHO",
        sub: "UNDER TIBET, WHERE THE CRUST ENDS",
        act: "I / THE CRUST",
    },
    SceneDef {
        bar: 12.0,
        bars: 3.0,
        kind: Kind::Descent,
        title: "THE MANTLE",
        sub: "2,900 KM OF SOLID ROCK THAT FLOWS",
        act: "II / THE MANTLE",
    },
    SceneDef {
        bar: 15.0,
        bars: 4.0,
        kind: Kind::Slabs,
        title: "THE SLABS",
        sub: "OCEAN FLOOR SINKING UNDER THE PACIFIC RIM",
        act: "II / THE MANTLE",
    },
    SceneDef {
        bar: 19.0,
        bars: 4.0,
        kind: Kind::Plumes,
        title: "THE PLUMES",
        sub: "HOT ROCK RISING FROM THE CORE",
        act: "II / THE MANTLE",
    },
    SceneDef {
        bar: 23.0,
        bars: 5.0,
        kind: Kind::Quake,
        title: "THE EARTHQUAKE",
        sub: "TOHOKU, 11 MARCH 2011",
        act: "III / THE CORE",
    },
    SceneDef {
        bar: 28.0,
        bars: 4.0,
        kind: Kind::Dynamo,
        title: "THE OUTER CORE",
        sub: "LIQUID IRON, AND THE DYNAMO",
        act: "III / THE CORE",
    },
    SceneDef {
        bar: 32.0,
        bars: 4.0,
        kind: Kind::Inner,
        title: "THE INNER CORE",
        sub: "A BALL OF SOLID IRON THE SIZE OF THE MOON",
        act: "III / THE CORE",
    },
    SceneDef {
        bar: 36.0,
        bars: 4.0,
        kind: Kind::Field,
        title: "THE FIELD",
        sub: "OUT ALONG THE LINES THE CORE MAKES",
        act: "IV / THE FIELD",
    },
    SceneDef {
        bar: 40.0,
        bars: 3.0,
        kind: Kind::Anomaly,
        title: "THE SOUTH ATLANTIC ANOMALY",
        sub: "WHERE THE SHIELD IS THINNEST",
        act: "IV / THE FIELD",
    },
    SceneDef {
        bar: 43.0,
        bars: 3.0,
        kind: Kind::Aurora,
        title: "THE AURORA",
        sub: "WHERE THE LINES COME DOWN",
        act: "IV / THE FIELD",
    },
    SceneDef {
        bar: 46.0,
        bars: 3.0,
        kind: Kind::Outro,
        title: "",
        sub: "",
        act: "",
    },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * BAR_SECONDS).collect()
}

fn scene_at(bar: f64) -> (usize, &'static SceneDef) {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// Thousands separators: 21000 -> "21,000".
pub fn thousands(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn latlon(lat: f64, lon: f64) -> String {
    format!(
        "{:.0}{} {:.0}{}",
        lat.abs(),
        if lat >= 0.0 { "N" } else { "S" },
        lon.abs(),
        if lon >= 0.0 { "E" } else { "W" }
    )
}

pub fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// The normal of the meridian plane at `lon`, pointing east of it.
fn meridian_normal(lon: f64) -> DVec3 {
    let l = lon.to_radians();
    DVec3::new(l.cos(), 0.0, -l.sin())
}

fn globe_cam(eye: DVec3, target: DVec3, up: DVec3, fov: f64) -> Camera {
    let near = ((eye.length() - 1.0).abs() * 0.1).clamp(2e-4, 0.1);
    Camera::look(Space::Globe, eye, target, up, fov, near, None)
}

/// A camera over (lat, lon) at `dist` Earth radii from the centre,
/// looking at the centre, north up.
fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    globe_cam(dir(lat, lon) * dist, DVec3::ZERO, DVec3::Y, fov)
}

/// The Sun from behind the viewer's shoulder, up and to the east, or
/// turned away (`night` 1).
fn sun_for(lat: f64, lon: f64, night: f64) -> DVec3 {
    let day = dir((lat + 25.0).clamp(-60.0, 60.0), lon + 35.0);
    let dark = dir(-lat * 0.4, lon + 180.0);
    day.lerp(dark, night).normalize_or(DVec3::Y)
}

/// The P speed, S speed (km/s) and density (g/cm3) under Tibet at
/// `depth` km: PREM, its crust (5.8 then 6.8 km/s) stretched down to
/// CRUST1.0's Moho there.
pub fn column(depth: f64) -> (f64, f64, f64) {
    if depth < LOCAL_MOHO_KM * 0.45 {
        (5.8, 3.2, 2.6)
    } else if depth < LOCAL_MOHO_KM {
        (6.8, 3.9, 2.9)
    } else {
        let p = prem::at_side(prem::R_EARTH - depth.max(LOCAL_MOHO_KM + 0.1), false);
        (p.vp, p.vs, p.rho)
    }
}

/// The camera's depth (km) through the Moho scene and the descent.
pub fn probe_depth(bar: f64) -> Option<f64> {
    if (9.0..12.0).contains(&bar) {
        Some((bar - 9.0) / (MOHO_BAR - 9.0) * LOCAL_MOHO_KM)
    } else if (12.0..15.0).contains(&bar) {
        let start = 3.0 / (MOHO_BAR - 9.0) * LOCAL_MOHO_KM;
        let u = smooth(0.0, 1.0, (bar - 12.0) / 3.0);
        Some(lerp(start, prem::R_EARTH - prem::R_CMB, u))
    } else {
        None
    }
}

// ---------------------------------------------------------------- shots

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    sun: DVec3,
    planet: PlanetU,
    lines: Option<LinesU>,
    dots: Option<DotsU>,
    stars: bool,
    /// The big number top right, and the lines under it.
    head: String,
    numbers: Vec<String>,
    /// Labels on the picture: text and where.
    labels: Vec<(String, DVec3)>,
    credit: &'static str,
    /// The camera's depth, for the gauge.
    depth: Option<f64>,
}

impl Shot {
    fn new(camera: Camera, sun: DVec3, planet: PlanetU) -> Shot {
        Shot {
            camera,
            sun,
            planet,
            lines: None,
            dots: None,
            stars: true,
            head: String::new(),
            numbers: Vec::new(),
            labels: Vec::new(),
            credit: "",
            depth: None,
        }
    }
}

const PREM_CREDIT: &str =
    "LAYERS: PREM (DZIEWONSKI AND ANDERSON 1981) / CRUST: CRUST1.0 (LASKE ET AL. 2013)";
const TOMO_CREDIT: &str =
    "TOMOGRAPHY AND QUAKES: TX2019SLAB (LU, GRAND, LAI AND GARNERO 2019), EARTHSCOPE EMC";
const FIELD_CREDIT: &str = "FIELD: IGRF-14 (IAGA), NOAA NCEI";

/// The layers' names on the cut face at `lon`, each at its own latitude
/// so they don't stack.
fn layer_labels(lon: f64) -> Vec<(String, DVec3)> {
    let on = |lat: f64, r: f64| dir(lat, lon) * r;
    vec![
        ("CRUST".into(), on(62.0, 0.997)),
        ("UPPER MANTLE".into(), on(48.0, 0.965)),
        ("TRANSITION ZONE".into(), on(36.0, 0.915)),
        ("LOWER MANTLE".into(), on(20.0, 0.74)),
        ("OUTER CORE: LIQUID".into(), on(5.0, 0.38)),
        ("INNER CORE: SOLID".into(), on(-12.0, 0.1)),
    ]
}

/// The PREM numbers at `depth` km.
fn prem_numbers(world: &World, depth: f64, column_vp: bool) -> Vec<String> {
    let r = prem::R_EARTH - depth;
    let (vp, vs, rho) = if column_vp {
        column(depth)
    } else {
        let p = prem::at_side(r, false);
        (p.vp, p.vs, p.rho)
    };
    let (g, pressure) = world.profile.at(r);
    vec![
        format!("P WAVES {vp:.2} KM/S   S WAVES {vs:.2} KM/S"),
        format!("DENSITY {rho:.2} G/CM3   GRAVITY {g:.2} M/S2"),
        format!(
            "PRESSURE {} GPA",
            if pressure < 10.0 {
                format!("{pressure:.1}")
            } else {
                thousands(pressure.round() as i64)
            }
        ),
        format!(
            "ABOUT {} C (ESTIMATED, NOT PREM)",
            thousands((prem::temperature(depth) / 50.0).round() as i64 * 50)
        ),
    ]
}

/// A set of lines.
fn set(colour: [f32; 3], width: f32, alpha: f32) -> SetU {
    SetU {
        colour: [colour[0], colour[1], colour[2], 1.0],
        reveal: [-1e9, 1e9, 0.0, 0.0],
        style: [width, alpha, 0.0, 0.0],
    }
}

fn field_lines(alpha: f32, speed: f32) -> LinesU {
    let mut l = LinesU::default();
    if let Some(s) = l.sets.get_mut(SET_FIELD) {
        *s = set([0.35, 0.75, 1.6], 1.6, alpha);
        s.style[2] = speed;
        s.style[3] = 1.4;
    }
    l
}

fn shot(world: &World, kind: Kind, u: f64, local: f64, bar: f64, p: &Pulse) -> Shot {
    let base = PlanetU::default();
    match kind {
        Kind::Title => {
            let lon = 70.0 + local * 1.5;
            let mut planet = base;
            planet.sky[1] = 1.0;
            let mut s = Shot::new(
                orbit(12.0, lon, lerp(4.4, 3.6, u), 30.0),
                sun_for(12.0, lon, 0.25),
                planet,
            );
            s.credit = "IMAGERY: NASA BLUE MARBLE / NIGHT LIGHTS: NASA DMSP";
            s
        }
        Kind::Skin => {
            let (lat, lon) = (lerp(30.0, 10.0, u), lerp(85.0, 150.0, u));
            let mut planet = base;
            planet.look[2] = smooth(0.05, 0.4, u) as f32;
            let mut s = Shot::new(
                orbit(lat, lon, lerp(2.9, 2.6, u), 34.0),
                sun_for(lat, lon, 0.0),
                planet,
            );
            s.head = format!("{:.0} KM", world.crust_max.0);
            s.numbers = vec![
                format!(
                    "THICKEST: {:.0} KM, {}",
                    world.crust_max.0,
                    latlon(world.crust_max.1, world.crust_max.2)
                ),
                format!("UNDER THE OCEANS ON AVERAGE {:.1} KM", world.crust_ocean),
                format!("UNDER THE CONTINENTS {:.1} KM", world.crust_land),
                "0.4 PERCENT OF THE WAY DOWN".into(),
            ];
            s.labels = vec![(
                "TIBET".into(),
                dir(world.crust_max.1, world.crust_max.2) * 1.01,
            )];
            s.credit = "CRUST: CRUST1.0, 1 DEGREE CELLS (LASKE, MASTERS, MA AND PASYANOS 2013)";
            s
        }
        Kind::Cut => {
            let open = smooth(0.0, 0.55, u) * 90.0;
            let mut planet = base;
            planet.cut_a = with_w(meridian_normal(CUT_LON), 1.0);
            planet.cut_b = with_w(-meridian_normal(CUT_LON + open.max(0.01)), 2.0);
            planet.core = [smooth(0.2, 0.8, u) as f32, 0.8, RC as f32, local as f32];
            planet.tomo[0] = 0.4;
            planet.look[0] = 0.8;
            let lon = CUT_LON + 45.0 + lerp(-10.0, 15.0, u);
            let lat = lerp(15.0, 28.0, u);
            let mut s = Shot::new(
                orbit(lat, lon, lerp(3.3, 2.7, u), 34.0),
                sun_for(lat, lon - 30.0, 0.0),
                planet,
            );
            s.head = "6,371 KM".into();
            s.numbers = vec![
                "CRUST TO 24 KM (PREM'S AVERAGE)".into(),
                "UPPER MANTLE TO 400 KM, TRANSITION ZONE TO 670".into(),
                "LOWER MANTLE TO 2,891 KM".into(),
                "OUTER CORE TO 5,150 KM, INNER CORE TO 6,371".into(),
            ];
            if u > 0.45 {
                s.labels = layer_labels(CUT_LON + 0.3);
            }
            s.credit = PREM_CREDIT;
            s
        }
        Kind::Moho | Kind::Descent => {
            let depth = probe_depth(bar).unwrap_or(0.0);
            let r = 1.0 - depth / prem::R_EARTH;
            let n = meridian_normal(CUT_LON);
            let mut planet = base;
            planet.cut_a = with_w(n, 1.0);
            planet.cut_b = with_w(-meridian_normal(CUT_LON + 90.0), 2.0);
            planet.core = [1.0, 0.9, RC as f32, local as f32];
            planet.tomo[0] = if kind == Kind::Descent { 1.0 } else { 0.3 };
            planet.look[0] = 0.7;
            planet.mark = [r as f32, 0.35, 22_000.0, 66_000.0];
            let (lat, lon) = TIBET;
            let at = dir(lat, lon + 0.02) * r;
            let back = if kind == Kind::Moho {
                0.035
            } else {
                lerp(0.04, 0.8, smooth(0.0, 0.75, u))
            };
            // Looking along the cut face from inside the wedge, a little down.
            let eye = at + n * back + DVec3::Y * back * 0.15 + dir(lat, lon) * back * 0.12;
            let up = dir(lat, lon);
            let camera = globe_cam(eye, at, up, 50.0);
            let mut s = Shot::new(camera, sun_for(lat, lon + 40.0, 0.0), planet);
            s.stars = kind == Kind::Moho;
            s.head = format!("{} KM DOWN", thousands(depth.round() as i64));
            s.numbers = prem_numbers(world, depth, kind == Kind::Moho || depth < 120.0);
            s.depth = Some(depth);
            let face = |d: f64, lat2: f64| dir(lat2, lon + 0.05) * (1.0 - d / prem::R_EARTH);
            if kind == Kind::Moho {
                s.labels = vec![
                    (
                        format!("MOHO {LOCAL_MOHO_KM:.0} KM: P JUMPS 6.8 TO 8.0 KM/S"),
                        face(LOCAL_MOHO_KM - 8.0, lat - 0.9),
                    ),
                    (
                        "CRUST: GRANITE, GNEISS, GABBRO".into(),
                        face(25.0, lat - 0.9),
                    ),
                    ("MANTLE: PERIDOTITE".into(), face(100.0, lat - 0.9)),
                ];
                s.credit = "MOHO: CRUST1.0 / SPEEDS: PREM, ITS CRUST STRETCHED TO THE LOCAL MOHO";
            } else {
                for (d, t) in [
                    (400.0, "400 KM: OLIVINE TURNS TO WADSLEYITE"),
                    (670.0, "670 KM: RINGWOODITE TO BRIDGMANITE"),
                    (2891.0, "2,891 KM: THE CORE"),
                ] {
                    if (depth - d).abs() < 900.0 {
                        s.labels.push((t.into(), face(d, lat + (d - depth) * 0.0)));
                    }
                }
                s.credit = "SPEEDS AND DENSITY: PREM / ROCK COLOURS: MINERALOGY, ILLUSTRATED / TINT: TX2019SLAB";
            }
            s
        }
        Kind::Slabs => {
            let lon = lerp(125.0, 185.0, u);
            let lat = lerp(15.0, -5.0, u);
            let mut planet = base;
            planet.look[1] = 1.0;
            planet.tomo = [0.0, 99.0, SLAB_Z, smooth(0.0, 0.25, u) as f32];
            planet.band = SLAB_BAND;
            planet.core = [0.4, 0.0, RC as f32, local as f32];
            let mut s = Shot::new(
                orbit(lat, lon, lerp(2.4, 2.1, u), 36.0),
                sun_for(lat, lon, 0.0),
                planet,
            );
            let reveal = smooth(0.1, 0.7, u) * 720.0;
            s.dots = Some(DotsU {
                look: [2.2, 0.32, reveal as f32, 1.0],
                more: [0.0, -0.1, 0.0, 0.0],
            });
            let shown = reveal.min(world.deepest);
            s.head = format!("{} KM", thousands(shown.round() as i64));
            s.numbers = vec![
                format!("{} EARTHQUAKES, RELOCATED", thousands(world.quakes as i64)),
                format!(
                    "THE DEEPEST AT {} KM",
                    thousands(world.deepest.round() as i64)
                ),
                format!(
                    "FAST (COLD) ROCK: UP TO +{:.1}% S-WAVE SPEED",
                    world.fastest
                ),
                "DOTS: HYPOCENTRES, COLOURED BY DEPTH".into(),
            ];
            s.labels = vec![
                ("JAPAN".into(), dir(36.0, 138.0) * 1.01),
                ("TONGA".into(), dir(-21.0, -175.0) * 1.01),
                ("MARIANAS".into(), dir(15.0, 145.0) * 1.01),
            ];
            s.credit = TOMO_CREDIT;
            s
        }
        Kind::Plumes => {
            let lon = lerp(10.0, -175.0, smooth(0.0, 1.0, u));
            let lat = lerp(-5.0, 10.0, u);
            let mut planet = base;
            planet.look[1] = 1.0;
            planet.tomo = [0.0, PLUME_Z, 99.0, 1.0];
            planet.band = PLUME_BAND;
            planet.core = [0.6, 0.0, RC as f32, local as f32];
            let mut s = Shot::new(
                orbit(lat, lon, lerp(2.3, 2.5, u), 36.0),
                sun_for(lat, lon, 0.0),
                planet,
            );
            s.head = format!("{:.1}%", world.slowest);
            s.numbers = vec![
                "SLOW (HOT) ROCK, SHEAR WAVES UP TO THIS MUCH SLOWER".into(),
                "TWO PILES ON THE CORE: UNDER AFRICA AND THE PACIFIC".into(),
                "EACH WIDER THAN A CONTINENT".into(),
                format!("SURFACES: {PLUME_Z} STANDARD DEVIATIONS SLOW FOR THEIR DEPTH"),
            ];
            s.labels = vec![
                ("ICELAND".into(), dir(64.9, -18.0) * 1.01),
                ("HAWAII".into(), dir(19.6, -155.5) * 1.01),
                ("AFRICA".into(), dir(-5.0, 20.0) * 1.01),
                ("AFAR".into(), dir(11.5, 41.0) * 1.01),
            ];
            s.credit = TOMO_CREDIT;
            s
        }
        Kind::Quake => {
            let q = &world.quake;
            let n = meridian_normal(q.lon);
            let mut planet = base;
            planet.cut_a = with_w(n, 2.0);
            planet.core = [0.25, 0.6, RC as f32, local as f32];
            planet.look[0] = 0.45;
            let real = ((bar - QUAKE_BAR) / (QUAKE_BARS * 0.92) * QUAKE_SECONDS).max(0.0);
            let eye = n * lerp(2.9, 2.6, u) + DVec3::Y * 0.15;
            let mut s = Shot::new(
                globe_cam(eye, DVec3::Y * 0.02, DVec3::Y, 36.0),
                sun_for(q.lat, q.lon + 80.0, 0.0),
                planet,
            );
            let mut l = LinesU::default();
            if let Some(x) = l.sets.get_mut(SET_P) {
                *x = set([0.3, 0.6, 1.6], 2.2, 0.5);
                x.reveal = [0.0, real as f32, 25.0, 400.0];
            }
            if let Some(x) = l.sets.get_mut(SET_S) {
                *x = set([1.6, 0.45, 0.08], 2.2, 0.6);
                x.reveal = [0.0, real as f32, 30.0, 450.0];
            }
            s.lines = Some(l);
            let back = |wave: prem::Wave| {
                world
                    .arrivals
                    .iter()
                    .filter(|a| a.0 == wave && a.2 <= real)
                    .count()
            };
            s.head = format!(
                "T+{:02}:{:02}",
                (real / 60.0).floor() as i64,
                (real % 60.0).floor() as i64
            );
            s.numbers = vec![
                format!("M{:.1} AT {} KM DEPTH", q.mag, q.depth.round() as i64),
                format!("P RAYS BACK AT THE SURFACE: {}", back(prem::Wave::P)),
                format!("S RAYS BACK AT THE SURFACE: {}", back(prem::Wave::S)),
                format!(
                    "NO DIRECT P FROM {:.0} TO {:.0} DEG, NO S PAST {:.0}",
                    world.p_shadow.0, world.p_shadow.1, world.s_reach
                ),
            ];
            let qd = dir(q.lat, q.lon);
            let north = (DVec3::Y - qd * qd.y).normalize_or(DVec3::Z);
            let around = |deg: f64, r: f64| {
                (qd * deg.to_radians().cos() + north * deg.to_radians().sin()) * r + n * 0.01
            };
            s.labels = vec![("TOHOKU".into(), qd * 1.02 + n * 0.01)];
            if real > 600.0 {
                s.labels.push((
                    "P SHADOW".into(),
                    around(-0.5 * (world.p_shadow.0 + world.p_shadow.1), 1.06),
                ));
                s.labels.push((
                    "S SHADOW: NO SHEAR THROUGH LIQUID".into(),
                    around(140.0, 1.08),
                ));
            }
            if real > 900.0 {
                s.labels
                    .push(("THE INNER CORE BENDS P BACK IN".into(), around(-150.0, 1.1)));
            }
            s.credit =
                "RAYS: TRACED THROUGH PREM BY SNELL'S LAW / QUAKE: USGS / 25 MINUTES IN 24 SECONDS";
            s
        }
        Kind::Dynamo => {
            let lon = -30.0 + local * 4.0;
            let lat = lerp(25.0, 10.0, u);
            let mut planet = base;
            planet.look[1] = 0.4;
            planet.core = [1.0, 0.0, RC as f32, local as f32];
            let mut s = Shot::new(
                orbit(lat, lon, lerp(2.0, 1.55, u), 40.0),
                sun_for(lat, lon, 0.0),
                planet,
            );
            let mut l = LinesU::default();
            if let Some(x) = l.sets.get_mut(SET_CORE) {
                *x = set([0.5, 0.9, 1.8], 1.5, smooth(0.0, 0.3, u) as f32 * 0.8);
                x.style[2] = 0.08;
                x.style[3] = 0.25;
            }
            s.lines = Some(l);
            let top = prem::at_side(prem::R_CMB, false);
            let bottom = prem::at_side(prem::R_ICB, true);
            s.head = "S WAVES 0 KM/S".into();
            s.numbers = vec![
                format!(
                    "LIQUID IRON AND NICKEL, {:.1} TO {:.1} G/CM3",
                    top.rho, bottom.rho
                ),
                format!(
                    "FIELD AT THE TOP OF THE CORE UP TO {} NT",
                    thousands((world.core_max / 1000.0).round() as i64 * 1000)
                ),
                "IT CHURNS AT ABOUT 15 KM A YEAR (ESTIMATE)".into(),
                "LINES: IGRF CONTINUED DOWN THROUGH THE MANTLE".into(),
            ];
            s.depth = Some(prem::R_EARTH - prem::R_CMB);
            s.credit = "FIELD LINES: IGRF-14 / FLOW PATTERN: ILLUSTRATED, NOT A SIMULATION";
            s
        }
        Kind::Inner => {
            let r = lerp(1.5, RI * 1.7, smooth(0.0, 0.85, u));
            let lon = 40.0 + local * 3.0;
            let lat = lerp(10.0, 25.0, u);
            let mut planet = base;
            planet.look[1] = 1.0 - smooth(0.0, 0.4, u) as f32 * 0.6;
            planet.core = [1.0 + p.drone * 0.3, 0.0, RI as f32, local as f32];
            let mut s = Shot::new(orbit(lat, lon, r, 50.0), sun_for(lat, lon, 0.0), planet);
            s.stars = r > 1.0;
            let depth = ((1.0 - r) * prem::R_EARTH).max(0.0);
            let centre = prem::at(0.0);
            let (_, pc) = world.profile.at(0.0);
            s.head = if u > 0.6 {
                "6,371 KM".into()
            } else if r > 1.0 {
                "THE CENTRE".into()
            } else {
                format!("{} KM DOWN", thousands(depth.round() as i64))
            };
            s.numbers = vec![
                format!("DENSITY AT THE CENTRE {:.2} G/CM3", centre.rho),
                format!(
                    "PRESSURE {} GPA (FROM PREM'S DENSITY)",
                    thousands(pc.round() as i64)
                ),
                "ABOUT 5,500 C (ESTIMATE): HOTTER THAN THE SUN'S SURFACE".into(),
                format!(
                    "SOLID: S WAVES {:.2} KM/S. PRESSURE KEEPS IT FROZEN",
                    centre.vs
                ),
            ];
            s.depth = Some(depth);
            s.credit = PREM_CREDIT;
            s
        }
        Kind::Field => {
            let r = lerp(RI * 1.7, 5.2, smooth(0.0, 0.9, u).powf(1.2));
            let lon = -60.0 + local * 2.0;
            let lat = lerp(5.0, 18.0, u);
            let mut planet = base;
            planet.look[1] = (1.0 - smooth(1.05, 1.5, r)) as f32;
            // Inside the core the inner core is the solid one, the outer
            // core a glow around the camera.
            planet.core = [
                1.0,
                0.0,
                if r < RC * 1.03 { RI } else { RC } as f32,
                local as f32,
            ];
            planet.sky[1] = 0.6;
            let mut s = Shot::new(orbit(lat, lon, r, 50.0), sun_for(lat, lon, 0.2), planet);
            s.stars = r > 1.0;
            s.lines = Some(field_lines(smooth(0.05, 0.4, u) as f32 * 0.7, 0.5));
            s.head = format!("TILT {:.1} DEG", world.tilt);
            s.numbers = vec![
                format!(
                    "NORTH GEOMAGNETIC POLE {}",
                    latlon(world.pole.0, world.pole.1)
                ),
                format!(
                    "{} TO {} NT AT THE SURFACE",
                    thousands(world.weakest.0.round() as i64),
                    thousands(world.strongest.0.round() as i64)
                ),
                format!("IGRF-14, EPOCH {:.0}, TO DEGREE 13", world.epoch),
                "THE LINES: TRACED THROUGH THE MODEL".into(),
            ];
            s.depth = (r < 1.0).then_some((1.0 - r) * prem::R_EARTH);
            s.credit = FIELD_CREDIT;
            s
        }
        Kind::Anomaly => {
            let (wl, wo) = (world.weakest.1, world.weakest.2);
            let lat = lerp(wl - 5.0, wl, u);
            let lon = lerp(wo - 25.0, wo + 10.0, u);
            let mut planet = base;
            planet.look[3] = smooth(0.0, 0.3, u) as f32;
            planet.mark[2] = world.weakest.0 as f32;
            planet.mark[3] = world.strongest.0 as f32;
            let mut s = Shot::new(
                orbit(lat, lon, lerp(3.2, 2.8, u), 36.0),
                sun_for(lat, lon, 0.0),
                planet,
            );
            s.lines = Some(field_lines(0.25, 0.4));
            s.head = format!("{} NT", thousands(world.weakest.0.round() as i64));
            s.numbers = vec![
                format!("THE WEAKEST FIELD ON EARTH, {}", latlon(wl, wo)),
                format!(
                    "A THIRD OF THE STRONGEST: {} NT",
                    thousands(world.strongest.0.round() as i64)
                ),
                "RADIATION REACHES LOW ORBIT HERE: SATELLITES GLITCH".into(),
                "CONTOURS EVERY 2,000 NT".into(),
            ];
            s.labels = vec![("WEAKEST".into(), dir(wl, wo) * 1.01)];
            s.credit = FIELD_CREDIT;
            s
        }
        Kind::Aurora => {
            let (pl, po) = world.pole;
            let lon = po + lerp(-30.0, 30.0, u);
            let lat = lerp(48.0, 55.0, u);
            let mut planet = base;
            planet.sky = [1.0 + p.bell * 0.3, 1.0, 0.8, world.aurora_peak as f32];
            planet.core[3] = local as f32;
            let mut s = Shot::new(
                globe_cam(
                    dir(lat, lon) * lerp(2.6, 2.2, u),
                    dir(pl, po) * 0.5,
                    DVec3::Y,
                    40.0,
                ),
                -dir(pl - 30.0, po),
                planet,
            );
            let mut l = LinesU::default();
            if let Some(x) = l.sets.get_mut(SET_AURORA) {
                *x = set([0.3, 1.4, 0.6], 1.3, 0.35);
                x.style[2] = 0.3;
                x.style[3] = 0.8;
            }
            s.lines = Some(l);
            s.head = format!("{:.0}%", world.aurora_peak);
            s.numbers = vec![
                "THE HIGHEST CHANCE OF AURORA OVERHEAD".into(),
                format!("NOAA OVATION FORECAST {}", world.aurora_time),
                "GREEN: OXYGEN AT 100-200 KM / RED: ABOVE".into(),
                "THE NIGHT SIDE AND THE CURTAINS: ILLUSTRATED".into(),
            ];
            s.credit = "AURORA: NOAA SWPC OVATION PRIME / FIELD LINES: IGRF-14";
            s
        }
        Kind::Outro => {
            let lon = -100.0 + local * 3.0;
            let mut planet = base;
            planet.sky = [0.8, 1.0, 1.0, world.aurora_peak as f32];
            planet.core[3] = local as f32;
            let mut s = Shot::new(
                orbit(35.0, lon, 3.6, 30.0),
                sun_for(35.0, lon, 0.55),
                planet,
            );
            s.lines = Some(field_lines(0.25, 0.4));
            s
        }
    }
}

fn with_w(v: DVec3, w: f32) -> [f32; 4] {
    let v = v.as_vec3();
    [v.x, v.y, v.z, w]
}

/// Where `p` (globe units) falls on a `size` frame, if in front.
fn project(camera: &Camera, p: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let c = camera.view_proj(aspect) * p.as_vec3().extend(1.0);
    if c.w <= 0.0 {
        return None;
    }
    let (x, y) = (c.x / c.w, c.y / c.w);
    ((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y)).then(|| {
        (
            (x * 0.5 + 0.5) * size[0] as f32,
            (0.5 - y * 0.5) * size[1] as f32,
        )
    })
}

/// Is a point on the surface `p` on the near side from `camera` (points
/// inside the planet are always shown)?
fn facing(camera: &Camera, p: DVec3) -> bool {
    p.length() < 0.999 || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 10] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "EARTH MODEL: PREM, A. M. DZIEWONSKI AND D. L. ANDERSON 1981",
    "MANTLE: TX2019SLAB, C. LU, S. P. GRAND, H. LAI AND E. J. GARNERO 2019, VIA THE EARTHSCOPE EMC",
    "CRUST: CRUST1.0, G. LASKE, G. MASTERS, Z. MA AND M. PASYANOS 2013",
    "FIELD: IGRF-14, IAGA WORKING GROUP V-MOD, VIA NOAA NCEI",
    "AURORA: NOAA SWPC OVATION PRIME / QUAKE: USGS / IMAGERY: NASA",
    "MODELLED: TEMPERATURES, THE CORE'S FLOW, THE ROCK'S COLOURS AND GLOW",
    "THE DEEPEST HOLE EVER DRILLED REACHED 12 KM. THE REST WE HEARD.",
    "",
    "",
];

const GREETINGS: &str = "GREETINGS TO INGE LEHMANN, WHO HEARD THE INNER CORE IN 1936, ANDRIJA MOHOROVICIC, BENO GUTENBERG, HARRIET AND THE GLOBAL SEISMOGRAPHIC NETWORK, EVERY STATION THAT HEARD TOHOKU, THE IGRF TEAM, AND YOU, 6,371 KM ABOVE THE CENTRE ...      ";

/// The demo's length, seconds.
pub fn length() -> f64 {
    BARS * BAR_SECONDS
}

/// The frame at `clock`.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let bar = t / BAR_SECONDS;
    let (index, sc) = scene_at(bar);
    let u = ((bar - sc.bar) / sc.bars).clamp(0.0, 1.0);
    let local = t - sc.bar * BAR_SECONDS;
    let dur = sc.bars * BAR_SECONDS;
    let p = music::pulse(t);
    let mut s = shot(world, sc.kind, u, local, bar, &p);
    s.planet.look[0] *= 1.0 + 0.12 * p.drone;
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.5).min(1.0) * ((length() - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if index > 0 && local < 0.9 {
        (local / 0.9) as f32
    } else {
        0.0
    };
    let rupture = (bar - QUAKE_BAR) * BAR_SECONDS;
    let flash = if (0.0..3.0).contains(&rupture) {
        0.9 * (-rupture * 2.5).exp()
    } else {
        0.0
    };
    let key = (bar - KEY_BAR) * BAR_SECONDS;
    let key_flash = if (0.0..2.0).contains(&key) {
        0.5 * (-key * 3.0).exp()
    } else {
        0.0
    };
    let shake = if (0.0..6.0).contains(&rupture) {
        0.6 * (-rupture * 0.8).exp()
    } else {
        0.0
    };
    let post = PostU {
        a: [
            fade as f32,
            (flash + key_flash) as f32 + p.kick * 0.05,
            0.03 + p.kick * 0.06 + shake as f32 * 0.3,
            0.08,
        ],
        b: [
            t as f32,
            0.25,
            if s.depth.is_some() { 0.4 } else { 0.7 },
            0.0,
        ],
        c: [1.0 / w, 1.0 / h, shake as f32 * 0.4, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(
        &mut glyphs,
        sc,
        index,
        &s,
        t as f32,
        local as f32,
        dur as f32,
        size,
        levels,
    );
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [
                smooth(0.5, 9.0, local) as f32 * (1.0 - smooth(dur - 1.5, dur, local) as f32),
                p.kick,
                (0.3 * (local * 0.25).sin()) as f32,
                1.2,
            ],
            b: [1.0, 0.4 + 0.6 * p.drone, 0.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [
                smooth(0.2, 3.0, local) as f32,
                p.kick,
                (0.3 * (local * 0.3).sin()) as f32,
                1.1,
            ],
            b: [14.0, 0.5, 0.0, 0.0],
        }),
        _ => None,
    };
    FrameDesc {
        stage: Stage {
            clock,
            sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
            views: vec![View::full(s.camera)],
        },
        planet: s.planet,
        lines: s.lines,
        dots: s.dots,
        stars: s.stars.then(SkyU::default),
        logo,
        glyphs,
        post,
    }
}

/// The depth gauge down the right edge: the layers, and the camera.
fn gauge(hud: &mut Hud, depth: f64, alpha: f32) {
    let u = hud.unit;
    let (x, top, height) = (hud.w - 90.0 * u, 260.0 * u, hud.h - 520.0 * u);
    let y_of = |d: f64| top + (d / prem::R_EARTH) as f32 * height;
    let dim = [0.5, 0.6, 0.7, 0.6 * alpha];
    for k in 0..=40 {
        hud.text_at(
            "-",
            x,
            top + k as f32 / 40.0 * height,
            1.0,
            dim,
            -100.0,
            0.2,
        );
    }
    for (d, name) in [
        (LOCAL_MOHO_KM, "MOHO"),
        (670.0, "670"),
        (2891.0, "CMB"),
        (5150.0, "ICB"),
        (6371.0, "CENTRE"),
    ] {
        let label_w = hud.width(name, 1.2);
        hud.text_at(
            name,
            x - label_w - 12.0 * u,
            y_of(d) - 4.0 * u,
            1.2,
            [0.75, 0.8, 0.85, 0.8 * alpha],
            -100.0,
            0.3,
        );
    }
    hud.text_at(
        "<",
        x + 10.0 * u,
        y_of(depth) - 7.0 * u,
        2.0,
        [1.0, 0.7, 0.3, alpha],
        -100.0,
        1.2,
    );
}

/// The titles, the head number and lines, the labels, the credit, the
/// gauge and the analyser; the credits and greetings at the end.
#[allow(clippy::too_many_arguments)]
fn titles(
    glyphs: &mut Vec<Glyph>,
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
    let white = [0.95, 0.93, 0.88, out];
    let hot = [1.0, 0.62, 0.3, out];
    let pale = [0.75, 0.82, 0.9, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred(
                "A JOURNEY 6,371 KM DOWN, AND OUT AGAIN",
                hud.h * 0.72,
                2.6,
                [1.0, 0.7, 0.45, out],
                st + 6.0,
                0.8,
            );
            hud.centred(
                "THROUGH THE EARTH ON REAL DATA",
                hud.h * 0.72 + 40.0 * u,
                1.8,
                pale,
                st + 8.0,
                0.5,
            );
        }
        Kind::Outro => {
            let mut y = hud.h * 0.56;
            for (i, line) in CREDITS.iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                hud.centred(
                    line,
                    y,
                    1.4,
                    [0.85, 0.88, 0.9, 1.0],
                    st + 0.5 + i as f32 * 0.3,
                    0.5,
                );
                y += 24.0 * u;
            }
            hud.scroller(
                GREETINGS,
                hud.h - 70.0 * u,
                3.0,
                st + 0.8,
                300.0,
                hud::rainbow,
            );
        }
        _ => {
            hud.text_at(
                sc.title,
                60.0 * u,
                hud.h - 190.0 * u,
                5.0,
                white,
                st + 0.3,
                1.0,
            );
            hud.text_at(
                sc.sub,
                62.0 * u,
                hud.h - 140.0 * u,
                2.0,
                pale,
                st + 0.8,
                0.5,
            );
            hud.text_at(
                sc.act,
                60.0 * u,
                50.0 * u,
                2.0,
                [0.65, 0.72, 0.8, 0.8 * out],
                st + 0.2,
                0.4,
            );
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(
                &count,
                60.0 * u,
                80.0 * u,
                1.6,
                [0.5, 0.55, 0.6, 0.7 * out],
                -100.0,
                0.3,
            );
            if !s.head.is_empty() {
                let dw = hud.width(&s.head, 4.0);
                hud.text_at(
                    &s.head,
                    hud.w - dw - 60.0 * u,
                    50.0 * u,
                    4.0,
                    hot,
                    -100.0,
                    0.9,
                );
            }
            for (i, n) in s.numbers.iter().enumerate() {
                hud.right(
                    n,
                    (110.0 + 30.0 * i as f32) * u,
                    2.0,
                    pale,
                    st + 1.0 + i as f32 * 0.3,
                );
            }
            hud.text_at(
                s.credit,
                62.0 * u,
                hud.h - 60.0 * u,
                1.3,
                [0.5, 0.55, 0.6, 0.7 * out],
                st + 1.5,
                0.2,
            );
            for (text, p) in &s.labels {
                if !facing(&s.camera, *p) {
                    continue;
                }
                if let Some((x, y)) = project(&s.camera, *p, size) {
                    hud.text_at(
                        "+",
                        x - 5.0 * u,
                        y - 7.0 * u,
                        1.6,
                        [1.0, 0.85, 0.5, out],
                        st + 1.0,
                        0.8,
                    );
                    hud.text_at(
                        text,
                        x + 10.0 * u,
                        y - 6.0 * u,
                        1.6,
                        [1.0, 0.92, 0.8, out],
                        st + 1.2,
                        0.6,
                    );
                }
            }
            if let Some(d) = s.depth {
                gauge(&mut hud, d, out);
            }
        }
    }
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
}

// ---------------------------------------------------------------- explore

/// The free mode: drag to turn, wheel to zoom (inside the planet too),
/// 1-8 for the views.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    view: u8,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 20.0,
            lon: 140.0,
            dist: 3.0,
            view: 3,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        if let Some(v) = key.parse::<u8>().ok().filter(|v| (1..=8).contains(v)) {
            self.view = v;
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0)) * (self.dist - 0.5).clamp(0.2, 3.0);
        self.lon -= f64::from(dx) * k;
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.9f64.powf(f64::from(steps))).clamp(0.3, 8.0);
    }
}

const VIEWS: [&str; 8] = [
    "SURFACE", "CRUST", "CUT", "SLABS", "PLUMES", "CORE", "FIELD", "AURORA",
];

pub fn explore(
    e: &mut Explore,
    world: &World,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let t = clock.t as f32;
    let mut planet = PlanetU::default();
    planet.core[3] = t;
    let mut lines = None;
    let mut dots = None;
    let mut sun = sun_for(e.lat, e.lon, 0.0);
    match e.view {
        2 => planet.look[2] = 1.0,
        3 => {
            planet.cut_a = with_w(meridian_normal(e.lon - 45.0), 1.0);
            planet.cut_b = with_w(-meridian_normal(e.lon + 45.0), 2.0);
            planet.core = [1.0, 0.8, RC as f32, t];
            planet.tomo[0] = 1.0;
        }
        4 => {
            planet.look[1] = 1.0;
            planet.tomo = [0.0, 99.0, SLAB_Z, 1.0];
            planet.band = SLAB_BAND;
            dots = Some(DotsU {
                look: [2.0, 0.5, 800.0, 1.0],
                more: [0.0, -0.1, 0.0, 0.0],
            });
        }
        5 => {
            planet.look[1] = 1.0;
            planet.tomo = [0.0, PLUME_Z, 99.0, 1.0];
            planet.band = PLUME_BAND;
        }
        6 => {
            planet.look[1] = 0.7;
            let mut l = LinesU::default();
            if let Some(x) = l.sets.get_mut(SET_CORE) {
                *x = set([0.5, 0.9, 1.8], 1.5, 0.8);
                x.style[2] = 0.08;
                x.style[3] = 0.25;
            }
            lines = Some(l);
        }
        7 => {
            planet.look[3] = 1.0;
            planet.mark[2] = world.weakest.0 as f32;
            planet.mark[3] = world.strongest.0 as f32;
            lines = Some(field_lines(0.5, 0.5));
        }
        8 => {
            planet.sky = [1.0, 1.0, 0.8, world.aurora_peak as f32];
            sun = -sun;
            let mut l = LinesU::default();
            if let Some(x) = l.sets.get_mut(SET_AURORA) {
                *x = set([0.3, 1.4, 0.6], 1.3, 0.35);
                x.style[2] = 0.3;
                x.style[3] = 0.8;
            }
            lines = Some(l);
        }
        _ => planet.sky[1] = 1.0,
    }
    let camera = orbit(e.lat, e.lon, e.dist, 40.0);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let p = music::pulse(song.t);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let name = VIEWS
            .get(usize::from(e.view.saturating_sub(1)))
            .copied()
            .unwrap_or("");
        let dw = hud.width(name, 4.0);
        hud.text_at(
            name,
            hud.w - dw - 60.0 * u,
            50.0 * u,
            4.0,
            [1.0, 0.62, 0.3, 1.0],
            -100.0,
            0.9,
        );
        if e.dist < 1.0 {
            let depth = (1.0 - e.dist) * prem::R_EARTH;
            hud.right(
                &format!("{} KM DOWN", thousands(depth.round() as i64)),
                110.0 * u,
                2.0,
                [0.75, 0.82, 0.9, 0.85],
                -100.0,
            );
            gauge(&mut hud, depth, 1.0);
        }
        hud.text_at(
            "EXPLORE",
            60.0 * u,
            hud.h - 150.0 * u,
            3.0,
            [0.95, 0.93, 0.88, 1.0],
            -100.0,
            0.8,
        );
        hud.text_at(
            "DRAG TURN / WHEEL ZOOM, INSIDE TOO / 1-8 VIEWS / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.6,
            [0.7, 0.8, 0.9, 0.8],
            -100.0,
            0.4,
        );
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun, 1.0),
            views: vec![View::full(camera)],
        },
        planet,
        lines,
        dots,
        stars: Some(SkyU::default()),
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.05 + p.kick * 0.1, 0.08],
            b: [t, 0.25, 0.8, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_tile_the_song() {
        let mut end = 0.0;
        for s in SCENES {
            assert_eq!(s.bar, end, "{:?} starts where the last ended", s.kind);
            end = s.bar + s.bars;
        }
        assert_eq!(end, BARS);
        assert!((engine::music::length(&music::Music) - length()).abs() < 0.05);
        let quake = SCENES
            .iter()
            .find(|s| s.kind == Kind::Quake)
            .map(|s| (s.bar, s.bars));
        assert_eq!(
            quake,
            Some((QUAKE_BAR, QUAKE_BARS)),
            "the music's quake is the picture's"
        );
        assert!(
            SCENES
                .iter()
                .any(|s| s.kind == Kind::Inner && s.bar == KEY_BAR),
            "the key changes at the inner core"
        );
    }

    #[test]
    fn the_descent_passes_the_moho_on_the_music() {
        let at = probe_depth(MOHO_BAR).unwrap_or(0.0);
        assert!((at - LOCAL_MOHO_KM).abs() < 1e-6);
        let end = probe_depth(14.999).unwrap_or(0.0);
        assert!((end - 2891.0).abs() < 5.0, "{end}");
        // The column's P speed jumps at the Moho.
        assert!(column(LOCAL_MOHO_KM - 1.0).0 < 7.0 && column(LOCAL_MOHO_KM + 1.0).0 > 7.9);
    }

    #[test]
    fn numbers_read_right() {
        assert_eq!(thousands(6371), "6,371");
        assert_eq!(latlon(-28.0, -58.0), "28S 58W");
    }
}
