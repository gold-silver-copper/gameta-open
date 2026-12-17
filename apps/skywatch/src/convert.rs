//! The feeds' data as the engine's layer inputs: aircraft as points
//! coloured by altitude, cloud pictures as cover grids, GFS fields as wind
//! and pressure grids, radar tiles as reflectivity, and the rest as points,
//! pulses and lines.

use engine::geo::lines::Line;
use engine::geo::points::{self, Point, Pulse, Shape};
use engine::geo::surface::Grid;
use skyfeeds::geo::LatLon;
use skyfeeds::imagery::Rgba;
use skyfeeds::traffic::Track;

/// The altitude legend: metres and sRGB colour.
pub const ALT_STOPS: [(f64, u32); 7] = [
    (0.0, 0xff5a3c),
    (1000.0, 0xff9a2e),
    (3000.0, 0xffd84a),
    (6000.0, 0x6ee06a),
    (9000.0, 0x3fd6e0),
    (11000.0, 0x6a8cff),
    (13000.0, 0xc77dff),
];
pub const GROUND: u32 = 0x9aa0a8;
pub const EMERGENCY: u32 = 0xff2020;
pub const MILITARY: u32 = 0xc8d850;

/// sRGB `0xRRGGBB` to linear (the scene is linear HDR).
pub fn lin(rgb: u32, a: f32) -> [f32; 4] {
    crate::ui::srgb(crate::ui::hex(rgb, a))
}

/// The altitude's colour, sRGB.
pub fn alt_rgb(alt_m: f64, on_ground: bool) -> u32 {
    if on_ground {
        return GROUND;
    }
    let mut prev = ALT_STOPS[0];
    for s in ALT_STOPS {
        if alt_m <= s.0 {
            let k = ((alt_m - prev.0) / (s.0 - prev.0).max(1.0)).clamp(0.0, 1.0);
            return mix_rgb(prev.1, s.1, k);
        }
        prev = s;
    }
    prev.1
}

fn mix_rgb(a: u32, b: u32, k: f64) -> u32 {
    let ch = |c: u32, s: u32| f64::from((c >> s) & 0xff);
    let m = |s: u32| ((ch(a, s) + (ch(b, s) - ch(a, s)) * k).round() as u32).min(255) << s;
    m(16) | m(8) | m(0)
}

/// An airport as the app names it everywhere: its IATA code ("SAN"), the
/// ICAO code ("KSAN") where it has none (the airport board's title gives
/// both once).
pub fn code(p: &skyfeeds::lookup::Place) -> String {
    p.iata.clone().unwrap_or_else(|| p.icao.clone())
}

pub fn is_emergency(t: &Track) -> bool {
    t.now.emergency.is_some() || matches!(t.now.squawk.as_deref(), Some("7500" | "7600" | "7700"))
}

pub fn is_helicopter(t: &Track) -> bool {
    t.now.category.as_deref() == Some("A7")
}

/// One aircraft as a point at its fix `fix` (drawn at app time `t`,
/// flown on by the GPU at `speed_k` times its speed).
#[allow(clippy::too_many_arguments)]
pub fn aircraft_point(
    tr: &Track,
    pos: LatLon,
    alt: f64,
    heading: f64,
    t: f32,
    speed_k: f64,
    selected: bool,
    stale: bool,
) -> Point {
    let a = &tr.now;
    let emergency = is_emergency(tr);
    let rgb = if emergency {
        EMERGENCY
    } else {
        alt_rgb(alt, a.on_ground)
    };
    // Not heard from for a while: greyed and faint, where it would be.
    let (rgb, alpha) = if stale && !selected {
        (mix_rgb(rgb, 0x8a909a, 0.6), 0.4)
    } else if a.on_ground {
        (rgb, 0.7)
    } else {
        (rgb, 0.95)
    };
    let shape = if is_helicopter(tr) {
        Shape::Diamond
    } else {
        Shape::Aircraft
    };
    let size = if selected {
        11.0
    } else if a.on_ground {
        4.5
    } else {
        7.0
    };
    let speed = if a.on_ground {
        0.0
    } else {
        a.speed.unwrap_or(0.0) * speed_k
    };
    let mut p = Point::new(
        pos.lat as f32,
        pos.lon as f32,
        alt as f32,
        heading as f32,
        speed as f32,
        t,
        shape,
        size,
        lin(rgb, alpha),
    );
    p.set_flag(points::SELECTED, selected);
    if a.on_ground {
        p.set_flag(points::NO_TAIL, true);
    }
    p
}

/// A cloud picture as cover 0..1, `w` x `w / 2`: infrared by how cold
/// (bright) it is, true colour by how white.
pub fn cloud_cover(img: &Rgba, w: u32, infrared: bool) -> Grid {
    let h = w / 2;
    let mut values = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let sy = ((f64::from(y) + 0.5) / f64::from(h) * f64::from(img.height)) as u32;
        for x in 0..w {
            let sx = ((f64::from(x) + 0.5) / f64::from(w) * f64::from(img.width)) as u32;
            let v = img.pixel(sx, sy).map_or(0.0, |[r, g, b, a]| {
                let (r, g, b, a) = (
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    f32::from(a) / 255.0,
                );
                if (r, g, b) == (0.0, 0.0, 0.0) {
                    return 0.0;
                }
                let s = |lo: f32, hi: f32, x: f32| {
                    let k = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
                    k * k * (3.0 - 2.0 * k)
                };
                if infrared {
                    // Grey is warm (sea and land, up to about 140 of
                    // 255), brighter grey colder cloud, colours the
                    // coldest tops.
                    let l = 0.3 * r + 0.55 * g + 0.15 * b;
                    let coloured = r.max(g).max(b) - r.min(g).min(b) > 0.12;
                    if coloured { a } else { s(0.58, 0.82, l) * a }
                } else {
                    let lo = r.min(g).min(b);
                    let hi = r.max(g).max(b);
                    s(0.45, 0.85, lo) * (1.0 - s(0.15, 0.35, hi - lo)) * a
                }
            });
            values.push(v);
        }
    }
    Grid::world([w, h], 1, values)
}

/// GFS node grids (360 x 181 from 90 N, columns from 0 E) as a grid of
/// `channels` with cells centred on the nodes.
pub fn gfs_grid(values: Vec<f32>, channels: u32) -> Grid {
    Grid {
        size: [skyfeeds::gfs::NI as u32, skyfeeds::gfs::NJ as u32],
        channels,
        values,
        bounds: [90.5, -90.5, -0.5, 359.5],
    }
}

/// A radar tile pixel as reflectivity, dBZ (RainViewer's "universal blue"
/// colours read back: translucent greys are drizzle, blues rain, then
/// yellow, orange, red and magenta for heavier cores); 0 for none.
pub fn radar_dbz([r, g, b, a]: [u8; 4]) -> f32 {
    if a == 0 {
        return 0.0;
    }
    let (rf, gf, bf) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let hi = rf.max(gf).max(bf);
    let lo = rf.min(gf).min(bf);
    if hi - lo < 0.25 || a < 250 {
        // Drizzle and snow: by opacity.
        return 6.0 + 14.0 * f32::from(a) / 255.0;
    }
    let d = hi - lo;
    let hue = if hi == rf {
        60.0 * ((gf - bf) / d).rem_euclid(6.0)
    } else if hi == gf {
        60.0 * ((bf - rf) / d + 2.0)
    } else {
        60.0 * ((rf - gf) / d + 4.0)
    };
    match hue {
        h if (170.0..250.0).contains(&h) => {
            let l = (rf + gf + bf) / 3.0;
            20.0 + ((0.8 - l) / 0.5).clamp(0.0, 1.0) * 15.0
        }
        h if (45.0..170.0).contains(&h) => 40.0,
        h if (25.0..45.0).contains(&h) => 47.0,
        h if !(25.0..330.0).contains(&h) => 55.0,
        // Purples and magentas: hail.
        _ => 63.0,
    }
}

/// Web Mercator tile row `y` of zoom `z`'s north edge latitude.
pub fn tile_lat(y: f64, z: u32) -> f64 {
    let n = f64::from(1u32 << z);
    (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees()
}

/// Radar tiles `x0..x0+nx`, `y0..y0+ny` of zoom `z` (each `Some` once
/// fetched) resampled into an equirectangular grid of reflectivity.
pub fn radar_grid(
    tiles: &[Option<std::sync::Arc<Rgba>>],
    z: u32,
    x0: u32,
    y0: u32,
    nx: u32,
    ny: u32,
) -> Grid {
    let n = 1u32 << z;
    let north = tile_lat(f64::from(y0), z);
    let south = tile_lat(f64::from(y0 + ny), z);
    let west = f64::from(x0) / f64::from(n) * 360.0 - 180.0;
    let east = f64::from(x0 + nx) / f64::from(n) * 360.0 - 180.0;
    let (w, h) = ((nx * 128).min(1024), (ny * 128).min(1024));
    let mut values = Vec::with_capacity((w * h) as usize);
    for j in 0..h {
        let lat = north + (south - north) * (f64::from(j) + 0.5) / f64::from(h);
        let ty = (1.0 - lat.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * f64::from(n);
        for i in 0..w {
            let lon = west + (east - west) * (f64::from(i) + 0.5) / f64::from(w);
            let tx = (lon + 180.0) / 360.0 * f64::from(n);
            let (cx, cy) = (
                tx.floor() as i64 - i64::from(x0),
                ty.floor() as i64 - i64::from(y0),
            );
            let v = if (0..i64::from(nx)).contains(&cx) && (0..i64::from(ny)).contains(&cy) {
                let k = (cy * i64::from(nx) + cx) as usize;
                tiles
                    .get(k)
                    .and_then(|t| t.as_ref())
                    .and_then(|t| {
                        let px = ((tx.fract()) * f64::from(t.width)) as u32;
                        let py = ((ty.fract()) * f64::from(t.height)) as u32;
                        t.pixel(px.min(t.width - 1), py.min(t.height - 1))
                    })
                    .map_or(0.0, radar_dbz)
            } else {
                0.0
            };
            values.push(v);
        }
    }
    Grid {
        size: [w, h],
        channels: 1,
        values,
        bounds: [north as f32, south as f32, west as f32, east as f32],
    }
}

/// A polygon as a closed line.
pub fn ring(area: &[LatLon], alt: f32, colour: [f32; 4], width: f32) -> Line {
    let mut pts: Vec<[f32; 3]> = area
        .iter()
        .map(|p| [p.lat as f32, p.lon as f32, alt])
        .collect();
    if let Some(first) = pts.first().copied() {
        pts.push(first);
    }
    Line::new(pts, colour, width)
}

/// A pulse at a place.
pub fn pulse(p: LatLon, start: f32, period: f32, radius_km: f32, rgb: u32) -> Pulse {
    Pulse::new(
        p.lat as f32,
        p.lon as f32,
        start,
        period,
        radius_km,
        2.0,
        lin(rgb, 1.0),
    )
}

/// A still marker.
pub fn marker(p: LatLon, alt: f32, shape: Shape, size: f32, colour: [f32; 4], t: f32) -> Point {
    let mut m = Point::new(
        p.lat as f32,
        p.lon as f32,
        alt,
        0.0,
        0.0,
        t,
        shape,
        size,
        colour,
    );
    m.set_flag(points::NO_TAIL, true);
    m
}

/// The flight category's colour (VFR green, MVFR blue, IFR red, LIFR
/// magenta).
pub fn category_rgb(c: Option<&str>) -> u32 {
    match c {
        Some("VFR") => 0x3cd070,
        Some("MVFR") => 0x3c8cff,
        Some("IFR") => 0xff4040,
        Some("LIFR") => 0xe040e0,
        _ => 0x9aa0a8,
    }
}

/// An airspace's colour on the map, and the legend's (none: not drawn).
pub fn airspace_rgb(k: &skyfeeds::air::airspace::Kind) -> Option<u32> {
    use skyfeeds::air::airspace::Kind;
    Some(match k {
        Kind::Class('B') => 0x3c78ff,
        Kind::Class('C') => 0xd040d0,
        Kind::Class('D') => 0x60a8ff,
        Kind::Restricted | Kind::Prohibited => 0xff4040,
        Kind::Moa | Kind::Warning | Kind::Danger | Kind::Alert => 0xffa040,
        _ => return None,
    })
}

/// A SIGMET or AIRMET's colour by its hazard.
pub fn hazard_rgb(hazard: &str) -> u32 {
    match hazard.to_uppercase().as_str() {
        "TURB" | "TURB-HI" | "TURB-LO" => 0xffb040,
        "ICE" | "ICING" => 0x60c0ff,
        "CONVECTIVE" | "TS" => 0xff4060,
        "ASH" | "VA" => 0xc0a080,
        "IFR" | "MT_OBSC" | "MTN OBSCN" => 0xc080ff,
        _ => 0xffe060,
    }
}

/// A pilot report's colour by its severity (1 light, 2 moderate, 3+
/// severe).
pub fn severity_rgb(sev: u8) -> u32 {
    match sev {
        0 | 1 => 0xffe060,
        2 => 0xffa030,
        _ => 0xff3030,
    }
}

/// A weather alert's colour: red warnings, orange watches, yellow the rest.
pub fn alert_rgb(event: &str) -> u32 {
    let ev = event.to_lowercase();
    if ev.contains("warning") {
        0xff3a3a
    } else if ev.contains("watch") {
        0xff9a30
    } else {
        0xffe050
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altitude_colours_run_from_warm_to_cold() {
        assert_eq!(alt_rgb(0.0, false), 0xff5a3c);
        assert_eq!(alt_rgb(20_000.0, false), 0xc77dff);
        assert_eq!(alt_rgb(500.0, true), GROUND);
        assert_ne!(alt_rgb(4500.0, false), alt_rgb(9500.0, false));
    }

    #[test]
    fn radar_colours_read_back_in_order() {
        let drizzle = radar_dbz([117, 112, 98, 52]);
        let light = radar_dbz([136, 221, 238, 255]);
        let moderate = radar_dbz([0, 98, 149, 255]);
        let heavy = radar_dbz([255, 0, 0, 255]);
        assert_eq!(radar_dbz([0, 0, 0, 0]), 0.0);
        assert!(
            drizzle < light && light < moderate && moderate < heavy,
            "{drizzle} {light} {moderate} {heavy}"
        );
    }

    #[test]
    fn mercator_rows_span_the_world() {
        assert!((tile_lat(0.0, 0) - 85.0511).abs() < 1e-3);
        assert!(tile_lat(1.0, 1).abs() < 1e-9);
    }
}
