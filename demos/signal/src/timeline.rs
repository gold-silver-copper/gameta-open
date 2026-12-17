//! The timeline: what each scene shows at each moment (the camera, the
//! cables, the people, the satellites, the packet), its titles and
//! numbers, the credits, and the explore mode after the end.
//!
//! What is shown as real comes from the data: TeleGeography's cables and
//! their years, the seafloor's depths, OpenStreetMap's data centres,
//! Natural Earth's cities, CelesTrak's satellites, the route the cable map
//! allows. What is modelled says so on screen: the day's traffic, the land
//! links of the route, the satellites' propagation, the pulses' speed.

use crate::gfx::{FloorU, FrameDesc, LineU, LogoU, Point};
use crate::music::{self, PACKET_LEAVES, PACKET_SECONDS, SCENE_BARS};
use crate::orbit;
use crate::route::FIBRE_KM_S;
use crate::world::{self, ASHBURN, World, dir};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::{GlobeU, SkyU};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::DVec3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Title,
    Landfall,
    Slope,
    Plain,
    Marea,
    Web,
    Egypt,
    Day,
    DataCentres,
    Sky,
    Packet,
    RoundTrip,
    Outro,
}

struct SceneDef {
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
    wipe: bool,
}

const SCENES: [SceneDef; 13] = [
    SceneDef { kind: Kind::Title, title: "", sub: "", act: "", wipe: false },
    SceneDef { kind: Kind::Landfall, title: "LANDFALL", sub: "MAREA ON THE SHELF OFF BILBAO, IN THE LAST OF THE SUN", act: "I / THE CABLE", wipe: false },
    SceneDef { kind: Kind::Slope, title: "THE SLOPE", sub: "DOWN THE EDGE OF THE CONTINENT", act: "I / THE CABLE", wipe: true },
    SceneDef { kind: Kind::Plain, title: "THE ABYSSAL PLAIN", sub: "MUD, COLD, DARK, AND A THREAD OF GLASS", act: "I / THE CABLE", wipe: true },
    SceneDef { kind: Kind::Marea, title: "MAREA", sub: "BILBAO TO VIRGINIA BEACH", act: "II / THE NETWORK", wipe: true },
    SceneDef { kind: Kind::Web, title: "THE WEB", sub: "EVERY CABLE, IN THE YEAR IT CAME ON", act: "II / THE NETWORK", wipe: true },
    SceneDef { kind: Kind::Egypt, title: "THE SQUEEZE", sub: "EUROPE TO ASIA, THROUGH EGYPT", act: "II / THE NETWORK", wipe: true },
    SceneDef { kind: Kind::Day, title: "THE INTERNET'S DAY", sub: "THE LOAD FOLLOWS THE EVENING ROUND THE WORLD", act: "III / THE DAY", wipe: true },
    SceneDef { kind: Kind::DataCentres, title: "WHERE IT LIVES", sub: "DATA CENTRES, AND THE BIGGEST CLUSTER OF ALL", act: "III / THE DAY", wipe: true },
    SceneDef { kind: Kind::Sky, title: "THE SKY LAYER", sub: "STARLINK, WHERE THE ELEMENTS PUT IT", act: "IV / THE SKY", wipe: true },
    SceneDef { kind: Kind::Packet, title: "ONE PACKET", sub: "LONDON TO SYDNEY AND BACK", act: "IV / THE SKY", wipe: true },
    SceneDef { kind: Kind::RoundTrip, title: "IN REAL TIME", sub: "LISTEN: EACH PING, AND ITS ANSWER", act: "IV / THE SKY", wipe: true },
    SceneDef { kind: Kind::Outro, title: "", sub: "", act: "", wipe: true },
];

pub fn scene_starts() -> Vec<f64> {
    SCENE_BARS.iter().map(|&b| music::bar_start(b)).collect()
}

/// The scene at `t`: its index, start and length (seconds).
fn scene_at(t: f64) -> (usize, f64, f64) {
    let starts = scene_starts();
    let i = starts.iter().rposition(|s| *s <= t).unwrap_or(0);
    let s = starts.get(i).copied().unwrap_or(0.0);
    let e = starts.get(i + 1).copied().unwrap_or_else(music::length);
    (i, s, (e - s).max(0.1))
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

fn glide(a: f64, b: f64, u: f64) -> f64 {
    (a.ln() + (b.ln() - a.ln()) * u.clamp(0.0, 1.0)).exp()
}

/// Thousands separators: 21299 -> "21,299".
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

fn latlon(p: DVec3) -> (f64, f64) {
    let r = p.length().max(1e-9);
    ((p.y / r).clamp(-1.0, 1.0).asin().to_degrees(), p.x.atan2(p.z).to_degrees())
}

/// A camera at `dist` Earth radii over (lat, lon), looking at the centre
/// (or `tilt` degrees past it towards the north), north up.
fn orbit_cam(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    Camera::look(Space::Globe, eye, DVec3::ZERO, DVec3::Y, fov, (dist - 1.0).max(0.002) * 0.2, None)
}

/// A camera over (lat, lon) at `dist` radii from the centre, looking at a
/// point on the ground `ahead` degrees north of below.
fn low_cam(lat: f64, lon: f64, dist: f64, ahead: f64, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    let target = dir(lat + ahead, lon);
    Camera::look(Space::Globe, eye, target, DVec3::Y, fov, (dist - 1.0).max(0.001) * 0.1, None)
}

/// A pleasant Sun for a globe camera over (lat, lon): behind the viewer,
/// up and to the east; `night` turns it away.
fn sun_for(lat: f64, lon: f64, night: f64) -> DVec3 {
    let day = dir((lat + 25.0).clamp(-60.0, 60.0), lon + 35.0);
    let dark = dir(lat * 0.3 - 10.0, lon + 140.0);
    day.lerp(dark, night).normalize_or(DVec3::Y)
}

fn globe_look(exposure: f32, lights: f32) -> GlobeU {
    GlobeU {
        look: [exposure, lights, 0.12, 1.0],
        look2: [0.6, 0.004, 0.025, 0.0],
        sky: [0.25, 0.5, 1.0, 1.0],
        ..GlobeU::default()
    }
}

fn p3(p: DVec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

fn point(p: DVec3, size: f32, rgb: [f32; 3], a: f32) -> Point {
    let [x, y, z] = p3(p);
    Point {
        pos: [x, y, z, size],
        colour: [rgb[0], rgb[1], rgb[2], a],
    }
}

const AMBER: [f32; 3] = [1.0, 0.62, 0.25];
const VIOLET: [f32; 3] = [0.85, 0.4, 1.0];
const WARM: [f32; 3] = [1.0, 0.85, 0.6];
const SAT: [f32; 3] = [0.75, 0.85, 1.0];

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    /// The Sun, in the camera's space.
    sun: DVec3,
    stars: bool,
    globe: Option<GlobeU>,
    floor: Option<FloorU>,
    cables: Option<LineU>,
    gains: Option<Vec<f32>>,
    floor_cable: Option<LineU>,
    route: Option<LineU>,
    points: Vec<Point>,
    /// The big readout top right, and lines of numbers under it.
    big: String,
    numbers: Vec<String>,
    labels: Vec<(String, DVec3)>,
    credit: &'static str,
    flash: f32,
    /// The day's load so far (share of the peak), for the sparkline.
    curve: Vec<f64>,
}

impl Shot {
    fn globe(camera: Camera, sun: DVec3, g: GlobeU) -> Shot {
        Shot {
            camera,
            sun,
            stars: true,
            globe: Some(g),
            floor: None,
            cables: None,
            gains: None,
            floor_cable: None,
            route: None,
            points: Vec::new(),
            big: String::new(),
            numbers: Vec::new(),
            labels: Vec::new(),
            credit: "",
            flash: 0.0,
            curve: Vec::new(),
        }
    }
}

const CABLE_CREDIT: &str = "CABLES: TELEGEOGRAPHY SUBMARINE CABLE MAP, CC BY-NC-SA 3.0 / ROUTES ARE SCHEMATIC";
const FLOOR_CREDIT: &str = "SEAFLOOR: MAPZEN TERRARIUM (GEBCO, ETOPO) / ROUTE: TELEGEOGRAPHY, SCHEMATIC";

// ---------------------------------------------------------------- the seafloor

/// How the seafloor is filmed at a moment: the height scale, the camera,
/// the cable km in focus, the light and the water.
struct Rig {
    exag: f64,
    s: f64,
    eye: DVec3,
    target: DVec3,
    /// Lamp strength, range (m), cone cosine.
    lamp: [f64; 3],
    vis: f64,
    relief: f64,
    shafts: f64,
    /// The fine patch's half size (m; 0 none).
    patch: f64,
    exposure: f64,
}

/// The slope's relief is drawn this many times higher than it is.
const SLOPE_EXAG: f64 = 4.0;

/// A camera close behind the cable at `s` km: `above` the floor, `back`
/// and to the `side` (m), looking `ahead` metres along it.
fn follow(world: &World, s: f64, above: f64, back: f64, side: f64, ahead: f64) -> (DVec3, DVec3) {
    let fc = &world.floor_cable;
    let (c, d) = fc.path.at(s);
    let d = DVec3::new(d.x, 0.0, d.z).normalize_or(DVec3::Z);
    let right = DVec3::new(-d.z, 0.0, d.x);
    let mut eye = c + right * side - d * back;
    let ground = f64::from(world.floor.height(eye.x, eye.z)).max(c.y);
    eye.y = (ground + above).min(-1.5);
    let (look, _) = fc.path.at(s + ahead / 1000.0);
    (eye, look - DVec3::Y * (above * 0.25))
}

fn floor_shot(world: &World, kind: Kind, u: f64, local: f64, t: f64, p: &music::Pulse) -> Shot {
    let fc = &world.floor_cable;
    let end = fc.path.len();
    let deep = fc.deep_km.clamp(5.0, (end - 1.0).max(5.0));
    let start = fc.start_km.clamp(0.0, deep - 3.0);
    let brk = fc.shelf_km.clamp(start + 1.0, deep - 2.0);
    // The foot of the steep part: where the cable first passes 2,900 m.
    let foot = fc.path.pts.iter().find(|q| q.1.y < -2900.0).map_or(deep - 10.0, |q| q.0).max(brk + 5.0);
    let su = smooth(0.0, 1.0, u);
    let rig = match kind {
        // On the shelf at the first depth the data can be trusted, in the
        // last of the sunlight: close on the cable, then a crane up.
        Kind::Title | Kind::Landfall => {
            let (s, above, back, side, ahead) = if kind == Kind::Title {
                (start + 0.003 * local, 1.4, 4.0, 1.6, 10.0)
            } else {
                (start + 0.029 + 0.006 * local, lerp(1.4, 9.0, su), lerp(4.0, 14.0, su), lerp(1.6, 5.0, su), lerp(10.0, 45.0, su))
            };
            let (eye, target) = follow(world, s, above, back, side, ahead);
            Rig { exag: 1.0, s, eye, target, lamp: [0.0, 10.0, 0.8], vis: 32.0, relief: 0.0, shafts: 1.0, patch: 70.0, exposure: 1.5 }
        }
        // Down the slope, wide, the relief drawn four times higher: the
        // sunlight dies behind the camera as it sinks.
        Kind::Slope => {
            let x = SLOPE_EXAG;
            let s = lerp(brk - 4.0, foot, su);
            let (c, d) = fc.path.at(s);
            let d = DVec3::new(d.x, 0.0, d.z).normalize_or(DVec3::Z);
            let right = DVec3::new(-d.z, 0.0, d.x);
            let c = DVec3::new(c.x, c.y * x, c.z);
            let mut eye = c - d * 7000.0 + right * lerp(-2500.0, 4500.0, su) + DVec3::Y * lerp(1800.0, 3200.0, su);
            let ground = f64::from(world.floor.height(eye.x, eye.z)) * x;
            eye.y = eye.y.max(ground + 900.0).min(-25.0 * x);
            let (look, _) = fc.path.at(s + 9.0);
            let target = DVec3::new(look.x, look.y * x, look.z);
            Rig { exag: x, s, eye, target, lamp: [0.0, 10.0, 0.8], vis: 45_000.0, relief: smooth(0.0, 0.25, u).max(0.35), shafts: 0.0, patch: 0.0, exposure: 1.1 }
        }
        // The abyssal plain, by lamplight.
        _ => {
            let s = deep + 4.0 + 0.0009 * local;
            let (eye, target) = follow(world, s, 1.7, 3.6, 1.2, 9.0);
            Rig { exag: 1.0, s, eye, target, lamp: [1.8, 8.0, 0.72], vis: 22.0, relief: 0.0, shafts: 0.0, patch: 70.0, exposure: 1.3 }
        }
    };
    let o = Geodetic::new(world.floor.centre.0, world.floor.centre.1, 0.0);
    let far = kind == Kind::Slope;
    let camera = Camera::look(Space::Local(o), rig.eye, rig.target, DVec3::Y, if far { 50.0 } else { 62.0 }, if far { 20.0 } else { 0.05 }, None);
    let (c, d) = fc.path.at(rig.s);
    let d = DVec3::new(d.x, 0.0, d.z).normalize_or(DVec3::Z);
    let depth = -f64::from(world.floor.height(c.x, c.z));
    let ext = world.floor.extent_m;
    let fwd = (rig.target - rig.eye).normalize_or(DVec3::Z);
    // The pulses: tens of metres apart close up, kilometres on the slope.
    let (speed, spacing) = if far { (2.0, 2.0) } else { (0.012, 0.025) };
    let gain = 1.0 + 1.5 * p.lead;
    let floor = FloorU {
        rect: [(-ext[0] * 0.5) as f32, (-ext[1] * 0.5) as f32, ext[0] as f32, ext[1] as f32],
        shape: [rig.exag as f32, if far { 0.0 } else { 1.0 }, 0.0, rig.patch as f32],
        lamp: [(rig.lamp[0] * (1.0 + 0.15 * f64::from(p.ping))) as f32, rig.lamp[1] as f32, rig.lamp[2] as f32, 1.0],
        fwd: [fwd.x as f32, fwd.y as f32, fwd.z as f32, t as f32],
        water: [rig.vis as f32, rig.exposure as f32, rig.relief as f32, rig.shafts as f32],
        cable: [c.x as f32, c.z as f32, d.x as f32, d.z as f32],
        flow: [rig.s as f32, speed as f32, spacing as f32, gain],
        near: [rig.eye.x as f32 + (fwd.x * 40.0) as f32, rig.eye.z as f32 + (fwd.z * 40.0) as f32, 0.0, 0.0],
    };
    let cable = LineU {
        colour: [0.35, 0.9, 1.0, 1.0],
        p: [3000.0, 1.0, if far { 2.2 } else { 1.0 }, if far { 0.0 } else { 0.04 }],
        flow: [t as f32, speed as f32, spacing as f32, gain],
        head: [-1.0, 1.0, -1.0, 1.0],
        more: [0.0, 0.0, if far { 0.9 } else { 0.22 }, 0.0],
        floor: [rig.exag as f32, if far { 0.6 } else { 0.004 }, if far { 30_000.0 } else { (rig.vis * 2.0) as f32 }, 0.0],
    };
    let mut points = Vec::new();
    if !far {
        // Marine snow: lit by the lamp in the deep, by what sunlight is
        // left in the shallows.
        let boxm = 16.0;
        let sun_left = (-0.05 * depth).exp();
        for i in 0..1800u32 {
            let h = |k: u32| f64::from(hud::hash(i, k)) / f64::from(u32::MAX);
            let base = DVec3::new(h(1), h(2), h(3)) * boxm;
            let drift = DVec3::new(0.05 * t + 0.04 * (t * 0.3 + h(4) * 6.0).sin(), -0.03 * t, 0.02 * t);
            let rel = base + drift - rig.eye;
            let wrap = |x: f64| x.rem_euclid(boxm) - boxm * 0.5;
            let q = rig.eye + DVec3::new(wrap(rel.x), wrap(rel.y), wrap(rel.z));
            let v = q - rig.eye;
            let dist = v.length();
            if dist < 0.4 {
                continue;
            }
            let cone = smooth(rig.lamp[2], 1.0, v.dot(fwd) / dist);
            let lit = rig.lamp[0] * cone / (1.0 + dist * dist / (rig.lamp[1] * rig.lamp[1])) * 1.5 + sun_left * 0.35;
            let fade = (1.0 - dist / (boxm * 0.5)).clamp(0.0, 1.0);
            let size = -0.006 - 0.012 * h(5);
            points.push(point(q, size as f32, [0.75, 0.85, 0.9], (lit * fade) as f32));
        }
    }
    let mut labels = Vec::new();
    if kind == Kind::Plain {
        // A siphonophore drifting through the lamp: a chain of
        // bioluminescent zooids, a wave of light running down it (drawn,
        // not filmed).
        let k = smooth(2.5, 11.5, local);
        if k > 0.0 && k < 1.0 {
            let right = fwd.cross(DVec3::Y).normalize_or(DVec3::X);
            let head = rig.eye + fwd * 4.5 + right * lerp(3.5, -4.0, k) + DVec3::Y * (0.6 + 0.3 * (local * 0.7).sin());
            for j in 0..48 {
                let a = f64::from(j) * 0.09;
                let q = head + right * a + DVec3::Y * (0.25 * (a * 2.3 + local * 1.4).sin()) + fwd * (0.3 * (a * 1.7 - local).cos());
                let wave = 0.4 + 1.6 * (((a * 6.0 - local * 5.0).sin() * 0.5 + 0.5).powi(6));
                let tail = (1.0 - f64::from(j) / 48.0).max(0.15);
                points.push(point(q, -0.06, [0.25, 0.85, 1.0], (wave * tail * (1.0 + f64::from(p.ping))) as f32));
            }
        }
    }
    if far {
        // Where the cable passes each depth, from the data.
        for want in [500.0, 1000.0, 2000.0, 3000.0] {
            if let Some(q) = fc.path.pts.iter().find(|q| q.1.y < -want) {
                labels.push((format!("{} M", thousands(want as i64)), DVec3::new(q.1.x, q.1.y * SLOPE_EXAG + 60.0, q.1.z)));
            }
        }
    }
    let blue = (-0.028 * depth).exp() * 100.0;
    let s = rig.s;
    let mut numbers = vec![format!("{} KM FROM THE COAST", if s < 10.0 { format!("{s:.1}") } else { thousands(s.round() as i64) })];
    match kind {
        Kind::Title | Kind::Landfall => {
            if let Some(c) = world.marea.and_then(|i| world.cables.get(i)) {
                numbers.push(format!("{} KM TO VIRGINIA BEACH", thousands(c.length_km.round() as i64)));
                numbers.push(format!("IN SERVICE {} / {}", c.year as i32, c.owners.to_uppercase()));
            }
            numbers.push(format!("BLUE SUNLIGHT LEFT {blue:.0}%"));
        }
        Kind::Slope => {
            numbers.push(format!("BLUE SUNLIGHT LEFT {:.3}%", blue.max(0.0)));
            numbers.push(format!("RELIEF DRAWN X{SLOPE_EXAG:.0}, LIT FOR SIGHT"));
            numbers.push("CONTOURS EVERY 100 M".into());
        }
        _ => {
            numbers.push(format!("NO SUNLIGHT. 2 C. {} ATMOSPHERES", (depth / 10.06 + 1.0).round()));
            numbers.push(format!("LIGHT IN THE FIBRE: {} KM A SECOND", thousands(FIBRE_KM_S.round() as i64)));
            numbers.push("THE PULSES ARE DRAWN, NOT TO SPEED".into());
        }
    }
    Shot {
        camera,
        sun: DVec3::new(0.25, 1.0, 0.35).normalize(),
        stars: false,
        globe: None,
        floor: Some(floor),
        cables: None,
        gains: None,
        floor_cable: Some(cable),
        route: None,
        points,
        big: format!("DEPTH {} M", thousands(depth.round() as i64)),
        numbers,
        labels,
        credit: FLOOR_CREDIT,
        flash: 0.0,
        curve: Vec::new(),
    }
}

// ---------------------------------------------------------------- the globe

fn cables_u(t: f64, year: f64) -> LineU {
    LineU {
        colour: [0.3, 0.85, 1.0, 1.0],
        p: [year as f32, 1.2, 1.3, 0.0],
        flow: [t as f32, 900.0, 2500.0, 1.6],
        head: [-1.0, 1.0, -1.0, 1.0],
        more: [0.0, 0.0, 0.55, 0.0],
        ..LineU::default()
    }
}

fn landing_points(world: &World, year: f64, a: f32) -> Vec<Point> {
    world
        .landings
        .iter()
        .zip(&world.landing_year)
        .filter(|(_, y)| f64::from(**y) <= year)
        .map(|(l, y)| {
            let fresh = (1.0 - (year - f64::from(*y)).abs() as f32).max(0.0);
            point(dir(l.lat, l.lon) * world::LIFT, 2.5 + 4.0 * fresh, AMBER, a * (0.6 + fresh))
        })
        .collect()
}

fn sat_points(world: &World, jd: f64, size: f32, a: f32) -> Vec<Point> {
    world.sats.iter().map(|e| point(orbit::position(e, jd), size, SAT, a)).collect()
}

fn dc_points(world: &World, size: f32, a: f32) -> Vec<Point> {
    world.data_centres.iter().map(|p| point(dir(p.0, p.1) * 1.0008, size, VIOLET, a)).collect()
}

/// Each cable's load at `utc`: the people near its ends, by their local
/// hour (the model), as 0.15..1.6 of its glow.
fn gains(world: &World, utc: f64) -> Vec<f32> {
    let top = world
        .cable_ends
        .iter()
        .map(|e| e.iter().map(|x| x.1).sum::<f64>())
        .fold(1.0, f64::max);
    world
        .cable_ends
        .iter()
        .map(|ends| {
            let w: f64 = ends.iter().map(|(lon, w)| w * world::load(world::local_hour(utc, *lon))).sum();
            (0.15 + 1.45 * (w / top).sqrt()) as f32
        })
        .collect()
}

fn hhmm(h: f64) -> String {
    let m = (h.rem_euclid(24.0) * 60.0).round() as i64;
    format!("{:02}:{:02}", (m / 60) % 24, m % 60)
}

/// A date from a Julian date: "14 NOV 2026".
pub fn date(jd: f64) -> String {
    let z = (jd + 0.5).floor() as i64;
    let a = ((z as f64 - 1_867_216.25) / 36_524.25).floor() as i64;
    let a = z + 1 + a - a / 4;
    let b = a + 1524;
    let c = ((b as f64 - 122.1) / 365.25).floor() as i64;
    let d = (365.25 * c as f64).floor() as i64;
    let e = ((b - d) as f64 / 30.6001).floor() as i64;
    let day = b - d - (30.6001 * e as f64).floor() as i64;
    let month = if e < 14 { e - 1 } else { e - 13 };
    let year = if month > 2 { c - 4716 } else { c - 4715 };
    let names = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    format!("{day} {} {year}", names.get((month - 1).clamp(0, 11) as usize).unwrap_or(&"JAN"))
}

fn globe_shot(world: &World, kind: Kind, u: f64, local: f64, t: f64, p: &music::Pulse) -> Shot {
    match kind {
        Kind::Marea => {
            let (lat, lon) = (lerp(30.0, 38.0, u), lerp(-55.0, -30.0, u));
            let mut s = Shot::globe(orbit_cam(lat, lon, lerp(1.9, 2.5, smooth(0.0, 1.0, u)), 36.0), sun_for(lat, lon, 0.0), globe_look(0.55, 0.6));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.head = [-1.0, 1.0, world.marea.map_or(-1.0, |i| i as f32), smooth(0.7, 1.0, u) as f32 * 0.6];
            c.flow = [t as f32, 1500.0, 900.0, 3.0 + 2.0 * p.lead];
            c.more[2] = 1.0;
            s.cables = Some(c);
            if let Some(m) = world.marea.and_then(|i| world.cables.get(i)) {
                let light = m.length_km / FIBRE_KM_S * 1000.0;
                s.big = format!("{} KM", thousands(m.length_km.round() as i64));
                s.numbers = vec![
                    format!("LIGHT CROSSES IT IN {light:.1} MS"),
                    format!("BUILT BY {}", m.owners.to_uppercase()),
                    format!("IN SERVICE {}", m.year as i32),
                ];
            }
            s.labels = vec![("VIRGINIA BEACH".into(), dir(36.85, -75.98) * 1.002), ("BILBAO".into(), dir(43.27, -2.95) * 1.002)];
            s.credit = CABLE_CREDIT;
            s
        }
        Kind::Web => {
            let year = lerp(1988.0, f64::from(world::THIS_YEAR) + 0.99, smooth(0.0, 0.92, u));
            let lon = lerp(-40.0, 200.0, u) + 0.0 * local;
            let lat = 20.0 + 12.0 * (u * std::f64::consts::PI).sin();
            let mut s = Shot::globe(orbit_cam(lat, lon, lerp(3.4, 2.9, u), 34.0), sun_for(lat, lon, 0.0), globe_look(0.45, 0.6));
            s.cables = Some(cables_u(t, year));
            s.points = landing_points(world, year, 0.8);
            let (n, km) = world.in_service(year);
            s.big = format!("{}", year.floor() as i64);
            s.numbers = vec![format!("{} CABLES IN SERVICE", thousands(n as i64)), format!("{} KM OF CABLE", thousands((km / 1000.0).round() as i64 * 1000))];
            if year >= f64::from(world::THIS_YEAR) {
                s.numbers.push("LENGTHS AS TELEGEOGRAPHY GIVES THEM".into());
            }
            s.flash = 0.0;
            s.credit = CABLE_CREDIT;
            s
        }
        Kind::Egypt => {
            let (lat, lon) = (lerp(31.0, 26.0, u), lerp(30.5, 34.5, u));
            let cam = low_cam(lat - 6.0, lon - 1.0, lerp(1.22, 1.16, u), 6.0, 40.0);
            let mut s = Shot::globe(cam, sun_for(lat, lon, 0.0), globe_look(0.6, 0.6));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.flow = [t as f32, 700.0, 350.0, 2.5 + 2.0 * p.hat];
            c.p[2] = 1.6;
            s.cables = Some(c);
            s.points = landing_points(world, f64::from(world::THIS_YEAR), 1.0);
            s.big = format!("{} CABLES", world.egypt);
            s.numbers = vec!["CROSS EGYPT BETWEEN THE MED AND THE RED SEA".into(), "COUNTED FROM THE MAP".into()];
            s.labels = vec![
                ("SUEZ".into(), dir(29.97, 32.55) * 1.001),
                ("ALEXANDRIA".into(), dir(31.2, 29.92) * 1.001),
                ("RED SEA".into(), dir(26.5, 35.0) * 1.001),
            ];
            s.credit = CABLE_CREDIT;
            s
        }
        Kind::Day => {
            let utc = 24.0 * u;
            let jd = (world.jd0 - 0.5).floor() + 0.5 + utc / 24.0;
            let sun = orbit::sun(jd);
            let (sun_lat, sun_lon) = latlon(sun);
            // Over the evening: a quarter turn behind the noon.
            let lon = sun_lon - 100.0;
            let lat = 18.0 - 0.3 * sun_lat;
            let mut s = Shot::globe(orbit_cam(lat, lon, 2.55, 36.0), sun, globe_look(0.55, 1.4));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.more[0] = 1.0;
            c.flow = [t as f32, 1200.0, 1800.0, 1.2];
            s.cables = Some(c);
            s.gains = Some(gains(world, utc));
            // The people: brighter where it is evening.
            let mut busiest: Option<(&crate::data::Place, f64)> = None;
            for pl in &world.places {
                let h = world::local_hour(utc, pl.lon);
                let l = world::load(h);
                let size = 1.2 + 9.0 * ((pl.pop / 2.0e7).sqrt() * l) as f32;
                s.points.push(point(dir(pl.lat, pl.lon) * 1.0006, size, WARM, (0.25 + 0.9 * l * l) as f32));
                let facing = dir(pl.lat, pl.lon).dot(s.camera.eye.normalize()) > 0.5;
                if facing && pl.pop > 5.0e6 && busiest.is_none_or(|b| pl.pop * l > b.1) && (20.0..22.5).contains(&h) {
                    busiest = Some((pl, pl.pop * l));
                }
            }
            if let Some((b, _)) = busiest {
                let h = world::local_hour(utc, b.lon);
                s.labels.push((format!("{} {}", b.name.to_uppercase(), hhmm(h)), dir(b.lat, b.lon) * 1.002));
            }
            let g = world.global_at(utc);
            let top = world.global.iter().copied().fold(0.01, f64::max);
            s.curve = (0..=(u * 96.0) as usize).map(|k| world.global_at(k as f64 / 4.0) / top).collect();
            s.big = format!("{} UTC", hhmm(utc));
            s.numbers = vec![
                date(jd),
                format!("WORLD LOAD {:.0}% OF ITS PEAK", g / world.global.iter().copied().fold(0.01, f64::max) * 100.0),
                "MODEL: PEOPLE X A TYPICAL DAY, BY LOCAL SOLAR TIME".into(),
            ];
            s.credit = "PEOPLE: NATURAL EARTH POPULATED PLACES / LIGHTS: NASA DMSP / LOAD: MODELLED";
            s
        }
        Kind::DataCentres => {
            let k = smooth(0.55, 1.0, u);
            let dist = glide(1.2, 2.8, k);
            let (lat, lon) = (lerp(ASHBURN.0 - 1.2, 30.0, k), lerp(ASHBURN.1, -40.0, k));
            let cam = if k < 0.01 { low_cam(lat, lon, dist, 1.2, 40.0) } else { orbit_cam(lat, lon, dist, 40.0) };
            let mut s = Shot::globe(cam, sun_for(lat, lon, 0.85), globe_look(0.5, smooth(0.3, 1.0, k) as f32));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.more[2] = 0.35;
            s.cables = Some(c);
            s.points = dc_points(world, lerp(5.0, 2.2, k) as f32, 0.9 + 0.3 * p.kick);
            s.big = if k < 0.5 { format!("{} DATA CENTRES", world.ashburn) } else { format!("{} DATA CENTRES", thousands(world.data_centres.len() as i64)) };
            s.numbers = if k < 0.5 {
                vec!["WITHIN 30 KM OF ASHBURN, VIRGINIA".into(), "AS MAPPED IN OPENSTREETMAP".into()]
            } else {
                vec!["MAPPED IN OPENSTREETMAP, WORLDWIDE".into(), "THE MAP IS INCOMPLETE: THERE ARE MORE".into()]
            };
            if k < 0.3 {
                s.labels = vec![("ASHBURN".into(), dir(ASHBURN.0, ASHBURN.1) * 1.0008)];
            }
            s.credit = "DATA CENTRES: OPENSTREETMAP CONTRIBUTORS, ODBL";
            s
        }
        Kind::Sky => {
            let jd = world.jd0 + local * 60.0 / 86_400.0;
            let lon = lerp(-10.0, 50.0, u);
            let lat = lerp(15.0, 35.0, u);
            let mut s = Shot::globe(orbit_cam(lat, lon, glide(1.6, 3.6, smooth(0.0, 1.0, u)), 36.0), sun_for(lat, lon, 0.65), globe_look(0.3, 0.8));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.more[2] = 0.3;
            s.cables = Some(c);
            s.points = sat_points(world, jd, 3.5, 2.2 + 0.8 * p.hat);
            s.big = format!("{} SATELLITES", thousands(world.sats.len() as i64));
            s.numbers = vec![
                format!("STARLINK ON {}, TIME X60", date(world.jd0)),
                format!("550 KM UP: {:.1} MS UP AND DOWN", 2.0 * 550.0 / 299_792.458 * 1000.0),
                format!("GEOSTATIONARY: {:.0} MS", 2.0 * 35_786.0 / 299_792.458 * 1000.0),
                "POSITIONS: KEPLER WITH J2 FROM THE ELEMENTS (MODEL)".into(),
            ];
            s.credit = "SATELLITES: CELESTRAK GP ELEMENTS (18TH SPACE DEFENSE SQUADRON DATA)";
            s
        }
        Kind::Packet => packet_shot(world, local, t, p),
        Kind::RoundTrip => round_trip_shot(world, local, t),
        Kind::Outro | Kind::Title | Kind::Landfall | Kind::Slope | Kind::Plain => {
            let lon = 10.0 + local * 3.0;
            let mut s = Shot::globe(orbit_cam(18.0, lon, 5.5, 32.0), sun_for(18.0, lon, 0.8), globe_look(0.15, 0.5));
            let mut c = cables_u(t, f64::from(world::THIS_YEAR));
            c.more[2] = 0.2;
            s.cables = Some(c);
            s.points = sat_points(world, world.jd0 + local * 30.0 / 86_400.0, 2.0, 0.6);
            s
        }
    }
}

fn route_u(t: f64, head: f64, trail: f64) -> LineU {
    LineU {
        colour: [1.0, 0.9, 0.7, 1.0],
        p: [3000.0, 1.0, 2.2, 0.0],
        flow: [t as f32, 0.0, 1000.0, 0.0],
        head: [head as f32, trail as f32, -1.0, 1.0],
        more: [0.0, 0.6, if head < 0.0 { 1.6 } else { 0.6 }, 0.0],
        ..LineU::default()
    }
}

fn packet_shot(world: &World, local: f64, t: f64, p: &music::Pulse) -> Shot {
    let len = world.route_path.len().max(1.0);
    let tt = (local - PACKET_LEAVES).clamp(0.0, PACKET_SECONDS);
    let half = PACKET_SECONDS * 0.5;
    let out = tt < half;
    let s_at = if out { len * smooth(0.0, 1.0, tt / half) } else { len * (1.0 - smooth(0.0, 1.0, (tt - half) / half)) };
    let (pos, _) = world.route_path.at(s_at);
    // The camera rides over the packet, a little behind it.
    let mut acc = DVec3::ZERO;
    for k in -3..=3 {
        acc += world.route_path.at(s_at + f64::from(k) * 600.0).0.normalize_or(DVec3::Z);
    }
    let (lat, lon) = latlon(acc);
    let mut s = Shot::globe(orbit_cam(lat - 8.0, lon, 1.85, 40.0), sun_for(lat, lon, 0.6), globe_look(0.45, 1.2));
    let mut c = cables_u(t, f64::from(world::THIS_YEAR));
    c.more[2] = 0.22;
    c.flow[3] = 0.4;
    s.cables = Some(c);
    s.route = Some(if out { route_u(t, s_at, 2500.0) } else { route_u(t, -1.0, 1.0) });
    let glow = 1.0 + 0.6 * p.ping;
    s.points = vec![point(pos * 1.0005, 14.0 * glow, [1.0, 0.95, 0.85], 1.4)];
    for (name, (la, lo)) in [("LONDON", crate::route::LONDON), ("SYDNEY", crate::route::SYDNEY)] {
        s.points.push(point(dir(la, lo) * 1.001, 8.0, AMBER, 1.0));
        s.labels.push((name.into(), dir(la, lo) * 1.001));
    }
    let rtt = world.route.one_way_s() * 2.0;
    let ms = tt / PACKET_SECONDS * rtt * 1000.0;
    s.big = format!("{ms:.1} MS");
    let on = match world.route_cable(s_at) {
        Some(c) => format!("ON {}", c.name.to_uppercase()),
        None => "OVER LAND (MODELLED: 1.25 X THE GREAT CIRCLE)".into(),
    };
    let done = if out { s_at } else { len + (len - s_at) };
    s.numbers = vec![
        format!("{} OF {} KM", thousands(done.round() as i64), thousands((len * 2.0).round() as i64)),
        on,
        format!("SLOWED {:.0} TIMES", PACKET_SECONDS / rtt),
    ];
    s.credit = "WAY: SHORTEST PATH ON TELEGEOGRAPHY'S CABLES IN SERVICE / LIGHT IN GLASS: C / 1.468";
    s
}

fn round_trip_shot(world: &World, local: f64, t: f64) -> Shot {
    let len = world.route_path.len().max(1.0);
    let mut s = Shot::globe(orbit_cam(-2.0, 85.0 + local * 0.5, 3.7, 34.0), sun_for(5.0, 80.0, 0.6), globe_look(0.4, 1.2));
    let mut c = cables_u(t, f64::from(world::THIS_YEAR));
    c.more[2] = 0.2;
    s.cables = Some(c);
    s.route = Some(route_u(t, -1.0, 1.0));
    let rtt = world.route.one_way_s() * 2.0;
    let start = music::bar_start(SCENE_BARS[11]);
    // The last ping and how far it has gone.
    if let Some(sent) = music::pings().iter().rev().find(|x| **x <= t && **x >= start - 0.01) {
        let dt = t - sent;
        if dt < rtt {
            let x = dt / rtt;
            let s_at = if x < 0.5 { len * x * 2.0 } else { len * (2.0 - x * 2.0) };
            for k in 0..8 {
                let (q, _) = world.route_path.at(s_at - f64::from(k) * if x < 0.5 { 900.0 } else { -900.0 });
                s.points.push(point(q * 1.0005, 12.0 - f64::from(k) as f32 * 1.2, [1.0, 0.95, 0.85], 1.4 - 0.15 * k as f32));
            }
        }
    }
    for (la, lo) in [crate::route::LONDON, crate::route::SYDNEY] {
        s.points.push(point(dir(la, lo) * 1.001, 8.0, AMBER, 1.0));
    }
    s.big = format!("{:.0} MS", rtt * 1000.0);
    s.numbers = vec![
        format!("LONDON TO SYDNEY AND BACK: {} KM", thousands((len * 2.0).round() as i64)),
        "AT THE SPEED OF LIGHT IN GLASS, ON THE SHORTEST WAY THE MAP ALLOWS".into(),
        "A REAL PING TAKES LONGER: ROUTERS, QUEUES, DETOURS".into(),
    ];
    s.credit = "WAY: SHORTEST PATH ON TELEGEOGRAPHY'S CABLES IN SERVICE / LIGHT IN GLASS: C / 1.468";
    s
}

fn shot(world: &World, kind: Kind, u: f64, local: f64, t: f64, p: &music::Pulse) -> Shot {
    match kind {
        Kind::Title | Kind::Landfall | Kind::Slope | Kind::Plain => floor_shot(world, kind, u, local, t, p),
        _ => globe_shot(world, kind, u, local, t, p),
    }
}

/// Where `p` (in the camera's space) falls on a `size` frame, if in front.
fn project(camera: &Camera, p: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let c = camera.view_proj(aspect) * p.as_vec3().extend(1.0);
    if c.w <= 0.0 {
        return None;
    }
    let (x, y) = (c.x / c.w, c.y / c.w);
    ((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y)).then(|| ((x * 0.5 + 0.5) * size[0] as f32, (0.5 - y * 0.5) * size[1] as f32))
}

fn facing(camera: &Camera, p: DVec3) -> bool {
    !matches!(camera.space, Space::Globe) || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 9] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "SUBMARINE CABLES AND LANDING POINTS: TELEGEOGRAPHY, CC BY-NC-SA 3.0",
    "DATA CENTRES: OPENSTREETMAP CONTRIBUTORS (ODBL)",
    "POPULATED PLACES: NATURAL EARTH (PUBLIC DOMAIN)",
    "SATELLITES: CELESTRAK GP ELEMENTS / SEAFLOOR: MAPZEN TERRARIUM",
    "EARTH: NASA BLUE MARBLE AND DMSP CITY LIGHTS",
    "MODELLED: THE DAY'S LOAD, LAND LINKS, ORBITS, THE LIGHT'S PULSES",
    "",
    "EVERY CLICK YOU MAKE CROSSES AN OCEAN ON THE SEAFLOOR.",
];

const GREETINGS: &str = "GREETINGS TO THE CABLE SHIPS AND THEIR CREWS, THE SPLICERS ON THE BEACH AT SOPELANA, EVERY NOC ON NIGHT SHIFT, THE OPENSTREETMAP MAPPERS OF ASHBURN, TELEGEOGRAPHY'S CARTOGRAPHERS, T. S. KELSO AT CELESTRAK, AND YOU, ON THE OTHER END OF THE LINE ...      ";

/// The frame at `clock`.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let (index, start, dur) = scene_at(t);
    let sc = SCENES.get(index).unwrap_or(&SCENES[0]);
    let local = t - start;
    let u = (local / dur).clamp(0.0, 1.0);
    let p = music::pulse(t);
    let s = shot(world, sc.kind, u, local, t, &p);
    let length = music::length();
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.5).min(1.0) * ((length - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if sc.wipe && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    let glitch = if matches!(sc.kind, Kind::Egypt | Kind::Web) { p.hat * 0.25 } else { p.hat * 0.06 };
    let post = PostU {
        a: [fade as f32, s.flash, 0.05 + p.kick * 0.1 + glitch * 0.3, 0.1],
        b: [t as f32, 0.22, 0.85, 0.0],
        c: [1.0 / w, 1.0 / h, glitch, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, sc, index, &s, t as f32, local as f32, dur as f32, size, levels);
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [(smooth(0.3, 7.0, local) * (1.0 - smooth(dur - 1.0, dur, local))) as f32, p.hat, (0.25 * (local * 0.3).sin()) as f32, 1.25],
            b: [1.0, p.ping, 0.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [smooth(0.2, 4.0, local) as f32, p.hat, (0.25 * (local * 0.3).sin()) as f32, 1.1],
            b: [14.0, p.ping, 0.0, 0.0],
        }),
        _ => None,
    };
    let sun_globe = Stage::sun_from(s.camera.space, s.sun);
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun_globe, 1.0),
            views: vec![View::full(s.camera)],
        },
        stars: s.stars.then(|| SkyU { look: [0.55, 0.8, 0.7, 0.0], ..SkyU::default() }),
        globe: s.globe,
        floor: s.floor,
        cables: s.cables,
        gains: s.gains,
        floor_cable: s.floor_cable,
        route: s.route,
        points: s.points,
        logo,
        glyphs,
        post,
    }
}

#[allow(clippy::too_many_arguments)]
fn titles(glyphs: &mut Vec<Glyph>, sc: &SceneDef, index: usize, s: &Shot, t: f32, local: f32, dur: f32, size: [u32; 2], levels: &Levels) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let white = [0.92, 0.97, 1.0, out];
    let cyan = [0.45, 0.9, 1.0, out];
    let pale = [0.65, 0.78, 0.88, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred("THE HIDDEN WIRING OF THE WORLD", hud.h * 0.7, 2.6, [0.55, 0.92, 1.0, out], st + 4.0, 0.8);
            hud.centred("NEARLY ALL TRAFFIC BETWEEN CONTINENTS GOES UNDER THE SEA", hud.h * 0.7 + 40.0 * u, 1.7, pale, st + 6.0, 0.5);
        }
        Kind::Outro => {
            let mut y = hud.h * 0.56;
            for (i, line) in CREDITS.iter().enumerate() {
                if line.is_empty() {
                    y += 12.0 * u;
                    continue;
                }
                hud.centred(line, y, 1.4, [0.82, 0.9, 0.95, 1.0], st + 0.5 + i as f32 * 0.35, 0.5);
                y += 24.0 * u;
            }
            hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, st + 1.0, 260.0, hud::rainbow);
        }
        _ => {
            hud.text_at(sc.title, 60.0 * u, hud.h - 190.0 * u, 5.0, white, st + 0.3, 1.0);
            hud.text_at(sc.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + 0.8, 0.5);
            hud.text_at(sc.act, 60.0 * u, 50.0 * u, 2.0, [0.55, 0.7, 0.8, 0.8 * out], st + 0.2, 0.4);
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(&count, 60.0 * u, 80.0 * u, 1.6, [0.5, 0.55, 0.6, 0.7 * out], -100.0, 0.3);
            hud.text_at(s.credit, 62.0 * u, hud.h - 60.0 * u, 1.3, [0.5, 0.55, 0.6, 0.7 * out], st + 1.5, 0.2);
        }
    }
    if !matches!(sc.kind, Kind::Outro) && !s.big.is_empty() {
        let bw = hud.width(&s.big, 4.0);
        hud.text_at(&s.big, hud.w - bw - 60.0 * u, 50.0 * u, 4.0, cyan, if sc.kind == Kind::Title { st + 3.0 } else { -100.0 }, 0.9);
        for (i, n) in s.numbers.iter().enumerate() {
            hud.right(n, (110.0 + 30.0 * i as f32) * u, 2.0, pale, st + 1.0 + i as f32 * 0.3);
        }
    }
    for (text, p) in &s.labels {
        if !facing(&s.camera, *p) {
            continue;
        }
        if let Some((x, y)) = project(&s.camera, *p, size) {
            hud.text_at("+", x - 5.0 * u, y - 7.0 * u, 1.6, [1.0, 0.8, 0.45, out], st + 1.0, 0.8);
            hud.text_at(text, x + 10.0 * u, y - 6.0 * u, 1.6, [1.0, 0.92, 0.8, out], st + 1.2, 0.6);
        }
    }
    if sc.kind == Kind::Day {
        sparkline(&mut hud, &s.curve, out);
    }
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
}

/// The day's modelled load so far, as a line of dots under the numbers.
fn sparkline(hud: &mut Hud, curve: &[f64], out: f32) {
    let unit = hud.unit;
    let (x0, y0, wd, ht) = (hud.w - 560.0 * unit, 300.0 * unit, 500.0 * unit, 70.0 * unit);
    hud.text_at("WORLD LOAD, 24 H (MODEL)", x0, y0 + ht + 14.0 * unit, 1.2, [0.5, 0.6, 0.7, 0.8 * out], -100.0, 0.2);
    for (k, v) in curve.iter().enumerate() {
        let x = x0 + k as f32 / 96.0 * wd;
        let y = y0 + ht * (1.0 - *v as f32);
        let last = k + 1 == curve.len();
        let c = if last { [1.0, 0.9, 0.6, out] } else { [0.45, 0.9, 1.0, 0.8 * out] };
        hud.text_at(if last { "@" } else { "." }, x, y, 1.2, c, -100.0, 0.6);
    }
}

// ---------------------------------------------------------------- explore

/// The free mode: drag the globe, wheel to zoom, a/d (or , .) to run the
/// day's clock, 1-4 to show or hide the cables, the data centres, the
/// satellites and the people.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    utc: f64,
    run: f64,
    layers: [bool; 4],
    last: f32,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 25.0,
            lon: 20.0,
            dist: 3.0,
            utc: 20.0,
            run: 0.0,
            layers: [true, false, true, true],
            last: 0.0,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "a" | "," => self.run = if self.run < 0.0 { 0.0 } else { -1.0 },
            "d" | "." => self.run = if self.run > 0.0 { 0.0 } else { 1.0 },
            " " => self.run = 0.0,
            k => {
                if let Some(l) = k.parse::<usize>().ok().and_then(|i| i.checked_sub(1)).and_then(|i| self.layers.get_mut(i)) {
                    *l = !*l;
                }
            }
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0)) * (self.dist - 1.0).max(0.05);
        self.lon -= f64::from(dx) * k;
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (1.0 + (self.dist - 1.0) * 0.85f64.powf(f64::from(steps))).clamp(1.03, 8.0);
    }
}

pub fn explore(e: &mut Explore, world: &World, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t as f32;
    let dt = f64::from((t - e.last).clamp(0.0, 0.1));
    e.last = t;
    e.utc = (e.utc + e.run * dt * 0.8).rem_euclid(24.0);
    let jd = (world.jd0 - 0.5).floor() + 0.5 + e.utc / 24.0;
    let sun = orbit::sun(jd);
    let camera = orbit_cam(e.lat, e.lon, e.dist, 36.0);
    let mut points = Vec::new();
    let [cables_on, dcs_on, sats_on, people_on] = e.layers;
    if people_on {
        for pl in &world.places {
            let l = world::load(world::local_hour(e.utc, pl.lon));
            points.push(point(dir(pl.lat, pl.lon) * 1.0006, 1.2 + 9.0 * ((pl.pop / 2.0e7).sqrt() * l) as f32, WARM, (0.25 + 0.9 * l * l) as f32));
        }
    }
    if dcs_on {
        points.extend(dc_points(world, 2.2, 0.9));
    }
    if sats_on {
        points.extend(sat_points(world, world.jd0 + f64::from(t) / 86_400.0 * 10.0, 1.6, 0.7));
    }
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let p = music::pulse(song.t);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let big = format!("{} UTC", hhmm(e.utc));
        let bw = hud.width(&big, 4.0);
        hud.text_at(&big, hud.w - bw - 60.0 * u, 50.0 * u, 4.0, [0.45, 0.9, 1.0, 1.0], -100.0, 0.9);
        let on = |b: bool| if b { "ON" } else { "OFF" };
        hud.right(&format!("1 CABLES {} / 2 DATA CENTRES {} / 3 SATELLITES {} / 4 PEOPLE {}", on(cables_on), on(dcs_on), on(sats_on), on(people_on)), 110.0 * u, 1.6, [0.65, 0.78, 0.88, 0.85], -100.0);
        hud.text_at("EXPLORE", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.92, 0.97, 1.0, 1.0], -100.0, 0.8);
        hud.text_at("DRAG TURN / WHEEL ZOOM / A D RUN THE CLOCK / 1-4 LAYERS / R REPLAY", 62.0 * u, hud.h - 110.0 * u, 1.6, [0.65, 0.78, 0.88, 0.8], -100.0, 0.4);
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    let mut c = cables_u(f64::from(t), f64::from(world::THIS_YEAR));
    c.more[0] = 1.0;
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun, 1.0),
            views: vec![View::full(camera)],
        },
        stars: Some(SkyU::default()),
        globe: Some(globe_look(0.55, 1.3)),
        floor: None,
        cables: cables_on.then_some(c),
        gains: Some(gains(world, e.utc)),
        floor_cable: None,
        route: None,
        points,
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.05 + p.kick * 0.08, 0.1],
            b: [t, 0.22, 0.85, 0.0],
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
        let starts = scene_starts();
        assert_eq!(starts.len(), SCENES.len());
        assert!(starts.windows(2).all(|w| w.first() < w.get(1)));
        let len = music::length();
        assert!((150.0..=240.0).contains(&len), "{len}");
        for (i, s) in starts.iter().enumerate() {
            assert_eq!(scene_at(s + 0.01).0, i);
        }
    }

    #[test]
    fn numbers_read_right() {
        assert_eq!(thousands(21299), "21,299");
        assert_eq!(hhmm(21.5), "21:30");
        assert_eq!(hhmm(23.999), "00:00");
        let jd = crate::data::julian("2026-11-14T06:00:00").unwrap_or(0.0);
        assert_eq!(date(jd), "14 NOV 2026");
    }
}
