//! INSIDE's data, downloaded once into the demo's `data/` directory:
//!
//! - [`tomography`]: TX2019slab (Lu, Grand, Lai & Garnero 2019, JGR Solid
//!   Earth 124, doi:10.1029/2019JB017448), the shear-wave speed of the
//!   whole mantle as percent off the average, 22 layers on a 1 degree
//!   grid, and the 130,000 relocated earthquakes the model was built
//!   with; from the EarthScope (IRIS) Earth Model Collaboration.
//! - [`crust`]: CRUST1.0 (Laske, Masters, Ma & Pasyanos 2013), the crust's
//!   layers on a 1 degree grid, from UC San Diego.
//! - [`igrf`]: IGRF-14 Gauss coefficients (IAGA), from NOAA NCEI.
//! - [`aurora`]: NOAA SWPC's OVATION Prime aurora forecast, the one for
//!   the moment of the first download.
//! - [`quake`]: the 2011 Tohoku earthquake from the USGS catalogue.
//!
//! Global rasters are equirectangular, rows north first with cell
//! centres at lat 89.5 .. -89.5, columns west first at lon -179.5 ...

use crate::igrf;
use engine::data::Cache;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn cache() -> Cache {
    Cache::new(dir())
}

const TX2019: &str = "https://data.earthscope.org/archive/seismology/products/emc/data/TX2019slab/TX2019slab.zip?type=file";
const CRUST1: &str = "https://igppweb.ucsd.edu/~gabi/crust1/crust1.0.tar.gz";
const IGRF: &str = "https://www.ngdc.noaa.gov/IAGA/vmod/coeffs/igrf14coeffs.txt";
const OVATION: &str = "https://services.swpc.noaa.gov/json/ovation_aurora_latest.json";
const TOHOKU: &str = "https://earthquake.usgs.gov/fdsnws/event/1/query?eventid=official20110311054624120_30&format=geojson";

/// The rasters' size: one degree.
pub const W: usize = 360;
pub const H: usize = 180;

// ---------------------------------------------------------------- archives

fn u16le(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2)
        .and_then(|s| <[u8; 2]>::try_from(s).ok())
        .map_or(0, |a| usize::from(u16::from_le_bytes(a)))
}

fn u32le(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map_or(0, |a| u32::from_le_bytes(a) as usize)
}

/// The files of a zip archive: (name, its bytes), inflated.
fn unzip(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let end = (0..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| zip.get(i..i + 4) == Some(&[0x50, 0x4b, 0x05, 0x06]))
        .ok_or("zip: no directory")?;
    let count = u16le(zip, end + 10);
    let mut at = u32le(zip, end + 16);
    let mut out = Vec::new();
    for _ in 0..count {
        if zip.get(at..at + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
            return Err("zip: broken directory".into());
        }
        let method = u16le(zip, at + 10);
        let size = u32le(zip, at + 20);
        let (n, e, c) = (
            u16le(zip, at + 28),
            u16le(zip, at + 30),
            u16le(zip, at + 32),
        );
        let local = u32le(zip, at + 42);
        let name =
            String::from_utf8_lossy(zip.get(at + 46..at + 46 + n).unwrap_or(&[])).into_owned();
        at += 46 + n + e + c;
        let data_at = local + 30 + u16le(zip, local + 26) + u16le(zip, local + 28);
        let raw = zip
            .get(data_at..data_at + size)
            .ok_or(format!("zip: {name} is cut short"))?;
        let bytes = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(raw)
                .map_err(|e| format!("zip: {name}: {e:?}"))?,
            m => return Err(format!("zip: {name}: method {m}")),
        };
        out.push((name, bytes));
    }
    Ok(out)
}

/// A gzip stream inflated.
fn gunzip(gz: &[u8]) -> Result<Vec<u8>, String> {
    if gz.get(0..2) != Some(&[0x1f, 0x8b]) {
        return Err("gzip: not gzip".into());
    }
    let flags = gz.get(3).copied().unwrap_or(0);
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + u16le(gz, at);
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            at += gz
                .get(at..)
                .and_then(|r| r.iter().position(|&b| b == 0))
                .ok_or("gzip: header")?
                + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec(gz.get(at..).unwrap_or(&[]))
        .map_err(|e| format!("gzip: {e:?}"))
}

/// The file `want` in a tar archive.
fn untar<'a>(tar: &'a [u8], want: &str) -> Result<&'a [u8], String> {
    let mut at = 0;
    while let Some(head) = tar.get(at..at + 512) {
        let name = String::from_utf8_lossy(head.get(0..100).unwrap_or(&[]))
            .trim_end_matches('\0')
            .to_string();
        if name.is_empty() {
            break;
        }
        let size_text = String::from_utf8_lossy(head.get(124..136).unwrap_or(&[]))
            .trim_matches(|c: char| c == '\0' || c == ' ')
            .to_string();
        let size = usize::from_str_radix(&size_text, 8).map_err(|e| format!("tar: {name}: {e}"))?;
        if name.trim_start_matches("./") == want {
            return tar
                .get(at + 512..at + 512 + size)
                .ok_or(format!("tar: {want} is cut short"));
        }
        at += 512 + size.div_ceil(512) * 512;
    }
    Err(format!("tar: no {want}"))
}

/// Whitespace-separated numbers, a row a line.
fn rows(text: &[u8]) -> impl Iterator<Item = Vec<f64>> + '_ {
    text.split(|&b| b == b'\n').filter_map(|l| {
        let l = std::str::from_utf8(l).ok()?;
        let v: Vec<f64> = l
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        (!v.is_empty()).then_some(v)
    })
}

/// A one-degree raster from `f(lat, lon)` at the cell centres.
fn raster(f: impl Fn(f64, f64) -> f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H {
        let lat = 89.5 - y as f64;
        for x in 0..W {
            out.push(f(lat, -179.5 + x as f64));
        }
    }
    out
}

// ---------------------------------------------------------------- tomography

/// TX2019slab's layers: depth ranges, km.
pub const LAYERS: [(f64, f64); 22] = [
    (0.0, 100.0),
    (100.0, 175.0),
    (175.0, 250.0),
    (250.0, 325.0),
    (325.0, 425.0),
    (425.0, 525.0),
    (525.0, 650.0),
    (650.0, 750.0),
    (750.0, 850.0),
    (850.0, 1000.0),
    (1000.0, 1150.0),
    (1150.0, 1300.0),
    (1300.0, 1450.0),
    (1450.0, 1600.0),
    (1600.0, 1750.0),
    (1750.0, 1900.0),
    (1900.0, 2050.0),
    (2050.0, 2200.0),
    (2200.0, 2350.0),
    (2350.0, 2500.0),
    (2500.0, 2650.0),
    (2650.0, 2890.0),
];

/// Depth levels of the volume, uniform in radius from the CMB up.
pub const DEPTHS: usize = 48;

/// The mantle's shear-wave anomalies as a volume: `W` x `H` x `DEPTHS`
/// cells of (anomaly in standard deviations of its depth, percent), the
/// depth axis from the core-mantle boundary (0) to the surface.
pub struct Tomography {
    pub cells: Vec<[f32; 2]>,
    /// Each layer's spread (percent, one standard deviation).
    pub spread: Vec<f32>,
    /// The relocated earthquakes: lat, lon, depth km.
    pub quakes: Vec<[f32; 3]>,
}

/// One 181 x 361 layer (lat 90..-90, lon -180..180) sampled at (lat, lon).
fn layer_at(grid: &[f32], lat: f64, lon: f64) -> f32 {
    let y = (90.0 - lat).clamp(0.0, 180.0);
    let x = (lon + 180.0).rem_euclid(360.0);
    let (y0, x0) = (y.floor() as usize, x.floor() as usize);
    let (fy, fx) = ((y - y.floor()) as f32, (x - x.floor()) as f32);
    let at = |yy: usize, xx: usize| {
        grid.get(yy.min(180) * 361 + xx.min(360))
            .copied()
            .unwrap_or(0.0)
    };
    let top = at(y0, x0) * (1.0 - fx) + at(y0, x0 + 1) * fx;
    let bot = at(y0 + 1, x0) * (1.0 - fx) + at(y0 + 1, x0 + 1) * fx;
    top * (1.0 - fy) + bot * fy
}

pub fn tomography() -> Result<Tomography, String> {
    let zip = cache().get("TX2019slab.zip", TX2019)?;
    let files = unzip(&zip)?;
    let mut layers: Vec<Vec<f32>> = vec![Vec::new(); LAYERS.len()];
    let mut quakes = Vec::new();
    for (name, bytes) in &files {
        let base = name.rsplit('/').next().unwrap_or(name);
        if let Some(k) = base
            .strip_prefix("TX2019slab_S_lat_lon_percent.layer_")
            .and_then(|s| s.strip_suffix(".dat"))
        {
            let k: usize = k.parse().map_err(|e| format!("TX2019slab: {base}: {e}"))?;
            let mut grid = vec![0.0f32; 181 * 361];
            for r in rows(bytes) {
                if let [lat, lon, v, ..] = r.as_slice() {
                    let (y, x) = (
                        (90.0 - lat).round() as usize,
                        (lon + 180.0).round() as usize,
                    );
                    if let Some(c) = grid.get_mut(y.min(180) * 361 + x.min(360)) {
                        *c = *v as f32;
                    }
                }
            }
            if let Some(slot) = k.checked_sub(1).and_then(|i| layers.get_mut(i)) {
                *slot = grid;
            }
        } else if base == "relocated_eq_list" {
            for r in rows(bytes) {
                if let [lat, lon, depth, ..] = r.as_slice() {
                    let lon = if *lon > 180.0 { lon - 360.0 } else { *lon };
                    quakes.push([*lat as f32, lon as f32, *depth as f32]);
                }
            }
        }
    }
    if layers.iter().any(Vec::is_empty) {
        return Err("TX2019slab: a shear-wave layer is missing".into());
    }
    // Each layer's mean and spread over the sphere (cells weighted by area).
    let stats: Vec<(f32, f32)> = layers
        .iter()
        .map(|g| {
            let (mut s, mut s2, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
            for (i, v) in g.iter().enumerate() {
                let lat = 90.0 - (i / 361) as f64;
                let w = lat.to_radians().cos().max(0.0);
                s += w * f64::from(*v);
                s2 += w * f64::from(*v) * f64::from(*v);
                wsum += w;
            }
            let mean = s / wsum.max(1e-9);
            (
                (mean) as f32,
                ((s2 / wsum.max(1e-9) - mean * mean).max(1e-9).sqrt()) as f32,
            )
        })
        .collect();
    let centres: Vec<f64> = LAYERS.iter().map(|(a, b)| 0.5 * (a + b)).collect();
    let mut cells = Vec::with_capacity(W * H * DEPTHS);
    for j in 0..DEPTHS {
        let r = crate::prem::R_CMB
            + (j as f64 + 0.5) / DEPTHS as f64 * (crate::prem::R_EARTH - crate::prem::R_CMB);
        let depth = crate::prem::R_EARTH - r;
        // Between which layers' centres.
        let i1 = centres
            .iter()
            .position(|&c| c >= depth)
            .unwrap_or(centres.len() - 1);
        let i0 = i1.saturating_sub(1);
        let (c0, c1) = (
            centres.get(i0).copied().unwrap_or(0.0),
            centres.get(i1).copied().unwrap_or(0.0),
        );
        let k = if c1 > c0 {
            ((depth - c0) / (c1 - c0)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let (g0, g1) = (layers.get(i0), layers.get(i1));
        let (s0, s1) = (
            stats.get(i0).copied().unwrap_or((0.0, 1.0)),
            stats.get(i1).copied().unwrap_or((0.0, 1.0)),
        );
        for y in 0..H {
            let lat = 89.5 - y as f64;
            for x in 0..W {
                let lon = -179.5 + x as f64;
                let (a, b) = (
                    g0.map_or(0.0, |g| layer_at(g, lat, lon)),
                    g1.map_or(0.0, |g| layer_at(g, lat, lon)),
                );
                let pct = a * (1.0 - k) + b * k;
                let z = ((a - s0.0) / s0.1) * (1.0 - k) + ((b - s1.0) / s1.1) * k;
                cells.push([z, pct]);
            }
        }
    }
    Ok(Tomography {
        cells,
        spread: stats.iter().map(|s| s.1).collect(),
        quakes,
    })
}

// ---------------------------------------------------------------- crust

/// CRUST1.0: the crust's thickness (km, sediments included, ice and
/// water not) and the Moho's depth below sea level (km), per cell.
pub struct Crust {
    pub thickness: Vec<f32>,
    pub moho: Vec<f32>,
    /// Cells under the sea (with water over them).
    pub ocean: Vec<bool>,
}

pub fn crust() -> Result<Crust, String> {
    let gz = cache().get("crust1.0.tar.gz", CRUST1)?;
    let tar = gunzip(&gz)?;
    let bnds = untar(&tar, "crust1.bnds")?;
    let (mut thickness, mut moho, mut ocean) = (
        Vec::with_capacity(W * H),
        Vec::with_capacity(W * H),
        Vec::with_capacity(W * H),
    );
    for r in rows(bnds) {
        if let (Some(water), Some(floor), Some(top), Some(bottom)) =
            (r.first(), r.get(1), r.get(2), r.get(8))
        {
            thickness.push((top - bottom) as f32);
            moho.push(-*bottom as f32);
            ocean.push(water - floor > 0.05);
        }
    }
    if thickness.len() != W * H {
        return Err(format!(
            "CRUST1.0: {} cells, expected {}",
            thickness.len(),
            W * H
        ));
    }
    Ok(Crust {
        thickness,
        moho,
        ocean,
    })
}

// ---------------------------------------------------------------- the field

pub fn igrf() -> Result<igrf::Model, String> {
    let bytes = cache().get("igrf14coeffs.txt", IGRF)?;
    igrf::parse(&String::from_utf8_lossy(&bytes), 2025.0)
}

// ---------------------------------------------------------------- aurora

/// The OVATION forecast: the probability of aurora overhead (percent)
/// per cell, its time, and its largest value.
pub struct Aurora {
    pub chance: Vec<f32>,
    pub time: String,
    pub peak: f32,
}

pub fn aurora() -> Result<Aurora, String> {
    let bytes = cache().get("ovation_aurora_latest.json", OVATION)?;
    let v: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("OVATION: {e}"))?;
    let time = v
        .get("Forecast Time")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();
    let coords = v
        .get("coordinates")
        .and_then(|c| c.as_array())
        .ok_or("OVATION: no coordinates")?;
    // lon 0..359, lat -90..90.
    let mut grid = vec![0.0f32; 360 * 181];
    for c in coords {
        let n = |i: usize| c.get(i).and_then(serde_json::Value::as_f64);
        if let (Some(lon), Some(lat), Some(a)) = (n(0), n(1), n(2))
            && let Some(slot) =
                grid.get_mut((lat + 90.0).round() as usize * 360 + (lon.round() as usize % 360))
        {
            *slot = a as f32;
        }
    }
    let at = |lat: f64, lon: f64| {
        let y = (lat + 90.0).clamp(0.0, 180.0);
        let x = lon.rem_euclid(360.0);
        let (y0, x0) = (y.floor() as usize, x.floor() as usize);
        let (fy, fx) = ((y - y.floor()) as f32, (x - x.floor()) as f32);
        let g = |yy: usize, xx: usize| {
            grid.get(yy.min(180) * 360 + xx % 360)
                .copied()
                .unwrap_or(0.0)
        };
        let a = g(y0, x0) * (1.0 - fx) + g(y0, x0 + 1) * fx;
        let b = g(y0 + 1, x0) * (1.0 - fx) + g(y0 + 1, x0 + 1) * fx;
        a * (1.0 - fy) + b * fy
    };
    let chance = raster(at);
    let peak = chance.iter().copied().fold(0.0, f32::max);
    if peak <= 0.0 {
        return Err("OVATION: an empty forecast".into());
    }
    Ok(Aurora { chance, time, peak })
}

// ---------------------------------------------------------------- the quake

/// An earthquake from the USGS catalogue.
#[derive(Clone, Debug)]
pub struct Quake {
    pub lat: f64,
    pub lon: f64,
    pub depth: f64,
    pub mag: f64,
    pub place: String,
}

pub fn quake() -> Result<Quake, String> {
    let bytes = cache().get("tohoku.geojson", TOHOKU)?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| format!("USGS: {e}"))?;
    let c = v
        .pointer("/geometry/coordinates")
        .and_then(|c| c.as_array())
        .ok_or("USGS: no coordinates")?;
    let n = |i: usize| {
        c.get(i)
            .and_then(serde_json::Value::as_f64)
            .ok_or("USGS: a coordinate is missing")
    };
    Ok(Quake {
        lon: n(0)?,
        lat: n(1)?,
        depth: n(2)?,
        mag: v
            .pointer("/properties/mag")
            .and_then(serde_json::Value::as_f64)
            .ok_or("USGS: no magnitude")?,
        place: v
            .pointer("/properties/place")
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .to_uppercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tar_and_gzip_read_back() {
        // A tar of one file, gzipped by miniz.
        let mut tar = vec![0u8; 1024];
        tar[..9].copy_from_slice(b"./a.bnds\0");
        tar[124..135].copy_from_slice(b"00000000003");
        tar.splice(512..515, *b"1 2");
        let deflated = miniz_oxide::deflate::compress_to_vec(&tar, 6);
        let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        gz.extend(deflated);
        let back = gunzip(&gz).unwrap();
        assert_eq!(untar(&back, "a.bnds").unwrap(), b"1 2");
    }

    /// The real data, where it has been downloaded (the demo's first run).
    #[test]
    fn the_downloads_read_right() {
        if !dir().join("TX2019slab.zip").exists() {
            return;
        }
        let c = crust().unwrap();
        let max = c.thickness.iter().copied().fold(0.0, f32::max);
        assert!((60.0..90.0).contains(&max), "thickest crust {max}");
        let t = tomography().unwrap();
        assert_eq!(t.cells.len(), W * H * DEPTHS);
        assert!(t.quakes.len() > 100_000 && t.quakes.iter().any(|q| q[2] > 600.0));
        let m = igrf().unwrap();
        let (axis, tilt) = m.dipole();
        let g = engine::world::Geodetic::from_globe(axis.to_array());
        println!("dipole tilt {tilt:.2}, pole {:.1} {:.1}", g.lat, g.lon);
        assert!((9.0..10.5).contains(&tilt) && (g.lon + 72.7).abs() < 2.0);
        let (_, lo, hi) = igrf::surface_strength(&m, 90, 45);
        println!("weakest {lo:?}, strongest {hi:?}");
        assert!(
            lo.0 < 24_000.0 && lo.1 < 0.0 && (-80.0..0.0).contains(&lo.2),
            "the South Atlantic Anomaly {lo:?}"
        );
        let q = quake().unwrap();
        assert!((q.mag - 9.1).abs() < 0.05);
        aurora().unwrap();
    }
}
