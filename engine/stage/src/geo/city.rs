//! A city in 3D from OpenStreetMap (ODbL): every building round a point
//! extruded to its mapped height (or its storeys, or a default), standing
//! on the ground's Terrarium elevation, as a [`Model`] mesh in metres
//! east, up and north of the point, its windows lit at night. Downloaded
//! once through Overpass.
//! Shown close up only (an only-3D layer).

use super::GeoGpu;
use super::model::{Mesh, Model, Pose, Vertex};
use crate::gfx::Gpu;
use glam::DVec3;

/// A footprint in metres (east, north) from the centre.
type P = (f64, f64);

/// The buildings within `radius_m` of (lat, lon) as a model posed there.
pub fn city(gpu: &Gpu, geo: &GeoGpu, lat: f64, lon: f64, radius_m: f64) -> Result<Model, String> {
    let verts = buildings(lat, lon, radius_m)?;
    let mut m = Model::new(gpu, geo, &verts);
    m.windows = 1.0;
    m.pose = Some(Pose {
        lat,
        lon,
        ..Pose::default()
    });
    Ok(m)
}

/// The mesh of the buildings within `radius_m` of (lat, lon).
pub fn buildings(lat: f64, lon: f64, radius_m: f64) -> Result<Vec<Vertex>, String> {
    let query = format!(
        "[out:json][timeout:120];way[\"building\"](around:{radius_m:.0},{lat:.5},{lon:.5});out tags geom;"
    );
    let name = format!("city_{lat:.3}_{lon:.3}_{radius_m:.0}.json");
    let bytes = crate::assets::overpass(&name, &query)?;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("{name}: {e}"))?;
    let elements = json
        .get("elements")
        .and_then(|e| e.as_array())
        .ok_or(format!("{name}: no elements"))?;
    let ground = Ground::new(lat, lon, radius_m)?;
    let k = std::f64::consts::PI / 180.0 * super::proj::EARTH_M;
    let local = |la: f64, lo: f64| ((lo - lon) * k * lat.to_radians().cos(), (la - lat) * k);
    let mut mesh = Mesh(Vec::new());
    for el in elements {
        let Some(geom) = el.get("geometry").and_then(|g| g.as_array()) else {
            continue;
        };
        let mut ring: Vec<P> = geom
            .iter()
            .filter_map(|p| Some(local(p.get("lat")?.as_f64()?, p.get("lon")?.as_f64()?)))
            .collect();
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        if ring.len() < 3 {
            continue;
        }
        let tags = el.get("tags");
        let tag = |k: &str| tags.and_then(|t| t.get(k)).and_then(|v| v.as_str());
        let num =
            |k: &str| tag(k).and_then(|v| v.trim_end_matches(" m").trim().parse::<f64>().ok());
        let height = num("height")
            .or_else(|| num("building:levels").map(|l| l * 3.2 + 1.0))
            .unwrap_or(9.0)
            .clamp(3.0, 400.0);
        let (cx, cy) = ring.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let n = ring.len() as f64;
        let base = ground.at(cx / n, cy / n) - 2.0;
        let seed = el.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        extrude(
            &mut mesh,
            &ring,
            base,
            base + 2.0 + height,
            colour(seed, height),
        );
    }
    Ok(mesh.0)
}

/// A building's colour: concrete, stone and stucco greys and creams, the
/// tall ones glassier.
fn colour(seed: u64, height: f64) -> [f32; 3] {
    let h = (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32 / 16_777_216.0;
    let warm = [0.62 + 0.15 * h, 0.58 + 0.12 * h, 0.5 + 0.08 * h];
    let glass = [0.32 + 0.1 * h, 0.4 + 0.1 * h, 0.48 + 0.08 * h];
    let t = ((height - 30.0) / 60.0).clamp(0.0, 1.0) as f32;
    [0, 1, 2].map(|i| {
        warm.get(i).copied().unwrap_or(0.5) * (1.0 - t) + glass.get(i).copied().unwrap_or(0.4) * t
    })
}

/// Walls and a flat roof over `ring` (counter-clockwise or not) from
/// `bottom` to `top` metres.
pub fn extrude(mesh: &mut Mesh, ring: &[P], bottom: f64, top: f64, colour: [f32; 3]) {
    let ccw = area2(ring) > 0.0;
    let v = |p: P, z: f64| DVec3::new(p.0, z, p.1);
    for i in 0..ring.len() {
        let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % ring.len())) else {
            continue;
        };
        let (a, b) = if ccw { (a, b) } else { (b, a) };
        // Outward: in the model's frame (right = east, forward = north) a
        // counter-clockwise ring's edge has the outside on its right.
        mesh.quad(v(a, bottom), v(a, top), v(b, top), v(b, bottom), colour);
    }
    let roof = colour.map(|c| c * 0.85);
    for [i, j, k] in triangulate(ring) {
        let (Some(&a), Some(&b), Some(&c)) = (ring.get(i), ring.get(j), ring.get(k)) else {
            continue;
        };
        let (b, c) = if ccw { (c, b) } else { (b, c) };
        mesh.tri(v(a, top), v(b, top), v(c, top), roof);
    }
}

/// Twice the signed area (counter-clockwise > 0).
pub fn area2(p: &[P]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (
                p.get(i).copied().unwrap_or_default(),
                p.get((i + 1) % p.len()).copied().unwrap_or_default(),
            );
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// Ear clipping: triangles of a simple polygon, by index.
pub fn triangulate(p: &[P]) -> Vec<[usize; 3]> {
    let sign = if area2(p) >= 0.0 { 1.0 } else { -1.0 };
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::with_capacity(p.len().saturating_sub(2));
    let at = |i: usize| p.get(i).copied().unwrap_or_default();
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut guard = 0;
    while idx.len() > 3 && guard < p.len() * p.len() {
        guard += 1;
        let n = idx.len();
        let ear = (0..n).find(|&k| {
            let (i0, i1, i2) = (idx.get((k + n - 1) % n), idx.get(k), idx.get((k + 1) % n));
            let (Some(&i0), Some(&i1), Some(&i2)) = (i0, i1, i2) else {
                return false;
            };
            let (a, b, c) = (at(i0), at(i1), at(i2));
            if cross(a, b, c) * sign <= 1e-12 {
                return false;
            }
            !idx.iter().any(|&j| {
                if j == i0 || j == i1 || j == i2 {
                    return false;
                }
                let q = at(j);
                // On an edge counts as inside (a notch's corner on the cut).
                q != a
                    && q != b
                    && q != c
                    && cross(a, b, q) * sign >= 0.0
                    && cross(b, c, q) * sign >= 0.0
                    && cross(c, a, q) * sign >= 0.0
            })
        });
        // A degenerate ring: cut where it stands.
        let k = ear.unwrap_or(0);
        let (Some(&i0), Some(&i1), Some(&i2)) =
            (idx.get((k + n - 1) % n), idx.get(k), idx.get((k + 1) % n))
        else {
            break;
        };
        out.push([i0, i1, i2]);
        idx.remove(k);
    }
    if let [a, b, c] = idx[..] {
        out.push([a, b, c]);
    }
    out
}

/// The ground's elevation round the centre (Terrarium, about 10 m a texel).
pub struct Ground {
    heights: Vec<f32>,
    size: usize,
    /// The mosaic's top-left in tiles, the zoom, the centre.
    x0: f64,
    y0: f64,
    zoom: u32,
    lat: f64,
    lon: f64,
}

impl Ground {
    pub fn new(lat: f64, lon: f64, radius_m: f64) -> Result<Ground, String> {
        let zoom = 14;
        let tile_m = std::f64::consts::TAU
            * super::proj::EARTH_M
            * lat.to_radians().cos().max(1e-6)
            / f64::from(1u32 << zoom);
        let span = ((2.0 * radius_m / tile_m).ceil() as u32 + 1).clamp(2, 8);
        let (mx, my) = super::tiles::merc(lat, lon, zoom);
        let (x0, y0) = (
            (mx - f64::from(span) / 2.0).floor().max(0.0),
            (my - f64::from(span) / 2.0).floor().max(0.0),
        );
        let heights = crate::assets::elevation(zoom, x0 as u32, y0 as u32, span, span)?;
        Ok(Ground {
            heights,
            size: span as usize * 256,
            x0,
            y0,
            zoom,
            lat,
            lon,
        })
    }

    /// Metres above sea level at (east, north) metres from the centre.
    pub fn at(&self, east: f64, north: f64) -> f64 {
        let k = 180.0 / std::f64::consts::PI / super::proj::EARTH_M;
        let (lat, lon) = (
            self.lat + north * k,
            self.lon + east * k / self.lat.to_radians().cos().max(1e-6),
        );
        let (mx, my) = super::tiles::merc(lat, lon, self.zoom);
        let (px, py) = ((mx - self.x0) * 256.0 - 0.5, (my - self.y0) * 256.0 - 0.5);
        f64::from(crate::data::bilinear(
            &self.heights,
            self.size,
            self.size,
            px as f32,
            py as f32,
        ))
        .max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_triangulate() {
        // An L, both ways round.
        let l = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        for ring in [l.to_vec(), l.iter().rev().copied().collect::<Vec<_>>()] {
            let t = triangulate(&ring);
            assert_eq!(t.len(), 4);
            let area: f64 = t
                .iter()
                .map(|[a, b, c]| area2(&[ring[*a], ring[*b], ring[*c]]).abs() / 2.0)
                .sum();
            assert!((area - 3.0).abs() < 1e-9, "{area}");
        }
    }

    /// Walls face out and roofs up.
    #[test]
    fn buildings_face_out() {
        let mut m = Mesh(Vec::new());
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        extrude(&mut m, &square, 0.0, 20.0, [0.5; 3]);
        for tri in m.0.chunks(3) {
            let Some(v) = tri.first() else { continue };
            let c = tri.iter().fold([0.0f32; 3], |s, v| {
                [
                    s[0] + v.pos[0] / 3.0,
                    s[1] + v.pos[1] / 3.0,
                    s[2] + v.pos[2] / 3.0,
                ]
            });
            let out = [c[0] - 5.0, 0.0, c[2] - 5.0];
            let dot = v.normal[0] * out[0] + v.normal[2] * out[2];
            assert!(dot > 0.0 || v.normal[1] > 0.99, "{:?} at {c:?}", v.normal);
        }
    }
}
