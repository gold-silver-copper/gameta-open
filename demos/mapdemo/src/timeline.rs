//! The demo's script: which map, style and overlays show when, the camera,
//! the transitions and the on-screen text. `frame(clock)` turns a moment
//! into everything the renderer draws: per view a camera of the engine's
//! (in a [`Space`]) and our look.

use crate::city;
use crate::earth::{self, Geo};
use crate::gfx::{FrameDesc, Kind, ViewDesc, ViewU};
use crate::music as audio;
use engine::clock::Clock;
use engine::gfx::PostU;
use engine::hud::{self, Hud};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use bytemuck::Zeroable;
use glam::{DVec3, Mat3, Mat4, Vec3};

// Projections (kept in step with common.wgsl).
const GLOBE: i32 = 0;
const EQUIRECT: i32 = 1;
const MERCATOR: i32 = 2;
const MOLLWEIDE: i32 = 3;
const ROBINSON: i32 = 4;
const WINKEL: i32 = 5;
const HAMMER: i32 = 6;
const SINUSOIDAL: i32 = 7;
const ORTHO: i32 = 8;
const STEREO: i32 = 9;
const AEQD: i32 = 10;
const LAEA: i32 = 11;
const ALBERS: i32 = 12;
const LCC: i32 = 13;
const GOODE: i32 = 14;
const EQUAL_EARTH: i32 = 15;
const GALL_PETERS: i32 = 16;
const BONNE: i32 = 17;
const GNOMONIC: i32 = 18;
const CYLINDER: i32 = 19;

const PROJ_NAMES: [&str; 20] = [
    "GLOBE",
    "PLATE CARREE",
    "MERCATOR",
    "MOLLWEIDE",
    "ROBINSON",
    "WINKEL TRIPEL",
    "HAMMER",
    "SINUSOIDAL",
    "ORTHOGRAPHIC",
    "STEREOGRAPHIC",
    "AZIMUTHAL EQUIDISTANT",
    "LAMBERT AZIMUTHAL",
    "ALBERS CONIC",
    "LAMBERT CONFORMAL CONIC",
    "GOODE HOMOLOSINE",
    "EQUAL EARTH",
    "GALL-PETERS",
    "BONNE",
    "GNOMONIC",
    "CYLINDER",
];

// Styles (kept in step with scene.wgsl).
const SAT: i32 = 0;
const TOPO: i32 = 1;
const POLITICAL: i32 = 2;
const CHORO: i32 = 3;
const THERMAL: i32 = 4;
const NIGHT: i32 = 5;
const VECTOR: i32 = 6;
const ANTIQUE: i32 = 7;
const BATHY: i32 = 8;
const HOLO: i32 = 9;
const BLUEPRINT: i32 = 10;
const NDVI: i32 = 11;
const DEM: i32 = 12;

const STYLE_NAMES: [&str; 13] = [
    "SATELLITE", "TOPOGRAPHIC", "POLITICAL", "CHOROPLETH", "THERMAL", "NIGHT LIGHTS", "VECTOR", "ANTIQUE",
    "BATHYMETRY", "HOLOGRAM", "BLUEPRINT", "NDVI", "DEM",
];

// Parameters: 0..16 are the overlays (map.wgsl `ov(i)`), the rest drive
// geometry and post effects. All of them blend across transitions.
const GRAT: usize = 0;
const COAST: usize = 1;
const BORDER: usize = 2;
const TISSOT: usize = 3;
const ROUTES: usize = 4;
const CITIES: usize = 5;
const TILES: usize = 6;
const CONTOUR: usize = 7;
const HEX: usize = 8;
const WIND: usize = 9;
const RANGE: usize = 10;
const QUAKE: usize = 11;
const ORBIT: usize = 12;
const CLOUDS: usize = 13;
const DAYNIGHT: usize = 14;
const THIESSEN: usize = 15;
const RELIEF: usize = 16;
const PRISM: usize = 17;
const SPIKES: usize = 18;
const TILE_Z: usize = 19;
const SPACE: usize = 20;
const CRT: usize = 21;
const INSET: usize = 22;
const PARTS: usize = 23;
const ARCS: usize = 24;
const AURORA: usize = 25;
const PART_WHITE: usize = 26;
const STARLINK: usize = 27;
const FLIGHTS: usize = 28;
const LOGO: usize = 29;
const VCLOUDS: usize = 30;
const N_PARAMS: usize = 31;

type Params = [f32; N_PARAMS];

#[derive(Clone, Copy)]
struct Pose {
    lat: f32,
    lon: f32,
    roll: f32,
    zoom: f32,
    pan: [f32; 2],
    dist: f32,
    tilt: f32,
    yaw: f32,
    focus: (f32, f32),
}

const POSE: Pose = Pose {
    lat: 0.0,
    lon: 0.0,
    roll: 0.0,
    zoom: 1.0,
    pan: [0.0, 0.0],
    dist: 4.6,
    tilt: 0.0,
    yaw: 0.0,
    focus: (0.0, 0.0),
};

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let d = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    a + d * t
}

impl Pose {
    fn mix(&self, o: &Pose, t: f32) -> Pose {
        Pose {
            lat: lerp(self.lat, o.lat, t),
            lon: lerp_angle(self.lon, o.lon, t),
            roll: lerp_angle(self.roll, o.roll, t),
            zoom: lerp(self.zoom, o.zoom, t),
            pan: [lerp(self.pan[0], o.pan[0], t), lerp(self.pan[1], o.pan[1], t)],
            dist: lerp(self.dist, o.dist, t),
            tilt: lerp(self.tilt, o.tilt, t),
            yaw: lerp(self.yaw, o.yaw, t),
            focus: (lerp(self.focus.0, o.focus.0, t), lerp_angle(self.focus.1, o.focus.1, t)),
        }
    }
}

pub struct Ctx<'a> {
    /// Seconds since the scene began.
    local: f32,
    /// Progress through the scene, 0..1.
    u: f32,
    world: &'a Geo,
}

impl Ctx<'_> {
    /// City `i` as (lat, lon) in degrees.
    fn city(&self, i: usize) -> (f32, f32) {
        self.world.cities.get(i).map(|c| (c.lat, c.lon)).unwrap_or((51.5, 0.0))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Special {
    None,
    Suite,
    Tunnel,
    Poly,
    Hex,
    City,
    Terrain,
    Grid,
}

struct Scene {
    bar: f32,
    bars: f32,
    morph: f32,
    special: Special,
    proj: i32,
    style: i32,
    params: &'static [(usize, f32)],
    pose: fn(&Ctx) -> Pose,
    anim: fn(&mut Params, &Ctx),
    title: &'static str,
    sub: &'static str,
    code: &'static str,
    flash: bool,
    /// Enter through a hexagon wipe from the previous scene's last frame.
    wipe: bool,
}

fn no_anim(_: &mut Params, _: &Ctx) {}

const GREETINGS: &str = "GREETINGS TO GERARDUS MERCATOR, KARL MOLLWEIDE, ERNST HAMMER, OSWALD WINKEL, \
J. PAUL GOODE, ARTHUR ROBINSON, BUCKMINSTER FULLER, ARNO PETERS, BOJAN SAVRIC, TOM PATTERSON AND BERNHARD JENNY, \
NATURAL EARTH, NASA, MAPZEN ... AND EVERYONE WHO EVER ARGUED ABOUT THE SIZE OF GREENLAND  ***  ";

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const SCENES: &[Scene] = &[
    Scene {
        bar: 0.0,
        bars: 4.0,
        morph: 0.0,
        special: Special::None,
        proj: GLOBE,
        style: VECTOR,
        params: &[(GRAT, 0.8), (SPACE, 1.0), (CRT, 0.5), (LOGO, 1.0)],
        pose: |c| Pose {
            dist: lerp(9.0, 3.3, smooth(0.0, 1.0, c.u)),
            lon: -c.local * 14.0,
            lat: 20.0,
            yaw: 0.0,
            ..POSE
        },
        anim: |p, c| {
            p[LOGO] = smooth(0.2, 4.5, c.local);
        },
        title: "MERIDIAN",
        sub: "A CARTOGRAPHIC DEMO",
        code: "",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 4.0,
        bars: 6.0,
        morph: 3.0,
        special: Special::None,
        proj: GLOBE,
        style: SAT,
        params: &[(VCLOUDS, 1.0), (DAYNIGHT, 1.0), (SPACE, 1.0), (AURORA, 0.8)],
        pose: |c| Pose {
            dist: lerp(3.3, 2.9, c.u),
            lon: 50.0 - c.local * 5.0,
            lat: 28.0 - c.u * 10.0,
            yaw: -8.0 + c.u * 16.0,
            ..POSE
        },
        anim: no_anim,
        title: "ORTHOGRAPHIC GLOBE",
        sub: "VOLUMETRIC CLOUDS / RAYLEIGH SKY / TERMINATOR / CITY LIGHTS",
        code: "WGS 84",
        flash: true,
        wipe: false,
    },
    Scene {
        bar: 10.0,
        bars: 2.0,
        morph: 4.0,
        special: Special::None,
        proj: EQUIRECT,
        style: SAT,
        params: &[(GRAT, 1.0), (CLOUDS, 0.5), (DAYNIGHT, 0.7), (COAST, 0.2)],
        pose: |c| Pose {
            lon: 10.0 - c.local * 1.5,
            ..POSE
        },
        anim: no_anim,
        title: "PLATE CARREE",
        sub: "EQUIRECTANGULAR / GRATICULE EVERY 10 AND 30 DEGREES",
        code: "EPSG:4326",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 12.0,
        bars: 4.0,
        morph: 2.5,
        special: Special::None,
        proj: MERCATOR,
        style: POLITICAL,
        params: &[(TILES, 1.0), (COAST, 0.6), (BORDER, 0.7), (CITIES, 1.0)],
        pose: |c| {
            let (lat, lon) = c.city(0);
            let z = 1.0 + 3.0 * smooth(0.25, 1.0, c.u);
            let y = (std::f32::consts::FRAC_PI_4 + lat.to_radians() * 0.5).tan().ln() * 0.62;
            Pose {
                lon,
                zoom: z,
                pan: [0.0, -y * z * smooth(0.15, 0.6, c.u)],
                ..POSE
            }
        },
        anim: |p, c| {
            p[TILE_Z] = 0.6 + 2.8 * smooth(0.2, 1.0, c.u);
        },
        title: "WEB MERCATOR",
        sub: "SLIPPY MAP TILES Z0 TO Z4 / CONFORMAL",
        code: "EPSG:3857 / 1569",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 16.0,
        bars: 12.0,
        morph: 0.0,
        special: Special::Suite,
        proj: MERCATOR,
        style: POLITICAL,
        params: &[],
        pose: |_| POSE,
        anim: no_anim,
        title: "PROJECTION SUITE",
        sub: "",
        code: "",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 28.0,
        bars: 6.0,
        morph: 3.0,
        special: Special::None,
        proj: GLOBE,
        style: SAT,
        params: &[(FLIGHTS, 1.0), (CITIES, 0.4), (DAYNIGHT, 1.0), (SPACE, 1.0), (AURORA, 1.0), (VCLOUDS, 0.6)],
        pose: |c| Pose {
            lat: 42.0,
            lon: -75.0 + c.local * 6.0,
            dist: lerp(3.2, 2.7, c.u),
            ..POSE
        },
        anim: no_anim,
        title: "AIR TRAFFIC",
        sub: "EVERY AIRLINE ROUTE ON EARTH, LIFTED OFF THE GLOBE / AURORA",
        code: "ADS-B",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 34.0,
        bars: 4.0,
        morph: 3.0,
        special: Special::None,
        proj: GLOBE,
        style: DEM,
        params: &[(PARTS, 1.0), (COAST, 0.8), (GRAT, 0.15), (SPACE, 1.0)],
        pose: |c| Pose {
            lat: 25.0,
            lon: 10.0 - c.local * 8.0,
            dist: 2.8,
            ..POSE
        },
        anim: no_anim,
        title: "WIND",
        sub: "16384 GPU PARTICLES / MIDPOINT INTEGRATION / DIVERGENCE-FREE FLOW",
        code: "COMPUTE SHADER",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 38.0,
        bars: 4.0,
        morph: 3.0,
        special: Special::None,
        proj: STEREO,
        style: BATHY,
        params: &[(QUAKE, 1.0), (GRAT, 0.6), (COAST, 0.8)],
        pose: |c| Pose {
            lat: -90.0,
            roll: -c.local * 5.0,
            ..POSE
        },
        anim: no_anim,
        title: "POLAR STEREOGRAPHIC",
        sub: "ANTARCTICA / REAL USGS EARTHQUAKES M4.5+, LAST 30 DAYS",
        code: "EPSG:3031",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 42.0,
        bars: 4.0,
        morph: 0.0,
        special: Special::Hex,
        proj: GLOBE,
        style: NIGHT,
        params: &[(SPACE, 1.0)],
        pose: |_| POSE,
        anim: no_anim,
        title: "DISCRETE GLOBAL GRID",
        sub: "12962 CELLS OF A GOLDBERG POLYHEDRON / ELEVATION, THEN NIGHT LIGHTS",
        code: "DGGS",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 46.0,
        bars: 2.0,
        morph: 2.5,
        special: Special::None,
        proj: EQUIRECT,
        style: CHORO,
        params: &[(PRISM, 0.35), (BORDER, 0.8)],
        pose: |c| Pose {
            lon: 10.0 + c.local * 2.0,
            dist: 4.8,
            tilt: lerp(20.0, 48.0, smooth(0.0, 0.7, c.u)),
            ..POSE
        },
        anim: no_anim,
        title: "PRISM MAP",
        sub: "EXTRUDED GDP PER PERSON",
        code: "3D",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 48.0,
        bars: 2.0,
        morph: 1.5,
        special: Special::None,
        proj: EQUIRECT,
        style: NIGHT,
        params: &[(SPIKES, 0.9), (GRAT, 0.2)],
        pose: |c| Pose {
            lon: 10.0 + c.local * 1.5,
            dist: 4.6,
            tilt: 52.0,
            ..POSE
        },
        anim: no_anim,
        title: "SPIKE MAP",
        sub: "THE 48 BIGGEST CITIES",
        code: "3D",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 50.0,
        bars: 8.0,
        morph: 0.0,
        special: Special::Terrain,
        proj: EQUIRECT,
        style: TOPO,
        params: &[(GRAT, 0.6)],
        pose: |_| POSE,
        anim: no_anim,
        title: "TERRAIN",
        sub: "HIMALAYA / RAYMARCHED DEM / 200 M CONTOURS / LIDAR SWEEP",
        code: "MT EVEREST / 2.5X VERTICAL",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 58.0,
        bars: 4.0,
        morph: 0.0,
        special: Special::None,
        proj: GLOBE,
        style: HOLO,
        params: &[(ORBIT, 1.0), (GRAT, 0.6), (SPACE, 1.0), (CRT, 0.5), (INSET, 1.0), (STARLINK, 1.0)],
        pose: |c| Pose {
            lon: -c.local * 10.0,
            lat: 25.0,
            dist: 3.1,
            ..POSE
        },
        anim: no_anim,
        title: "ORBITAL",
        sub: "STARLINK SHELL 1: 72 PLANES X 22 / ISS GROUND TRACKS / FOOTPRINT",
        code: "TLE",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 62.0,
        bars: 2.0,
        morph: 1.5,
        special: Special::None,
        proj: GLOBE,
        style: SAT,
        params: &[(SPACE, 1.0), (GRAT, 0.25), (CITIES, 0.8), (VCLOUDS, 1.0)],
        pose: |c| Pose {
            lat: 40.75,
            lon: -73.99,
            dist: 1.0 + 2.2 * (-c.local * 1.9).exp(),
            ..POSE
        },
        anim: no_anim,
        title: "POWERS OF TEN",
        sub: "FROM ORBIT TO MIDTOWN MANHATTAN",
        code: "40.75N 73.99W",
        flash: false,
        wipe: false,
    },
    Scene {
        bar: 64.0,
        bars: 8.0,
        morph: 0.0,
        special: Special::City,
        proj: GLOBE,
        style: NIGHT,
        params: &[],
        pose: |_| POSE,
        anim: no_anim,
        title: "MANHATTAN",
        sub: "OPENSTREETMAP BUILDINGS AT THEIR MAPPED HEIGHTS / LIVE TRAFFIC",
        code: "OSM / ODBL",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 72.0,
        bars: 8.0,
        morph: 0.0,
        special: Special::Poly,
        proj: GLOBE,
        style: SAT,
        params: &[(GRAT, 0.3), (COAST, 0.4), (SPACE, 1.0)],
        pose: |_| POSE,
        anim: no_anim,
        title: "DYMAXION",
        sub: "BUCKMINSTER FULLER / THE ICOSAHEDRON UNFOLDED",
        code: "1943",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 80.0,
        bars: 2.0,
        morph: 0.0,
        special: Special::Tunnel,
        proj: GLOBE,
        style: SAT,
        params: &[],
        pose: |_| POSE,
        anim: no_anim,
        title: "MERCATOR TUNNEL",
        sub: "LOG-POLAR IS MERCATOR: ONE CONFORMAL EARTH AFTER ANOTHER",
        code: "LOXODROME",
        flash: true,
        wipe: false,
    },
    Scene {
        bar: 82.0,
        bars: 6.0,
        morph: 0.0,
        special: Special::Grid,
        proj: GLOBE,
        style: SAT,
        params: &[(GRAT, 0.5), (COAST, 0.3)],
        pose: |_| POSE,
        anim: no_anim,
        title: "ATLAS",
        sub: "TWELVE PROJECTIONS / ONE PLANET",
        code: "",
        flash: false,
        wipe: true,
    },
    Scene {
        bar: 88.0,
        bars: 6.0,
        morph: 3.0,
        special: Special::None,
        proj: GLOBE,
        style: NIGHT,
        params: &[(DAYNIGHT, 1.0), (SPACE, 1.0), (CITIES, 0.3), (FLIGHTS, 1.0), (AURORA, 1.0), (VCLOUDS, 0.8), (LOGO, 1.0)],
        pose: |c| Pose {
            lon: -c.local * 9.0,
            lat: 15.0,
            dist: lerp(3.0, 7.5, smooth(0.2, 1.0, c.u)),
            ..POSE
        },
        anim: |p, c| {
            p[LOGO] = smooth(1.0, 5.0, c.local) * (1.0 - smooth(9.0, 11.5, c.local));
        },
        title: "MERIDIAN",
        sub: "",
        code: "",
        flash: false,
        wipe: false,
    },
];

/// Screen y of latitude `lat` (degrees) on the central meridian of the
/// Albers map (common.wgsl `p_albers` and its fit).
fn albers_y(lat: f32) -> f32 {
    let (p1, p2, p0) = (29.5f32.to_radians(), 45.5f32.to_radians(), 23f32.to_radians());
    let n = 0.5 * (p1.sin() + p2.sin());
    let c = p1.cos() * p1.cos() + 2.0 * n * p1.sin();
    let rho = |p: f32| (c - 2.0 * n * p.sin()).max(0.0).sqrt() / n;
    (rho(p0) - rho(lat.to_radians()) + 0.35) * 0.62
}

/// Scenes' start times (seconds), for skipping.
pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| f64::from(s.bar) * audio::BAR_SECONDS).collect()
}

pub fn length() -> f64 {
    audio::SONG_BARS * audio::BAR_SECONDS
}

fn scene_at(bar: f32) -> Option<(usize, &'static Scene)> {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    SCENES.get(i).map(|s| (i, s))
}

fn params_of(s: &Scene, c: &Ctx) -> Params {
    let mut p = [0.0; N_PARAMS];
    for (i, v) in s.params {
        if let Some(slot) = p.get_mut(*i) {
            *slot = *v;
        }
    }
    (s.anim)(&mut p, c);
    p
}

/// The aspect frame's rotation: aspect (0, 0) looks at (lat, lon), turned by roll.
fn aspect_rotation(lat: f32, lon: f32, roll: f32) -> Mat3 {
    let (la, lo, r) = (lat.to_radians(), lon.to_radians(), roll.to_radians());
    let c = Vec3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos());
    let e = Vec3::new(lo.cos(), 0.0, -lo.sin());
    let n = c.cross(e);
    let e2 = e * r.cos() + n * r.sin();
    let n2 = -e * r.sin() + n * r.cos();
    Mat3::from_cols(e2, n2, c)
}

/// The whole frame.
const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// The Sun on the globe at `t` seconds: it runs west over the day.
fn sun_dir(t: f32) -> Vec3 {
    let lon = (40.0 - t * 5.0).to_radians();
    let dec = 18f32.to_radians();
    Vec3::new(dec.cos() * lon.sin(), dec.sin(), dec.cos() * lon.cos())
}

fn dir(lat: f32, lon: f32) -> Vec3 {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    Vec3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos())
}

struct Look {
    proj: [i32; 2],
    proj_mix: f32,
    style: [i32; 2],
    style_mix: f32,
    pose: Pose,
    params: Params,
    swipe: Option<i32>,
}

/// The camera of a pose: orbiting the globe (or facing the flat map) in
/// the aspect frame, which `ViewU::rot` turns onto the Earth. The engine
/// takes it as a globe camera: for the globe aspect (0, 0) that is the
/// Earth itself, for the flat maps the plane they lie in.
fn camera(pose: &Pose) -> Camera {
    let tilt = f64::from(pose.tilt).to_radians();
    let yaw = f64::from(pose.yaw).to_radians();
    let dist = f64::from(pose.dist);
    let eye = DVec3::new(yaw.sin() * tilt.cos() * dist, -tilt.sin() * dist, yaw.cos() * tilt.cos() * dist);
    // Close to the globe the near plane follows the surface in (the dive).
    let near = ((dist - 1.0) * 0.3).clamp(0.0003, 0.05);
    Camera::look(Space::Globe, eye, DVec3::ZERO, DVec3::Y, 35.0, near, Some(100.0))
}

struct Common {
    t: f32,
    kick: f32,
    bar: f32,
    /// The lead's note envelope and the crash's: the pictures hit on them.
    lead: f32,
    crash: f32,
}

/// A map view of `look` in `rect`: its camera and its look.
fn map_view(look: &Look, k: &Common, globe_space: f32, rect: [f32; 4], kind: Kind) -> ViewDesc {
    // Crashes punch the camera in.
    let mut pose = look.pose;
    pose.dist *= 1.0 - k.crash * 0.035;
    pose.zoom *= 1.0 + k.crash * 0.03;
    ViewDesc {
        camera: camera(&pose),
        rect,
        u: look_u(look, k, globe_space),
        kind,
    }
}

/// The look of `look`: projections, styles, overlays and effects.
fn look_u(look: &Look, k: &Common, globe_space: f32) -> ViewU {
    let rot = aspect_rotation(look.pose.lat, look.pose.lon, look.pose.roll);
    let p = &look.params;
    let g = |i: usize| p.get(i).copied().unwrap_or(0.0);
    let globe_w = |i: i32, w: f32| if i == GLOBE { w } else { 0.0 };
    let gw = globe_w(look.proj[0], 1.0 - look.proj_mix) + globe_w(look.proj[1], look.proj_mix);
    let focus = dir(look.pose.focus.0, look.pose.focus.1);
    let mut ov = [[0.0; 4]; 4];
    for (i, slot) in ov.iter_mut().flat_map(|r| r.iter_mut()).enumerate() {
        *slot = g(i);
    }
    let (swipe_x, swipe_style) = match look.swipe {
        Some(s) => ((k.t * 0.9).sin() * 0.55, s as f32),
        None => (-2.0, 0.0),
    };
    ViewU {
        rot: Mat4::from_mat3(rot).to_cols_array_2d(),
        proj: [look.proj[0] as f32, look.proj[1] as f32, look.proj_mix, look.pose.zoom],
        pan: [look.pose.pan[0], look.pose.pan[1], g(RELIEF), g(PRISM)],
        style: [look.style[0] as f32, look.style[1] as f32, look.style_mix, g(SPIKES)],
        focus: [focus.x, focus.y, focus.z, g(TILE_Z)],
        terr: [g(PARTS), g(ARCS), g(AURORA), g(PART_WHITE)],
        misc: [swipe_x, swipe_style, 1.0, if g(RELIEF) + g(PRISM) + g(SPIKES) > 0.0 { 1.0 } else { 2.0 }],
        ov,
        fx: [g(STARLINK), 0.0, 0.0, 0.0],
        fx2: [0.0, g(FLIGHTS), g(LOGO), g(VCLOUDS)],
        env: [gw, g(SPACE) * globe_space, k.kick, k.lead],
    }
}

/// A look with nothing on but the clock's envelopes.
fn plain_u(k: &Common) -> ViewU {
    ViewU {
        rot: Mat4::IDENTITY.to_cols_array_2d(),
        misc: [-2.0, 0.0, 1.0, 1.0],
        env: [0.0, 0.0, k.kick, k.lead],
        ..ViewU::zeroed()
    }
}

/// Everything to draw at `clock` into a `size` frame.
pub fn frame(clock: Clock, size: [u32; 2], world: &Geo, levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let tf = t as f32;
    let bar = (t / audio::BAR_SECONDS) as f32;
    let Some((index, scene)) = scene_at(bar) else {
        return FrameDesc::new(clock, sun_dir(tf), Vec::new(), Vec::new(), PostU::default(), None);
    };
    let start = scene.bar * audio::BAR_SECONDS as f32;
    let dur = scene.bars * audio::BAR_SECONDS as f32;
    let local = tf - start;
    let c = Ctx {
        local,
        u: (local / dur).clamp(0.0, 1.0),
        world,
    };
    let pulse = audio::pulse(t);
    let kick = pulse.kick;
    let k = Common {
        t: tf,
        kick,
        bar,
        lead: pulse.lead,
        crash: pulse.crash,
    };
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let aspect = w / h;
    let unit = h / 1080.0;

    let mut views = Vec::new();
    let mut glyphs = Vec::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit,
        t: tf,
        w,
        h,
    };
    let mut post = PostU {
        a: [1.0, 0.0, 0.06 + kick * 0.3, 0.0],
        b: [tf, 0.35, 0.85, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    };
    if scene.flash {
        post.a[1] = (-local * 5.0).exp() * 0.7;
        post.c[2] = (1.0 - local * 2.5).max(0.0) * 0.6;
    }
    // Hits: snares tear the picture a little, crashes flash it.
    post.c[2] += pulse.snare * 0.12;
    post.a[1] += pulse.crash * 0.1;

    let mut poly = None;
    match scene.special {
        Special::Poly => poly = Some(poly_view(&mut views, &c, &k)),
        Special::Hex => hex_view(&mut views, &c, &k),
        Special::Tunnel => views.push(tunnel_view(&k)),
        Special::City => views.push(city_view(&c, &k)),
        Special::Terrain => views.push(terrain_view(&c, &k)),
        Special::Grid => grid_views(&mut views, &mut hud, &c, &k, w, h),
        Special::Suite => suite_view(&mut views, &mut hud, &c, &k, &mut post),
        Special::None => {
            let prev = index.checked_sub(1).and_then(|i| SCENES.get(i));
            let look = blend(scene, prev, &c, world);
            post.a[3] = look.params.get(CRT).copied().unwrap_or(0.0);
            post.c[3] = post.a[3];
            views.push(map_view(&look, &k, 1.0, FULL, Kind::Map));
            let inset = look.params.get(INSET).copied().unwrap_or(0.0);
            if inset > 0.01 {
                inset_view(&mut views, &mut hud, &k, inset, w, h);
            }
        }
    }

    // Text.
    let text_alpha = (local / 0.3).min(1.0) * ((dur - local) / 0.4).clamp(0.0, 1.0);
    match (index, scene.special) {
        (0, _) => intro_text(&mut hud, &c),
        (_, Special::Suite) => {}
        (i, _) if i + 1 == SCENES.len() => {
            outro_text(&mut hud, &c);
            hud.scroller(GREETINGS, hud.h * 0.86, 4.0, start + 4.0, 260.0, hud::rainbow);
        }
        (_, Special::Grid) => {
            scene_text(&mut hud, scene, start, text_alpha, index);
            hud.scroller(GREETINGS, hud.h * 0.5 - 20.0 * hud.unit, 5.0, start + 1.0, 300.0, hud::rainbow);
        }
        _ => scene_text(&mut hud, scene, start, text_alpha, index),
    }
    if !matches!(scene.special, Special::Grid) && index > 0 && index + 1 < SCENES.len() {
        readout(&mut hud, scene, &c, &k, index, text_alpha);
    }

    // Enter through a hexagon wipe; flare the sun on the globe.
    if scene.wipe && local < 1.2 {
        post.d[0] = smooth(0.0, 1.2, local).max(0.001);
    }
    if let Some(f) = views.first().filter(|v| v.kind == Kind::Map).and_then(|v| flare(v, aspect, tf)) {
        post.d[1] = f[0];
        post.d[2] = f[1];
        post.d[3] = f[2];
    }
    // The music drives the glow: the low bands swell the bloom.
    let bass = levels.iter().take(3).sum::<f32>() / 3.0;
    post.b[2] += bass * 0.35;
    if index > 0 && index + 1 < SCENES.len() {
        hud.spectrum(levels, text_alpha.max(0.4), 60.0, hud::heat);
    }

    // Fades.
    let total = length() as f32;
    let fade_in = (tf / 2.5).min(1.0);
    let fade_out = ((total - tf) / 4.0).clamp(0.0, 1.0);
    post.a[0] = fade_in * fade_out;
    // A breath: the music stops for a beat, the picture holds its breath too.
    if pulse.breath {
        post.a[0] *= 0.3;
        post.c[2] = post.c[2].max(0.5);
    }
    FrameDesc::new(clock, sun_dir(tf), views, glyphs, post, poly)
}

fn blend(scene: &Scene, prev: Option<&Scene>, c: &Ctx, world: &Geo) -> Look {
    let cur_params = params_of(scene, c);
    let cur_pose = (scene.pose)(c);
    let swipe = None;
    let Some(prev) = prev.filter(|p| p.special == Special::None && scene.morph > 0.0) else {
        return Look {
            proj: [scene.proj, scene.proj],
            proj_mix: 1.0,
            style: [scene.style, scene.style],
            style_mix: 1.0,
            pose: cur_pose,
            params: cur_params,
            swipe,
        };
    };
    let pdur = prev.bars * audio::BAR_SECONDS as f32;
    let pc = Ctx {
        local: pdur,
        u: 1.0,
        world,
    };
    let prev_params = params_of(prev, &pc);
    let prev_pose = (prev.pose)(&pc);
    let m = smooth(0.0, scene.morph, c.local);
    let ms = smooth(0.0, (scene.morph * 0.7).max(0.5), c.local);
    let mut params = [0.0; N_PARAMS];
    for (i, slot) in params.iter_mut().enumerate() {
        let a = prev_params.get(i).copied().unwrap_or(0.0);
        let b = cur_params.get(i).copied().unwrap_or(0.0);
        *slot = lerp(a, b, ms);
    }
    Look {
        proj: [prev.proj, scene.proj],
        proj_mix: m,
        style: [prev.style, scene.style],
        style_mix: ms,
        pose: prev_pose.mix(&cur_pose, m),
        params,
        swipe: swipe.filter(|_| ms > 0.99),
    }
}

fn inset_view(views: &mut Vec<ViewDesc>, hud: &mut Hud, k: &Common, alpha: f32, w: f32, h: f32) {
    let iw = 0.30;
    let ih = iw * w / h * 0.5;
    let rect = [1.0 - iw - 0.02, 1.0 - ih - 0.03, iw, ih];
    let mut params = [0.0; N_PARAMS];
    params[ORBIT] = 1.0;
    params[GRAT] = 0.4;
    params[COAST] = 0.6;
    params[DAYNIGHT] = 0.6;
    let look = Look {
        proj: [EQUIRECT, EQUIRECT],
        proj_mix: 1.0,
        style: [SAT, SAT],
        style_mix: 1.0,
        pose: Pose {
            lon: 0.0,
            lat: 0.0,
            dist: 4.15,
            ..POSE
        },
        params,
        swipe: None,
    };
    let mut v = map_view(&look, k, 0.0, rect, Kind::Map);
    v.u.misc[2] = alpha;
    v.u.misc[3] = 2.0;
    views.push(v);
    hud.text(
        "GROUND TRACK / PLATE CARREE",
        rect[0] * w,
        (rect[1] * h) - 30.0 * hud.unit,
        2.0,
        [0.6, 1.2, 1.4, alpha],
        0.0,
    );
}

/// The Himalaya flyover: a camera over Everest, in metres east, up and
/// south of the peak (the shader's unit is 10 km).
fn terrain_view(c: &Ctx, k: &Common) -> ViewDesc {
    let (plat_deg, plon_deg) = earth::PEAK;
    let (plat, plon) = (plat_deg.to_radians(), plon_deg.to_radians());
    let exag = 2.5;
    // One unit is 10 km. Fly north (towards -z) from the Ganges plain,
    // past Everest, onto the Tibetan plateau.
    let path = |s: f32| -> Vec3 {
        let z = 40.0 - s * 4.2;
        let x = 7.0 * (0.23 * (s - 9.5)).sin() - 1.5;
        Vec3::new(x, 0.0, z)
    };
    let ground = |p: Vec3| -> f32 {
        let lat = plat - p.z * 10.0 / 6371.0;
        let lon = plon + p.x * 10.0 / (6371.0 * plat.cos().max(0.1));
        c.world.detail_km(lat.to_degrees(), lon.to_degrees()).max(0.0) * exag / 10.0
    };
    let s = c.local;
    let here = path(s);
    let mut floor: f32 = 0.0;
    for i in 0..12 {
        let q = path(s + i as f32 * 0.4);
        for dx in [-2.0, 0.0, 2.0] {
            floor = floor.max(ground(q + Vec3::new(dx, 0.0, 0.0)));
        }
    }
    let alt = floor + 0.9 + 0.3 * (s * 0.3).sin();
    let eye = Vec3::new(here.x, alt, here.z);
    let ahead = path(s + 1.5);
    let target = Vec3::new(ahead.x, alt - 0.9, ahead.z - 4.0);
    let unit = 10_000.0;
    let peak = Space::Local(Geodetic::new(f64::from(plat_deg), f64::from(plon_deg), 0.0));
    let camera = Camera::look(peak, eye.as_dvec3() * unit, target.as_dvec3() * unit, DVec3::Y, 55.0, 0.02 * unit, Some(400.0 * unit));
    let mut u = plain_u(k);
    u.ov[0][0] = 0.5;
    u.terr = [plat, plon, exag, smooth(0.35, 0.5, c.u) * (1.0 - smooth(0.85, 0.95, c.u))];
    u.misc[3] = smooth(0.1, 0.3, c.u);
    ViewDesc {
        camera,
        rect: FULL,
        u,
        kind: Kind::Terrain,
    }
}

const GRID: [(i32, i32); 12] = [
    (GLOBE, SAT),
    (EQUIRECT, TOPO),
    (MERCATOR, POLITICAL),
    (MOLLWEIDE, CHORO),
    (ROBINSON, THERMAL),
    (WINKEL, NIGHT),
    (HAMMER, NDVI),
    (GOODE, BATHY),
    (EQUAL_EARTH, ANTIQUE),
    (AEQD, HOLO),
    (STEREO, VECTOR),
    (BONNE, BLUEPRINT),
];

fn grid_views(views: &mut Vec<ViewDesc>, hud: &mut Hud, c: &Ctx, k: &Common, w: f32, h: f32) {
    let (cols, rows) = (4usize, 3usize);
    // Styles move one cell along every bar.
    let shift = (c.local / audio::BAR_SECONDS as f32).floor() as usize;
    let bar_phase = (c.local / audio::BAR_SECONDS as f32).fract();
    let ms = smooth(0.0, 0.3, bar_phase);
    for (i, (proj, _)) in GRID.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let pad = 0.004;
        let rect = [
            col as f32 / cols as f32 + pad,
            row as f32 / rows as f32 + pad,
            1.0 / cols as f32 - 2.0 * pad,
            1.0 / rows as f32 - 2.0 * pad,
        ];
        let style_of = |s: usize| GRID.get((i + s) % GRID.len()).map(|g| g.1).unwrap_or(SAT);
        let mut params = [0.0; N_PARAMS];
        params[GRAT] = 0.5;
        params[COAST] = 0.3;
        params[SPACE] = 1.0;
        params[CLOUDS] = if style_of(shift) == SAT { 0.6 } else { 0.0 };
        params[DAYNIGHT] = if style_of(shift) == SAT { 0.5 } else { 0.0 };
        let appear = smooth(i as f32 * 0.08, i as f32 * 0.08 + 0.5, c.local);
        let globe = *proj == GLOBE;
        let look = Look {
            proj: [*proj, *proj],
            proj_mix: 1.0,
            style: [style_of(shift.saturating_sub(1)), style_of(shift)],
            style_mix: if shift == 0 { 1.0 } else { ms },
            pose: Pose {
                lon: -k.t * 12.0,
                lat: match *proj {
                    AEQD => 90.0,
                    STEREO => -90.0,
                    GLOBE => 20.0,
                    _ => 0.0,
                },
                dist: if globe { 3.0 } else { 6.0 } / appear.max(0.05),
                focus: (90.0, 0.0),
                ..POSE
            },
            params,
            swipe: None,
        };
        let mut v = map_view(&look, k, 1.0, rect, Kind::Map);
        v.u.misc[2] = appear;
        v.u.misc[3] = 4.0;
        views.push(v);
        let name = PROJ_NAMES.get(*proj as usize).copied().unwrap_or("");
        let sname = STYLE_NAMES.get(style_of(shift) as usize).copied().unwrap_or("");
        hud.text(name, rect[0] * w + 10.0 * hud.unit, rect[1] * h + 10.0 * hud.unit, 2.0, [1.3, 1.3, 1.4, appear], 0.0);
        hud.text(sname, rect[0] * w + 10.0 * hud.unit, rect[1] * h + 30.0 * hud.unit, 1.6, [0.9, 0.8, 0.5, appear], 0.0);
    }
}

/// MERIDIAN's labels: settled text that decodes in from `start - 10`.
trait Label {
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, colour: [f32; 4], start: f32);
}

impl Label for Hud<'_> {
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, colour: [f32; 4], start: f32) {
        self.text_at(s, x, y, size, colour, start - 10.0, 0.8);
    }
}

fn intro_text(hud: &mut Hud, c: &Ctx) {
    let a = ((c.local - 0.8) / 0.5).clamp(0.0, 1.0) * ((8.0 - c.local) / 0.6).clamp(0.0, 1.0);
    // The title itself is the chrome logo (fx.wgsl).
    let y = hud.h * 0.5 + 110.0 * hud.unit;
    let lines = ["A CARTOGRAPHIC DEMO", "EVERY MAP IS A LIE  /  HERE ARE TWENTY OF THEM"];
    for (i, l) in lines.iter().enumerate() {
        let lw = hud.width(l, 3.0);
        hud.text_at(
            l,
            (hud.w - lw) * 0.5,
            y + (130.0 + i as f32 * 36.0) * hud.unit,
            3.0,
            [0.5, 1.4, 0.9, a],
            hud.t - c.local + 2.2 + i as f32 * 0.8,
            1.0,
        );
    }
}

fn outro_text(hud: &mut Hud, c: &Ctx) {
    let a = ((c.local - 1.0) / 0.6).clamp(0.0, 1.0);
    let lines: [(&str, f32, [f32; 4]); 7] = [
        ("", 12.0, [1.0; 4]),
        ("", 3.0, [1.0; 4]),
        ("CODE  SHADERS  SYNTH  IN RUST", 2.6, [1.1, 1.2, 1.3, a]),
        ("WGPU / WINIT / GAMETA AUDIO", 2.6, [1.1, 1.2, 1.3, a]),
        ("NASA  DMSP  NATURAL EARTH  AWS TERRAIN  OPENSTREETMAP  OPENFLIGHTS  USGS", 1.8, [0.8, 0.9, 1.0, a]),
        ("", 3.0, [1.0; 4]),
        ("THE EARTH IS NOT FLAT. NOR IS IT ANY OF THESE.", 2.6, [1.4, 1.0, 0.5, a]),
    ];
    let mut y = hud.h * 0.66;
    for (i, (l, size, col)) in lines.iter().enumerate().skip(2) {
        let lw = hud.width(l, *size);
        hud.text_at(l, (hud.w - lw) * 0.5, y, *size, *col, hud.t - c.local + 1.0 + i as f32 * 0.9, 1.2);
        y += (size * 7.0 + 22.0) * hud.unit;
    }
}

fn scene_text(hud: &mut Hud, scene: &Scene, start: f32, alpha: f32, index: usize) {
    let u = hud.unit;
    let x = 60.0 * u;
    let base = hud.h - 150.0 * u;
    hud.text_at(scene.title, x, base, 7.0, [1.5, 1.55, 1.6, alpha], start + 0.15, 1.4);
    hud.text_at(scene.sub, x, base + 70.0 * u, 2.4, [0.9, 1.1, 1.25, alpha * 0.9], start + 0.5, 0.8);
    hud.text_at(scene.code, x, 50.0 * u, 3.0, [1.4, 1.0, 0.45, alpha], start + 0.3, 1.0);
    let n = format!("{:02}/{:02}", index, SCENES.len() - 2);
    let nw = hud.width(&n, 2.4);
    hud.text_at(&n, hud.w - nw - 60.0 * u, hud.h - 80.0 * u, 2.4, [0.8, 0.85, 0.9, alpha], start, 0.6);
}

fn fmt_lat(v: f32) -> String {
    format!("{:05.2}{}", v.abs(), if v >= 0.0 { 'N' } else { 'S' })
}

fn fmt_lon(v: f32) -> String {
    let v = (v + 540.0).rem_euclid(360.0) - 180.0;
    format!("{:06.2}{}", v.abs(), if v >= 0.0 { 'E' } else { 'W' })
}

fn readout(hud: &mut Hud, scene: &Scene, c: &Ctx, k: &Common, _index: usize, alpha: f32) {
    let u = hud.unit;
    let (lat, lon, zoom) = match scene.special {
        Special::Terrain => (earth::PEAK.0, earth::PEAK.1, 0.0),
        _ => {
            let p = (scene.pose)(c);
            (p.lat, p.lon, p.zoom)
        }
    };
    let style = STYLE_NAMES.get(scene.style as usize).copied().unwrap_or("");
    let lines = [
        format!("CTR {} {}", fmt_lat(lat), fmt_lon(lon)),
        if zoom > 0.0 {
            format!("SCALE 1:{:.0}M", 90.0 / zoom.max(0.01))
        } else {
            "SCALE 1:250K".to_string()
        },
        format!("STYLE {style}"),
        format!("T+{:06.2} BAR {:03}", k.t, k.bar.floor() as i32),
    ];
    let mut y = 50.0 * u;
    for l in &lines {
        let lw = hud.width(l, 2.0);
        hud.text_at(l, hud.w - lw - 60.0 * u, y, 2.0, [0.75, 0.85, 0.95, alpha * 0.85], 0.0, 0.5);
        y += 22.0 * u;
    }
}

/// The Dymaxion scene: globe, to icosahedron, unfolded flat, folded back.
fn poly_view(views: &mut Vec<ViewDesc>, c: &Ctx, k: &Common) -> crate::poly::PolyU {
    let l = c.local;
    let inflate = 1.0 - smooth(1.5, 3.5, l) + smooth(13.0, 15.5, l);
    let open = smooth(4.0, 9.0, l) * (1.0 - smooth(10.5, 13.0, l));
    let edge = smooth(1.5, 3.0, l) * (1.0 - smooth(13.5, 15.5, l));
    let mut params = [0.0; N_PARAMS];
    params[GRAT] = 0.3;
    params[COAST] = 0.4;
    params[SPACE] = 1.0;
    params[CLOUDS] = inflate * 0.5;
    params[DAYNIGHT] = inflate * 0.6;
    // Fuller's orientation puts an icosahedron vertex near 64.7N 10.5E.
    let look = Look {
        proj: [GLOBE, GLOBE],
        proj_mix: 1.0,
        style: [SAT, SAT],
        style_mix: smooth(8.5, 9.5, l) * (1.0 - smooth(10.0, 11.0, l)),
        pose: Pose {
            lat: -25.3,
            lon: 10.5,
            roll: 0.0,
            dist: lerp(3.0, 4.7, smooth(3.5, 8.0, l) * (1.0 - smooth(10.5, 14.0, l))),
            yaw: 55.0 * (1.0 - smooth(0.0, 5.0, l)) - 55.0 * smooth(11.0, 16.0, l),
            tilt: 12.0 * (1.0 - open),
            ..POSE
        },
        params,
        swipe: None,
    };
    let mut v = map_view(&look, k, 1.0, FULL, Kind::Poly);
    v.u.env[0] = inflate.clamp(0.0, 1.0);
    views.push(v);
    crate::poly::Net::new().uniform(open, inflate.clamp(0.0, 1.0), edge)
}

/// The hexagonal global grid: cells rise in a wave with elevation, then
/// trade it for the night lights.
fn hex_view(views: &mut Vec<ViewDesc>, c: &Ctx, k: &Common) {
    let l = c.local;
    let mut params = [0.0; N_PARAMS];
    params[SPACE] = 1.0;
    let look = Look {
        proj: [GLOBE, GLOBE],
        proj_mix: 1.0,
        style: [NIGHT, NIGHT],
        style_mix: 1.0,
        pose: Pose {
            lat: 30.0 + smooth(4.0, 7.0, l) * 10.0,
            lon: 30.0 - l * 4.0 + smooth(4.0, 7.0, l) * 50.0,
            dist: lerp(3.1, 2.6, smooth(0.0, 8.0, l)),
            tilt: -8.0,
            focus: (5.0, 20.0),
            ..POSE
        },
        params,
        swipe: None,
    };
    let mut v = map_view(&look, k, 1.0, FULL, Kind::Hex);
    v.u.misc[3] = 2.0;
    v.u.fx = [0.0, smooth(0.0, 3.5, l), smooth(4.2, 6.0, l), 0.0];
    views.push(v);
}

fn catmull(p: &[Vec3], s: f32) -> Vec3 {
    let n = p.len();
    if n == 0 {
        return Vec3::ZERO;
    }
    let i = (s.floor().max(0.0) as usize).min(n - 1);
    let f = (s - i as f32).clamp(0.0, 1.0);
    let at = |j: isize| -> Vec3 {
        let j = j.clamp(0, n as isize - 1) as usize;
        p.get(j).copied().unwrap_or(Vec3::ZERO)
    };
    let (p0, p1, p2, p3) = (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
    0.5 * ((2.0 * p1) + (-p0 + p2) * f + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f * f * f)
}

/// Midtown at night: a camera flight through the towers, keyed in units
/// of 100 m round the Empire State Building.
fn city_view(c: &Ctx, k: &Common) -> ViewDesc {
    let eyes = [
        Vec3::new(5.0, 34.0, 26.0),
        Vec3::new(-14.0, 9.0, 15.0),
        Vec3::new(-6.0, 3.6, 7.5),
        Vec3::new(9.0, 5.0, -7.0),
        Vec3::new(3.0, 20.0, -22.0),
    ];
    let targets = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(1.0, 3.5, -3.0),
        Vec3::new(0.0, 2.5, 2.0),
        Vec3::new(0.0, 0.5, 0.0),
    ];
    let s = c.local / 4.0;
    let eye = catmull(&eyes, s);
    let target = catmull(&targets, s);
    let unit = 100.0;
    let camera = Camera::look(city_space(), eye.as_dvec3() * unit, target.as_dvec3() * unit, DVec3::Y, 50.0, 0.01 * unit, Some(300.0 * unit));
    let hv = smooth(0.55, 0.62, c.u) * (1.0 - smooth(0.86, 0.93, c.u));
    let lidar = smooth(0.3, 0.36, c.u) * (1.0 - smooth(0.5, 0.56, c.u)) + hv * 0.6;
    ViewDesc {
        camera,
        rect: FULL,
        u: city_u(k, hv, lidar),
        kind: Kind::City,
    }
}

/// The city's frame: metres east, up and south of the Empire State
/// Building (city.rs, in units of 100 m).
fn city_space() -> Space {
    Space::Local(Geodetic::new(city::ORIGIN.0, city::ORIGIN.1, 0.0))
}

/// The city's look at night, with the height colouring `hv` and the LIDAR
/// sweep `lidar`.
fn city_u(k: &Common, hv: f32, lidar: f32) -> ViewU {
    let mut u = plain_u(k);
    u.style = [NIGHT as f32, NIGHT as f32, 0.0, 0.0];
    u.env[1] = 0.6;
    u.fx[3] = hv;
    u.fx2[0] = lidar;
    u
}

/// Where the sun's flare goes for a globe view `v` of a frame `aspect`
/// wide at `t`: (u, v, strength), or none when the sun is off screen or
/// behind the planet.
fn flare(v: &ViewDesc, aspect: f32, t: f32) -> Option<[f32; 3]> {
    let u = &v.u;
    let gw = u.env[0] * u.env[1];
    if gw <= 0.01 {
        return None;
    }
    let rot = Mat4::from_cols_array_2d(&u.rot);
    let sun_w = rot.transpose().transform_vector3(sun_dir(t)).normalize();
    let eye = v.camera.eye.as_vec3();
    // Hidden behind the globe?
    let b = eye.dot(sun_w);
    let disc = b * b - (eye.dot(eye) - 1.0);
    if disc > 0.0 && -b - disc.sqrt() > 0.0 {
        return None;
    }
    let clip = v.camera.view_proj(f64::from(aspect)) * (eye + sun_w * 50.0).extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let fade = 1.0 - smooth(0.9, 1.4, ndc.x.abs().max(ndc.y.abs()));
    (fade > 0.0).then_some([ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, gw * fade])
}

/// The Mercator tunnel: a camera at the origin looking down -z (the
/// shader only takes its rays).
fn tunnel_view(k: &Common) -> ViewDesc {
    ViewDesc {
        camera: Camera::look(Space::Globe, DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, 70.0, 0.01, Some(10.0)),
        rect: FULL,
        u: plain_u(k),
        kind: Kind::Tunnel,
    }
}

/// The projection suite: one map a bar, each snapping in on the downbeat.
/// Entries are scenes (one bar long) so they blend like any other.
const SUITE: &[Scene] = &[
    suite(MERCATOR, SAT, &[(TISSOT, 1.0), (GRAT, 0.8), (COAST, 0.3)], |c| Pose {
        lon: 30.0 + c.local * 6.0,
        roll: 90.0,
        zoom: 0.85,
        ..POSE
    }, "TRANSVERSE MERCATOR", "THE CYLINDER TURNED ON ITS SIDE / TISSOT INDICATRIX", "UTM"),
    suite(MOLLWEIDE, POLITICAL, &[(TISSOT, 1.0), (BORDER, 1.0), (COAST, 0.5), (GRAT, 0.5)], |c| Pose {
        lon: 10.0 - c.local * 2.0,
        ..POSE
    }, "MOLLWEIDE", "EQUAL AREA / EVERY CIRCLE KEEPS ITS AREA", "ESRI:54009 / 1805"),
    suite(ROBINSON, CHORO, &[(BORDER, 1.0), (GRAT, 0.4), (COAST, 0.3)], |c| Pose {
        lon: 10.0 - c.local * 2.0,
        ..POSE
    }, "ROBINSON", "GDP PER PERSON / SIX QUANTILE CLASSES", "ESRI:54030 / 1963"),
    suite(WINKEL, NIGHT, &[(FLIGHTS, 1.0), (GRAT, 0.25), (COAST, 0.15)], |c| Pose {
        lon: 10.0 - c.local * 2.0,
        ..POSE
    }, "WINKEL TRIPEL", "THE AIRLINE NETWORK / OPENFLIGHTS", "ESRI:54042 / 1921"),
    suite(HAMMER, THERMAL, &[(PARTS, 1.0), (PART_WHITE, 1.0), (WIND, 0.3), (COAST, 0.9), (GRAT, 0.3)], |c| Pose {
        lon: 10.0 - c.local * 2.0,
        ..POSE
    }, "HAMMER-AITOFF", "SURFACE TEMPERATURE / WIND", "EQUAL AREA / 1892"),
    suite(GOODE, NDVI, &[(COAST, 0.5), (GRAT, 0.35)], |_| POSE, "GOODE HOMOLOSINE", "INTERRUPTED EQUAL AREA / VEGETATION INDEX", "ESRI:54052 / 1923"),
    suite(EQUAL_EARTH, DEM, &[(HEX, 1.0), (COAST, 0.4)], |c| Pose {
        lon: -c.local * 2.0,
        ..POSE
    }, "EQUAL EARTH", "HEXBIN NIGHT LIGHTS / RAW ELEVATION", "EPSG:8857 / 2018"),
    suite(AEQD, HOLO, &[(RANGE, 1.0), (GRAT, 0.8), (CRT, 0.5)], |c| Pose {
        lat: 90.0,
        roll: c.local * 8.0,
        focus: (90.0, 0.0),
        ..POSE
    }, "AZIMUTHAL EQUIDISTANT", "POLAR ASPECT / RANGE RINGS / RADAR SWEEP", "ESRI:54032"),
    suite(LAEA, TOPO, &[(CONTOUR, 1.0), (COAST, 0.8), (GRAT, 0.4)], |c| Pose {
        lat: 52.0,
        lon: 10.0 + c.local,
        zoom: 1.6,
        ..POSE
    }, "LAMBERT AZIMUTHAL", "EUROPE / HYPSOMETRIC TINTS / CONTOURS", "EPSG:3035 / 1772"),
    suite(ALBERS, BLUEPRINT, &[(GRAT, 1.0)], |_| Pose {
        lon: -96.0,
        zoom: 2.4,
        pan: [0.0, -albers_y(38.0) * 2.4],
        ..POSE
    }, "ALBERS CONIC", "CONTERMINOUS USA / STANDARD PARALLELS 29.5N 45.5N", "EPSG:5070 / 1805"),
    suite(BONNE, ANTIQUE, &[(THIESSEN, 1.0), (CITIES, 1.0), (BORDER, 0.8), (GRAT, 0.5)], |c| Pose {
        lon: 10.0 - c.local * 2.0,
        ..POSE
    }, "BONNE", "TERRA INCOGNITA / THIESSEN POLYGONS", "ESRI:54024 / 1752"),
    suite(GNOMONIC, VECTOR, &[(ROUTES, 1.0), (CITIES, 1.0), (GRAT, 0.7), (CRT, 0.4)], |c| {
        let (lat, lon) = c.city(0);
        Pose {
            lat,
            lon,
            roll: c.local * 6.0,
            ..POSE
        }
    }, "GNOMONIC", "CENTRED ON LONDON / EVERY GREAT CIRCLE IS STRAIGHT", "THALES / 600 BC"),
];

#[allow(clippy::too_many_arguments)]
const fn suite(
    proj: i32,
    style: i32,
    params: &'static [(usize, f32)],
    pose: fn(&Ctx) -> Pose,
    title: &'static str,
    sub: &'static str,
    code: &'static str,
) -> Scene {
    Scene {
        bar: 0.0,
        bars: 1.0,
        morph: 0.8,
        special: Special::None,
        proj,
        style,
        params,
        pose,
        anim: no_anim,
        title,
        sub,
        code,
        flash: false,
        wipe: false,
    }
}

/// One bar of the suite: blend from the previous map (the Web Mercator
/// scene before the first), and its own title.
fn suite_view(views: &mut Vec<ViewDesc>, hud: &mut Hud, c: &Ctx, k: &Common, post: &mut PostU) {
    let bar = audio::BAR_SECONDS as f32;
    let n = ((c.local / bar).floor().max(0.0) as usize).min(SUITE.len() - 1);
    let lt = c.local - n as f32 * bar;
    let Some(cur) = SUITE.get(n) else {
        return;
    };
    let prev = if n == 0 { SCENES.get(3) } else { SUITE.get(n - 1) };
    let ic = Ctx {
        local: lt,
        u: lt / bar,
        world: c.world,
    };
    let look = blend(cur, prev, &ic, c.world);
    let crt = look.params.get(CRT).copied().unwrap_or(0.0);
    post.a[3] = crt;
    post.c[3] = crt;
    views.push(map_view(&look, k, 1.0, FULL, Kind::Map));
    let start = k.t - lt;
    let alpha = (lt / 0.2).min(1.0) * ((bar - lt) / 0.15).clamp(0.0, 1.0);
    scene_text(hud, cur, start, alpha, 5 + n);
}

// ---------------------------------------------------------------- layer

/// Below this the world layer shows the ground's own detail (Sentinel-2
/// on the globe, the Himalaya as terrain, Midtown's towers), metres.
const DETAIL_ALT: f64 = 50_000.0;

/// MERIDIAN's Earth alone (no text, no fades) from any `camera`: the
/// orbital globe in satellite colours, day and night, with its
/// atmosphere and clouds, sharpening into Sentinel-2 over New York as it
/// nears the ground; the Himalaya as terrain and Midtown's buildings
/// below [`DETAIL_ALT`] where it has them.
pub fn layer(camera: &Camera, clock: Clock, size: [u32; 2]) -> FrameDesc {
    let tf = clock.t as f32;
    let k = Common {
        t: tf,
        kick: clock.pulse,
        bar: clock.bar as f32,
        lead: 0.0,
        crash: 0.0,
    };
    let globe = camera.to_space(Space::Globe);
    let place = globe.place();
    let alt = place.alt_m.max(0.1);
    // The near plane follows the ground in, as in the dive.
    let h = alt / engine::world::EARTH_RADIUS_M;
    let camera = Camera {
        near: (h * 0.3).clamp(1e-7, 0.05),
        far: Some(globe.eye.length().max(1.0) + 100.0),
        ..globe
    };
    let [w, hp] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let [la0, la1, lo0, lo1] = earth::DETAIL_BOUNDS.map(f64::from);
    let over_himalaya = (la0..la1).contains(&place.lat) && (lo0..lo1).contains(&place.lon);
    let mut views = Vec::new();
    if alt < DETAIL_ALT && over_himalaya {
        let (plat, plon) = earth::PEAK;
        let mut u = plain_u(&k);
        u.terr = [plat.to_radians(), plon.to_radians(), 1.0, 0.0];
        u.misc[3] = 0.0;
        views.push(ViewDesc {
            camera: camera.to_space(Space::Local(Geodetic::new(f64::from(plat), f64::from(plon), 0.0))),
            rect: FULL,
            u,
            kind: Kind::Terrain,
        });
    } else {
        // Overlays meant for orbit fade out on the way down.
        let high = smooth(2e5, 2e6, alt as f32);
        let mut params = [0.0; N_PARAMS];
        for (i, v) in [(SPACE, 1.0), (DAYNIGHT, 1.0), (VCLOUDS, smooth(3e5, 1.5e6, alt as f32)), (GRAT, 0.25 * high), (CITIES, 0.8 * high), (AURORA, 0.8 * high)] {
            if let Some(slot) = params.get_mut(i) {
                *slot = v;
            }
        }
        // The Earth itself: the aspect frame is the globe's.
        let look = Look {
            proj: [GLOBE, GLOBE],
            proj_mix: 1.0,
            style: [SAT, SAT],
            style_mix: 1.0,
            pose: POSE,
            params,
            swipe: None,
        };
        let mut u = look_u(&look, &k, 1.0);
        u.misc[3] = 1.0;
        views.push(ViewDesc {
            camera,
            rect: FULL,
            u,
            kind: Kind::Map,
        });
        let streets = camera.to_space(city_space());
        let off = streets.eye.x.hypot(streets.eye.z);
        if alt < DETAIL_ALT && off < 2.0 * DETAIL_ALT {
            views.push(ViewDesc {
                camera: streets,
                rect: FULL,
                u: city_u(&k, 0.0, 0.0),
                kind: Kind::Streets,
            });
        }
    }
    let post = PostU {
        a: [1.0, 0.0, 0.06, 0.0],
        b: [tf, 0.35, 0.85, 0.0],
        c: [1.0 / w, 1.0 / hp, 0.0, 0.0],
        d: [0.0; 4],
    };
    // A fixed Sun, the real one of the evening the other layers show
    // (2026-11-14 20:00 UT): mid-afternoon over New York.
    FrameDesc::new(clock, dir(-18.3, -116.0), views, Vec::new(), post, None)
}

// ---------------------------------------------------------------- explore

const EXPLORE_PROJ: [i32; 20] = [
    GLOBE, EQUIRECT, MERCATOR, MOLLWEIDE, ROBINSON, WINKEL, HAMMER, SINUSOIDAL, ORTHO, STEREO, AEQD, LAEA, ALBERS,
    LCC, GOODE, EQUAL_EARTH, GALL_PETERS, BONNE, GNOMONIC, CYLINDER,
];

const OVERLAYS: [(&str, &[(usize, f32)]); 14] = [
    ("NOTHING", &[]),
    ("GRATICULE", &[(GRAT, 1.0), (COAST, 0.4)]),
    ("BORDERS", &[(BORDER, 1.0), (COAST, 0.6)]),
    ("TISSOT INDICATRIX", &[(TISSOT, 1.0), (GRAT, 0.5)]),
    ("FLIGHTS", &[(FLIGHTS, 1.0)]),
    ("WIND", &[(PARTS, 1.0), (COAST, 0.6)]),
    ("EARTHQUAKES", &[(QUAKE, 1.0), (COAST, 0.6)]),
    ("CITIES", &[(THIESSEN, 1.0), (CITIES, 1.0)]),
    ("CONTOURS", &[(CONTOUR, 1.0)]),
    ("HEXBIN", &[(HEX, 1.0)]),
    ("WEB TILES", &[(TILES, 1.0), (TILE_Z, 2.0)]),
    ("RADAR", &[(RANGE, 1.0)]),
    ("SATELLITES", &[(ORBIT, 1.0), (STARLINK, 1.0)]),
    ("DAY AND NIGHT", &[(DAYNIGHT, 1.0), (VCLOUDS, 1.0), (AURORA, 1.0)]),
];

/// The free mode after the demo: the viewer drives.
pub struct Explore {
    lat: f32,
    lon: f32,
    zoom: f32,
    proj: usize,
    prev_proj: usize,
    proj_at: f32,
    style: usize,
    prev_style: usize,
    style_at: f32,
    overlay: usize,
    swipe: bool,
    spin: bool,
    spun: f32,
    last_t: f32,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            lat: 20.0,
            lon: 10.0,
            zoom: 1.0,
            proj: 0,
            prev_proj: 0,
            proj_at: t - 10.0,
            style: SAT as usize,
            prev_style: SAT as usize,
            style_at: t - 10.0,
            overlay: 13,
            swipe: false,
            spin: true,
            spun: 0.0,
            last_t: t,
        }
    }

    /// A key: p/P projection, s/S style, o/O overlay, w swipe, space spin.
    fn key(&mut self, key: &str, t: f32) {
        let step = |i: usize, n: usize, back: bool| if back { (i + n - 1) % n } else { (i + 1) % n };
        let back = key.chars().all(|c| c.is_uppercase());
        match key.to_lowercase().as_str() {
            "p" => {
                self.prev_proj = self.proj;
                self.proj = step(self.proj, EXPLORE_PROJ.len(), back);
                self.proj_at = t;
            }
            "s" => {
                self.prev_style = self.style;
                self.style = step(self.style, STYLE_NAMES.len(), back);
                self.style_at = t;
            }
            "o" => self.overlay = step(self.overlay, OVERLAYS.len(), back),
            "w" => self.swipe = !self.swipe,
            " " => self.spin = !self.spin,
            _ => {}
        }
    }

    /// Dragging by (dx, dy) pixels of a `h`-pixel-tall view turns the globe.
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 120.0 / h.max(1.0) / self.zoom;
        self.lon -= dx * k;
        self.lat = (self.lat + dy * k).clamp(-89.0, 89.0);
        self.spin = false;
    }

    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.15f32.powf(steps)).clamp(0.5, 400.0);
    }
}

pub fn explore(e: &mut Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let tf = clock.t as f32;
    if e.spin {
        e.spun += (tf - e.last_t).clamp(0.0, 0.1) * 6.0 / e.zoom.sqrt();
    }
    e.last_t = tf;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let aspect = w / h;
    let pulse = audio::pulse(song.t);
    let k = Common {
        t: tf,
        kick: pulse.kick,
        bar: 0.0,
        lead: pulse.lead,
        crash: 0.0,
    };
    let pm = smooth(0.0, 1.2, tf - e.proj_at);
    let sm = smooth(0.0, 0.8, tf - e.style_at);
    let proj = |i: usize| EXPLORE_PROJ.get(i).copied().unwrap_or(GLOBE);
    let (pa, pb) = (proj(e.prev_proj), proj(e.proj));
    let globe = |p: i32| if p == GLOBE { 1.0 } else { 0.0 };
    let gw = lerp(globe(pa), globe(pb), pm);
    let mut params = [0.0; N_PARAMS];
    params[SPACE] = 1.0;
    for (i, v) in OVERLAYS.get(e.overlay).map(|o| o.1).unwrap_or(&[]) {
        if let Some(s) = params.get_mut(*i) {
            *s = *v;
        }
    }
    params[TILE_Z] = (1.0 + e.zoom.log2()).clamp(0.0, 8.0);
    let look = Look {
        proj: [pa, pb],
        proj_mix: pm,
        style: [e.prev_style as i32, e.style as i32],
        style_mix: sm,
        pose: Pose {
            lat: e.lat,
            lon: e.lon - e.spun,
            zoom: lerp(e.zoom, 1.0, gw),
            dist: lerp(4.6, 1.0 + 2.1 / e.zoom, gw),
            focus: (e.lat, e.lon - e.spun),
            ..POSE
        },
        params,
        swipe: e.swipe.then_some(((e.style + 1) % STYLE_NAMES.len()) as i32),
    };
    let mut view = map_view(&look, &k, 1.0, FULL, Kind::Map);
    view.u.misc[3] = 1.0;
    let mut glyphs = Vec::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    let un = hud.unit;
    let name = PROJ_NAMES.get(pb as usize).copied().unwrap_or("");
    hud.text_at(name, 60.0 * un, h - 150.0 * un, 7.0, [1.5, 1.55, 1.6, 1.0], e.proj_at, 1.4);
    let sub = format!(
        "{}  /  {}{}",
        STYLE_NAMES.get(e.style).copied().unwrap_or(""),
        OVERLAYS.get(e.overlay).map(|o| o.0).unwrap_or(""),
        if e.swipe { "  /  SWIPE" } else { "" }
    );
    hud.text_at(&sub, 60.0 * un, h - 80.0 * un, 2.4, [0.9, 1.1, 1.25, 0.9], e.style_at, 0.8);
    hud.text_at(
        "EXPLORE   DRAG TURN   WHEEL ZOOM   P PROJECTION   S STYLE   O OVERLAY   W SWIPE   SPACE SPIN   R REPLAY   ESC QUIT",
        60.0 * un,
        50.0 * un,
        1.7,
        [0.8, 0.9, 1.0, 0.85],
        0.0,
        0.5,
    );
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
    let mut post = PostU {
        a: [1.0, 0.0, 0.06 + k.kick * 0.2, 0.0],
        b: [tf, 0.3, 0.85, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    };
    if let Some(f) = flare(&view, aspect, tf) {
        post.d = [0.0, f[0], f[1], f[2]];
    }
    FrameDesc::new(clock, sun_dir(tf), vec![view], glyphs, post, None)
}
