//! The data made into the world the pictures show: the cables as segments
//! on the globe, MAREA draped on the seafloor off Bilbao, the packet's
//! route, the stations, the people, the data centres and the satellites,
//! and the numbers the HUD reads out (each counted from the data).

use crate::data::{self, Cable, Elements, Landing, Place, Seafloor, haversine_km};
use crate::gfx::Seg;
use crate::route::{self, Route};
use glam::DVec3;

/// How far above the surface the cables are drawn (Earth radii).
pub const LIFT: f64 = 1.0008;

pub fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(engine::world::Geodetic::new(lat, lon, 0.0).to_globe())
}

/// A polyline with distances (km) along it, to find a point at any
/// distance.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub pts: Vec<(f64, DVec3)>,
}

impl Path {
    pub fn len(&self) -> f64 {
        self.pts.last().map_or(0.0, |p| p.0)
    }
    /// The point `s` km along (clamped), and the direction there.
    pub fn at(&self, s: f64) -> (DVec3, DVec3) {
        let i = self.pts.partition_point(|p| p.0 < s).clamp(1, self.pts.len().saturating_sub(1).max(1));
        let (Some(a), Some(b)) = (self.pts.get(i - 1), self.pts.get(i)) else {
            return (DVec3::Z, DVec3::X);
        };
        let u = ((s - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
        (a.1.lerp(b.1, u), (b.1 - a.1).normalize_or(DVec3::X))
    }
}

/// MAREA on the seafloor: its path in the seafloor's local space (metres;
/// distances km from the shore) and the depth under it.
pub struct FloorCable {
    pub path: Path,
    pub segs: Vec<Seg>,
    /// Where it first passes 30 m of water (nearer the shore Terrarium is
    /// too coarse to trust), 200 m (the shelf break), and 4,000 m (km
    /// from the shore).
    pub start_km: f64,
    pub shelf_km: f64,
    pub deep_km: f64,
}

pub struct World {
    pub cables: Vec<Cable>,
    pub segs: Vec<Seg>,
    pub landings: Vec<Landing>,
    /// The year each station got its first cable (0 unknown).
    pub landing_year: Vec<f32>,
    pub places: Vec<Place>,
    pub data_centres: Vec<(f64, f64)>,
    pub sats: Vec<Elements>,
    /// The moment the sky is shown at: the newest element set's epoch, to
    /// the hour (Julian date).
    pub jd0: f64,
    pub floor: Seafloor,
    pub floor_cable: FloorCable,
    pub route: Route,
    pub route_path: Path,
    pub route_segs: Vec<Seg>,
    /// For each km band of the route, which cable carries it.
    pub route_cable_at: Vec<(f64, Option<usize>)>,
    pub marea: Option<usize>,
    /// Cables in service each year: (year, count, km).
    pub by_year: Vec<(f32, usize, f64)>,
    /// Cables crossing Egypt between the Mediterranean and the Red Sea.
    pub egypt: usize,
    /// Data centres within 30 km of Ashburn, Virginia.
    pub ashburn: usize,
    /// Each cable's ends' longitudes and the places' share near them, for
    /// the day's load: (cable, longitude, weight).
    pub cable_ends: Vec<Vec<(f64, f64)>>,
    /// The whole world's modelled load (share of the peak), every quarter
    /// hour of a UTC day.
    pub global: Vec<f64>,
}

pub const ASHBURN: (f64, f64) = (39.044, -77.487);
pub const THIS_YEAR: f32 = 2026.0;

fn cable_segs(cables: &[Cable]) -> Vec<Seg> {
    let mut out = Vec::new();
    for (ci, c) in cables.iter().enumerate() {
        let year = if c.year > 0.0 { c.year } else { 0.0 };
        for line in &c.lines {
            let mut s = 0.0;
            // Densify long straight stretches so they follow the sphere.
            let mut pts: Vec<(f64, f64)> = Vec::new();
            for w in line.windows(2) {
                if let [a, b] = w {
                    let d = haversine_km(*a, *b);
                    let n = (d / 150.0).ceil().max(1.0) as usize;
                    let (va, vb) = (dir(a.0, a.1), dir(b.0, b.1));
                    for k in 0..n {
                        let v = va.lerp(vb, k as f64 / n as f64).normalize_or(va);
                        let lat = v.y.clamp(-1.0, 1.0).asin().to_degrees();
                        let lon = v.x.atan2(v.z).to_degrees();
                        pts.push((lat, lon));
                    }
                }
            }
            pts.extend(line.last().copied());
            for w in pts.windows(2) {
                if let [a, b] = w {
                    let d = haversine_km(*a, *b);
                    let (pa, pb) = (dir(a.0, a.1) * LIFT, dir(b.0, b.1) * LIFT);
                    out.push(Seg {
                        a: [pa.x as f32, pa.y as f32, pa.z as f32, s as f32],
                        b: [pb.x as f32, pb.y as f32, pb.z as f32, (s + d) as f32],
                        c: [year, ci as f32, 0.0, 0.0],
                    });
                    s += d;
                }
            }
        }
    }
    out
}

type RouteGeom = (Path, Vec<Seg>, Vec<(f64, Option<usize>)>);

fn route_geometry(route: &Route) -> RouteGeom {
    let mut path = Path::default();
    let mut segs = Vec::new();
    let mut bands = Vec::new();
    let mut s = 0.0;
    for leg in &route.legs {
        let land = leg.cable.is_none();
        // Land legs are drawn on the great circle but counted with the detour.
        let k = if land { route::LAND_DETOUR } else { 1.0 };
        bands.push((s, leg.cable));
        for w in leg.points.windows(2) {
            if let [a, b] = w {
                let d = haversine_km(*a, *b);
                let n = (d / 100.0).ceil().max(1.0) as usize;
                let (va, vb) = (dir(a.0, a.1), dir(b.0, b.1));
                for j in 0..n {
                    let pa = va.lerp(vb, j as f64 / n as f64).normalize_or(va) * (LIFT + 0.0005);
                    let pb = va.lerp(vb, (j + 1) as f64 / n as f64).normalize_or(vb) * (LIFT + 0.0005);
                    let step = d * k / n as f64;
                    if path.pts.is_empty() {
                        path.pts.push((s, pa));
                    }
                    segs.push(Seg {
                        a: [pa.x as f32, pa.y as f32, pa.z as f32, s as f32],
                        b: [pb.x as f32, pb.y as f32, pb.z as f32, (s + step) as f32],
                        c: [0.0, 0.0, if land { 1.0 } else { 0.0 }, 0.0],
                    });
                    s += step;
                    path.pts.push((s, pb));
                }
            }
        }
    }
    (path, segs, bands)
}

/// MAREA from the shore near Bilbao out across the seafloor block.
fn floor_cable(floor: &Seafloor, marea: Option<&Cable>) -> FloorCable {
    let line: Vec<(f64, f64)> = marea
        .and_then(|c| c.lines.iter().max_by_key(|l| l.len()).cloned())
        .unwrap_or_else(|| vec![(43.27, -2.95), (44.69, -4.5)]);
    // From the Bilbao end.
    let mut line = line;
    if line.first().is_some_and(|p| p.1 < -10.0) {
        line.reverse();
    }
    let mut local: Vec<(f64, f64)> = Vec::new();
    for w in line.windows(2) {
        if let [a, b] = w {
            let (pa, pb) = (floor.local(a.0, a.1), floor.local(b.0, b.1));
            let d = ((pb.0 - pa.0).powi(2) + (pb.1 - pa.1).powi(2)).sqrt();
            let n = (d / 40.0).ceil().max(1.0) as usize;
            for k in 0..n {
                let u = k as f64 / n as f64;
                local.push((pa.0 + (pb.0 - pa.0) * u, pa.1 + (pb.1 - pa.1) * u));
            }
        }
    }
    let half = (floor.extent_m[0] * 0.5 - 500.0, floor.extent_m[1] * 0.5 - 500.0);
    let inside = |p: &(f64, f64)| p.0.abs() < half.0 && p.1.abs() < half.1;
    // The shore: the first point under 3 m of water.
    let shore = local.iter().position(|p| inside(p) && floor.height(p.0, p.1) < -3.0).unwrap_or(0);
    let mut path = Path::default();
    let mut segs = Vec::new();
    let mut s = 0.0;
    let mut deep_km = 0.0;
    let mut shelf_km = 0.0;
    let mut start_km = 0.0;
    let mut prev: Option<DVec3> = None;
    for p in local.iter().skip(shore).take_while(|p| inside(p)) {
        let h = f64::from(floor.height(p.0, p.1));
        // Its centre just above the data's floor: the sediment round it
        // (floor.wgsl) buries it in places.
        let v = DVec3::new(p.0, h + 0.02, p.1);
        if let Some(q) = prev {
            let d = (v - q).length() / 1000.0;
            segs.push(Seg {
                a: [q.x as f32, q.y as f32, q.z as f32, s as f32],
                b: [v.x as f32, v.y as f32, v.z as f32, (s + d) as f32],
                c: [0.0, 0.0, 0.0, 0.0],
            });
            s += d;
        }
        if start_km == 0.0 && h < -30.0 {
            start_km = s;
        }
        if shelf_km == 0.0 && h < -200.0 {
            shelf_km = s;
        }
        if deep_km == 0.0 && h < -4000.0 {
            deep_km = s;
        }
        path.pts.push((s, v));
        prev = Some(v);
    }
    if deep_km == 0.0 {
        deep_km = s * 0.7;
    }
    FloorCable {
        path,
        segs,
        start_km,
        shelf_km,
        deep_km,
    }
}

impl World {
    pub fn new(
        cables: Vec<Cable>,
        landings: Vec<Landing>,
        places: Vec<Place>,
        data_centres: Vec<(f64, f64)>,
        sats: Vec<Elements>,
        floor: Seafloor,
    ) -> World {
        let segs = cable_segs(&cables);
        let marea = cables.iter().position(|c| c.id == "marea");
        let floor_cable = floor_cable(&floor, marea.and_then(|i| cables.get(i)));
        let route = route::shortest(&cables, &landings, THIS_YEAR, route::LONDON, route::SYDNEY).unwrap_or_default();
        let (route_path, route_segs, route_cable_at) = route_geometry(&route);
        // Years.
        let mut by_year = Vec::new();
        let lengths: Vec<f64> = cables.iter().map(|c| if c.length_km > 0.0 { c.length_km } else { c.route_km() }).collect();
        for y in 1985..=THIS_YEAR as i32 {
            let y = y as f32;
            let live: Vec<usize> = (0..cables.len()).filter(|&i| cables.get(i).is_some_and(|c| c.year > 0.0 && c.year <= y && !c.planned)).collect();
            by_year.push((y, live.len(), live.iter().map(|&i| lengths.get(i).copied().unwrap_or(0.0)).sum()));
        }
        // Each station's first cable: the earliest whose route ends near it.
        let ends: Vec<(f64, f64, f32)> = cables
            .iter()
            .filter(|c| c.year > 0.0)
            .flat_map(|c| c.lines.iter().flat_map(move |l| [l.first(), l.last()].into_iter().flatten().map(move |p| (p.0, p.1, c.year))))
            .collect();
        let landing_year = landings
            .iter()
            .map(|l| {
                ends.iter()
                    .filter(|e| (e.0 - l.lat).abs() < 0.5 && (e.1 - l.lon).abs() < 0.7 && haversine_km((e.0, e.1), (l.lat, l.lon)) < 30.0)
                    .map(|e| e.2)
                    .fold(0.0f32, |m, y| if m == 0.0 { y } else { m.min(y) })
            })
            .collect();
        let egypt = cables
            .iter()
            .filter(|c| !c.planned && c.lines.iter().flatten().any(|p| (28.0..31.4).contains(&p.0) && (31.8..34.5).contains(&p.1)))
            .count();
        let ashburn = data_centres.iter().filter(|p| haversine_km(**p, ASHBURN) < 30.0).count();
        // The day's load: the people within 1500 km of each end, by longitude.
        let big: Vec<&Place> = places.iter().filter(|p| p.pop > 300_000.0).collect();
        let cable_ends = cables
            .iter()
            .map(|c| {
                let mut v: Vec<(f64, f64)> = Vec::new();
                for l in &c.lines {
                    for p in [l.first(), l.last()].into_iter().flatten() {
                        let w: f64 = big.iter().filter(|q| haversine_km((q.lat, q.lon), *p) < 1500.0).map(|q| q.pop).sum();
                        v.push((p.1, w));
                    }
                }
                v
            })
            .collect();
        let people: f64 = places.iter().map(|p| p.pop).sum::<f64>().max(1.0);
        let global = (0..96)
            .map(|k| {
                let utc = f64::from(k) / 4.0;
                places.iter().map(|p| p.pop * load(local_hour(utc, p.lon))).sum::<f64>() / people
            })
            .collect();
        let jd0 = sats.iter().map(|s| s.epoch).fold(0.0, f64::max);
        let jd0 = if jd0 > 0.0 { (jd0 * 24.0).floor() / 24.0 } else { data::julian("2026-11-14T00:00:00").unwrap_or(2_461_358.5) };
        World {
            cables,
            segs,
            landings,
            landing_year,
            places,
            data_centres,
            sats,
            jd0,
            floor,
            floor_cable,
            route,
            route_path,
            route_segs,
            route_cable_at,
            marea,
            by_year,
            egypt,
            ashburn,
            cable_ends,
            global,
        }
    }

    /// The world's modelled load at `utc` hours.
    pub fn global_at(&self, utc: f64) -> f64 {
        let x = utc.rem_euclid(24.0) * 4.0;
        let i = x.floor() as usize;
        let a = self.global.get(i % 96).copied().unwrap_or(0.5);
        let b = self.global.get((i + 1) % 96).copied().unwrap_or(0.5);
        a + (b - a) * (x - x.floor())
    }

    /// The cable carrying the route at `s` km.
    pub fn route_cable(&self, s: f64) -> Option<&Cable> {
        let i = self.route_cable_at.partition_point(|b| b.0 <= s).saturating_sub(1);
        self.route_cable_at.get(i).and_then(|b| b.1).and_then(|c| self.cables.get(c))
    }

    /// Cables in service in `year`: (count, km).
    pub fn in_service(&self, year: f64) -> (usize, f64) {
        let y = year.floor() as f32;
        self.by_year.iter().rev().find(|b| b.0 <= y).map_or((0, 0.0), |b| (b.1, b.2))
    }
}

/// The day's traffic, as a share of the evening peak, by local hour: the
/// shape of a typical internet exchange's day (a model: low before dawn,
/// climbing through the day, highest in the evening).
pub const DAY_CURVE: [f64; 24] = [
    0.62, 0.50, 0.42, 0.36, 0.33, 0.33, 0.37, 0.45, 0.55, 0.62, 0.67, 0.70, 0.72, 0.73, 0.74, 0.76, 0.79, 0.83, 0.88, 0.94, 0.99, 1.0, 0.93, 0.78,
];

/// The model's load at local solar hour `h` (0..24, wrapping).
pub fn load(h: f64) -> f64 {
    let h = h.rem_euclid(24.0);
    let i = h.floor() as usize;
    let u = h - h.floor();
    let a = DAY_CURVE.get(i % 24).copied().unwrap_or(0.5);
    let b = DAY_CURVE.get((i + 1) % 24).copied().unwrap_or(0.5);
    a + (b - a) * u
}

/// Local solar hour at longitude `lon` when it is `utc` hours in Greenwich.
pub fn local_hour(utc: f64, lon: f64) -> f64 {
    (utc + lon / 15.0).rem_euclid(24.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_peaks_in_the_evening() {
        let peak = (0..24).max_by(|a, b| load(f64::from(*a)).total_cmp(&load(f64::from(*b)))).unwrap_or(0);
        assert_eq!(peak, 21);
        assert!(load(4.5) < 0.4);
        assert!((local_hour(12.0, 150.0) - 22.0).abs() < 1e-9);
        assert!((load(23.99) - load(0.0)).abs() < 0.2);
    }

    #[test]
    fn paths_find_points_along_them() {
        let p = Path {
            pts: vec![(0.0, DVec3::ZERO), (10.0, DVec3::X * 10.0)],
        };
        assert!((p.at(5.0).0.x - 5.0).abs() < 1e-9);
        assert!((p.at(50.0).0.x - 10.0).abs() < 1e-9);
        assert_eq!(p.len(), 10.0);
    }
}

