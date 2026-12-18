//! The timeline: what each scene shows at each moment (the camera, which
//! rivers glow and how, the drop's progress), its titles and numbers, the
//! credits, and the explore mode after the end.
//!
//! The numbers on screen come from the data: HydroRIVERS' lengths, areas,
//! counts and (modelled, and labelled so) discharges; the heights from
//! Terrarium. The two lake levels (the Caspian's -28 m, Kati Thanda's
//! -15 m) are the usual cited figures. The rain on the mountain is a
//! simulation, and says so.

use crate::data::{Basin, PathPoint, Stats};
use crate::gfx::{FrameDesc, GlobeU, LinesU, LogoU, Set};
use crate::music::{self, BAR, BARS, Pulse};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::{SkyU, TerrainU};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::DVec3;

/// The drops, in [`crate::data::SOURCES`] order.
pub const AMAZON: usize = 0;
pub const NILE: usize = 1;
pub const MISSISSIPPI: usize = 2;
pub const GANGES: usize = 3;

/// Basins by their mouths (lon, lat), to name HydroRIVERS' largest.
const NAMES: [(&str, f32, f32); 40] = [
    ("AMAZON", -51.1, -0.7),
    ("CONGO", 12.5, -6.1),
    ("MISSISSIPPI", -89.3, 29.1),
    ("NILE", 30.4, 31.4),
    ("PARANA", -58.5, -33.9),
    ("YENISEI", 84.5, 69.6),
    ("OB", 70.0, 66.8),
    ("LENA", 128.6, 72.0),
    ("NIGER", 6.1, 4.4),
    ("AMUR", 140.7, 53.1),
    ("YANGTZE", 120.2, 31.9),
    ("MACKENZIE", -135.2, 69.2),
    ("GANGES-BRAHMAPUTRA", 90.6, 23.2),
    ("VOLGA", 47.7, 45.6),
    ("ZAMBEZI", 36.3, -18.8),
    ("ST LAWRENCE", -71.2, 46.8),
    ("NELSON", -92.7, 56.9),
    ("ORINOCO", -61.0, 8.6),
    ("ORANGE", 16.5, -28.6),
    ("INDUS", 67.7, 24.1),
    ("YUKON", -164.5, 63.0),
    ("TIGRIS-EUPHRATES", 48.5, 30.0),
    ("DANUBE", 29.7, 45.2),
    ("MURRAY-DARLING", 139.4, -35.3),
    ("MEKONG", 106.3, 9.6),
    ("TOCANTINS", -49.4, -2.2),
    ("TARIM", 90.4, 40.2),
    ("YELLOW RIVER", 119.2, 37.8),
    ("JUBBA", 42.6, -0.3),
    ("KOLYMA", 161.4, 69.4),
    ("COLUMBIA", -123.5, 46.3),
    ("SAO FRANCISCO", -36.4, -10.5),
    ("COLORADO", -115.0, 31.9),
    ("LAKE CHAD", 14.5, 13.1),
    ("OKAVANGO", 26.0, -20.9),
    ("DNIEPER", 32.4, 46.5),
    ("RIO GRANDE", -97.1, 26.0),
    ("AMU DARYA", 59.7, 44.9),
    ("SENEGAL", -16.5, 16.1),
    ("KATI THANDA-LAKE EYRE", 137.2, -28.4),
];

/// What the timeline needs to know of the data.
pub struct World {
    pub basins: Vec<Basin>,
    /// Each basin's name ("" if it has none here).
    pub names: Vec<&'static str>,
    pub paths: Vec<Vec<PathPoint>>,
    pub stats: Stats,
    /// The close-up: centre, ground size (m), Mercator west, north, span,
    /// height exaggeration, and its heights (rows north first).
    pub centre: (f64, f64),
    pub extent: [f64; 2],
    pub merc: [f64; 3],
    pub relief: f64,
    pub heights: Vec<f32>,
    pub side: usize,
}

/// The basin named `name` here, if it is: (slot from 1, basin).
pub fn basin<'a>(w: &'a World, name: &str) -> Option<(usize, &'a Basin)> {
    w.names
        .iter()
        .position(|n| *n == name)
        .and_then(|i| w.basins.get(i).map(|b| (i + 1, b)))
}

/// Names for the basins by their mouths (within 300 km).
pub fn name_basins(basins: &[Basin]) -> Vec<&'static str> {
    basins
        .iter()
        .map(|b| {
            NAMES
                .iter()
                .map(|(n, lon, lat)| {
                    (
                        n,
                        crate::data::km_between(
                            [f64::from(*lon), f64::from(*lat)],
                            [f64::from(b.mouth[0]), f64::from(b.mouth[1])],
                        ),
                    )
                })
                .filter(|(_, d)| *d < 300.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or("", |(n, _)| *n)
        })
        .collect()
}

/// Mismi's summit (lat, lon): the farthest source of the Amazon.
pub const MISMI: (f64, f64) = (-15.517, -71.687);

// ---------------------------------------------------------------- scenes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Title,
    Rain,
    Source,
    Amazon,
    Nile,
    Mississippi,
    Ganges,
    Basins,
    Every,
    Caspian,
    GreatBasin,
    Eyre,
    Inland,
    Outro,
}

struct SceneDef {
    bar: f64,
    bars: f64,
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
    wipe: bool,
}

const SCENES: [SceneDef; 14] = [
    SceneDef {
        bar: 0.0,
        bars: 6.0,
        kind: Kind::Title,
        title: "",
        sub: "",
        act: "",
        wipe: false,
    },
    SceneDef {
        bar: 6.0,
        bars: 6.0,
        kind: Kind::Rain,
        title: "RAIN ON MISMI",
        sub: "THE FARTHEST SOURCE OF THE AMAZON, PERU",
        act: "I / THE DROP",
        wipe: true,
    },
    SceneDef {
        bar: 12.0,
        bars: 4.0,
        kind: Kind::Source,
        title: "THE FIRST STREAM",
        sub: "THE DROPS FIND THE VALLEYS ON THEIR OWN",
        act: "I / THE DROP",
        wipe: true,
    },
    SceneDef {
        bar: 16.0,
        bars: 8.0,
        kind: Kind::Amazon,
        title: "THE AMAZON",
        sub: "ONE DROP, FROM THE ANDES TO THE ATLANTIC",
        act: "I / THE DROP",
        wipe: true,
    },
    SceneDef {
        bar: 24.0,
        bars: 8.0,
        kind: Kind::Nile,
        title: "THE NILE",
        sub: "FROM THE HILLS OF RWANDA TO THE MEDITERRANEAN",
        act: "II / THE GREAT RIVERS",
        wipe: true,
    },
    SceneDef {
        bar: 32.0,
        bars: 8.0,
        kind: Kind::Mississippi,
        title: "THE MISSISSIPPI",
        sub: "FROM THE ROCKIES BY THE MISSOURI TO THE GULF",
        act: "II / THE GREAT RIVERS",
        wipe: true,
    },
    SceneDef {
        bar: 40.0,
        bars: 8.0,
        kind: Kind::Ganges,
        title: "THE GANGES",
        sub: "FROM ITS GLACIER TO THE DELTA IT SHARES WITH THE BRAHMAPUTRA",
        act: "II / THE GREAT RIVERS",
        wipe: true,
    },
    SceneDef {
        bar: 48.0,
        bars: 10.0,
        kind: Kind::Basins,
        title: "THE GREAT BASINS",
        sub: "EACH ONE A TREE OF RIVERS WITH A SINGLE MOUTH",
        act: "III / EVERY RIVER",
        wipe: true,
    },
    SceneDef {
        bar: 58.0,
        bars: 10.0,
        kind: Kind::Every,
        title: "EVERY RIVER ON EARTH",
        sub: "LIT FROM THEIR SOURCES DOWN TO THE SEA",
        act: "III / EVERY RIVER",
        wipe: true,
    },
    SceneDef {
        bar: 68.0,
        bars: 4.0,
        kind: Kind::Caspian,
        title: "THE CASPIAN",
        sub: "THE VOLGA FLOWS INTO A SEA WITH NO WAY OUT",
        act: "IV / NEVER THE SEA",
        wipe: true,
    },
    SceneDef {
        bar: 72.0,
        bars: 4.0,
        kind: Kind::GreatBasin,
        title: "THE GREAT BASIN",
        sub: "NEVADA AND UTAH: RIVERS THAT END IN SALT AND SAND",
        act: "IV / NEVER THE SEA",
        wipe: true,
    },
    SceneDef {
        bar: 76.0,
        bars: 4.0,
        kind: Kind::Eyre,
        title: "KATI THANDA-LAKE EYRE",
        sub: "A SALT PAN THAT FILLS A FEW TIMES A CENTURY",
        act: "IV / NEVER THE SEA",
        wipe: true,
    },
    SceneDef {
        bar: 80.0,
        bars: 4.0,
        kind: Kind::Inland,
        title: "NEVER THE SEA",
        sub: "EVERY RIVER THAT ENDS INLAND",
        act: "IV / NEVER THE SEA",
        wipe: true,
    },
    SceneDef {
        bar: 84.0,
        bars: 8.0,
        kind: Kind::Outro,
        title: "",
        sub: "",
        act: "",
        wipe: true,
    },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * BAR).collect()
}

fn scene_at(bar: f64) -> (usize, &'static SceneDef) {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

/// The tour of the great basins in Act III, in the order they light.
const TOUR: [&str; 16] = [
    "AMAZON",
    "PARANA",
    "ORINOCO",
    "CONGO",
    "NIGER",
    "NILE",
    "ZAMBEZI",
    "VOLGA",
    "OB",
    "YENISEI",
    "LENA",
    "AMUR",
    "YANGTZE",
    "GANGES-BRAHMAPUTRA",
    "MACKENZIE",
    "MISSISSIPPI",
];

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

fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// A camera on the globe over (lat, lon) at `dist` radii from the centre.
fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    Camera::look(
        Space::Globe,
        eye,
        DVec3::ZERO,
        DVec3::Y,
        fov,
        (dist - 1.0).max(0.002) * 0.2,
        None,
    )
}

/// The Sun for a globe camera over (lat, lon): over the viewer's shoulder.
fn sun_for(lat: f64, lon: f64) -> DVec3 {
    dir((lat + 30.0).clamp(-60.0, 70.0), lon - 40.0)
}

/// The point `km` along a path, and its reach's discharge.
fn along(path: &[PathPoint], km: f64) -> (f64, f64, f64) {
    let km = km as f32;
    let i = path.partition_point(|p| p.km < km);
    let (a, b) = match (i.checked_sub(1).and_then(|j| path.get(j)), path.get(i)) {
        (Some(a), Some(b)) => (a, b),
        (None, Some(b)) => (b, b),
        (Some(a), None) => (a, a),
        (None, None) => return (0.0, 0.0, 0.0),
    };
    let u = if b.km > a.km {
        ((km - a.km) / (b.km - a.km)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (
        f64::from(a.lat + (b.lat - a.lat) * u),
        f64::from(a.lon + (b.lon - a.lon) * u),
        f64::from(a.q.max(b.q)),
    )
}

fn path_km(path: &[PathPoint]) -> f64 {
    path.last().map_or(0.0, |p| f64::from(p.km))
}

/// A camera following a drop `km` along `path`, `alt` radii up, looking
/// down the path ahead.
fn follow(path: &[PathPoint], km: f64, alt: f64, fov: f64) -> (Camera, (f64, f64)) {
    let lag = alt * 6371.0 * 1.1;
    let (hl, ho, _) = along(path, km);
    let (bl, bo, _) = along(path, (km - lag).max(0.0));
    let head = dir(hl, ho);
    let back = dir(bl, bo);
    // Behind the head along the path (or to the south if it has not moved).
    let mut off = back - head;
    if off.length() < 1e-6 {
        off = dir(hl - 1.0, ho) - head;
    }
    let side = off.normalize_or(DVec3::Z) * alt * 0.9;
    let eye = (head + side).normalize() * (1.0 + alt);
    let target = head * 1.0;
    let cam = Camera::look(Space::Globe, eye, target, head, fov, alt * 0.05, None);
    (cam, (hl, ho))
}

/// The close-up's local metres (x east, z south) of (lat, lon), and the
/// ground height there (exaggerated).
fn local(w: &World, lat: f64, lon: f64) -> DVec3 {
    let m = crate::data::merc(lat, lon);
    let u = (m[0] - w.merc[0]) / w.merc[2];
    let v = (m[1] - w.merc[1]) / w.merc[2];
    let n = w.side as f32;
    let h = engine::data::bilinear(
        &w.heights,
        w.side,
        w.side,
        (u as f32) * n - 0.5,
        (v as f32) * n - 0.5,
    );
    DVec3::new(
        -w.extent[0] * 0.5 + u * w.extent[0],
        f64::from(h) * w.relief,
        -w.extent[1] * 0.5 + v * w.extent[1],
    )
}

/// The highest ground within `r` pixels of (lat, lon) in the close-up (m).
pub fn summit(w: &World, lat: f64, lon: f64, r: i64) -> f32 {
    let m = crate::data::merc(lat, lon);
    let cx = ((m[0] - w.merc[0]) / w.merc[2] * w.side as f64) as i64;
    let cy = ((m[1] - w.merc[1]) / w.merc[2] * w.side as f64) as i64;
    let mut best = 0.0f32;
    for y in cy - r..=cy + r {
        for x in cx - r..=cx + r {
            if x >= 0 && y >= 0 && (x as usize) < w.side && (y as usize) < w.side {
                best = best.max(
                    w.heights
                        .get(y as usize * w.side + x as usize)
                        .copied()
                        .unwrap_or(0.0),
                );
            }
        }
    }
    best
}

/// A camera over the close-up circling `at` at `dist` metres, `pitch`
/// degrees down, from `yaw` degrees.
fn local_cam(w: &World, at: DVec3, dist: f64, pitch: f64, yaw: f64, fov: f64) -> Camera {
    let (p, y) = (pitch.to_radians(), yaw.to_radians());
    let back = DVec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos());
    Camera::look(
        Space::Local(Geodetic::new(w.centre.0, w.centre.1, 0.0)),
        at + back * dist,
        at,
        DVec3::Y,
        fov,
        (dist * 0.002).max(1.0),
        None,
    )
}

/// The world's rivers as a backdrop: dim, all of them.
fn backdrop(glow: f32) -> LinesU {
    LinesU {
        a: [0.0, 1.0, 0.0, 1.0],
        e: [0.0, glow, 0.0, 0.0],
        ..LinesU::default()
    }
}

/// A drop's way, lit up to `km` with a bright head.
fn trail(km: f64, space: f32, width: f32) -> LinesU {
    LinesU {
        a: [space, width, 0.0, 1.0],
        e: [0.6, 0.6, 0.0, 0.0],
        f: [km as f32, 250.0, 0.45, 0.0],
        ..LinesU::default()
    }
}

// ---------------------------------------------------------------- frames

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    sun: DVec3,
    globe: Option<GlobeU>,
    terrain: Option<TerrainU>,
    lines: Vec<(Set, LinesU)>,
    stars: bool,
    /// The big number top right, and lines under it.
    head: String,
    numbers: Vec<String>,
    labels: Vec<(String, DVec3)>,
    credit: &'static str,
}

impl Shot {
    fn globe(camera: Camera, sun: DVec3) -> Shot {
        Shot {
            camera,
            sun,
            globe: Some(GlobeU::default()),
            terrain: None,
            lines: Vec::new(),
            stars: true,
            head: String::new(),
            numbers: Vec::new(),
            labels: Vec::new(),
            credit: RIVERS_CREDIT,
        }
    }
}

const RIVERS_CREDIT: &str =
    "RIVERS: HYDRORIVERS V1.0, LEHNER AND GRILL 2013 / RELIEF: MAPZEN TERRARIUM";
const MODELLED: &str = "DISCHARGE MODELLED (WATERGAP, VIA HYDRORIVERS)";

fn cms(q: f64) -> String {
    format!("{} M3/S", thousands(q.round() as i64))
}

/// A great river's drop: the camera following it to the sea, its basin
/// lighting as it goes.
fn great_river(w: &World, path: usize, basin_name: &str, u: f64, alt: (f64, f64, f64)) -> Shot {
    let p = w.paths.get(path).map_or(&[][..], Vec::as_slice);
    let total = path_km(p);
    let k = smooth(0.02, 0.88, u);
    let km = total * k;
    let a = if k < 0.5 {
        lerp(alt.0, alt.1, smooth(0.0, 0.5, k))
    } else {
        lerp(alt.1, alt.2, smooth(0.5, 1.0, k))
    };
    let (camera, (hl, ho)) = follow(p, km, a, 46.0);
    let mut s = Shot::globe(camera, sun_for(hl, ho));
    let mut world = backdrop(0.22);
    world.a[3] = 1.2;
    world.b[2] = 120.0;
    let mut slot_q = 0.0;
    let mut area = 0.0;
    if let Some((slot, b)) = basin(w, basin_name) {
        world.slot(slot, 0.4 + 1.2 * smooth(0.1, 0.9, u) as f32);
        slot_q = f64::from(b.q);
        area = f64::from(b.area);
    }
    world.f[3] = 0.8;
    s.lines = vec![(Set::World, world), (Set::Path(path), trail(km, 0.0, 2.2))];
    let (_, _, q) = along(p, km);
    s.head = format!("{} KM", thousands(km.round() as i64));
    s.numbers = vec![
        format!(
            "OF {} KM FROM SOURCE TO SEA",
            thousands(total.round() as i64)
        ),
        format!("HERE THE RIVER CARRIES {}", cms(q)),
        format!(
            "BASIN {} KM2, MOUTH {}",
            thousands(area.round() as i64),
            cms(slot_q)
        ),
        MODELLED.into(),
    ];
    s
}

fn shot(w: &World, kind: Kind, u: f64, local_t: f64, p: &Pulse) -> Shot {
    let (_, amazon) = basin(w, "AMAZON").unwrap_or((0, &DEFAULT_BASIN));
    match kind {
        Kind::Title => {
            let lon = -62.0 + local_t * 0.8;
            let mut s = Shot::globe(
                orbit(-8.0, lon, lerp(3.3, 2.7, u), 32.0),
                sun_for(-8.0, lon),
            );
            let mut world = backdrop(0.3);
            world.b[0] = (lerp(0.0, 3.5, smooth(0.05, 0.95, u))).exp() as f32 * 60.0 - 60.0;
            world.b[1] = 120.0;
            world.f[3] = 0.6;
            s.lines = vec![(Set::World, world)];
            s.credit = "";
            s
        }
        Kind::Rain | Kind::Source => {
            let summit_h = summit(w, MISMI.0, MISMI.1, 25);
            let peak = local(w, MISMI.0, MISMI.1);
            let rain = kind == Kind::Rain;
            let (dist, pitch, yaw) = if rain {
                (
                    lerp(22_000.0, 15_000.0, u),
                    lerp(32.0, 24.0, u),
                    lerp(200.0, 235.0, u),
                )
            } else {
                (
                    lerp(16_000.0, 52_000.0, smooth(0.0, 1.0, u)),
                    lerp(26.0, 55.0, u),
                    lerp(235.0, 260.0, u),
                )
            };
            let camera = local_cam(w, peak, dist, pitch, yaw, 50.0);
            let terrain = TerrainU {
                rect: [
                    -w.extent[0] as f32 * 0.5,
                    -w.extent[1] as f32 * 0.5,
                    w.extent[0] as f32,
                    w.extent[1] as f32,
                ],
                shape: [w.relief as f32, 0.0, 0.0, 1.0],
                haze: [0.35, 0.42, 0.55, 90_000.0],
                stops: [0.0, 1500.0, 4000.0, 0.55],
                ..TerrainU::default()
            };
            let rain_t = if rain { local_t } else { local_t + 6.0 * BAR };
            let drops = LinesU {
                a: [
                    1.0,
                    1.0,
                    0.0,
                    (3.0 + 1.5 * p.rain) * if rain { 1.0 } else { (1.0 - u as f32) * 0.5 },
                ],
                e: [0.0, 1.0, 0.0, 0.0],
                f: [rain_t as f32, 0.5, 0.0, 0.0],
                ..LinesU::default()
            };
            let detail = LinesU {
                a: [1.0, 1.4, 0.0, 1.0],
                b: [
                    if rain {
                        (u * 30.0) as f32
                    } else {
                        30.0 + (u * 400.0) as f32
                    },
                    8.0,
                    0.8,
                    1.5,
                ],
                e: [0.6, 0.7, 0.0, 0.0],
                f: [-1e9, 1.0, 0.0, 0.9],
                ..LinesU::default()
            };
            let mut lines = vec![(Set::Rain, drops), (Set::Detail, detail)];
            if !rain {
                lines.push((
                    Set::Path(AMAZON),
                    trail(lerp(0.0, 60.0, smooth(0.2, 1.0, u)), 1.0, 3.0),
                ));
            }
            let simulated = crate::sim::DROPS;
            Shot {
                camera,
                sun: DVec3::new(-0.5, 0.55, 0.45).normalize(),
                globe: None,
                terrain: Some(terrain),
                lines,
                stars: false,
                head: format!("{} M", thousands(summit_h.round() as i64)),
                numbers: if rain {
                    vec![
                        "NEVADO MISMI, AREQUIPA".into(),
                        format!(
                            "{} SIMULATED DROPS RUN DOWNHILL",
                            thousands(i64::from(simulated))
                        ),
                        "ON THE REAL TERRAIN (A MODEL)".into(),
                        format!("HEIGHTS EXAGGERATED {:.1} TIMES", w.relief),
                    ]
                } else {
                    vec![
                        "WHERE THEY GATHER, HYDRORIVERS MAPS A STREAM".into(),
                        format!(
                            "THE CARHUASANTA: {} KM TO THE ATLANTIC",
                            thousands(
                                path_km(w.paths.first().map_or(&[][..], Vec::as_slice)).round()
                                    as i64
                            )
                        ),
                    ]
                },
                labels: vec![(
                    format!("MISMI {} M", thousands(summit_h.round() as i64)),
                    peak + DVec3::Y * 200.0,
                )],
                credit: "TERRAIN: MAPZEN TERRARIUM / IMAGERY: EOX SENTINEL-2 CLOUDLESS / STREAMS: HYDRORIVERS",
            }
        }
        Kind::Amazon => {
            let mut s = great_river(w, AMAZON, "AMAZON", u, (0.012, 0.45, 0.22));
            let share = f64::from(amazon.q) / w.stats.to_sea.max(1.0) * 100.0;
            if u > 0.75 {
                s.numbers.insert(
                    0,
                    format!("{share:.0} PERCENT OF ALL THE RIVER WATER REACHING THE SEA"),
                );
            }
            s
        }
        Kind::Nile => great_river(w, NILE, "NILE", u, (0.05, 0.6, 0.35)),
        Kind::Mississippi => great_river(w, MISSISSIPPI, "MISSISSIPPI", u, (0.04, 0.5, 0.3)),
        Kind::Ganges => {
            let mut s = great_river(w, GANGES, "GANGES-BRAHMAPUTRA", u, (0.03, 0.3, 0.12));
            if let Some((slot, _)) = basin(w, "GANGES-BRAHMAPUTRA")
                && let Some((Set::World, l)) = s.lines.first_mut()
            {
                l.slot(slot, 0.4 + 1.4 * smooth(0.1, 0.9, u) as f32);
            }
            s
        }
        Kind::Basins => {
            // One basin every so often; the camera glides between them.
            let n = TOUR.len() as f64;
            let f = (u * 1.02 * n).min(n - 0.001);
            let i = f.floor() as usize;
            let mid = |k: usize| {
                TOUR.get(k)
                    .and_then(|name| basin(w, name))
                    .map_or((0.0, 0.0), |(_, b)| {
                        (f64::from(b.middle[1]), f64::from(b.middle[0]))
                    })
            };
            let (a, b) = (mid(i.saturating_sub(1)), mid(i));
            let k = smooth(0.0, 0.7, f - i as f64);
            let mut dlon = b.1 - a.1;
            if dlon > 180.0 {
                dlon -= 360.0;
            }
            if dlon < -180.0 {
                dlon += 360.0;
            }
            let (lat, lon) = (lerp(a.0, b.0, k), a.1 + dlon * k);
            let mut s = Shot::globe(orbit(lat * 0.8, lon, 2.6, 34.0), sun_for(lat, lon));
            let mut world = backdrop(0.18);
            world.e[2] = 0.0;
            let mut area = 0.0;
            let mut lit = 0;
            for (k, name) in TOUR.iter().enumerate() {
                if let Some((slot, bs)) = basin(w, name) {
                    let on = smooth(k as f64, k as f64 + 0.6, f) as f32;
                    world.slot(slot, on * (0.9 + 0.6 * p.lead));
                    if f >= k as f64 {
                        area += f64::from(bs.area);
                        lit += 1;
                    }
                }
            }
            s.lines = vec![(Set::World, world)];
            if let Some(name) = TOUR.get(i)
                && let Some((_, bs)) = basin(w, name)
            {
                s.labels = vec![(
                    name.to_string(),
                    dir(f64::from(bs.middle[1]), f64::from(bs.middle[0])) * 1.01,
                )];
                s.numbers = vec![
                    format!(
                        "{name}: {} KM2",
                        thousands(f64::from(bs.area).round() as i64)
                    ),
                    format!("{} REACHES", thousands(i64::from(bs.reaches))),
                    format!(
                        "{lit} BASINS: {:.0} PERCENT OF THE LAND",
                        area / (w.stats.sea_area + w.stats.sink_area).max(1.0) * 100.0
                    ),
                ];
            }
            s.head = format!("{lit} / {}", TOUR.len());
            s
        }
        Kind::Every => {
            let lon = 20.0 + local_t * 6.0;
            let lat = lerp(15.0, 25.0, u);
            let mut s = Shot::globe(
                orbit(lat, lon, lerp(2.2, 3.2, smooth(0.0, 0.7, u)), 34.0),
                sun_for(lat, lon),
            );
            let mut world = backdrop(lerp(0.35, 0.6, u) as f32);
            world.e[2] = 1.0;
            world.a[3] = 1.1;
            world.b = [(smooth(0.0, 0.6, u) * 7000.0) as f32, 300.0, 400.0, 900.0];
            world.f[3] = 0.6 + 0.6 * p.kick;
            s.lines = vec![(Set::World, world)];
            s.head = format!("{} REACHES", thousands(i64::from(w.stats.reaches)));
            s.numbers = vec![
                format!("{} KM OF RIVER", thousands(w.stats.km.round() as i64)),
                format!("{} REACH THE SEA EVERY SECOND", cms(w.stats.to_sea)),
                format!(
                    "THROUGH {} MOUTHS",
                    thousands(i64::from(w.stats.outlets - w.stats.endorheic_outlets))
                ),
                MODELLED.into(),
            ];
            s
        }
        Kind::Caspian | Kind::GreatBasin | Kind::Eyre => {
            let (lat, lon, dist, bx) = match kind {
                Kind::Caspian => (48.0, 50.0, lerp(1.9, 1.75, u), [40.0, 36.0, 62.0, 62.0]),
                Kind::GreatBasin => (
                    40.0,
                    -116.0,
                    lerp(1.45, 1.35, u),
                    [-121.0, 35.5, -110.0, 44.0],
                ),
                _ => (
                    -26.0,
                    138.0,
                    lerp(1.5, 1.38, u),
                    [130.0, -32.0, 146.0, -19.0],
                ),
            };
            let lon = lon + lerp(-4.0, 4.0, u);
            let mut s = Shot::globe(orbit(lat - 3.0, lon, dist, 34.0), sun_for(lat, lon));
            let mut world = backdrop(0.16);
            world.e = [0.35, 0.16, 0.0, 1.0 + 0.5 * p.kick];
            world.bx = bx;
            world.b[2] = 60.0;
            world.f[3] = 0.9;
            if kind == Kind::Caspian
                && let Some((slot, _)) = basin(w, "VOLGA")
            {
                world.slot(slot, 0.7);
            }
            s.lines = vec![(Set::World, world)];
            s.globe = Some(GlobeU {
                look: [0.6, 0.35, 1.2, 1.0],
                tint: [0.22, 0.18, 0.14, 1.0],
            });
            match kind {
                Kind::Caspian => {
                    let q = basin(w, "VOLGA").map_or(0.0, |(_, b)| f64::from(b.q));
                    s.head = "-28 M".into();
                    s.numbers = vec![
                        "THE CASPIAN'S SURFACE, BELOW THE OCEAN".into(),
                        format!("THE VOLGA BRINGS IT {}", cms(q)),
                        "IT LEAVES ONLY AS VAPOUR".into(),
                        "HYDRORIVERS ROUTES THE CASPIAN AS A SEA".into(),
                    ];
                    s.labels = vec![
                        ("CASPIAN SEA".into(), dir(41.5, 51.0) * 1.01),
                        ("VOLGA".into(), dir(52.0, 47.0) * 1.01),
                    ];
                }
                Kind::GreatBasin => {
                    s.head = "0 TO THE SEA".into();
                    s.numbers = vec![
                        "HUMBOLDT, CARSON, BEAR: ALL END INLAND".into(),
                        "GREAT SALT LAKE, PYRAMID LAKE, THE SINKS".into(),
                    ];
                    s.labels = vec![
                        ("GREAT SALT LAKE".into(), dir(41.1, -112.5) * 1.01),
                        ("HUMBOLDT SINK".into(), dir(39.95, -118.6) * 1.01),
                    ];
                }
                _ => {
                    let a =
                        basin(w, "KATI THANDA-LAKE EYRE").map_or(0.0, |(_, b)| f64::from(b.area));
                    s.head = "-15 M".into();
                    s.numbers = vec![
                        format!(
                            "COOPER CREEK, DIAMANTINA: {} KM2",
                            thousands(a.round() as i64)
                        ),
                        "THE LOWEST POINT OF AUSTRALIA".into(),
                    ];
                    s.labels = vec![("KATI THANDA".into(), dir(-28.4, 137.3) * 1.01)];
                }
            }
            s
        }
        Kind::Inland => {
            let lon = 40.0 + local_t * 5.0;
            let mut s = Shot::globe(orbit(25.0, lon, 2.9, 34.0), sun_for(25.0, lon));
            let mut world = backdrop(0.12);
            world.e = [0.6 + 0.3 * p.kick, 0.12, 0.0, 0.0];
            world.f[3] = 0.8;
            s.lines = vec![(Set::World, world)];
            let share = w.stats.sink_area / (w.stats.sea_area + w.stats.sink_area).max(1.0) * 100.0;
            s.head = format!("{share:.0} PERCENT");
            s.numbers = vec![
                "OF THE LAND DRAINS TO NO SEA".into(),
                format!(
                    "{} INLAND SINKS",
                    thousands(i64::from(w.stats.endorheic_outlets))
                ),
                format!(
                    "{} REACHES",
                    thousands(i64::from(w.stats.endorheic_reaches))
                ),
            ];
            s
        }
        Kind::Outro => {
            let lon = -50.0 + local_t * 3.0;
            let mut s = Shot::globe(orbit(10.0, lon, 5.2, 30.0), sun_for(10.0, lon));
            s.globe = Some(GlobeU {
                look: [0.18, 0.08, 1.0, 0.6],
                ..GlobeU::default()
            });
            let mut world = backdrop(0.1);
            world.e = [0.2, 0.1, 0.6, 0.0];
            s.lines = vec![(Set::World, world)];
            s.credit = "";
            s
        }
    }
}

const DEFAULT_BASIN: Basin = Basin {
    main: 0,
    endorheic: 0,
    mouth: [0.0; 2],
    middle: [0.0; 2],
    area: 0.0,
    length: 0.0,
    q: 0.0,
    reaches: 0,
};

/// Where `p` (in the camera's space) falls on a `size` frame, if in front.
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

/// Is `p` on the globe's near side from `camera`?
fn facing(camera: &Camera, p: DVec3) -> bool {
    !matches!(camera.space, Space::Globe) || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 8] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "RIVERS: HYDRORIVERS V1.0 (WWF / B. LEHNER AND G. GRILL 2013), HYDROSHEDS LICENCE",
    "DISCHARGE: HYDRORIVERS' WATERGAP MODEL ESTIMATES",
    "ELEVATION: MAPZEN TERRARIUM ON AWS OPEN DATA",
    "IMAGERY: EOX SENTINEL-2 CLOUDLESS (CC BY-NC-SA 4.0) / NASA BLUE MARBLE",
    "THE RAIN ON MISMI IS A SIMULATION ON THE REAL TERRAIN",
    "",
    "EVERY DROP THAT FALLS ON LAND IS ON ITS WAY SOMEWHERE.",
];

const GREETINGS: &str = "GREETINGS TO BERNHARD LEHNER AND THE HYDROSHEDS TEAM, ARTHUR STRAHLER, THE GAUGE READERS OF EVERY RIVER STATION, THE 1971 MISMI EXPEDITION, THE BOATMEN OF THE SUNDARBANS, LAKE EYRE'S PELICANS, AND YOU, DOWNSTREAM OF SOMEONE ...      ";

/// The frame at `clock`.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let bar = t / BAR;
    let (index, sc) = scene_at(bar);
    let u = ((bar - sc.bar) / sc.bars).clamp(0.0, 1.0);
    let local_t = t - sc.bar * BAR;
    let dur = sc.bars * BAR;
    let p = music::pulse(t);
    let mut s = shot(world, sc.kind, u, local_t, &p);
    if let Some(g) = &mut s.globe {
        g.look[3] *= 1.0 + 0.4 * p.drone;
    }
    let length = BARS * BAR;
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((length - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if sc.wipe && local_t < 0.9 {
        (local_t / 0.9) as f32
    } else {
        0.0
    };
    let flash = if sc.kind == Kind::Every {
        0.5 * (-local_t * 2.0).exp() as f32
    } else {
        0.0
    } + p.kick * 0.02;
    let post = PostU {
        a: [fade as f32, flash, 0.04 + p.kick * 0.06, 0.06],
        b: [t as f32, 0.2, 0.85, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(
        &mut glyphs,
        sc,
        index,
        &s,
        t as f32,
        local_t as f32,
        dur as f32,
        size,
        levels,
    );
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [
                (1.0 - smooth(dur - 1.5, dur, local_t)) as f32,
                (local_t - 1.0) as f32,
                p.kick,
                1.5,
            ],
            b: [0.62, 1.4, 6.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [
                smooth(0.2, 2.0, local_t) as f32,
                (local_t + 20.0) as f32,
                p.kick,
                13.0,
            ],
            b: [0.42, 1.4, 6.0, 0.0],
        }),
        _ => None,
    };
    FrameDesc {
        stage: Stage {
            clock,
            sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
            views: vec![View::full(s.camera)],
        },
        globe: s.globe,
        terrain: s.terrain,
        lines: s.lines,
        stars: s.stars.then(|| SkyU {
            look: [0.6, 1.0, 0.7, 0.0],
            ..SkyU::default()
        }),
        logo,
        glyphs,
        post,
    }
}

/// The titles, the numbers, the labels, the credit line and the analyser;
/// the credits and greetings at the end.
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
    let white = [0.92, 0.96, 1.0, out];
    let water = [0.55, 0.85, 1.0, out];
    let pale = [0.65, 0.78, 0.9, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred(
                "WHERE EVERY RAINDROP GOES",
                hud.h * 0.7,
                2.6,
                [0.6, 0.88, 1.0, out],
                st + 6.0,
                0.8,
            );
            hud.centred(
                "EVERY RIVER ON EARTH, FROM HYDRORIVERS",
                hud.h * 0.7 + 40.0 * u,
                1.8,
                pale,
                st + 8.0,
                0.5,
            );
        }
        Kind::Outro => {
            let mut y = hud.h * 0.52;
            for (i, line) in CREDITS.iter().enumerate() {
                if !line.is_empty() {
                    hud.centred(
                        line,
                        y,
                        1.4,
                        [0.8, 0.88, 0.95, 1.0],
                        st + 1.0 + i as f32 * 0.35,
                        0.5,
                    );
                }
                y += 24.0 * u;
            }
            hud.scroller(
                GREETINGS,
                hud.h - 70.0 * u,
                3.0,
                st + 2.0,
                260.0,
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
                [0.55, 0.7, 0.85, 0.8 * out],
                st + 0.2,
                0.4,
            );
            let hw = hud.width(&s.head, 4.0);
            hud.text_at(
                &s.head,
                hud.w - hw - 60.0 * u,
                50.0 * u,
                4.0,
                water,
                -100.0,
                0.9,
            );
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
                [0.5, 0.58, 0.65, 0.7 * out],
                st + 1.5,
                0.2,
            );
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(
                &count,
                60.0 * u,
                80.0 * u,
                1.6,
                [0.5, 0.58, 0.65, 0.7 * out],
                -100.0,
                0.3,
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
                        [0.7, 0.9, 1.0, out],
                        st + 1.0,
                        0.8,
                    );
                    hud.text_at(
                        text,
                        x + 10.0 * u,
                        y - 6.0 * u,
                        1.6,
                        [0.85, 0.95, 1.0, out],
                        st + 1.2,
                        0.6,
                    );
                }
            }
        }
    }
    hud.spectrum(levels, 0.7, 60.0, |f| [0.2 + 0.6 * f, 0.6 + 0.6 * f, 1.4]);
}

// ---------------------------------------------------------------- explore

/// The free mode: drag the globe, wheel to zoom; 1-4 send a drop down the
/// Amazon, the Nile, the Mississippi or the Ganges; b lights the next great
/// basin; i the inland rivers; h colours the basins.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    /// The drop sent, and when.
    drop: Option<(usize, f32)>,
    basin: Option<usize>,
    inland: bool,
    hues: bool,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 10.0,
            lon: -40.0,
            dist: 3.0,
            drop: None,
            basin: None,
            inland: false,
            hues: true,
        }
    }

    fn key(&mut self, key: &str, t: f32) {
        match key {
            "1" | "2" | "3" | "4" => {
                let i = key.parse::<usize>().unwrap_or(1) - 1;
                self.drop = Some((i, t));
                self.basin = None;
            }
            "b" => {
                self.basin = Some(self.basin.map_or(0, |b| (b + 1) % TOUR.len()));
                self.drop = None;
            }
            "i" => self.inland = !self.inland,
            "h" => self.hues = !self.hues,
            " " => {
                self.drop = None;
                self.basin = None;
            }
            _ => {}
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

pub fn explore(
    e: &mut Explore,
    w: &World,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let t = clock.t as f32;
    let p = music::pulse(song.t);
    let mut world = backdrop(0.4);
    world.e[2] = if e.hues { 0.8 } else { 0.0 };
    world.e[0] = if e.inland { 0.7 } else { 0.0 };
    world.f[3] = 0.6;
    let mut lines = Vec::new();
    let mut head = String::new();
    let mut note = String::new();
    if let Some(b) = e.basin
        && let Some(name) = TOUR.get(b)
        && let Some((slot, bs)) = basin(w, name)
    {
        world.slot(slot, 1.5);
        world.e[1] = 0.15;
        head = name.to_string();
        note = format!("{} KM2", thousands(f64::from(bs.area).round() as i64));
    }
    lines.push((Set::World, world));
    if let Some((i, at)) = e.drop
        && let Some(path) = w.paths.get(i)
    {
        let total = path_km(path);
        let km = (f64::from(t - at) / 20.0).min(1.0) * total;
        lines.push((Set::Path(i), trail(km, 0.0, 2.2)));
        let (lat, lon, _) = along(path, km);
        e.lat += (lat - e.lat) * 0.04;
        e.lon += (lon - e.lon) * 0.04;
        head = format!("{} KM", thousands(km.round() as i64));
        note = ["THE AMAZON", "THE NILE", "THE MISSISSIPPI", "THE GANGES"]
            .get(i)
            .copied()
            .unwrap_or("")
            .to_string();
    }
    let camera = orbit(e.lat, e.lon, e.dist, 34.0);
    let (wd, ht) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let hw = hud.width(&head, 4.0);
        hud.text_at(
            &head,
            hud.w - hw - 60.0 * u,
            50.0 * u,
            4.0,
            [0.55, 0.85, 1.0, 1.0],
            -100.0,
            0.9,
        );
        hud.right(&note, 110.0 * u, 2.0, [0.65, 0.78, 0.9, 0.85], -100.0);
        hud.text_at(
            "EXPLORE",
            60.0 * u,
            hud.h - 150.0 * u,
            3.0,
            [0.92, 0.96, 1.0, 1.0],
            -100.0,
            0.8,
        );
        hud.text_at(
            "DRAG TURN / WHEEL ZOOM / 1-4 SEND A DROP / B NEXT BASIN / I INLAND / H HUES / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.6,
            [0.65, 0.78, 0.9, 0.8],
            -100.0,
            0.4,
        );
        hud.spectrum(levels, 0.7, 60.0, |f| [0.2 + 0.6 * f, 0.6 + 0.6 * f, 1.4]);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun_for(e.lat, e.lon), 1.0),
            views: vec![View::full(camera)],
        },
        globe: Some(GlobeU::default()),
        terrain: None,
        lines,
        stars: Some(SkyU {
            look: [0.6, 1.0, 0.7, 0.0],
            ..SkyU::default()
        }),
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.04 + p.kick * 0.05, 0.06],
            b: [t, 0.2, 0.85, 0.0],
            c: [1.0 / wd, 1.0 / ht, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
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
    }

    #[test]
    fn a_path_is_walked_in_order() {
        let p: Vec<PathPoint> = (0..10)
            .map(|i| PathPoint {
                lon: i as f32,
                lat: 0.0,
                km: i as f32 * 100.0,
                q: i as f32,
            })
            .collect();
        let (lat, lon, q) = along(&p, 450.0);
        assert!(lat.abs() < 1e-9 && (lon - 4.5).abs() < 1e-6 && (q - 5.0).abs() < 1e-6);
        assert_eq!(along(&p, -5.0).1, 0.0);
        assert_eq!(along(&p, 5000.0).1, 9.0);
        assert_eq!(thousands(5899), "5,899");
    }

    #[test]
    fn basins_are_named_by_their_mouths() {
        let b = Basin {
            mouth: [-51.08, -0.67],
            ..DEFAULT_BASIN
        };
        let far = Basin {
            mouth: [0.0, -60.0],
            ..DEFAULT_BASIN
        };
        assert_eq!(name_basins(&[b, far]), vec!["AMAZON", ""]);
    }
}
