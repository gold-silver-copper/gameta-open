//! Four cities from OpenStreetMap (ODbL, via the Overpass API): every
//! building and building part extruded to its mapped height, the streets
//! as a graph the traffic drives on, the railways, water and parks, the
//! mapped trees. Downloaded once through the engine's asset service (as
//! `<city>.json` in the shared data directory).
//!
//! Each city has its own frame: one unit is a metre, x east, z south,
//! y up, the origin at the city's centre.

use crate::metropolis::geom::{self, P};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// Ground mask resolution (pixels per side).
pub const MASK: usize = 2048;
pub const ROSE_BINS: usize = 36;

pub struct Spec {
    pub key: &'static str,
    pub name: &'static str,
    pub district: &'static str,
    /// south, west, north, east, exactly as sent to Overpass.
    pub bbox: &'static str,
    pub origin: (f64, f64),
    /// Hours ahead of UTC in July 2026.
    pub utc: f64,
    pub left_hand: bool,
    /// Storeys assumed for a building with no height or levels tagged.
    pub default_levels: f64,
    pub storey: f64,
    /// Where the walking isochrone starts.
    pub hub: (&'static str, f64, f64),
    /// Untagged wall and roof colours (linear RGB).
    pub wall: [f32; 3],
    pub roof: [f32; 3],
    /// Street light colour (linear RGB, unnormalised).
    pub lamp: [f32; 3],
    pub cars: usize,
    pub walkers: usize,
}

pub const SPECS: [Spec; 4] = [
    Spec {
        key: "tokyo",
        name: "TOKYO",
        district: "SHINJUKU",
        bbox: "35.678,139.685,35.702,139.715",
        origin: (35.690, 139.700),
        utc: 9.0,
        left_hand: true,
        default_levels: 3.0,
        storey: 3.4,
        hub: ("SHINJUKU STATION", 35.6896, 139.7006),
        wall: [0.42, 0.42, 0.42],
        roof: [0.30, 0.31, 0.32],
        lamp: [0.85, 0.95, 1.2],
        cars: 2600,
        walkers: 3500,
    },
    Spec {
        key: "paris",
        name: "PARIS",
        district: "TOUR EIFFEL / ETOILE",
        bbox: "48.850,2.280,48.878,2.315",
        origin: (48.864, 2.2975),
        utc: 2.0,
        left_hand: false,
        default_levels: 6.0,
        storey: 3.3,
        hub: ("TOUR EIFFEL", 48.8583, 2.2945),
        wall: [0.62, 0.55, 0.43],
        roof: [0.22, 0.24, 0.27],
        lamp: [1.25, 0.8, 0.42],
        cars: 2200,
        walkers: 3200,
    },
    Spec {
        key: "newyork",
        name: "NEW YORK",
        district: "MIDTOWN MANHATTAN",
        bbox: "40.742,-74.008,40.770,-73.962",
        origin: (40.756, -73.985),
        utc: -4.0,
        left_hand: false,
        default_levels: 5.0,
        storey: 3.8,
        hub: ("TIMES SQUARE", 40.7580, -73.9855),
        wall: [0.40, 0.33, 0.28],
        roof: [0.25, 0.25, 0.26],
        lamp: [1.1, 0.95, 0.8],
        cars: 3200,
        walkers: 3800,
    },
    Spec {
        key: "dubai",
        name: "DUBAI",
        district: "DOWNTOWN / BURJ KHALIFA",
        bbox: "25.183,55.258,25.210,55.290",
        origin: (25.1965, 55.274),
        utc: 4.0,
        left_hand: false,
        default_levels: 2.0,
        storey: 3.6,
        hub: ("BURJ KHALIFA", 25.1972, 55.2744),
        wall: [0.62, 0.56, 0.46],
        roof: [0.55, 0.50, 0.42],
        lamp: [1.3, 0.85, 0.45],
        cars: 2600,
        walkers: 1800,
    },
];

impl Spec {
    /// (x east, z south) metres of a point in this city's frame.
    pub fn local(&self, lat: f64, lon: f64) -> Vec2 {
        let (e, n) = to_local(self.origin, lat, lon);
        Vec2::new(e as f32, -n as f32)
    }
}

fn to_local(origin: (f64, f64), lat: f64, lon: f64) -> P {
    let (lat0, lon0) = origin;
    (
        (lon - lon0) * lat0.to_radians().cos() * 111_320.0,
        (lat - lat0) * 110_574.0,
    )
}

// ---------------------------------------------------------------- GPU data

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct CityVertex {
    /// Position and kind: 0 wall, 1 roof, 2 underside, 4 lattice, 5 chrome logo.
    pub pos: [f32; 4],
    /// Normal and a per-building random seed.
    pub normal: [f32; 4],
    /// Metres along the wall, metres above ground, top of the building (m), storey height (m).
    pub uv: [f32; 4],
    /// Packed tagged colour (r*65536+g*256+b, or -1), use class, flags (1 height tagged,
    /// 2 levels tagged, 4 default height), bottom of the building (m).
    pub extra: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct RoadVertex {
    /// Position and metres along the way.
    pub pos: [f32; 4],
    /// Class (0 service .. 4 motorway, 5 footway, 6 rail, 7 tram), seed,
    /// walking minutes from the hub (or 1e4), lateral -1..1.
    pub info: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Instance {
    /// Position and heading (radians, 0 = east, counter-clockwise seen from above).
    pub pos: [f32; 4],
    /// Length, width, height, kind (0 car, 1 bus, 2 walker, 3 train car, 4 tree, 5 lamp).
    pub size: [f32; 4],
    /// Colour and a light state (brake lights, lit cabin).
    pub colour: [f32; 4],
}

#[derive(Default)]
pub struct Mesh {
    pub verts: Vec<CityVertex>,
    pub idx: Vec<u32>,
}

impl Mesh {
    fn quad(&mut self, v: [CityVertex; 4]) {
        let b = self.verts.len() as u32;
        self.verts.extend_from_slice(&v);
        self.idx
            .extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
    }
}

// ---------------------------------------------------------------- graph

pub struct Edge {
    pub pts: Vec<Vec3>,
    pub cum: Vec<f32>,
    pub len: f32,
    pub to: usize,
    pub class: u8,
    /// m/s.
    pub speed: f32,
    pub lanes: u8,
    /// The undirected way segment this edge drives along (both directions share it).
    pub seg: usize,
    pub oneway: bool,
    pub width: f32,
}

impl Edge {
    /// Position and unit direction at `s` metres along.
    pub fn at(&self, s: f32) -> (Vec3, Vec3) {
        let s = s.clamp(0.0, self.len);
        let i = self
            .cum
            .partition_point(|&c| c <= s)
            .clamp(1, self.pts.len().max(2) - 1);
        let (a, b) = match (self.pts.get(i - 1), self.pts.get(i)) {
            (Some(a), Some(b)) => (*a, *b),
            _ => return (Vec3::ZERO, Vec3::X),
        };
        let (ca, cb) = (
            self.cum.get(i - 1).copied().unwrap_or(0.0),
            self.cum.get(i).copied().unwrap_or(1.0),
        );
        let f = ((s - ca) / (cb - ca).max(1e-4)).clamp(0.0, 1.0);
        (a.lerp(b, f), (b - a).normalize_or(Vec3::X))
    }

    pub fn start_dir(&self) -> Vec3 {
        self.at(0.5).1
    }

    pub fn end_dir(&self) -> Vec3 {
        self.at(self.len - 0.5).1
    }
}

#[derive(Default)]
pub struct Node {
    pub pos: Vec3,
    pub out: Vec<usize>,
    /// A traffic light: the axis (radians) whose approaches go first, and its phase offset (s).
    pub signal: Option<(f32, f32)>,
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// A rail route trains run along, end to end.
pub struct Route {
    pub pts: Vec<Vec3>,
    pub cum: Vec<f32>,
    pub len: f32,
    pub tunnel: bool,
}

impl Route {
    pub fn at(&self, s: f32) -> (Vec3, Vec3) {
        let s = s.clamp(0.0, self.len);
        let i = self
            .cum
            .partition_point(|&c| c <= s)
            .clamp(1, self.pts.len().max(2) - 1);
        let (a, b) = match (self.pts.get(i - 1), self.pts.get(i)) {
            (Some(a), Some(b)) => (*a, *b),
            _ => return (Vec3::ZERO, Vec3::X),
        };
        let (ca, cb) = (
            self.cum.get(i - 1).copied().unwrap_or(0.0),
            self.cum.get(i).copied().unwrap_or(1.0),
        );
        let f = ((s - ca) / (cb - ca).max(1e-4)).clamp(0.0, 1.0);
        (a.lerp(b, f), (b - a).normalize_or(Vec3::X))
    }
}

#[derive(Default, Clone)]
pub struct Stats {
    pub buildings: usize,
    pub tagged: usize,
    pub tallest: (String, f32),
    pub street_km: f32,
    pub rail_km: f32,
    pub trees: usize,
    pub signals: usize,
}

pub struct City {
    pub spec: usize,
    /// Half the side of the square the city fits in (m).
    pub half: f32,
    pub mesh: Mesh,
    pub roads: Vec<RoadVertex>,
    pub road_idx: Vec<u32>,
    pub trees: Vec<Instance>,
    pub lamps: Vec<Instance>,
    /// RGBA: water, green, plaza, building footprints (blurred).
    pub mask: Vec<u8>,
    pub drive: Graph,
    pub walk: Graph,
    pub routes: Vec<Route>,
    pub rose: [f32; ROSE_BINS],
    pub phi: f32,
    pub stats: Stats,
    pub hub: Vec3,
    /// The walking time (minutes) furthest reached, for the isochrone's legend.
    pub iso_max: f32,
}

impl City {
    pub fn spec(&self) -> &'static Spec {
        SPECS.get(self.spec).unwrap_or(&SPECS[0])
    }
}

// ---------------------------------------------------------------- download

/// The Overpass query for a bounding box (kept in step with the cached files).
fn query(bb: &str) -> String {
    format!(
        "[out:json][timeout:600];(way[\"building\"]({bb});way[\"building:part\"]({bb});relation[\"building\"]({bb});\
         relation[\"building:part\"]({bb});way[\"highway\"]({bb});\
         way[\"railway\"~\"^(rail|subway|light_rail|monorail|tram|narrow_gauge)$\"]({bb});way[\"natural\"=\"water\"]({bb});\
         relation[\"natural\"=\"water\"]({bb});way[\"waterway\"=\"riverbank\"]({bb});\
         way[\"leisure\"~\"^(park|garden|pitch|playground)$\"]({bb});relation[\"leisure\"=\"park\"]({bb});\
         way[\"landuse\"~\"^(grass|forest|recreation_ground|village_green|cemetery|meadow)$\"]({bb});\
         node[\"natural\"=\"tree\"]({bb}););out geom;"
    )
}

fn fetch(spec: &Spec) -> Result<Arc<Vec<u8>>, String> {
    let name = format!("{}.json", spec.key);
    if !engine::assets::cache().dir.join(&name).exists() {
        eprintln!(
            "downloading {} from OpenStreetMap (about a minute, once)...",
            spec.name
        );
    }
    engine::assets::overpass(&name, &query(spec.bbox))
}

/// Loads all four cities, building them in parallel.
pub fn load_all() -> Result<Vec<City>, String> {
    // Downloads one at a time (Overpass asks for that), builds in parallel;
    // holding the extracts keeps them decoded for the builders.
    let _held = SPECS.iter().map(fetch).collect::<Result<Vec<_>, _>>()?;
    let results: Vec<Result<City, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..SPECS.len())
            .map(|i| scope.spawn(move || build(i)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("a city builder crashed".to_string()))
            })
            .collect()
    });
    results.into_iter().collect()
}

// ---------------------------------------------------------------- tags

type Tags = serde_json::Map<String, serde_json::Value>;

fn tag<'a>(t: &'a Tags, k: &str) -> Option<&'a str> {
    t.get(k).and_then(|v| v.as_str())
}

/// A length in metres: "330", "12.5 m", "100'", "40 ft".
fn metres(t: &Tags, k: &str) -> Option<f64> {
    let s = tag(t, k)?.trim();
    let digits: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let v: f64 = digits.parse().ok()?;
    Some(if s.contains('\'') || s.contains("ft") {
        v * 0.3048
    } else {
        v
    })
}

fn number(t: &Tags, k: &str) -> Option<f64> {
    let s = tag(t, k)?.trim();
    let digits: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    digits.parse().ok()
}

/// A colour tag as sRGB bytes: "#rrggbb", "#rgb" or a common name.
fn colour(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        let v = u32::from_str_radix(h, 16).ok()?;
        return match h.len() {
            6 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]),
            3 => Some([
                ((v >> 8) & 15) as u8 * 17,
                ((v >> 4) & 15) as u8 * 17,
                (v & 15) as u8 * 17,
            ]),
            _ => None,
        };
    }
    Some(match s.as_str() {
        "white" => [235, 235, 230],
        "black" => [30, 30, 32],
        "grey" | "gray" => [128, 128, 128],
        "lightgrey" | "lightgray" | "silver" => [192, 192, 192],
        "darkgrey" | "darkgray" => [80, 80, 80],
        "brown" => [120, 80, 50],
        "red" => [170, 60, 50],
        "maroon" | "darkred" => [110, 35, 30],
        "beige" => [220, 205, 170],
        "tan" => [210, 180, 140],
        "cream" | "ivory" => [240, 230, 205],
        "yellow" => [225, 200, 90],
        "orange" => [220, 130, 60],
        "blue" => [70, 100, 170],
        "lightblue" => [160, 190, 220],
        "darkblue" | "navy" => [30, 40, 90],
        "green" => [70, 130, 80],
        "darkgreen" => [30, 70, 40],
        "pink" => [230, 170, 180],
        "sandybrown" => [244, 164, 96],
        "gold" => [212, 175, 55],
        "teal" => [40, 120, 120],
        _ => return None,
    })
}

fn use_class(b: &str) -> f32 {
    match b {
        "apartments" | "residential" | "house" | "detached" | "terrace" | "dormitory"
        | "semidetached_house" => 1.0,
        "commercial" | "office" => 2.0,
        "retail" | "supermarket" | "kiosk" | "hotel" => 3.0,
        "industrial" | "warehouse" | "service" | "garage" | "garages" | "parking"
        | "construction" => 4.0,
        "church" | "cathedral" | "mosque" | "temple" | "shrine" | "chapel" | "school"
        | "university" | "college" | "hospital" | "public" | "civic" | "government" | "museum"
        | "theatre" | "kindergarten" | "fire_station" => 5.0,
        "train_station" | "transportation" => 6.0,
        _ => 0.0,
    }
}

fn hash(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

// ---------------------------------------------------------------- parsing

struct Way {
    id: u64,
    nodes: Vec<u64>,
    pts: Vec<P>,
    tags: Tags,
}

struct Rel {
    id: u64,
    members: Vec<(String, Vec<P>)>,
    tags: Tags,
}

fn points(v: Option<&serde_json::Value>, origin: (f64, f64)) -> Vec<P> {
    v.and_then(|g| g.as_array())
        .map(|g| {
            g.iter()
                .filter_map(|p| {
                    Some(to_local(
                        origin,
                        p.get("lat")?.as_f64()?,
                        p.get("lon")?.as_f64()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One building or part, its rings in the plane.
struct Footprint {
    id: u64,
    outer: Vec<Vec<P>>,
    inner: Vec<Vec<P>>,
    tags: Tags,
    part: bool,
}

fn ccw(mut r: Vec<P>, want_ccw: bool) -> Vec<P> {
    r = geom::open_ring(r);
    if (geom::area2(&r) > 0.0) != want_ccw {
        r.reverse();
    }
    r
}

fn centroid(r: &[P]) -> P {
    let n = r.len().max(1) as f64;
    let (sx, sy) = r.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    (sx / n, sy / n)
}

fn in_footprint(p: P, f: &Footprint) -> bool {
    f.outer.iter().any(|r| geom::point_in_ring(p, r))
        && !f.inner.iter().any(|r| geom::point_in_ring(p, r))
}

fn road_class(kind: &str) -> Option<u8> {
    Some(match kind {
        "motorway" | "motorway_link" => 4,
        "trunk" | "trunk_link" | "primary" | "primary_link" => 3,
        "secondary" | "secondary_link" | "tertiary" | "tertiary_link" => 2,
        "residential" | "unclassified" | "living_street" => 1,
        "service" => 0,
        "footway" | "pedestrian" | "path" | "steps" | "cycleway" | "track" | "bridleway" => 5,
        _ => return None,
    })
}

fn road_width(kind: &str, t: &Tags) -> f32 {
    let base: f32 = match kind {
        "motorway" | "trunk" => 13.0,
        "primary" => 12.0,
        "secondary" => 10.5,
        "tertiary" => 9.0,
        "residential" | "unclassified" => 7.5,
        "living_street" => 5.5,
        "service" => 4.5,
        k if k.ends_with("_link") => 6.5,
        "pedestrian" => 6.0,
        "steps" | "path" => 2.0,
        _ => 2.6,
    };
    match number(t, "lanes") {
        Some(l) if base > 4.0 && road_class(kind).is_some_and(|c| c <= 4) => {
            (l as f32 * 3.3 + 1.5).clamp(4.0, 30.0)
        }
        _ => base,
    }
}

fn drivable(kind: &str, t: &Tags) -> bool {
    road_class(kind).is_some_and(|c| c <= 4)
        && tag(t, "area") != Some("yes")
        && tag(t, "service") != Some("parking_aisle")
        && tag(t, "access") != Some("no")
        && tag(t, "access") != Some("private")
}

fn walkable(kind: &str, t: &Tags) -> bool {
    matches!(
        kind,
        "footway"
            | "pedestrian"
            | "path"
            | "steps"
            | "living_street"
            | "residential"
            | "service"
            | "unclassified"
            | "tertiary"
            | "secondary"
            | "primary"
            | "cycleway"
            | "track"
            | "tertiary_link"
            | "secondary_link"
    ) && tag(t, "area") != Some("yes")
        && tag(t, "access") != Some("no")
        && tag(t, "access") != Some("private")
}

/// Height of a way above the ground: bridges by their layer, tunnels below.
fn way_level(t: &Tags) -> f32 {
    let layer = number(t, "layer").unwrap_or(0.0) as f32;
    if tag(t, "tunnel").is_some_and(|v| v != "no") || tag(t, "location") == Some("underground") {
        -12.0 + layer.min(0.0) * 6.0
    } else if tag(t, "bridge").is_some_and(|v| v != "no") {
        6.5 * layer.max(1.0)
    } else if tag(t, "railway").is_some() && layer > 0.0 {
        6.5 * layer
    } else {
        0.0
    }
}

fn speed(kind: &str, t: &Tags) -> f32 {
    if let Some(s) = tag(t, "maxspeed") {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(v) = digits.parse::<f32>() {
            let kmh = if s.contains("mph") { v * 1.609 } else { v };
            return (kmh / 3.6).clamp(3.0, 35.0);
        }
    }
    match kind {
        "motorway" | "motorway_link" => 20.0,
        "trunk" | "primary" | "trunk_link" | "primary_link" => 13.9,
        "secondary" | "tertiary" | "secondary_link" | "tertiary_link" => 12.0,
        "residential" | "unclassified" => 8.3,
        "living_street" => 4.0,
        _ => 5.5,
    }
}

// ---------------------------------------------------------------- build

pub fn build(index: usize) -> Result<City, String> {
    let spec = SPECS.get(index).ok_or("no such city")?;
    let bytes = fetch(spec)?;
    let mut json: serde_json::Value = serde_json::from_slice(bytes.as_slice())
        .map_err(|e| format!("{}: overpass json: {e}", spec.key))?;
    let elements = json
        .get_mut("elements")
        .and_then(|e| e.as_array_mut())
        .map(std::mem::take)
        .ok_or("overpass: no elements")?;
    let origin = spec.origin;
    let mut ways = Vec::new();
    let mut rels = Vec::new();
    let mut tree_nodes = Vec::new();
    for mut el in elements {
        let tags = match el.get_mut("tags").map(serde_json::Value::take) {
            Some(serde_json::Value::Object(m)) => m,
            _ => Tags::new(),
        };
        let id = el.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        match el.get("type").and_then(|v| v.as_str()) {
            Some("node") => {
                if let (Some(lat), Some(lon)) = (
                    el.get("lat").and_then(|v| v.as_f64()),
                    el.get("lon").and_then(|v| v.as_f64()),
                ) {
                    tree_nodes.push((id, to_local(origin, lat, lon), tags));
                }
            }
            Some("way") => {
                let nodes: Vec<u64> = el
                    .get("nodes")
                    .and_then(|n| n.as_array())
                    .map(|n| n.iter().filter_map(|v| v.as_u64()).collect())
                    .unwrap_or_default();
                let pts = points(el.get("geometry"), origin);
                if pts.len() >= 2 {
                    ways.push(Way {
                        id,
                        nodes,
                        pts,
                        tags,
                    });
                }
            }
            Some("relation") => {
                let members = el
                    .get("members")
                    .and_then(|m| m.as_array())
                    .map(|m| {
                        m.iter()
                            .filter(|x| x.get("type").and_then(|t| t.as_str()) == Some("way"))
                            .map(|x| {
                                let role = x
                                    .get("role")
                                    .and_then(|r| r.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                (role, points(x.get("geometry"), origin))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                rels.push(Rel { id, members, tags });
            }
            _ => {}
        }
    }
    // The square the city is drawn in.
    let bb: Vec<f64> = spec
        .bbox
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let (s, w, n, e) = match bb.as_slice() {
        [s, w, n, e] => (*s, *w, *n, *e),
        _ => return Err(format!("{}: bad bbox", spec.key)),
    };
    let sw = to_local(origin, s, w);
    let ne = to_local(origin, n, e);
    let half = (sw.0.abs().max(sw.1.abs()).max(ne.0.abs()).max(ne.1.abs()) as f32).ceil();
    let inside = |p: P| p.0.abs() < f64::from(half) && p.1.abs() < f64::from(half);

    let mut city = City {
        spec: index,
        half,
        mesh: Mesh::default(),
        roads: Vec::new(),
        road_idx: Vec::new(),
        trees: Vec::new(),
        lamps: Vec::new(),
        mask: Vec::new(),
        drive: Graph::default(),
        walk: Graph::default(),
        routes: Vec::new(),
        rose: [0.0; ROSE_BINS],
        phi: 0.0,
        stats: Stats::default(),
        hub: Vec3::ZERO,
        iso_max: 0.0,
    };

    // ---- buildings
    let mut prints: Vec<Footprint> = Vec::new();
    for wy in &ways {
        let part = tag(&wy.tags, "building:part").is_some_and(|v| v != "no");
        let bld = tag(&wy.tags, "building").is_some_and(|v| v != "no");
        if (part || bld) && wy.pts.len() >= 4 {
            prints.push(Footprint {
                id: wy.id,
                outer: vec![ccw(wy.pts.clone(), true)],
                inner: Vec::new(),
                tags: wy.tags.clone(),
                part,
            });
        }
    }
    for r in &rels {
        let part = tag(&r.tags, "building:part").is_some_and(|v| v != "no");
        let bld = tag(&r.tags, "building").is_some_and(|v| v != "no");
        if !(part || bld) {
            continue;
        }
        let outer_m: Vec<Vec<P>> = r
            .members
            .iter()
            .filter(|m| m.0 != "inner")
            .map(|m| m.1.clone())
            .collect();
        let inner_m: Vec<Vec<P>> = r
            .members
            .iter()
            .filter(|m| m.0 == "inner")
            .map(|m| m.1.clone())
            .collect();
        let outer: Vec<Vec<P>> = geom::join_rings(outer_m)
            .into_iter()
            .map(|x| ccw(x, true))
            .collect();
        let inner: Vec<Vec<P>> = geom::join_rings(inner_m)
            .into_iter()
            .map(|x| ccw(x, false))
            .collect();
        if !outer.is_empty() {
            prints.push(Footprint {
                id: r.id,
                outer,
                inner,
                tags: r.tags.clone(),
                part,
            });
        }
    }
    // Outlines that have parts inside are drawn by their parts (Simple 3D Buildings).
    let cell = 40.0;
    let key = |p: P| ((p.0 / cell).floor() as i64, (p.1 / cell).floor() as i64);
    let mut part_grid: HashMap<(i64, i64), Vec<P>> = HashMap::new();
    for f in prints.iter().filter(|f| f.part) {
        if let Some(r) = f.outer.first() {
            let c = centroid(r);
            part_grid.entry(key(c)).or_default().push(c);
        }
    }
    let has_parts = |f: &Footprint| -> bool {
        let Some(r) = f.outer.first() else {
            return false;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in r {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
        let (k0, k1) = (key((x0, y0)), key((x1, y1)));
        for gx in k0.0..=k1.0 {
            for gy in k0.1..=k1.1 {
                if let Some(list) = part_grid.get(&(gx, gy))
                    && list.iter().any(|&c| in_footprint(c, f))
                {
                    return true;
                }
            }
        }
        false
    };
    // Lattice towers (the Eiffel Tower): drawn by their own generator.
    let towers: Vec<usize> = prints
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            !f.part
                && tag(&f.tags, "man_made") == Some("tower")
                && metres(&f.tags, "height").unwrap_or(0.0) > 150.0
        })
        .map(|(i, _)| i)
        .collect();
    let mut named_tallest: (String, f32) = (String::new(), 0.0);
    for (i, f) in prints.iter().enumerate() {
        let Some(first) = f.outer.first() else {
            continue;
        };
        if !inside(centroid(first)) {
            continue;
        }
        let height_tag = metres(&f.tags, "height");
        let levels = number(&f.tags, "building:levels");
        let flags = if height_tag.is_some() {
            1.0
        } else if levels.is_some() {
            2.0
        } else {
            4.0
        };
        let roof_levels = number(&f.tags, "roof:levels").unwrap_or(0.0);
        let h = height_tag
            .or(levels.map(|l| (l + roof_levels * 0.5) * spec.storey))
            .unwrap_or(spec.default_levels * spec.storey)
            .clamp(2.5, 900.0);
        let min_h = metres(&f.tags, "min_height")
            .or(number(&f.tags, "building:min_level").map(|l| l * spec.storey))
            .unwrap_or(0.0)
            .clamp(0.0, h - 0.5);
        if h as f32 > named_tallest.1 {
            let name = |t: &Tags| {
                tag(t, "name:en")
                    .or(tag(t, "name"))
                    .filter(|n| n.is_ascii())
                    .map(str::to_uppercase)
            };
            let own = name(&f.tags).or_else(|| {
                let c = centroid(first);
                prints
                    .iter()
                    .filter(|o| !o.part && in_footprint(c, o))
                    .find_map(|o| name(&o.tags))
            });
            named_tallest = (own.unwrap_or_default(), h as f32);
        }
        if towers.contains(&i) {
            lattice_tower(&mut city.mesh, first, h as f32, hash(f.id));
            city.stats.buildings += 1;
            city.stats.tagged += 1;
            continue;
        }
        // Everything mapped inside a lattice tower is the tower itself.
        let near_tower = |tw: &Footprint| {
            tw.outer.first().is_some_and(|r| {
                let (c, me) = (centroid(r), centroid(first));
                let reach = r
                    .iter()
                    .map(|p| (p.0 - c.0).hypot(p.1 - c.1))
                    .fold(0.0, f64::max);
                (me.0 - c.0).hypot(me.1 - c.1) < reach * 1.1
            })
        };
        if towers.iter().any(|&t| {
            prints
                .get(t)
                .is_some_and(|tw| f.part && near_tower(tw) || in_footprint(centroid(first), tw))
        }) {
            continue;
        }
        if !f.part && has_parts(f) {
            continue;
        }
        let area: f64 = f.outer.iter().map(|r| geom::area2(r).abs() * 0.5).sum();
        if area < 6.0 {
            continue;
        }
        let storey = levels
            .filter(|l| *l >= 1.0)
            .map(|l| (h - min_h) / l)
            .unwrap_or(spec.storey)
            .clamp(2.6, 6.0);
        let packed = |k: &str| -> f32 {
            tag(&f.tags, k)
                .and_then(colour)
                .map(|[r, g, b]| (u32::from(r) * 65536 + u32::from(g) * 256 + u32::from(b)) as f32)
                .unwrap_or(-1.0)
        };
        let wall_c = {
            let c = packed("building:colour");
            if c >= 0.0 { c } else { packed("colour") }
        };
        let roof_c = packed("roof:colour");
        let class = use_class(tag(&f.tags, "building").unwrap_or(""));
        let seed = hash(f.id);
        extrude(
            &mut city.mesh,
            f,
            Extrude {
                h: h as f32,
                min_h: min_h as f32,
                seed,
                storey: storey as f32,
                wall_c,
                roof_c,
                class,
                flags,
            },
        );
        city.stats.buildings += 1;
        if flags < 3.0 {
            city.stats.tagged += 1;
        }
    }
    city.stats.tallest = named_tallest;

    // ---- ground mask
    let to_px = |p: P| {
        let s = MASK as f64 / (2.0 * f64::from(half));
        ((p.0 + f64::from(half)) * s, (f64::from(half) - p.1) * s)
    };
    let layer = || vec![0u8; MASK * MASK];
    let (mut water, mut green, mut plaza, mut foot) = (layer(), layer(), layer(), layer());
    let mut forests: Vec<Vec<Vec<P>>> = Vec::new();
    for wy in &ways {
        let t = &wy.tags;
        let closed = wy.pts.len() >= 4 && wy.pts.first() == wy.pts.last();
        if !closed {
            continue;
        }
        let ring = std::slice::from_ref(&wy.pts);
        if tag(t, "natural") == Some("water") || tag(t, "waterway") == Some("riverbank") {
            geom::fill(&mut water, MASK, ring, 255, to_px);
        } else if matches!(tag(t, "leisure"), Some("park" | "garden"))
            || matches!(
                tag(t, "landuse"),
                Some(
                    "grass"
                        | "forest"
                        | "recreation_ground"
                        | "village_green"
                        | "cemetery"
                        | "meadow"
                )
            )
        {
            geom::fill(&mut green, MASK, ring, 255, to_px);
            if tag(t, "landuse") == Some("forest") {
                forests.push(vec![wy.pts.clone()]);
            }
        } else if matches!(tag(t, "leisure"), Some("pitch" | "playground"))
            || (tag(t, "highway").is_some() && tag(t, "area") == Some("yes"))
        {
            geom::fill(&mut plaza, MASK, ring, 255, to_px);
        }
    }
    for r in &rels {
        let rings: Vec<Vec<P>> = r.members.iter().map(|m| m.1.clone()).collect();
        let rings = geom::join_rings(rings);
        if tag(&r.tags, "natural") == Some("water") {
            geom::fill(&mut water, MASK, &rings, 255, to_px);
        } else if tag(&r.tags, "leisure") == Some("park") {
            geom::fill(&mut green, MASK, &rings, 255, to_px);
        }
    }
    for f in prints.iter().filter(|f| !f.part) {
        let mut rings = f.outer.clone();
        rings.extend(f.inner.iter().cloned());
        geom::fill(&mut foot, MASK, &rings, 255, to_px);
    }
    geom::blur(&mut foot, MASK, 4);
    geom::blur(&mut water, MASK, 1);
    geom::blur(&mut green, MASK, 1);
    city.mask = water
        .iter()
        .zip(&green)
        .zip(&plaza)
        .zip(&foot)
        .flat_map(|(((a, b), c), d)| [*a, *b, *c, *d])
        .collect();

    // ---- trees: every mapped tree, and forests filled
    for (id, p, t) in &tree_nodes {
        if tag(t, "natural") != Some("tree") || !inside(*p) {
            continue;
        }
        let r = hash(*id);
        let h = metres(t, "height")
            .unwrap_or(8.0 + 6.0 * f64::from(r))
            .clamp(3.0, 35.0) as f32;
        let crown = metres(t, "diameter_crown")
            .map(|d| d as f32 * 0.5)
            .unwrap_or(h * 0.33);
        city.trees.push(tree(*p, h, crown, r));
    }
    for poly in &forests {
        let Some(ring) = poly.first() else { continue };
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in ring {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
        let step = 9.0;
        let mut k = 0u64;
        let mut y = y0;
        while y < y1 && city.trees.len() < 60_000 {
            let mut x = x0;
            while x < x1 {
                k += 1;
                let jx = f64::from(hash(k * 7 + 1)) - 0.5;
                let jy = f64::from(hash(k * 13 + 5)) - 0.5;
                let p = (x + jx * step, y + jy * step);
                if inside(p) && geom::point_in_ring(p, ring) {
                    let r = hash(k * 31 + 9);
                    city.trees.push(tree(p, 10.0 + 8.0 * r, 3.5 + 2.0 * r, r));
                }
                x += step;
            }
            y += step;
        }
    }
    city.stats.trees = city.trees.len();

    // ---- streets, rails, graphs
    let mut node_pos: HashMap<u64, Vec3> = HashMap::new();
    let mut walk_adj: HashMap<u64, Vec<(u64, f32)>> = HashMap::new();
    for wy in &ways {
        let Some(kind) = tag(&wy.tags, "highway") else {
            continue;
        };
        if wy.nodes.len() != wy.pts.len() || !walkable(kind, &wy.tags) {
            continue;
        }
        for w in wy.nodes.windows(2).zip(wy.pts.windows(2)) {
            if let ([a, b], [pa, pb]) = w {
                let d = ((pb.0 - pa.0).hypot(pb.1 - pa.1)) as f32;
                walk_adj.entry(*a).or_default().push((*b, d));
                walk_adj.entry(*b).or_default().push((*a, d));
                node_pos.insert(*a, Vec3::new(pa.0 as f32, 0.0, -pa.1 as f32));
                node_pos.insert(*b, Vec3::new(pb.0 as f32, 0.0, -pb.1 as f32));
            }
        }
    }
    let hub2 = spec.local(spec.hub.1, spec.hub.2);
    city.hub = Vec3::new(hub2.x, 0.0, hub2.y);
    let iso = isochrone(&walk_adj, &node_pos, city.hub);
    city.iso_max = iso
        .values()
        .copied()
        .filter(|v| *v < 1e3)
        .fold(0.0, f32::max);

    let mut drive_ways: Vec<&Way> = Vec::new();
    let mut walk_ways: Vec<&Way> = Vec::new();
    let mut rail_ways: Vec<&Way> = Vec::new();
    for wy in &ways {
        if let Some(kind) = tag(&wy.tags, "highway") {
            if wy.nodes.len() != wy.pts.len() || tag(&wy.tags, "area") == Some("yes") {
                continue;
            }
            if tag(&wy.tags, "indoor").is_some_and(|v| v != "no") || kind == "corridor" {
                continue;
            }
            let Some(class) = road_class(kind) else {
                continue;
            };
            let level = way_level(&wy.tags);
            ribbon(
                &mut city,
                wy,
                f32::from(class),
                road_width(kind, &wy.tags),
                level,
                &iso,
            );
            if drivable(kind, &wy.tags) {
                drive_ways.push(wy);
            }
            if walkable(kind, &wy.tags) {
                walk_ways.push(wy);
            }
        } else if let Some(r) = tag(&wy.tags, "railway") {
            if wy.nodes.len() != wy.pts.len() {
                continue;
            }
            let class = if r == "tram" { 7.0 } else { 6.0 };
            ribbon(
                &mut city,
                wy,
                class,
                3.4,
                way_level(&wy.tags),
                &HashMap::new(),
            );
            rail_ways.push(wy);
        }
    }
    city.drive = graph(&drive_ways, true, spec);
    city.walk = graph(&walk_ways, false, spec);
    city.stats.signals = city
        .drive
        .nodes
        .iter()
        .filter(|n| n.signal.is_some())
        .count();
    city.stats.street_km = drive_ways.iter().map(|w| polyline_len(&w.pts)).sum::<f32>() / 1000.0;
    city.stats.rail_km = rail_ways.iter().map(|w| polyline_len(&w.pts)).sum::<f32>() / 1000.0;
    city.routes = routes(&rail_ways);
    lamps(&mut city, &drive_ways);
    rose(&mut city, &drive_ways);
    eprintln!(
        "{}: {} buildings ({:.0}% with heights), tallest {} {:.0} m, {:.0} km of streets, {} lights, {:.0} km of track ({} routes), {} trees, walk {} min",
        spec.key,
        city.stats.buildings,
        100.0 * city.stats.tagged as f32 / city.stats.buildings.max(1) as f32,
        city.stats.tallest.0,
        city.stats.tallest.1,
        city.stats.street_km,
        city.stats.signals,
        city.stats.rail_km,
        city.routes.len(),
        city.stats.trees,
        city.iso_max as i32,
    );
    eprintln!(
        "{}: {} building triangles, {} road triangles, {} lamps",
        spec.key,
        city.mesh.idx.len() / 3,
        city.road_idx.len() / 3,
        city.lamps.len()
    );
    Ok(city)
}

fn polyline_len(p: &[P]) -> f32 {
    p.windows(2)
        .map(|w| match w {
            [a, b] => (b.0 - a.0).hypot(b.1 - a.1) as f32,
            _ => 0.0,
        })
        .sum()
}

fn tree(p: P, h: f32, crown: f32, r: f32) -> Instance {
    Instance {
        pos: [p.0 as f32, 0.0, -p.1 as f32, r * std::f32::consts::TAU],
        size: [crown, crown, h, 4.0],
        colour: [0.06 + 0.04 * r, 0.12 + 0.06 * r, 0.04, 0.0],
    }
}

struct Extrude {
    h: f32,
    min_h: f32,
    seed: f32,
    storey: f32,
    wall_c: f32,
    roof_c: f32,
    class: f32,
    flags: f32,
}

fn extrude(mesh: &mut Mesh, f: &Footprint, e: Extrude) {
    let v = |p: P, y: f32, n: [f32; 3], kind: f32, u: f32, col: f32| CityVertex {
        pos: [p.0 as f32, y, -p.1 as f32, kind],
        normal: [n[0], n[1], n[2], e.seed],
        uv: [u, y, e.h, e.storey],
        extra: [col, e.class, e.flags, e.min_h],
    };
    for ring in f.outer.iter().chain(&f.inner) {
        let n = ring.len();
        let mut along = 0.0f32;
        for i in 0..n {
            let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % n)) else {
                continue;
            };
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy);
            if len < 1e-4 {
                continue;
            }
            let nrm = [(dy / len) as f32, 0.0, (dx / len) as f32];
            let l = len as f32;
            mesh.quad([
                v(a, e.min_h, nrm, 0.0, along, e.wall_c),
                v(b, e.min_h, nrm, 0.0, along + l, e.wall_c),
                v(a, e.h, nrm, 0.0, along, e.wall_c),
                v(b, e.h, nrm, 0.0, along + l, e.wall_c),
            ]);
            along += l;
        }
    }
    for (k, outer) in f.outer.iter().enumerate() {
        // Holes belong to the outer ring that contains them.
        let holes: Vec<Vec<P>> = f
            .inner
            .iter()
            .filter(|h| {
                h.first().is_some_and(|p| geom::point_in_ring(*p, outer)) || f.outer.len() == 1
            })
            .cloned()
            .collect();
        let poly = if holes.is_empty() {
            outer.clone()
        } else {
            geom::bridge_holes(outer, &holes)
        };
        let tris = geom::triangulate(&poly);
        let _ = k;
        for (y, nrm, kind, flip) in [
            (e.h, [0.0, 1.0, 0.0], 1.0, false),
            (e.min_h, [0.0, -1.0, 0.0], 2.0, true),
        ] {
            if flip && e.min_h < 1.0 {
                continue;
            }
            let b = mesh.verts.len() as u32;
            for &p in &poly {
                mesh.verts.push(v(p, y, nrm, kind, p.0 as f32, e.roof_c));
            }
            for t in &tris {
                let [a, bb, c] = t.map(|i| b + i as u32);
                if flip {
                    mesh.idx.extend_from_slice(&[a, c, bb]);
                } else {
                    mesh.idx.extend_from_slice(&[a, bb, c]);
                }
            }
        }
    }
}

/// A wrought-iron lattice tower over a square footprint, tapering on an
/// exponential profile: four legs to the second platform, one shaft above,
/// an antenna on top. Its faces are cut into a lattice in the shader.
fn lattice_tower(mesh: &mut Mesh, outline: &[P], height: f32, seed: f32) {
    // The footprint's orientation: the edge direction whose box is smallest.
    let mut best = (f64::MAX, 0.0f64);
    for w in outline.windows(2) {
        if let [a, b] = w {
            let ang = (b.1 - a.1).atan2(b.0 - a.0);
            let (c, s) = (ang.cos(), ang.sin());
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in outline {
                let (u, v) = (p.0 * c + p.1 * s, -p.0 * s + p.1 * c);
                x0 = x0.min(u);
                x1 = x1.max(u);
                y0 = y0.min(v);
                y1 = y1.max(v);
            }
            let area = (x1 - x0) * (y1 - y0);
            if area < best.0 {
                best = (area, ang);
            }
        }
    }
    let ang = best.1 as f32;
    let c = centroid(outline);
    let half0 = outline
        .iter()
        .map(|p| ((p.0 - c.0) * f64::from(ang.cos()) + (p.1 - c.1) * f64::from(ang.sin())).abs())
        .fold(0.0, f64::max) as f32;
    let centre = Vec3::new(c.0 as f32, 0.0, -c.1 as f32);
    let ax = Vec3::new(ang.cos(), 0.0, -ang.sin());
    let az = Vec3::new(-ang.sin(), 0.0, -ang.cos());
    let k = height * 0.267;
    let w = |y: f32| half0 * (-y / k).exp();
    let at = |u: f32, v: f32, y: f32| centre + ax * u + az * v + Vec3::Y * y;
    let colour = (64.0f32 * 65536.0 + 48.0 * 256.0 + 36.0).floor();
    // A box between two square sections (centred at (u, v), half sizes a then b).
    let prism = |mesh: &mut Mesh,
                 (u0, v0, a0, y0): (f32, f32, f32, f32),
                 (u1, v1, a1, y1): (f32, f32, f32, f32),
                 kind: f32| {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for i in 0..4 {
            let (ca, cb) = (
                corners.get(i).copied().unwrap_or((0.0, 0.0)),
                corners.get((i + 1) % 4).copied().unwrap_or((0.0, 0.0)),
            );
            let p00 = at(u0 + ca.0 * a0, v0 + ca.1 * a0, y0);
            let p10 = at(u0 + cb.0 * a0, v0 + cb.1 * a0, y0);
            let p01 = at(u1 + ca.0 * a1, v1 + ca.1 * a1, y1);
            let p11 = at(u1 + cb.0 * a1, v1 + cb.1 * a1, y1);
            let n = (p10 - p00).cross(p01 - p00).normalize_or(Vec3::Y) * -1.0;
            let wd = (p10 - p00).length();
            let vx = |p: Vec3, u: f32| CityVertex {
                pos: [p.x, p.y, p.z, kind],
                normal: [n.x, n.y, n.z, seed],
                uv: [u, p.y, height, 4.0],
                extra: [colour, 5.0, 1.0, 0.0],
            };
            mesh.quad([vx(p00, 0.0), vx(p10, wd), vx(p01, 0.0), vx(p11, wd)]);
        }
    };
    let split = height * 0.35;
    let steps = 14;
    for leg in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        for i in 0..steps {
            let ya = split * i as f32 / steps as f32;
            let yb = split * (i + 1) as f32 / steps as f32;
            let sec = |y: f32| {
                let o = w(y);
                let t = (0.18 + 0.5 * y / split) * o;
                let mid = o - t * 0.5;
                (leg.0 * mid, leg.1 * mid, t * 0.5, y)
            };
            prism(mesh, sec(ya), sec(yb), 4.0);
        }
    }
    let shaft_top = height * 0.84;
    for i in 0..12 {
        let ya = split + (shaft_top - split) * i as f32 / 12.0;
        let yb = split + (shaft_top - split) * (i + 1) as f32 / 12.0;
        prism(mesh, (0.0, 0.0, w(ya), ya), (0.0, 0.0, w(yb), yb), 4.0);
    }
    // Platforms (solid) and the antenna.
    for (y, t) in [
        (height * 0.175, height * 0.02),
        (split, height * 0.012),
        (shaft_top, height * 0.012),
    ] {
        let a = w(y) + 2.0;
        prism(mesh, (0.0, 0.0, a, y), (0.0, 0.0, a, y + t), 0.0);
        prism(mesh, (0.0, 0.0, a, y + t), (0.0, 0.0, 0.01, y + t), 0.0);
    }
    prism(
        mesh,
        (0.0, 0.0, 1.6, shaft_top),
        (0.0, 0.0, 0.5, height),
        0.0,
    );
}

/// A ribbon for a way: two vertices per point, mitred at the joints.
fn ribbon(city: &mut City, wy: &Way, class: f32, width: f32, level: f32, iso: &HashMap<u64, f32>) {
    let seed = hash(wy.id);
    let pts: Vec<Vec2> = wy
        .pts
        .iter()
        .map(|p| Vec2::new(p.0 as f32, -p.1 as f32))
        .collect();
    let n = pts.len();
    if n < 2 {
        return;
    }
    let lift = if class >= 6.0 {
        0.09
    } else if class >= 5.0 {
        0.03
    } else {
        0.05 + class * 0.004
    };
    let total = polyline_len(&wy.pts);
    let base = city.roads.len() as u32;
    let mut dist = 0.0;
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or(Vec2::ZERO);
        let prev = pts.get(i.wrapping_sub(1)).copied();
        let next = pts.get(i + 1).copied();
        if let Some(q) = prev {
            dist += p.distance(q);
        }
        let d_in = prev.map(|q| (p - q).normalize_or_zero());
        let d_out = next.map(|q| (q - p).normalize_or_zero());
        let dir = match (d_in, d_out) {
            (Some(a), Some(b)) => (a + b).normalize_or(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            _ => Vec2::X,
        };
        let side = Vec2::new(-dir.y, dir.x);
        let miter = match (d_in, d_out) {
            (Some(a), Some(_)) => (1.0 / side.dot(Vec2::new(-a.y, a.x)).max(0.4)).min(2.5),
            _ => 1.0,
        };
        // Bridges ramp to the ground over their first and last 40 m.
        let ramp = if level > 0.0 {
            (dist / 40.0).min((total - dist) / 40.0).clamp(0.15, 1.0)
        } else {
            1.0
        };
        let y = level * ramp + lift;
        let t = wy
            .nodes
            .get(i)
            .and_then(|id| iso.get(id))
            .copied()
            .unwrap_or(1e4);
        for lat in [-1.0f32, 1.0] {
            let q = p + side * lat * width * 0.5 * miter;
            city.roads.push(RoadVertex {
                pos: [q.x, y, q.y, dist],
                info: [class, seed, t, lat],
            });
        }
        if i > 0 {
            let a = base + 2 * (i as u32 - 1);
            city.road_idx
                .extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
}

/// Walking minutes from `hub` to every node (Dijkstra). It starts from the
/// twenty nearest nodes at once, each at its straight-line walk from the
/// hub, so a hub inside a building or a park still reaches the streets.
fn isochrone(
    adj: &HashMap<u64, Vec<(u64, f32)>>,
    pos: &HashMap<u64, Vec3>,
    hub: Vec3,
) -> HashMap<u64, f32> {
    let mut near: Vec<(u64, f32)> = pos.iter().map(|(id, p)| (*id, p.distance(hub))).collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(20);
    let mut dist: HashMap<u64, f32> = HashMap::new();
    let mut heap = std::collections::BinaryHeap::new();
    for (id, d) in near {
        dist.insert(id, d);
        heap.push(std::cmp::Reverse(((d * 100.0) as u32, id)));
    }
    while let Some(std::cmp::Reverse((dm, id))) = heap.pop() {
        let d = dm as f32 / 100.0;
        if dist.get(&id).is_some_and(|&x| x < d - 0.01) {
            continue;
        }
        for &(nb, w) in adj.get(&id).map(Vec::as_slice).unwrap_or(&[]) {
            let nd = d + w;
            if dist.get(&nb).is_none_or(|&x| nd < x) {
                dist.insert(nb, nd);
                heap.push(std::cmp::Reverse(((nd * 100.0) as u32, nb)));
            }
        }
    }
    // Metres to minutes at 5 km/h.
    dist.into_iter().map(|(k, v)| (k, v / 83.33)).collect()
}

/// Splits ways at their junctions into a directed graph.
fn graph(ways: &[&Way], oneway_aware: bool, spec: &Spec) -> Graph {
    let mut uses: HashMap<u64, u32> = HashMap::new();
    for w in ways {
        for (i, id) in w.nodes.iter().enumerate() {
            let end = i == 0 || i + 1 == w.nodes.len();
            *uses.entry(*id).or_default() += if end { 2 } else { 1 };
        }
    }
    let mut g = Graph::default();
    let mut index: HashMap<u64, usize> = HashMap::new();
    let mut node_of = |g: &mut Graph, id: u64, p: Vec3| -> usize {
        *index.entry(id).or_insert_with(|| {
            g.nodes.push(Node {
                pos: p,
                ..Node::default()
            });
            g.nodes.len() - 1
        })
    };
    // Undirected neighbours, for the traffic lights.
    let mut ways_at: HashMap<usize, Vec<(Vec3, u8)>> = HashMap::new();
    let mut seg = 0;
    for w in ways {
        let kind = tag(&w.tags, "highway").unwrap_or("");
        let class = road_class(kind).unwrap_or(0);
        let level = way_level(&w.tags);
        let oneway = oneway_aware
            && (matches!(tag(&w.tags, "oneway"), Some("yes" | "true" | "1" | "-1"))
                || tag(&w.tags, "junction") == Some("roundabout")
                || kind == "motorway"
                || kind == "motorway_link");
        let reverse_only = oneway_aware && tag(&w.tags, "oneway") == Some("-1");
        let lanes = number(&w.tags, "lanes")
            .map(|l| l as u8)
            .unwrap_or(if class >= 3 { 4 } else { 2 })
            .clamp(1, 8);
        let width = road_width(kind, &w.tags);
        let sp = speed(kind, &w.tags);
        let total = polyline_len(&w.pts);
        let mut along = 0.0;
        let mut piece: Vec<Vec3> = Vec::new();
        let mut start_node: Option<usize> = None;
        for (i, (id, p)) in w.nodes.iter().zip(&w.pts).enumerate() {
            if let Some(q) = piece.last() {
                along += Vec2::new(p.0 as f32, -p.1 as f32).distance(Vec2::new(q.x, q.z));
            }
            let ramp = if level > 0.0 {
                (along / 40.0).min((total - along) / 40.0).clamp(0.15, 1.0)
            } else {
                1.0
            };
            let v = Vec3::new(p.0 as f32, level * ramp, -p.1 as f32);
            piece.push(v);
            let junction = uses.get(id).copied().unwrap_or(0) >= 2;
            if i == 0 {
                start_node = Some(node_of(&mut g, *id, v));
                continue;
            }
            if junction || i + 1 == w.nodes.len() {
                let to = node_of(&mut g, *id, v);
                if let Some(from) = start_node {
                    let mut add = |pts: Vec<Vec3>, a: usize, b: usize| {
                        let mut cum = Vec::with_capacity(pts.len());
                        let mut acc = 0.0;
                        for (k, q) in pts.iter().enumerate() {
                            if k > 0 {
                                acc += pts.get(k - 1).map(|r| r.distance(*q)).unwrap_or(0.0);
                            }
                            cum.push(acc);
                        }
                        if acc < 0.5 {
                            return;
                        }
                        let e = g.edges.len();
                        g.edges.push(Edge {
                            pts,
                            cum,
                            len: acc,
                            to: b,
                            class,
                            speed: sp,
                            lanes,
                            seg,
                            oneway,
                            width,
                        });
                        if let Some(n) = g.nodes.get_mut(a) {
                            n.out.push(e);
                        }
                    };
                    if !oneway || !reverse_only {
                        add(piece.clone(), from, to);
                    }
                    if !oneway || reverse_only {
                        add(piece.iter().rev().copied().collect(), to, from);
                    }
                    let fp = g.nodes.get(from).map(|n| n.pos).unwrap_or(v);
                    let tp = g.nodes.get(to).map(|n| n.pos).unwrap_or(v);
                    let first_dir = piece.get(1).copied().unwrap_or(tp) - fp;
                    let last_dir = piece.iter().rev().nth(1).copied().unwrap_or(fp) - tp;
                    ways_at.entry(from).or_default().push((first_dir, class));
                    ways_at.entry(to).or_default().push((last_dir, class));
                    seg += 1;
                }
                piece = vec![v];
                start_node = Some(to);
            }
        }
    }
    if oneway_aware {
        // Traffic lights where three or more streets meet and none is a
        // service road or a motorway.
        let mut k = 0u64;
        for (n, list) in &ways_at {
            k += 1;
            if list.len() >= 3 && list.iter().all(|(_, c)| (1..=3).contains(c)) {
                let main = list
                    .iter()
                    .max_by_key(|(_, c)| *c)
                    .map(|(d, _)| d.z.atan2(d.x))
                    .unwrap_or(0.0);
                if let Some(node) = g.nodes.get_mut(*n) {
                    node.signal = Some((main, hash(k + *n as u64 * 31) * 90.0));
                }
            }
        }
    }
    let _ = spec;
    g
}

/// Rail routes: from every track, follow the straightest continuation both
/// ways until the line ends.
fn routes(ways: &[&Way]) -> Vec<Route> {
    let mut adj: HashMap<u64, Vec<(u64, Vec3)>> = HashMap::new();
    let mut pos: HashMap<u64, Vec3> = HashMap::new();
    for w in ways {
        let level = way_level(&w.tags);
        for (pair, pp) in w.nodes.windows(2).zip(w.pts.windows(2)) {
            if let ([a, b], [pa, pb]) = (pair, pp) {
                let va = Vec3::new(pa.0 as f32, level, -pa.1 as f32);
                let vb = Vec3::new(pb.0 as f32, level, -pb.1 as f32);
                pos.entry(*a).or_insert(va);
                pos.entry(*b).or_insert(vb);
                adj.entry(*a).or_default().push((*b, vb));
                adj.entry(*b).or_default().push((*a, va));
            }
        }
    }
    let mut used: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut starts: Vec<u64> = ways
        .iter()
        .filter_map(|w| w.nodes.get(w.nodes.len() / 2).copied())
        .collect();
    starts.sort_unstable();
    starts.dedup();
    let walk = |from: u64, to: u64, used: &std::collections::HashSet<(u64, u64)>| -> Vec<u64> {
        let mut path = vec![from, to];
        let mut seen: std::collections::HashSet<u64> = path.iter().copied().collect();
        while path.len() < 4000 {
            let (Some(&a), Some(&b)) = (path.get(path.len() - 2), path.last()) else {
                break;
            };
            let (Some(pa), Some(pb)) = (pos.get(&a), pos.get(&b)) else {
                break;
            };
            let d = (*pb - *pa).normalize_or_zero();
            let next = adj
                .get(&b)
                .into_iter()
                .flatten()
                .filter(|(n, _)| *n != a && !seen.contains(n) && !used.contains(&(b, *n)))
                .map(|(n, p)| (*n, (*p - *pb).normalize_or_zero().dot(d)))
                .filter(|(_, c)| *c > 0.9)
                .max_by(|x, y| x.1.total_cmp(&y.1));
            let Some((n, _)) = next else { break };
            seen.insert(n);
            path.push(n);
        }
        path
    };
    for s in starts {
        let Some(list) = adj.get(&s) else { continue };
        let Some(&(t, _)) = list.first() else {
            continue;
        };
        if used.contains(&(s, t)) {
            continue;
        }
        let fwd = walk(s, t, &used);
        let back = walk(t, s, &used);
        let mut ids: Vec<u64> = back.into_iter().rev().collect();
        ids.extend(fwd.into_iter().skip(2));
        for pair in ids.windows(2) {
            if let [a, b] = pair {
                used.insert((*a, *b));
                used.insert((*b, *a));
            }
        }
        let pts: Vec<Vec3> = ids.iter().filter_map(|id| pos.get(id).copied()).collect();
        let mut cum = vec![0.0];
        let mut acc = 0.0;
        for w in pts.windows(2) {
            if let [a, b] = w {
                acc += a.distance(*b);
                cum.push(acc);
            }
        }
        if acc > 400.0 {
            let tunnel = pts.iter().all(|p| p.y < -1.0);
            out.push(Route {
                pts,
                cum,
                len: acc,
                tunnel,
            });
        }
    }
    out.sort_by(|a, b| b.len.total_cmp(&a.len));
    out.truncate(96);
    out
}

/// Street lights every 30 m along both sides of the streets.
fn lamps(city: &mut City, ways: &[&Way]) {
    let lamp = city.spec().lamp;
    for w in ways {
        let kind = tag(&w.tags, "highway").unwrap_or("");
        if road_class(kind).is_none_or(|c| c == 0) || way_level(&w.tags) < 0.0 {
            continue;
        }
        let width = road_width(kind, &w.tags);
        let level = way_level(&w.tags).max(0.0);
        let mut next = 15.0 * hash(w.id);
        let mut along = 0.0;
        let mut side = 1.0;
        for pair in w.pts.windows(2) {
            let [a, b] = pair else { continue };
            let pa = Vec2::new(a.0 as f32, -a.1 as f32);
            let pb = Vec2::new(b.0 as f32, -b.1 as f32);
            let len = pa.distance(pb);
            let d = (pb - pa).normalize_or_zero();
            let n = Vec2::new(-d.y, d.x);
            while next < along + len && city.lamps.len() < 24_000 {
                let p = pa + d * (next - along) + n * side * (width * 0.5 + 0.8);
                city.lamps.push(Instance {
                    pos: [p.x, level, p.y, side],
                    size: [0.25, 0.25, 8.0 + width * 0.15, 5.0],
                    colour: [lamp[0], lamp[1], lamp[2], 0.0],
                });
                side = -side;
                next += 30.0;
            }
            along += len;
        }
    }
}

/// The street-orientation rose: street bearings weighted by length, both
/// ways, in 10-degree bins centred on north; and the orientation order
/// phi (Boeing 2019): 1 for a perfect grid, 0 for every direction alike.
fn rose(city: &mut City, ways: &[&Way]) {
    let mut bins = [0.0f32; ROSE_BINS];
    for w in ways {
        let kind = tag(&w.tags, "highway").unwrap_or("");
        if kind.ends_with("_link") || kind == "service" {
            continue;
        }
        for pair in w.pts.windows(2) {
            let [a, b] = pair else { continue };
            let len = ((b.0 - a.0).hypot(b.1 - a.1)) as f32;
            let bearing = ((b.0 - a.0).atan2(b.1 - a.1).to_degrees() as f32).rem_euclid(360.0);
            for th in [bearing, (bearing + 180.0).rem_euclid(360.0)] {
                let i = ((th / 10.0).round() as usize) % ROSE_BINS;
                if let Some(slot) = bins.get_mut(i) {
                    *slot += len;
                }
            }
        }
    }
    let total: f32 = bins.iter().sum::<f32>().max(1e-3);
    let p: Vec<f32> = bins.iter().map(|b| b / total).collect();
    let h: f32 = -p
        .iter()
        .filter(|x| **x > 0.0)
        .map(|x| x * x.ln())
        .sum::<f32>();
    let (hmax, hg) = ((ROSE_BINS as f32).ln(), 4f32.ln());
    city.phi = 1.0 - ((h - hg) / (hmax - hg)).powi(2);
    let peak = p.iter().copied().fold(0.0, f32::max).max(1e-6);
    for (slot, x) in city.rose.iter_mut().zip(p) {
        *slot = x / peak;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn lengths_parse_in_metres_and_feet() {
        let mut t = Tags::new();
        t.insert("height".into(), "100'".into());
        t.insert("min_height".into(), "12.5 m".into());
        assert!((metres(&t, "height").unwrap_or(0.0) - 30.48).abs() < 1e-6);
        assert_eq!(metres(&t, "min_height"), Some(12.5));
    }

    #[test]
    fn colours_parse() {
        assert_eq!(colour("#ff8000"), Some([255, 128, 0]));
        assert_eq!(colour("#fff"), Some([255, 255, 255]));
        assert_eq!(colour("Grey"), Some([128, 128, 128]));
        assert_eq!(colour("mauve-ish"), None);
    }

    /// A perfect grid scores 1 and an even spread of bearings 0.
    #[test]
    fn grid_order_is_one() {
        let mk = |pts: Vec<P>| Way {
            id: 1,
            nodes: vec![],
            pts,
            tags: Tags::new(),
        };
        let grid = [
            mk(vec![(0.0, 0.0), (0.0, 100.0)]),
            mk(vec![(0.0, 0.0), (100.0, 0.0)]),
        ];
        let refs: Vec<&Way> = grid.iter().collect();
        let mut c = test_city();
        rose(&mut c, &refs);
        assert!((c.phi - 1.0).abs() < 1e-4, "phi {}", c.phi);
        let spread: Vec<Way> = (0..36)
            .map(|i| {
                let a = (i as f64 * 10.0).to_radians();
                mk(vec![(0.0, 0.0), (a.sin() * 50.0, a.cos() * 50.0)])
            })
            .collect();
        let refs: Vec<&Way> = spread.iter().collect();
        rose(&mut c, &refs);
        assert!(c.phi.abs() < 1e-3, "phi {}", c.phi);
    }

    /// A 4 x 4 grid of two-way residential streets, 150 m apart.
    pub(crate) fn grid_city() -> City {
        let mut ways = Vec::new();
        let id = |x: usize, y: usize| (y * 4 + x + 1) as u64;
        let p = |x: usize, y: usize| (x as f64 * 150.0, y as f64 * 150.0);
        let mut tags = Tags::new();
        tags.insert("highway".into(), "residential".into());
        for k in 0..4 {
            ways.push(Way {
                id: 100 + k as u64,
                nodes: (0..4).map(|x| id(x, k)).collect(),
                pts: (0..4).map(|x| p(x, k)).collect(),
                tags: tags.clone(),
            });
            ways.push(Way {
                id: 200 + k as u64,
                nodes: (0..4).map(|y| id(k, y)).collect(),
                pts: (0..4).map(|y| p(k, y)).collect(),
                tags: tags.clone(),
            });
        }
        let refs: Vec<&Way> = ways.iter().collect();
        let mut c = test_city();
        c.spec = 1;
        c.drive = graph(&refs, true, &SPECS[1]);
        c.walk = graph(&refs, false, &SPECS[1]);
        c
    }

    #[test]
    fn grid_junctions_get_lights() {
        let c = grid_city();
        // The four inner crossings and the eight edge T-junctions.
        assert_eq!(
            c.drive.nodes.iter().filter(|n| n.signal.is_some()).count(),
            12
        );
    }

    fn test_city() -> City {
        City {
            spec: 0,
            half: 10.0,
            mesh: Mesh::default(),
            roads: Vec::new(),
            road_idx: Vec::new(),
            trees: Vec::new(),
            lamps: Vec::new(),
            mask: Vec::new(),
            drive: Graph::default(),
            walk: Graph::default(),
            routes: Vec::new(),
            rose: [0.0; ROSE_BINS],
            phi: 0.0,
            stats: Stats::default(),
            hub: Vec3::ZERO,
            iso_max: 0.0,
        }
    }

    /// A one-way street is driven only one way; a two-way street both ways.
    #[test]
    fn oneway_streets_have_one_direction() {
        let mut one = Tags::new();
        one.insert("highway".into(), "residential".into());
        one.insert("oneway".into(), "yes".into());
        let mut two = Tags::new();
        two.insert("highway".into(), "residential".into());
        let a = Way {
            id: 1,
            nodes: vec![1, 2],
            pts: vec![(0.0, 0.0), (100.0, 0.0)],
            tags: one,
        };
        let b = Way {
            id: 2,
            nodes: vec![2, 3],
            pts: vec![(100.0, 0.0), (200.0, 0.0)],
            tags: two,
        };
        let g = graph(&[&a, &b], true, &SPECS[0]);
        assert_eq!(g.edges.len(), 3);
        let first = g.edges.iter().filter(|e| e.seg == 0).count();
        assert_eq!(first, 1);
    }
}
