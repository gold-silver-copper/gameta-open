//! Midtown Manhattan from OpenStreetMap (ODbL, via the Overpass API):
//! every building extruded to its mapped height, and the street network.
//! The engine's shared `manhattan.json`.
//!
//! Local frame: one unit is 100 m, x east, z south, y up, origin at
//! [`ORIGIN`] (the Empire State Building).

use bytemuck::{Pod, Zeroable};

pub const ORIGIN: (f64, f64) = (40.7484, -73.9857);
const BBOX: &str = "40.735,-74.005,40.765,-73.965";
const UNIT_M: f64 = 100.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CityVertex {
    /// Position (units) and kind: 0 wall, 1 roof, 2 ground.
    pub pos: [f32; 4],
    /// Normal and a per-building random seed.
    pub normal: [f32; 4],
    /// Metres along the wall, metres up, building height (m), unused.
    pub uv: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct RoadVertex {
    /// Position (units) and metres along the road.
    pub pos: [f32; 4],
    /// Road class 0..3 (residential .. motorway), random seed, unused.
    pub info: [f32; 4],
}

#[derive(Default)]
pub struct City {
    pub mesh: Vec<CityVertex>,
    pub roads: Vec<RoadVertex>,
    pub buildings: usize,
    pub tallest_m: f32,
}

fn hash(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// (east, north) metres from the origin.
fn local(lat: f64, lon: f64) -> (f64, f64) {
    let (lat0, lon0) = ORIGIN;
    let e = (lon - lon0) * lat0.to_radians().cos() * 111_320.0;
    let n = (lat - lat0) * 110_540.0;
    (e, n)
}

fn parse_height(tags: &serde_json::Value) -> f64 {
    let num = |k: &str| -> Option<f64> {
        let s = tags.get(k)?.as_str()?;
        let digits: String = s
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let v: f64 = digits.parse().ok()?;
        Some(if s.contains('\'') || s.contains("ft") { v * 0.3048 } else { v })
    };
    num("height")
        .or_else(|| num("building:levels").map(|l| l * 3.6 + 2.0))
        .unwrap_or(14.0)
        .clamp(3.0, 600.0)
}

fn area2(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p.get(i), p.get((i + 1) % n));
            match (a, b) {
                (Some(a), Some(b)) => a.0 * b.1 - b.0 * a.1,
                _ => 0.0,
            }
        })
        .sum()
}

fn cross(o: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn inside(p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
}

/// Ear clipping for a counter-clockwise simple polygon; falls back to a
/// fan if the polygon is not simple.
fn triangulate(p: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut tris = Vec::new();
    let at = |i: usize| p.get(i).copied().unwrap_or((0.0, 0.0));
    let mut guard = 0;
    while idx.len() > 3 && guard < p.len() * p.len() + 8 {
        guard += 1;
        let n = idx.len();
        let mut clipped = false;
        for i in 0..n {
            let (ia, ib, ic) = (
                idx.get((i + n - 1) % n).copied().unwrap_or(0),
                idx.get(i).copied().unwrap_or(0),
                idx.get((i + 1) % n).copied().unwrap_or(0),
            );
            let (a, b, c) = (at(ia), at(ib), at(ic));
            if cross(a, b, c) <= 1e-9 {
                continue;
            }
            let blocked = idx
                .iter()
                .any(|&j| j != ia && j != ib && j != ic && inside(at(j), a, b, c));
            if !blocked {
                tris.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        if let [a, b, c] = idx.as_slice() {
            tris.push([*a, *b, *c]);
        }
    } else if idx.len() > 3 {
        for w in 1..idx.len() - 1 {
            if let (Some(&a), Some(&b), Some(&c)) = (idx.first(), idx.get(w), idx.get(w + 1)) {
                tris.push([a, b, c]);
            }
        }
    }
    tris
}

fn road_class(kind: &str) -> f32 {
    match kind {
        "motorway" | "trunk" => 3.0,
        "primary" => 2.0,
        "secondary" | "tertiary" => 1.0,
        _ => 0.0,
    }
}

/// The OpenStreetMap extract, from the engine's shared data (downloaded
/// once, about a minute).
fn fetch() -> Result<std::sync::Arc<Vec<u8>>, String> {
    let query = format!(
        "[out:json][timeout:240];(way[\"building\"]({BBOX});\
         way[\"highway\"~\"^(motorway|trunk|primary|secondary|tertiary|residential)$\"]({BBOX}););out tags geom;"
    );
    engine::assets::overpass("manhattan.json", &query)
}

/// Loads the city; on failure an empty one (the scene then shows no
/// buildings) and a message.
pub fn load() -> City {
    match build() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("city: {e}; the city scene will be empty");
            City::default()
        }
    }
}

fn build() -> Result<City, String> {
    let json: serde_json::Value = serde_json::from_slice(&fetch()?).map_err(|e| format!("overpass json: {e}"))?;
    let elements = json.get("elements").and_then(|e| e.as_array()).ok_or("overpass: no elements")?;
    let mut city = City::default();
    let unit = |v: f64| (v / UNIT_M) as f32;
    for el in elements {
        let tags = el.get("tags").cloned().unwrap_or(serde_json::Value::Null);
        let id = el.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let pts: Vec<(f64, f64)> = el
            .get("geometry")
            .and_then(|g| g.as_array())
            .map(|g| {
                g.iter()
                    .filter_map(|p| Some(local(p.get("lat")?.as_f64()?, p.get("lon")?.as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        if pts.len() < 2 {
            continue;
        }
        if let Some(kind) = tags.get("highway").and_then(|v| v.as_str()) {
            let class = road_class(kind);
            let seed = hash(id);
            let mut dist = 0.0;
            for w in pts.windows(2) {
                if let [a, b] = w {
                    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                    for (p, d) in [(a, dist), (b, dist + len)] {
                        city.roads.push(RoadVertex {
                            pos: [unit(p.0), 0.03, -unit(p.1), d as f32],
                            info: [class, seed, 0.0, 0.0],
                        });
                    }
                    dist += len;
                }
            }
            continue;
        }
        if tags.get("building").is_none() || pts.len() < 4 {
            continue;
        }
        let mut ring = pts;
        if ring.first() == ring.last() {
            ring.pop();
        }
        if area2(&ring) < 0.0 {
            ring.reverse();
        }
        if ring.len() < 3 || area2(&ring).abs() < 4.0 {
            continue;
        }
        let h = parse_height(&tags);
        let seed = hash(id);
        city.tallest_m = city.tallest_m.max(h as f32);
        city.buildings += 1;
        // Walls.
        let n = ring.len();
        let mut along = 0.0;
        for i in 0..n {
            let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % n)) else {
                continue;
            };
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 {
                continue;
            }
            // Outward for a counter-clockwise (east, north) ring; z is south.
            let nrm = [(dy / len) as f32, 0.0, (dx / len) as f32];
            let corner = |p: (f64, f64), up: f64, u: f64| CityVertex {
                pos: [unit(p.0), unit(up), -unit(p.1), 0.0],
                normal: [nrm[0], nrm[1], nrm[2], seed],
                uv: [u as f32, up as f32, h as f32, 0.0],
            };
            let (a0, b0, a1, b1) = (
                corner(a, 0.0, along),
                corner(b, 0.0, along + len),
                corner(a, h, along),
                corner(b, h, along + len),
            );
            city.mesh.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
            along += len;
        }
        // Roof.
        for t in triangulate(&ring) {
            for i in t {
                let p = ring.get(i).copied().unwrap_or((0.0, 0.0));
                city.mesh.push(CityVertex {
                    pos: [unit(p.0), unit(h), -unit(p.1), 1.0],
                    normal: [0.0, 1.0, 0.0, seed],
                    uv: [p.0 as f32, p.1 as f32, h as f32, 0.0],
                });
            }
        }
    }
    // Ground.
    let g = 40.0;
    let ground = |x: f32, z: f32| CityVertex {
        pos: [x, 0.0, z, 2.0],
        normal: [0.0, 1.0, 0.0, 0.0],
        uv: [x * 100.0, -z * 100.0, 0.0, 0.0],
    };
    city.mesh.extend_from_slice(&[
        ground(-g, -g),
        ground(g, -g),
        ground(g, g),
        ground(-g, -g),
        ground(g, g),
        ground(-g, g),
    ]);
    eprintln!(
        "city: {} buildings (tallest {:.0} m), {} road segments",
        city.buildings,
        city.tallest_m,
        city.roads.len() / 2
    );
    Ok(city)
}
