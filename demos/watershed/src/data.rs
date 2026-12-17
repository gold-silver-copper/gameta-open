//! WATERSHED's data, downloaded once into the demo's `data/` directory and
//! boiled down there into one compact cache (`rivers_v1.bin`), so later
//! runs start in seconds.
//!
//! - [`rivers`]: HydroRIVERS v1.0 (Lehner and Grill 2013, Hydrological
//!   Processes 27: 2171-2186; free for non-commercial and commercial use
//!   under the HydroSHEDS licence, with attribution), all eight continental
//!   shapefiles: every river reach on Earth with its next reach downstream,
//!   its basin's outlet, its distances to the sea and to its furthest
//!   source, its upstream area, its Strahler order, whether it is
//!   endorheic, and its long-term discharge (modelled by WaterGAP, labelled
//!   as such on screen).
//! - [`elevation`], [`region`]: today's elevation (Mapzen Terrarium, AWS
//!   Open Data) and the Sentinel-2 cloudless mosaic (EOX, CC BY-NC-SA 4.0),
//!   through the engine's shared tile cache.
//!
//! Every global raster is equirectangular: rows north first, columns west
//! first, cell centres at half steps.

use bytemuck::{Pod, Zeroable};
use engine::assets::{Pyramid, SENTINEL2, TERRARIUM};
use engine::data::Cache;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Web Mercator's sphere (m), for tile ground sizes.
const MERC_R: f64 = 6_378_137.0;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn cache() -> Cache {
    Cache::new(dir())
}

/// Writes `bytes` to `path` whole or not at all.
fn store(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------- zip

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at + 2)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes)
}

fn i32le(b: &[u8], at: usize) -> Option<i32> {
    b.get(at..at + 4)?.try_into().ok().map(i32::from_le_bytes)
}

fn i32be(b: &[u8], at: usize) -> Option<i32> {
    b.get(at..at + 4)?.try_into().ok().map(i32::from_be_bytes)
}

fn f64le(b: &[u8], at: usize) -> Option<f64> {
    b.get(at..at + 8)?.try_into().ok().map(f64::from_le_bytes)
}

/// A file in a zip archive, from its central directory.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    method: u16,
    csize: u64,
    size: u64,
    offset: u64,
}

/// The entries of a whole zip archive in memory.
fn zip_entries(zip: &[u8]) -> Result<Vec<Entry>, String> {
    let lo = zip.len().saturating_sub(22 + 65535);
    let eocd = (lo..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| u32le(zip, i) == Some(0x0605_4b50))
        .ok_or("zip: no end of central directory")?;
    let size = u32le(zip, eocd + 12).ok_or("zip: cut short")? as usize;
    let start = u32le(zip, eocd + 16).ok_or("zip: cut short")? as usize;
    let cd = zip
        .get(start..start + size)
        .ok_or("zip: central directory out of bounds")?;
    let mut out = Vec::new();
    let mut at = 0;
    while u32le(cd, at) == Some(0x0201_4b50) {
        let field = |o: usize| u32le(cd, at + o).ok_or("zip: central directory cut short");
        let short = |o: usize| {
            u16le(cd, at + o)
                .map(usize::from)
                .ok_or("zip: central directory cut short")
        };
        let (nl, el, cl) = (short(28)?, short(30)?, short(32)?);
        let name = cd.get(at + 46..at + 46 + nl).ok_or("zip: name cut short")?;
        let (csize, size, offset) = (field(20)?, field(24)?, field(42)?);
        if [csize, size, offset].contains(&u32::MAX) {
            return Err("zip: zip64 entries are not supported".into());
        }
        out.push(Entry {
            name: String::from_utf8_lossy(name).into_owned(),
            method: u16le(cd, at + 10).ok_or("zip: cut short")?,
            csize: u64::from(csize),
            size: u64::from(size),
            offset: u64::from(offset),
        });
        at += 46 + nl + el + cl;
    }
    Ok(out)
}

/// The contents of the entry whose name ends with `suffix`.
fn zip_file(zip: &[u8], entries: &[Entry], suffix: &str) -> Result<Vec<u8>, String> {
    let e = entries
        .iter()
        .find(|e| e.name.ends_with(suffix))
        .ok_or_else(|| format!("zip: no {suffix}"))?;
    let local = zip
        .get(e.offset as usize..)
        .ok_or("zip: entry out of bounds")?;
    if u32le(local, 0) != Some(0x0403_4b50) {
        return Err(format!("zip {}: no local header", e.name));
    }
    let nl = usize::from(u16le(local, 26).ok_or("zip: cut short")?);
    let el = usize::from(u16le(local, 28).ok_or("zip: cut short")?);
    let start = 30 + nl + el;
    let raw = local
        .get(start..start + e.csize as usize)
        .ok_or_else(|| format!("zip {}: data cut short", e.name))?;
    let data = match e.method {
        0 => raw.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.size as usize)
            .map_err(|err| format!("zip {}: inflate: {err:?}", e.name))?,
        m => {
            return Err(format!(
                "zip {}: compression method {m} not supported",
                e.name
            ));
        }
    };
    if data.len() as u64 != e.size {
        return Err(format!("zip {}: corrupt", e.name));
    }
    Ok(data)
}

// ---------------------------------------------------------------- dbf and shp

/// A dBase table: its columns and fixed-width records.
struct Dbf<'a> {
    bytes: &'a [u8],
    count: usize,
    header: usize,
    record: usize,
    /// Name, offset in the record, width.
    fields: Vec<(String, usize, usize)>,
}

impl<'a> Dbf<'a> {
    fn new(bytes: &'a [u8]) -> Result<Dbf<'a>, String> {
        let count = u32le(bytes, 4).ok_or("dbf: cut short")? as usize;
        let header = usize::from(u16le(bytes, 8).ok_or("dbf: cut short")?);
        let record = usize::from(u16le(bytes, 10).ok_or("dbf: cut short")?);
        let mut fields = Vec::new();
        let mut at = 32;
        let mut off = 1;
        while bytes.get(at).is_some_and(|b| *b != 0x0d) && at + 32 <= header {
            let raw = bytes.get(at..at + 11).ok_or("dbf: field cut short")?;
            let name: String = raw
                .iter()
                .take_while(|b| **b != 0)
                .map(|b| *b as char)
                .collect();
            let width = usize::from(*bytes.get(at + 16).ok_or("dbf: field cut short")?);
            fields.push((name, off, width));
            off += width;
            at += 32;
        }
        Ok(Dbf {
            bytes,
            count,
            header,
            record,
            fields,
        })
    }

    /// The column `name`'s place in a record.
    fn column(&self, name: &str) -> Result<(usize, usize), String> {
        self.fields
            .iter()
            .find(|f| f.0 == name)
            .map(|f| (f.1, f.2))
            .ok_or_else(|| format!("dbf: no column {name}"))
    }

    /// Record `i`'s value in column `c`, as a number (0 if blank).
    fn num(&self, i: usize, c: (usize, usize)) -> f64 {
        let at = self.header + i * self.record + c.0;
        self.bytes
            .get(at..at + c.1)
            .and_then(|s| std::str::from_utf8(s).ok())
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0)
    }
}

/// The byte offsets of a shapefile's records' contents, in order.
fn shp_records(shp: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 100;
    while let Some(words) = i32be(shp, at + 4) {
        out.push(at + 8);
        at += 8 + (words.max(0) as usize) * 2;
    }
    out
}

/// A polyline record's points (lon, lat), all its parts in order.
fn shp_points(shp: &[u8], at: usize) -> Vec<[f64; 2]> {
    if i32le(shp, at) != Some(3) {
        return Vec::new();
    }
    let parts = i32le(shp, at + 36).unwrap_or(0).max(0) as usize;
    let n = i32le(shp, at + 40).unwrap_or(0).max(0) as usize;
    let p0 = at + 44 + parts * 4;
    (0..n)
        .filter_map(|k| Some([f64le(shp, p0 + k * 16)?, f64le(shp, p0 + k * 16 + 8)?]))
        .collect()
}

/// A polyline record's first point.
fn shp_first(shp: &[u8], at: usize) -> Option<[f64; 2]> {
    if i32le(shp, at) != Some(3) {
        return None;
    }
    let parts = i32le(shp, at + 36)?.max(0) as usize;
    let p0 = at + 44 + parts * 4;
    Some([f64le(shp, p0)?, f64le(shp, p0 + 8)?])
}

// ---------------------------------------------------------------- rivers

/// One stretch of river between two points, as the GPU draws it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug, PartialEq)]
pub struct Seg {
    /// Upstream end (lon, lat), downstream end.
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Kilometres to the sea (or the inland sink) at each end.
    pub dn: [f32; 2],
    /// Kilometres from the furthest source at each end.
    pub up: [f32; 2],
    /// The reach's long-term discharge, m3/s (modelled).
    pub q: f32,
    /// Basin slot (bits 0-7), basin hue (8-15), Strahler order (16-19),
    /// endorheic (bit 20).
    pub meta: u32,
}

pub const ENDORHEIC: u32 = 1 << 20;

/// A great basin: its outlet, size and where it lies.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Basin {
    /// HydroRIVERS ID of its most downstream reach.
    pub main: u32,
    /// 1 if it drains to an inland sink.
    pub endorheic: u32,
    /// The outlet (lon, lat).
    pub mouth: [f32; 2],
    /// Its middle (lon, lat): the length-weighted mean of its reaches.
    pub middle: [f32; 2],
    /// Upstream area at the outlet (km2), longest flow path (km), discharge
    /// at the outlet (m3/s, modelled), reaches.
    pub area: f32,
    pub length: f32,
    pub q: f32,
    pub reaches: u32,
}

/// One point of a raindrop's way to the sea.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct PathPoint {
    pub lon: f32,
    pub lat: f32,
    /// Kilometres from the source.
    pub km: f32,
    /// Discharge of the reach (m3/s, modelled).
    pub q: f32,
}

/// The whole world's rivers, boiled down.
pub struct Rivers {
    /// Every reach draining at least [`GLOBAL_MIN_SKM`], simplified.
    pub world: Vec<Seg>,
    /// Every reach round the Amazon's source, in full detail.
    pub detail: Vec<Seg>,
    /// The drops' ways from the sources of [`SOURCES`] to the sea.
    pub paths: Vec<Vec<PathPoint>>,
    /// The largest basins, largest first; slot `i + 1` in [`Seg::meta`].
    pub basins: Vec<Basin>,
    pub stats: Stats,
}

/// Totals over every reach of HydroRIVERS.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Stats {
    pub reaches: u32,
    pub endorheic_reaches: u32,
    pub outlets: u32,
    pub endorheic_outlets: u32,
    /// Kilometres of river.
    pub km: f64,
    /// Discharge into the sea and into inland sinks (m3/s, modelled).
    pub to_sea: f64,
    pub to_sinks: f64,
    /// Land draining to the sea and to inland sinks (km2).
    pub sea_area: f64,
    pub sink_area: f64,
}

/// The eight continental files.
const CONTINENTS: [&str; 8] = ["af", "ar", "as", "au", "eu", "na", "sa", "si"];
/// The world map keeps reaches draining at least this much land (km2).
pub const GLOBAL_MIN_SKM: f64 = 400.0;
/// Its simplification tolerance (degrees).
const SIMPLIFY: f64 = 0.006;
/// The basins the demo knows by slot.
pub const BASINS: usize = 48;
/// Round the Amazon's source: the detailed map (centre lat, lon, half-size
/// in degrees).
pub const DETAIL: (f64, f64, f64) = (-15.45, -71.75, 0.45);
/// Where the drops start (lat, lon): the sources of the Amazon (Nevado
/// Mismi, the Carhuasanta stream), the Nile (the Rukarara in Nyungwe), the
/// Missouri-Mississippi (Brower's Spring) and the Ganges (Gaumukh); and
/// where each must reach the sea (lon, lat), so a drop on a divide goes the
/// right way.
pub const SOURCES: [(f64, f64); 4] = [
    (-15.505, -71.70),
    (-2.28, 29.33),
    (44.55, -111.47),
    (30.93, 79.08),
];
const MOUTHS: [[f64; 2]; 4] = [[-51.1, -0.7], [30.4, 31.4], [-89.3, 29.1], [90.6, 23.2]];

const MAGIC: &[u8; 8] = b"WSHED001";

fn url(c: &str) -> String {
    format!("https://data.hydrosheds.org/file/HydroRIVERS/HydroRIVERS_v10_{c}_shp.zip")
}

/// Everything one continent gives.
#[derive(Default)]
struct Part {
    world: Vec<Seg>,
    /// The basin outlet (MAIN_RIV) of each world segment.
    world_main: Vec<u32>,
    detail: Vec<Seg>,
    detail_main: Vec<u32>,
    paths: Vec<(usize, Vec<PathPoint>)>,
    basins: Vec<Basin>,
    stats: Stats,
}

/// Douglas-Peucker on (lon, lat) with longitude shrunk by cos(lat).
fn simplify(p: &[[f64; 2]], tol: f64) -> Vec<usize> {
    let n = p.len();
    if n < 3 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    if let Some(k) = keep.first_mut() {
        *k = true;
    }
    if let Some(k) = keep.last_mut() {
        *k = true;
    }
    let c = p.first().map_or(1.0, |a| a[1].to_radians().cos());
    let mut stack = vec![(0usize, n - 1)];
    while let Some((i, j)) = stack.pop() {
        let (Some(a), Some(b)) = (p.get(i), p.get(j)) else {
            continue;
        };
        let (ax, ay, bx, by) = (a[0] * c, a[1], b[0] * c, b[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-18);
        let mut worst = (0.0, i);
        for k in i + 1..j {
            let Some(q) = p.get(k) else { continue };
            let (qx, qy) = (q[0] * c - ax, q[1] - ay);
            let t = ((qx * dx + qy * dy) / len2).clamp(0.0, 1.0);
            let (ex, ey) = (qx - t * dx, qy - t * dy);
            let d = (ex * ex + ey * ey).sqrt();
            if d > worst.0 {
                worst = (d, k);
            }
        }
        if worst.0 > tol {
            if let Some(k) = keep.get_mut(worst.1) {
                *k = true;
            }
            stack.push((i, worst.1));
            stack.push((worst.1, j));
        }
    }
    (0..n)
        .filter(|&k| keep.get(k).copied().unwrap_or(false))
        .collect()
}

/// Great-circle kilometres between two (lon, lat) points.
pub fn km_between(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (la, lb) = (a[1].to_radians(), b[1].to_radians());
    let dl = (b[0] - a[0]).to_radians();
    let h = ((lb - la) * 0.5).sin().powi(2) + la.cos() * lb.cos() * (dl * 0.5).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

fn unit(lon: f64, lat: f64) -> [f64; 3] {
    let (lo, la) = (lon.to_radians(), lat.to_radians());
    [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()]
}

/// One reach's attributes.
#[derive(Clone, Copy)]
struct Reach {
    id: u32,
    next: u32,
    main: u32,
    len: f64,
    dn: f64,
    up: f64,
    upland: f64,
    endo: bool,
    q: f64,
    order: u32,
    rec: usize,
}

/// The segments of one reach's points: distances along it, interpolated.
fn reach_segs(r: &Reach, pts: &[[f64; 2]], keep: &[usize]) -> Vec<Seg> {
    // Kilometres from each point to the reach's outlet, scaled so the
    // whole is the reach's own length.
    let mut along = vec![0.0; pts.len()];
    for k in (0..pts.len().saturating_sub(1)).rev() {
        let (Some(a), Some(b)) = (pts.get(k), pts.get(k + 1)) else {
            continue;
        };
        let next = along.get(k + 1).copied().unwrap_or(0.0);
        if let Some(v) = along.get_mut(k) {
            *v = next + km_between(*a, *b);
        }
    }
    let total = along.first().copied().unwrap_or(0.0).max(1e-6);
    let scale = if r.len > 0.0 { r.len / total } else { 1.0 };
    let meta = (r.order.min(15) << 16) | if r.endo { ENDORHEIC } else { 0 };
    keep.windows(2)
        .filter_map(|w| {
            let (&i, &j) = (w.first()?, w.get(1)?);
            let (a, b) = (pts.get(i)?, pts.get(j)?);
            let (ka, kb) = (along.get(i)? * scale, along.get(j)? * scale);
            Some(Seg {
                a: [a[0] as f32, a[1] as f32],
                b: [b[0] as f32, b[1] as f32],
                dn: [(r.dn + ka) as f32, (r.dn + kb) as f32],
                up: [(r.up - ka).max(0.0) as f32, (r.up - kb).max(0.0) as f32],
                q: r.q as f32,
                meta,
            })
        })
        .collect()
}

/// Reads one continent's zip.
fn continent(code: &str) -> Result<Part, String> {
    let t0 = std::time::Instant::now();
    let path = cache().path(&format!("HydroRIVERS_v10_{code}_shp.zip"), &url(code))?;
    let zip = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let entries = zip_entries(&zip)?;
    let dbf_bytes = zip_file(&zip, &entries, ".dbf")?;
    let shp = zip_file(&zip, &entries, ".shp")?;
    drop(zip);
    let dbf = Dbf::new(&dbf_bytes)?;
    let recs = shp_records(&shp);
    if recs.len() != dbf.count {
        return Err(format!(
            "HydroRIVERS {code}: {} shapes but {} records",
            recs.len(),
            dbf.count
        ));
    }
    let col = |n: &str| dbf.column(n);
    let (cid, cnext, cmain, clen, cdn, cup, cupl, cendo, cq, cord) = (
        col("HYRIV_ID")?,
        col("NEXT_DOWN")?,
        col("MAIN_RIV")?,
        col("LENGTH_KM")?,
        col("DIST_DN_KM")?,
        col("DIST_UP_KM")?,
        col("UPLAND_SKM")?,
        col("ENDORHEIC")?,
        col("DIS_AV_CMS")?,
        col("ORD_STRA")?,
    );
    let reaches: Vec<Reach> = (0..dbf.count)
        .map(|i| Reach {
            id: dbf.num(i, cid) as u32,
            next: dbf.num(i, cnext) as u32,
            main: dbf.num(i, cmain) as u32,
            len: dbf.num(i, clen),
            dn: dbf.num(i, cdn),
            up: dbf.num(i, cup),
            upland: dbf.num(i, cupl),
            endo: dbf.num(i, cendo) > 0.5,
            q: dbf.num(i, cq),
            order: dbf.num(i, cord) as u32,
            rec: recs.get(i).copied().unwrap_or(0),
        })
        .collect();
    drop(dbf_bytes);
    let index: HashMap<u32, usize> = reaches.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let mut part = Part::default();
    // Basins: outlets, and the middles of the big ones.
    let mut middles: HashMap<u32, ([f64; 3], f64, u32)> = HashMap::new();
    for r in &reaches {
        if r.next == 0 {
            part.stats.outlets += 1;
            if r.endo {
                part.stats.endorheic_outlets += 1;
                part.stats.to_sinks += r.q;
                part.stats.sink_area += r.upland;
            } else {
                part.stats.to_sea += r.q;
                part.stats.sea_area += r.upland;
            }
            if r.upland >= 30_000.0 {
                middles.insert(r.id, ([0.0; 3], 0.0, 0));
            }
        }
    }
    let (dlat, dlon, dh) = DETAIL;
    for r in &reaches {
        part.stats.reaches += 1;
        part.stats.km += r.len;
        if r.endo {
            part.stats.endorheic_reaches += 1;
        }
        let world = r.upland >= GLOBAL_MIN_SKM;
        let pts = shp_points(&shp, r.rec);
        if let Some(m) = middles.get_mut(&r.main)
            && let Some(p) = pts.get(pts.len() / 2)
        {
            let u = unit(p[0], p[1]);
            m.0 = [
                m.0[0] + u[0] * r.len,
                m.0[1] + u[1] * r.len,
                m.0[2] + u[2] * r.len,
            ];
            m.1 += r.len;
            m.2 += 1;
        }
        if world {
            let segs = reach_segs(r, &pts, &simplify(&pts, SIMPLIFY));
            part.world_main
                .extend(std::iter::repeat_n(r.main, segs.len()));
            part.world.extend(segs);
        }
        if pts
            .iter()
            .any(|p| (p[1] - dlat).abs() < dh && (p[0] - dlon).abs() < dh)
        {
            let all: Vec<usize> = (0..pts.len()).collect();
            let segs = reach_segs(r, &pts, &all);
            part.detail_main
                .extend(std::iter::repeat_n(r.main, segs.len()));
            part.detail.extend(segs);
        }
    }
    for (id, (sum, len, n)) in middles {
        let Some(r) = index.get(&id).and_then(|&i| reaches.get(i)) else {
            continue;
        };
        let pts = shp_points(&shp, r.rec);
        let mouth = pts.last().copied().unwrap_or([0.0, 0.0]);
        let l = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2])
            .sqrt()
            .max(1e-9);
        let _ = len;
        let mid = [
            sum[0].atan2(sum[2]).to_degrees(),
            (sum[1] / l).asin().to_degrees(),
        ];
        part.basins.push(Basin {
            main: id,
            endorheic: u32::from(r.endo),
            mouth: [mouth[0] as f32, mouth[1] as f32],
            middle: [mid[0] as f32, mid[1] as f32],
            area: r.upland as f32,
            length: r.up as f32,
            q: r.q as f32,
            reaches: n,
        });
    }
    // The drops: from the reach nearest each source down to the sink.
    for (si, &(slat, slon)) in SOURCES.iter().enumerate() {
        let mut best: Option<(f64, usize)> = None;
        let mouth = MOUTHS.get(si).copied().unwrap_or([0.0, 0.0]);
        for (i, r) in reaches.iter().enumerate() {
            if r.order > 2 {
                continue;
            }
            let Some(p) = shp_first(&shp, r.rec) else {
                continue;
            };
            if (p[1] - slat).abs() > 0.3 || (p[0] - slon).abs() > 0.3 {
                continue;
            }
            let d = km_between(p, [slon, slat]);
            if best.is_some_and(|b| d >= b.0) {
                continue;
            }
            let outlet = index
                .get(&r.main)
                .and_then(|&m| reaches.get(m))
                .map(|m| shp_points(&shp, m.rec));
            if !outlet
                .and_then(|o| o.last().copied())
                .is_some_and(|o| km_between(o, mouth) < 300.0)
            {
                continue;
            }

            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i));
            }
        }
        let Some((_, mut i)) = best else { continue };
        let mut out: Vec<PathPoint> = Vec::new();
        let mut km = 0.0;
        let mut last: Option<[f64; 2]> = None;
        for _ in 0..200_000 {
            let Some(r) = reaches.get(i) else { break };
            for p in shp_points(&shp, r.rec) {
                if let Some(l) = last {
                    km += km_between(l, p);
                }
                last = Some(p);
                out.push(PathPoint {
                    lon: p[0] as f32,
                    lat: p[1] as f32,
                    km: km as f32,
                    q: r.q as f32,
                });
            }
            match index.get(&r.next) {
                Some(&n) if r.next != 0 => i = n,
                _ => break,
            }
        }
        part.paths.push((si, out));
    }
    eprintln!(
        "watershed: HydroRIVERS {code}: {} reaches, {} world segments, {:.1}s",
        reaches.len(),
        part.world.len(),
        t0.elapsed().as_secs_f32()
    );
    Ok(part)
}

/// A hue 0..255 for a basin, from its ID.
fn hue(main: u32) -> u32 {
    engine::hud::hash(main, 7) & 0xff
}

/// Every continent's rivers, from the cache if it is there.
pub fn rivers() -> Result<Rivers, String> {
    let file = dir().join("rivers_v1.bin");
    if let Some(r) = std::fs::read(&file).ok().and_then(|b| decode(&b)) {
        return Ok(r);
    }
    let mut world = Vec::new();
    let mut world_main = Vec::new();
    let mut detail = Vec::new();
    let mut detail_main = Vec::new();
    let mut paths: Vec<Vec<PathPoint>> = vec![Vec::new(); SOURCES.len()];
    let mut basins = Vec::new();
    let mut stats = Stats::default();
    // Two continents at a time: each takes up to a gigabyte while it is read.
    for pair in CONTINENTS.chunks(2) {
        let parts: Vec<Result<Part, String>> = std::thread::scope(|s| {
            let jobs: Vec<_> = pair.iter().map(|c| s.spawn(move || continent(c))).collect();
            jobs.into_iter()
                .map(|j| {
                    j.join()
                        .unwrap_or_else(|_| Err("HydroRIVERS: a reader failed".into()))
                })
                .collect()
        });
        for p in parts {
            let p = p?;
            world.extend(p.world);
            world_main.extend(p.world_main);
            detail.extend(p.detail);
            detail_main.extend(p.detail_main);
            for (i, path) in p.paths {
                if let Some(slot) = paths.get_mut(i)
                    && path.len() > slot.len()
                {
                    *slot = path;
                }
            }
            basins.extend(p.basins);
            let s = p.stats;
            stats.reaches += s.reaches;
            stats.endorheic_reaches += s.endorheic_reaches;
            stats.outlets += s.outlets;
            stats.endorheic_outlets += s.endorheic_outlets;
            stats.km += s.km;
            stats.to_sea += s.to_sea;
            stats.to_sinks += s.to_sinks;
            stats.sea_area += s.sea_area;
            stats.sink_area += s.sink_area;
        }
    }
    basins.sort_by(|a, b| b.area.total_cmp(&a.area));
    basins.truncate(BASINS);
    let slot: HashMap<u32, u32> = basins
        .iter()
        .enumerate()
        .map(|(i, b)| (b.main, i as u32 + 1))
        .collect();
    let tag = |segs: &mut [Seg], mains: &[u32]| {
        for (s, m) in segs.iter_mut().zip(mains) {
            s.meta |= slot.get(m).copied().unwrap_or(0) | (hue(*m) << 8);
        }
    };
    tag(&mut world, &world_main);
    tag(&mut detail, &detail_main);
    let r = Rivers {
        world,
        detail,
        paths,
        basins,
        stats,
    };
    store(&file, &encode(&r))?;
    Ok(r)
}

fn encode(r: &Rivers) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let mut put = |b: &[u8]| {
        out.extend((b.len() as u64).to_le_bytes());
        out.extend(b);
    };
    put(bytemuck::cast_slice(&r.world));
    put(bytemuck::cast_slice(&r.detail));
    put(bytemuck::cast_slice(&r.basins));
    put(bytemuck::bytes_of(&r.stats));
    for p in &r.paths {
        put(bytemuck::cast_slice(p));
    }
    out
}

fn decode(b: &[u8]) -> Option<Rivers> {
    if b.get(..8)? != MAGIC {
        return None;
    }
    let mut at = 8;
    let mut next = || -> Option<&[u8]> {
        let n = u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?) as usize;
        let s = b.get(at + 8..at + 8 + n)?;
        at += 8 + n;
        Some(s)
    };
    fn vec<T: Pod>(s: &[u8]) -> Option<Vec<T>> {
        bytemuck::try_cast_slice::<u8, T>(s)
            .ok()
            .map(<[T]>::to_vec)
            .or_else(|| {
                // Unaligned: copy through a fresh buffer.
                let n = s.len() / std::mem::size_of::<T>();
                let mut v = vec![T::zeroed(); n];
                bytemuck::cast_slice_mut::<T, u8>(&mut v)
                    .copy_from_slice(s.get(..n * std::mem::size_of::<T>())?);
                Some(v)
            })
    }
    let world = vec::<Seg>(next()?)?;
    let detail = vec::<Seg>(next()?)?;
    let basins = vec::<Basin>(next()?)?;
    let stats = *vec::<Stats>(next()?)?.first()?;
    let mut paths = Vec::new();
    for _ in 0..SOURCES.len() {
        paths.push(vec::<PathPoint>(next()?)?);
    }
    Some(Rivers {
        world,
        detail,
        paths,
        basins,
        stats,
    })
}

// ---------------------------------------------------------------- today

const EW: usize = 4096;
const EH: usize = 2048;

/// Today's elevation and bathymetry (m), 4096x2048, from Terrarium tiles at
/// zoom 4 reprojected from Web Mercator (beyond +-85 deg clamped).
pub fn elevation() -> Result<(Vec<f32>, [u32; 2]), String> {
    let size = [EW as u32, EH as u32];
    let file = dir().join(format!("elevation_z4_{EW}x{EH}.f16"));
    if let Ok(b) = std::fs::read(&file)
        && b.len() == EW * EH * 2
    {
        let v = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| half_to_f32(u16::from_le_bytes(*c)))
            .collect();
        return Ok((v, size));
    }
    let merc = engine::assets::elevation(4, 0, 0, 16, 16)?;
    let px: Vec<f32> = (0..EW)
        .map(|c| {
            engine::data::merc_x(-180.0 + (c as f32 + 0.5) * 360.0 / EW as f32, 4) * 256.0 - 0.5
        })
        .collect();
    let out: Vec<f32> = (0..EH)
        .flat_map(|r| {
            let py =
                engine::data::merc_y(90.0 - (r as f32 + 0.5) * 180.0 / EH as f32, 4) * 256.0 - 0.5;
            let merc = &merc;
            px.iter()
                .map(move |&x| engine::data::bilinear(merc, 4096, 4096, x, py))
        })
        .collect();
    store(&file, &engine::gfx::halves(&out))?;
    Ok((out, size))
}

fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((h >> 10) & 0x1f);
    let mant = f32::from(h & 0x3ff);
    match exp {
        0 => sign * mant * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        e => sign * (1.0 + mant / 1024.0) * 2f32.powi(e - 15),
    }
}

/// A square of terrain: heights (m, rows north first), its drape, its
/// ground size (m) and its place in Web Mercator (x0, y0 in tiles of
/// `zoom`, tiles a side).
pub struct Region {
    pub heights: Vec<f32>,
    pub size: [u32; 2],
    pub drape: Option<(Vec<u8>, [u32; 2])>,
    pub extent_m: [f32; 2],
    pub centre: (f64, f64),
    /// Its west and north edges in Web Mercator (0..1 over the world), and
    /// its span there.
    pub merc: [f64; 3],
}

const DRAPE_MAX: usize = 4096;

fn tile_x(lon: f64, n: f64) -> f64 {
    (lon + 180.0) / 360.0 * n
}

fn tile_y(lat: f64, n: f64) -> f64 {
    let l = lat.clamp(-85.051_128, 85.051_128).to_radians();
    (1.0 - (std::f64::consts::FRAC_PI_4 + l * 0.5).tan().ln() / std::f64::consts::PI) * 0.5 * n
}

fn tile_lat(y: f64, n: f64) -> f64 {
    (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees()
}

/// Web Mercator (0..1 over the world) of (lat, lon).
pub fn merc(lat: f64, lon: f64) -> [f64; 2] {
    [tile_x(lon, 1.0), tile_y(lat, 1.0)]
}

/// (lat, lon) of Web Mercator (0..1).
pub fn unmerc(x: f64, y: f64) -> (f64, f64) {
    (tile_lat(y, 1.0), x * 360.0 - 180.0)
}

/// Tiles x0..x0+nx, y0..y0+ny at `z`, row by row.
fn tiles<T: Send + Sync + 'static>(
    p: &'static Pyramid<T>,
    z: u32,
    x0: u32,
    y0: u32,
    nx: u32,
    ny: u32,
) -> Result<Vec<Arc<T>>, String> {
    p.tiles(z, x0, y0, nx, ny)
}

/// Tiles of 256 x 256 pixels (`ch` samples each) as one mosaic, nx tiles wide.
fn stitch<T: Copy + Default>(tiles: &[&[T]], nx: usize, ny: usize, ch: usize) -> Vec<T> {
    let row = 256 * ch;
    let w = nx * row;
    let mut out = vec![T::default(); w * ny * 256];
    for (i, tile) in tiles.iter().enumerate() {
        let (tx, ty) = (i % nx, i / nx);
        for (y, line) in tile.chunks(row).take(256).enumerate() {
            let start = (ty * 256 + y) * w + tx * row;
            if let Some(dst) = out.get_mut(start..start + line.len()) {
                dst.copy_from_slice(line);
            }
        }
    }
    out
}

/// A square of terrain round (lat, lon): `tiles` x `tiles` Terrarium tiles
/// at `zoom`, and the Sentinel-2 mosaic over it from tiles at `drape_zoom`.
pub fn region(
    lat: f64,
    lon: f64,
    zoom: u32,
    tiles: u32,
    drape_zoom: u32,
) -> Result<Region, String> {
    if zoom > TERRARIUM.max_zoom
        || tiles == 0
        || tiles > 1 << zoom
        || drape_zoom > SENTINEL2.max_zoom
    {
        return Err(format!("region: {tiles} tiles at zoom {zoom} do not fit"));
    }
    let n = 1u32 << zoom;
    let nf = f64::from(n);
    let x0 = ((tile_x(lon, nf) - f64::from(tiles) * 0.5).round().max(0.0) as u32).min(n - tiles);
    let y0 = ((tile_y(lat, nf) - f64::from(tiles) * 0.5).round().max(0.0) as u32).min(n - tiles);
    let t = self::tiles(&TERRARIUM, zoom, x0, y0, tiles, tiles)?;
    let slices: Vec<&[f32]> = t.iter().map(|v| v.as_slice()).collect();
    let heights = stitch(&slices, tiles as usize, tiles as usize, 1);
    let side = tiles * 256;
    let (cx, cy) = (
        f64::from(x0) + f64::from(tiles) * 0.5,
        f64::from(y0) + f64::from(tiles) * 0.5,
    );
    let centre = (tile_lat(cy, nf), cx / nf * 360.0 - 180.0);
    let ground =
        f64::from(tiles) * 2.0 * std::f64::consts::PI * MERC_R * centre.0.to_radians().cos() / nf;
    // The drape.
    let s = 2f64.powi(drape_zoom as i32 - zoom as i32);
    let (bx, by, span) = (f64::from(x0) * s, f64::from(y0) * s, f64::from(tiles) * s);
    let (tx0, ty0) = (bx.floor() as u32, by.floor() as u32);
    let ntx = ((bx + span).ceil() as u32 - tx0).max(1);
    let nty = ((by + span).ceil() as u32 - ty0).max(1);
    let imgs = self::tiles(&SENTINEL2, drape_zoom, tx0, ty0, ntx, nty)?;
    let islices: Vec<&[u8]> = imgs.iter().map(|i| i.pixels.as_slice()).collect();
    let src = stitch(&islices, ntx as usize, nty as usize, 4);
    let out = ((span * 256.0).round() as usize).clamp(1, DRAPE_MAX);
    let step = (span * 256.0 / out as f64).round().max(1.0) as usize;
    let sw = ntx as usize * 256;
    let mut drape = vec![255u8; out * out * 4];
    for (j, line) in drape.chunks_mut(out * 4).enumerate() {
        for (i, p) in line.chunks_mut(4).enumerate() {
            let (x, y) = (i * step, j * step);
            if let Some(src) = src.get((y * sw + x) * 4..(y * sw + x) * 4 + 3) {
                p.get_mut(..3).map(|d| d.copy_from_slice(src));
            }
        }
    }
    Ok(Region {
        heights,
        size: [side, side],
        drape: Some((drape, [out as u32, out as u32])),
        extent_m: [ground as f32, ground as f32],
        centre,
        merc: [
            f64::from(x0) / nf,
            f64::from(y0) / nf,
            f64::from(tiles) / nf,
        ],
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn simplify_keeps_the_ends_and_the_corner() {
        let p = [[0.0, 0.0], [1.0, 0.001], [2.0, 0.0], [2.0, 1.0], [2.0, 2.0]];
        assert_eq!(simplify(&p, 0.01), vec![0, 2, 4]);
    }

    #[test]
    fn distances_along_a_reach_add_up() {
        let r = Reach {
            id: 1,
            next: 0,
            main: 1,
            len: 30.0,
            dn: 100.0,
            up: 50.0,
            upland: 1000.0,
            endo: false,
            q: 5.0,
            order: 3,
            rec: 0,
        };
        let pts = [[0.0, 0.0], [0.1, 0.0], [0.2, 0.0]];
        let s = reach_segs(&r, &pts, &[0, 1, 2]);
        assert_eq!(s.len(), 2);
        assert!((s[0].dn[0] - 130.0).abs() < 0.01, "{:?}", s[0]);
        assert!((s[1].dn[1] - 100.0).abs() < 0.01);
        assert!((s[0].up[0] - 20.0).abs() < 0.01 && (s[1].up[1] - 50.0).abs() < 0.01);
    }

    #[test]
    fn mercator_round_trips() {
        let m = merc(-15.5, -71.7);
        let (lat, lon) = unmerc(m[0], m[1]);
        assert!((lat + 15.5).abs() < 1e-9 && (lon + 71.7).abs() < 1e-9);
    }

    /// The real data: needs the network on a first run (about 550 MB).
    #[test]
    #[ignore]
    fn the_rivers_load() {
        let r = rivers().unwrap();
        println!("{:?}", r.stats);
        println!(
            "world {} segs, detail {} segs",
            r.world.len(),
            r.detail.len()
        );
        for p in &r.paths {
            let (a, b) = (p.first().unwrap(), p.last().unwrap());
            println!(
                "path {} pts {:.0} km, {:?} -> {:?}",
                p.len(),
                b.km,
                (a.lat, a.lon),
                (b.lat, b.lon)
            );
        }
        for b in r.basins.iter().take(BASINS) {
            println!(
                "basin {} endo {} mouth {:?} mid {:?} area {:.0} len {:.0} q {:.0}",
                b.main, b.endorheic, b.mouth, b.middle, b.area, b.length, b.q
            );
        }
        assert!(r.stats.reaches > 8_000_000);
        assert!(r.paths.iter().all(|p| p.len() > 100));
    }
}
