//! DEEP TIME's data: the planet's surface through time, downloaded once
//! into the demo's `data/` directory and cached there as raw rasters.
//!
//! - [`paleo`]: PALEOMAP PaleoDEMs, 0 to 250 Ma (Scotese & Wright 2018,
//!   CC BY 4.0, doi:10.5281/zenodo.5460860).
//! - [`ice`]: ice-sheet margins 0 to 25 ka (Gowan et al. 2021, PaleoMIST
//!   1.0, CC BY 4.0, doi:10.1594/PANGAEA.905800), thickened with Nye's
//!   plastic ice profile.
//! - [`sea_level`]: global mean sea level 0 to 30 ka (Spratt & Lisiecki
//!   2016, Clim. Past 12, 1079-1092, CC BY 3.0; data from NOAA NCEI).
//! - [`elevation`], [`region`]: today's elevation (Mapzen Terrarium, AWS
//!   Open Data) and the Sentinel-2 cloudless mosaic (EOX, CC BY-NC-SA 4.0),
//!   through the engine's shared tile cache.
//!
//! Every global raster is equirectangular: rows north first with cell
//! centres at lat 90 - dy/2 .. -90 + dy/2, columns west first with cell
//! centres at lon -180 + dx/2 ...

use engine::assets::{Pyramid, SENTINEL2, TERRARIUM};
use engine::data::Cache;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const AGENT: &str = "demoscene-demo/0.1";
/// The mean Earth radius (m), for distances on the sphere.
const EARTH_R: f64 = 6_371_000.0;
/// Web Mercator's sphere (m), for tile ground sizes.
const MERC_R: f64 = 6_378_137.0;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn cache() -> Cache {
    Cache::new(dir())
}

// ---------------------------------------------------------------- files

/// Writes `bytes` to `path` whole or not at all.
fn store(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

fn save_f32(path: &Path, v: &[f32]) -> Result<(), String> {
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    store(path, &bytes)
}

/// The `n` little-endian floats of `path`, or None if it is missing or
/// has another length (a stale cache is then rebuilt).
fn load_f32(path: &Path, n: usize) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() != n * 4 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect(),
    )
}

/// The `len` bytes of `url` from `start` on, by an HTTP Range request.
fn range(url: &str, start: u64, len: u64) -> Result<Vec<u8>, String> {
    let end = start + len.max(1) - 1;
    let get = || {
        ureq::get(url)
            .header("User-Agent", AGENT)
            .header("Range", format!("bytes={start}-{end}"))
            .call()
    };
    // PANGAEA answers 429 (too many requests) to bursts: back off and retry.
    let mut resp = get();
    for wait in [2, 5, 10, 20, 40] {
        match resp {
            Err(ureq::Error::StatusCode(429 | 502 | 503 | 504)) => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                resp = get();
            }
            _ => break,
        }
    }
    let mut resp = resp.map_err(|e| format!("{url} bytes {start}-{end}: {e}"))?;
    if resp.status().as_u16() != 206 {
        return Err(format!("{url}: range request answered {}", resp.status()));
    }
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(len)
        .read_to_vec()
        .map_err(|e| format!("{url} bytes {start}-{end}: {e}"))?;
    if bytes.len() as u64 != len {
        return Err(format!("{url}: got {} bytes of {len}", bytes.len()));
    }
    Ok(bytes)
}

// ---------------------------------------------------------------- zip

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at + 2)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes)
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// A file in a zip archive, from its central directory.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    method: u16,
    crc: u32,
    csize: u64,
    size: u64,
    /// Where its local header starts in the archive.
    offset: u64,
}

/// The entries of a zip central directory.
fn central_directory(cd: &[u8]) -> Result<Vec<Entry>, String> {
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
            crc: field(16)?,
            csize: u64::from(csize),
            size: u64::from(size),
            offset: u64::from(offset),
        });
        at += 46 + nl + el + cl;
    }
    if out.is_empty() {
        return Err("zip: no central directory entries".into());
    }
    Ok(out)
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
    central_directory(
        zip.get(start..start + size)
            .ok_or("zip: central directory out of bounds")?,
    )
}

/// The contents of `e`, from bytes that start at its local header.
fn entry_data(local: &[u8], e: &Entry) -> Result<Vec<u8>, String> {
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
    if data.len() as u64 != e.size || crc32(&data) != e.crc {
        return Err(format!("zip {}: corrupt (size or CRC)", e.name));
    }
    Ok(data)
}

/// The contents of `e` in a whole zip archive in memory.
fn zip_read(zip: &[u8], e: &Entry) -> Result<Vec<u8>, String> {
    entry_data(
        zip.get(e.offset as usize..)
            .ok_or("zip: entry out of bounds")?,
        e,
    )
}

// ---------------------------------------------------------------- paleo

pub struct Paleo {
    pub ages: Vec<f32>,
    pub size: [u32; 2],
    pub elev: Vec<f32>,
}

const PALEO_URL: &str =
    "https://zenodo.org/api/records/5460860/files/PaleoDEMS_long_lat_elev_csv_v2.zip/content";
const PW: usize = 360;
const PH: usize = 180;
/// The PaleoDEM CSVs are node grids: lon -180..=180, lat 90..=-90, 1 degree.
const NW: usize = 361;
const NH: usize = 181;
const PALEO_AGES: usize = 51;
/// A node more than this far (m) from the median of its neighbours is a
/// spike in the source (there are some of 9-10.5 km), replaced by that median.
const SPIKE: f32 = 4000.0;

/// The PaleoDEMs from 0 to 250 Ma in 5 Myr steps (ages ascending, Ma), each resampled to 360x180, metres; layer i is elev[i*w*h..].
pub fn paleo() -> Result<Paleo, String> {
    let ages: Vec<f32> = (0..PALEO_AGES).map(|i| i as f32 * 5.0).collect();
    let size = [PW as u32, PH as u32];
    let file = dir().join(format!("paleodem_{PW}x{PH}x{PALEO_AGES}.f32"));
    if let Some(elev) = load_f32(&file, PW * PH * PALEO_AGES) {
        return Ok(Paleo { ages, size, elev });
    }
    let zip = cache().get("paleodem/PaleoDEMS_long_lat_elev_csv_v2.zip", PALEO_URL)?;
    let entries = zip_entries(&zip)?;
    let pick: Vec<&Entry> = ages
        .iter()
        .map(|&a| {
            entries
                .iter()
                .find(|e| csv_age(&e.name) == Some(a))
                .ok_or_else(|| format!("paleodem: no map for {a} Ma"))
        })
        .collect::<Result<_, _>>()?;
    let layers: Vec<Result<Vec<f32>, String>> = std::thread::scope(|s| {
        let zip = &zip;
        let handles: Vec<_> = pick
            .chunks(PALEO_AGES.div_ceil(8))
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .map(|e| {
                            let nodes = csv_nodes(&zip_read(zip, e)?)
                                .map_err(|err| format!("{}: {err}", e.name))?;
                            Ok(node_cells(&despike(nodes)))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| {
                h.join()
                    .unwrap_or_else(|_| vec![Err("paleodem: parse thread failed".into())])
            })
            .collect()
    });
    let mut elev = Vec::with_capacity(PW * PH * PALEO_AGES);
    for l in layers {
        elev.extend(l?);
    }
    save_f32(&file, &elev)?;
    Ok(Paleo { ages, size, elev })
}

/// The age (Ma) of a PaleoDEM CSV from its name, `.../MapNN_TTTMa.csv`.
fn csv_age(name: &str) -> Option<f32> {
    let base = name.rsplit('/').next()?;
    let tail = base.strip_suffix("Ma.csv")?.rsplit('_').next()?;
    tail.parse().ok()
}

/// A PaleoDEM CSV as its 361x181 node grid (rows north first). Lines end
/// in LF or CR; header lines are skipped; 360x180 files (no lon 180 column,
/// no lat -90 row) get those copied from lon -180 and lat -89.
fn csv_nodes(text: &[u8]) -> Result<Vec<f32>, String> {
    let mut nodes = vec![f32::NAN; NW * NH];
    for line in text.split(|&b| b == b'\n' || b == b'\r') {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let mut it = line.split(',').map(|f| f.trim().parse::<f32>());
        let (Some(Ok(lon)), Some(Ok(lat)), Some(Ok(z)), None) =
            (it.next(), it.next(), it.next(), it.next())
        else {
            continue;
        };
        let (c, r) = ((lon + 180.0).round(), (90.0 - lat).round());
        if !(0.0..=360.0).contains(&c) || !(0.0..=180.0).contains(&r) {
            return Err(format!("point {lon},{lat} off the globe"));
        }
        if let Some(n) = nodes.get_mut(r as usize * NW + c as usize) {
            *n = z;
        }
    }
    for r in 0..NH {
        let west = nodes.get(r * NW).copied().unwrap_or(f32::NAN);
        if let Some(n) = nodes.get_mut(r * NW + NW - 1)
            && n.is_nan()
        {
            *n = west;
        }
    }
    for c in 0..NW {
        let above = nodes.get((NH - 2) * NW + c).copied().unwrap_or(f32::NAN);
        if let Some(n) = nodes.get_mut((NH - 1) * NW + c)
            && n.is_nan()
        {
            *n = above;
        }
    }
    let missing = nodes.iter().filter(|z| z.is_nan()).count();
    if missing > 0 {
        return Err(format!("{missing} of {} grid points missing", NW * NH));
    }
    Ok(nodes)
}

/// Whether a node is a placeholder, not an elevation: the source has
/// values of 9.3 to 10.5 km, single or in small clusters (the first point
/// of many maps, the pole rows), where no 1-degree average reaches 9 km.
fn invalid(z: f32) -> bool {
    !(-10_000.0..=9000.0).contains(&z)
}

/// The median of the valid nodes within `radius` of (r, c), longitude
/// wrapping.
fn median_around(
    nodes: &[f32],
    r: usize,
    c: usize,
    radius: usize,
    around: &mut Vec<f32>,
) -> Option<f32> {
    around.clear();
    let rows = r.saturating_sub(radius)..(r + radius + 1).min(NH);
    for rr in rows {
        for dc in 0..=2 * radius {
            let cc = (c + NW - 1 + dc - radius) % (NW - 1);
            if (rr, cc) != (r, c)
                && let Some(&z) = nodes.get(rr * NW + cc)
                && !invalid(z)
            {
                around.push(z);
            }
        }
    }
    around.sort_by(f32::total_cmp);
    around.get(around.len() / 2).copied()
}

/// Repairs the source's artefacts: placeholders become the median of the
/// valid nodes within 2 degrees, then single-node spikes (more than
/// [`SPIKE`] from the median of their 8 neighbours) that median.
fn despike(nodes: Vec<f32>) -> Vec<f32> {
    let mut around = Vec::with_capacity(24);
    let mut fixed = nodes.clone();
    for (pass, radius) in [(0, 2), (1, 1)] {
        let src = fixed.clone();
        for r in 0..NH {
            for c in 0..NW - 1 {
                let Some(z) = src.get(r * NW + c).copied() else {
                    continue;
                };
                if pass == 0 && !invalid(z) {
                    continue;
                }
                let m = median_around(&src, r, c, radius, &mut around).unwrap_or(0.0);
                if let Some(v) = fixed.get_mut(r * NW + c)
                    && (pass == 0 || (z - m).abs() > SPIKE)
                {
                    *v = m;
                }
            }
            let west = fixed.get(r * NW).copied().unwrap_or(0.0);
            if let Some(v) = fixed.get_mut(r * NW + NW - 1) {
                *v = west;
            }
        }
    }
    fixed
}

/// The 360x180 cells between the nodes, each the mean of its four corners.
fn node_cells(nodes: &[f32]) -> Vec<f32> {
    let at = |r: usize, c: usize| nodes.get(r * NW + c).copied().unwrap_or(0.0);
    (0..PH)
        .flat_map(|r| (0..PW).map(move |c| (r, c)))
        .map(|(r, c)| (at(r, c) + at(r, c + 1) + at(r + 1, c) + at(r + 1, c + 1)) * 0.25)
        .collect()
}

// ---------------------------------------------------------------- ice

pub struct Ice {
    pub ages: Vec<f32>,
    pub size: [u32; 2],
    pub thickness: Vec<f32>,
}

const ICE_URL: &str = "https://hs.pangaea.de/Maps/Global_Ice_Sheets/Gowan_ice_reconstruction.zip";
/// Where the 3.7 GB archive's central directory is (it is not zip64).
const ICE_CD: (u64, u64) = (3_706_038_123, 343_426);
/// Range requests in flight at once (PANGAEA limits bursts).
const RANGE_JOBS: usize = 2;
const ICE_REGIONS: [&str; 4] = ["North_America", "Eurasia", "Antarctica", "Patagonia"];
/// The margin times used, years before present: 0 to 25 ka, 2.5 kyr apart.
const ICE_STEP: u32 = 2500;
const ICE_AGES: usize = 11;
const IW: usize = 720;
const IH: usize = 360;
/// Nye's profile: basal shear stress (Pa), ice density, gravity, cap (m).
const TAU: f64 = 100_000.0;
const RHO: f64 = 917.0;
const G: f64 = 9.81;
const ICE_CAP: f64 = 4000.0;

/// Ice thickness (m) at each Gowan margin time from 0 to 25 ka (ages ascending, ka), 720x360. Inside each margin polygon the thickness is a MODEL: Nye's perfectly plastic ice-sheet profile from the distance d (m) to the margin, h = sqrt(2*tau*d/(rho*g)) with tau = 100 kPa, rho = 917, g = 9.81, capped at 4000 m (distance on the sphere, computed on the grid, e.g. a distance transform with latitude-correct cell sizes).
pub fn ice() -> Result<Ice, String> {
    let years: Vec<u32> = (0..ICE_AGES as u32).map(|i| i * ICE_STEP).collect();
    let ages = years.iter().map(|&y| y as f32 / 1000.0).collect();
    let size = [IW as u32, IH as u32];
    let file = dir().join(format!("ice_nye_{IW}x{IH}x{ICE_AGES}.f32"));
    if let Some(thickness) = load_f32(&file, IW * IH * ICE_AGES) {
        return Ok(Ice {
            ages,
            size,
            thickness,
        });
    }
    let margins = gowan_margins(&years)?;
    let layers: Vec<Vec<f32>> = std::thread::scope(|s| {
        let handles: Vec<_> = margins
            .iter()
            .map(|texts| {
                s.spawn(move || {
                    let polys: Vec<Polygon> = texts.iter().flat_map(|t| gmt(t)).collect();
                    nye_thickness(&polys, IW, IH)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| vec![0.0; IW * IH]))
            .collect()
    });
    let thickness: Vec<f32> = layers.concat();
    save_f32(&file, &thickness)?;
    Ok(Ice {
        ages,
        size,
        thickness,
    })
}

/// The margin files of every region at each time (by time, then region),
/// fetched from the big archive by range requests the first time.
fn gowan_margins(years: &[u32]) -> Result<Vec<Vec<String>>, String> {
    let gdir = dir().join("gowan");
    let path = |region: &str, y: u32| gdir.join(format!("{region}_{y}.gmt"));
    let jobs: Vec<(&str, u32)> = years
        .iter()
        .flat_map(|&y| ICE_REGIONS.iter().map(move |&r| (r, y)))
        .collect();
    if jobs.iter().any(|&(r, y)| !path(r, y).exists()) {
        let cd_file = gdir.join("central_directory.bin");
        let cd = match std::fs::read(&cd_file) {
            Ok(b) => b,
            Err(_) => {
                eprintln!("downloading the PaleoMIST index from {ICE_URL}");
                let b = range(ICE_URL, ICE_CD.0, ICE_CD.1)?;
                store(&cd_file, &b)?;
                b
            }
        };
        let entries = central_directory(&cd)?;
        let fetch = |&(region, y): &(&str, u32)| -> Result<(), String> {
            let p = path(region, y);
            if p.exists() {
                return Ok(());
            }
            let name = format!("ice_reconstruction/margins/{region}/{y}.gmt");
            let e = entries
                .iter()
                .find(|e| e.name == name)
                .ok_or_else(|| format!("PaleoMIST: no {name}"))?;
            // The local header repeats the name and may carry its own extra field.
            let len = (30 + e.name.len() as u64 + 1024 + e.csize).min(ICE_CD.0 - e.offset);
            eprintln!("downloading {name} ({} kB)", e.csize / 1000);
            store(&p, &entry_data(&range(ICE_URL, e.offset, len)?, e)?)
        };
        std::thread::scope(|s| {
            let handles: Vec<_> = jobs
                .chunks(jobs.len().div_ceil(RANGE_JOBS))
                .map(|c| s.spawn(move || c.iter().try_for_each(fetch)))
                .collect();
            handles.into_iter().try_for_each(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("PaleoMIST: download thread failed".into()))
            })
        })?;
    }
    years
        .iter()
        .map(|&y| {
            ICE_REGIONS
                .iter()
                .map(|r| {
                    std::fs::read_to_string(path(r, y))
                        .map_err(|e| format!("{}: {e}", path(r, y).display()))
                })
                .collect()
        })
        .collect()
}

/// A polygon: its outline, then any holes; points are (lon, lat) degrees.
type Polygon = Vec<Vec<[f64; 2]>>;

/// The polygons of a GMT/OGR text file: `>` starts a ring, `# @H` marks
/// it a hole of the polygon before it.
fn gmt(text: &str) -> Vec<Polygon> {
    let mut polys: Vec<Polygon> = Vec::new();
    let mut ring: Vec<[f64; 2]> = Vec::new();
    let mut hole = false;
    let mut flush = |ring: &mut Vec<[f64; 2]>, hole: bool| {
        if ring.len() >= 3 {
            match polys.last_mut() {
                Some(p) if hole => p.push(std::mem::take(ring)),
                _ => polys.push(vec![std::mem::take(ring)]),
            }
        }
        ring.clear();
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('>') {
            flush(&mut ring, hole);
            hole = false;
        } else if let Some(c) = line.strip_prefix('#') {
            if c.trim_start().starts_with("@H") {
                hole = true;
            }
        } else {
            let mut it = line.split_whitespace().map(str::parse::<f64>);
            if let (Some(Ok(lon)), Some(Ok(lat))) = (it.next(), it.next()) {
                ring.push([lon, lat]);
            }
        }
    }
    flush(&mut ring, hole);
    polys
}

fn wrap180(d: f64) -> f64 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// A ring with continuous longitudes (no jumps at the antimeridian), and
/// its edges as drawn in the source. A ring that goes once around a pole
/// (Antarctica's) is closed along that pole, an edge not in the source.
fn unwrap_ring(ring: &[[f64; 2]]) -> (Vec<[f64; 2]>, Vec<[[f64; 2]; 2]>) {
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(ring.len() + 3);
    for &[lon, lat] in ring {
        let x = match pts.last() {
            Some(&[px, _]) => px + wrap180(lon - wrap180(px)),
            None => lon,
        };
        pts.push([x, lat]);
    }
    let mut edges: Vec<[[f64; 2]; 2]> = pts
        .windows(2)
        .filter_map(|w| Some([*w.first()?, *w.get(1)?]))
        .collect();
    if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
        let back = [last[0] + wrap180(first[0] - last[0]), first[1]];
        edges.push([last, back]);
        if (back[0] - first[0]).abs() > 180.0 {
            let mean = pts.iter().map(|p| p[1]).sum::<f64>() / pts.len() as f64;
            let pole = if mean < 0.0 { -90.0 } else { 90.0 };
            pts.extend([back, [back[0], pole], [first[0], pole]]);
        }
    }
    (pts, edges)
}

/// Which cells of a w x h grid have their centre inside any polygon.
fn rasterize(polys: &[Polygon], w: usize, h: usize) -> Vec<bool> {
    let (dx, dy) = (360.0 / w as f64, 180.0 / h as f64);
    let mut mask = vec![false; w * h];
    let mut xs = Vec::new();
    for poly in polys {
        let rings: Vec<Vec<[f64; 2]>> = poly.iter().map(|r| unwrap_ring(r).0).collect();
        let (lo, hi) = rings
            .iter()
            .flatten()
            .fold((90.0f64, -90.0f64), |(lo, hi), p| {
                (lo.min(p[1]), hi.max(p[1]))
            });
        let r0 = ((90.0 - hi) / dy - 0.5).floor().max(0.0) as usize;
        let r1 = (((90.0 - lo) / dy - 0.5).ceil().max(0.0) as usize + 1).min(h);
        for r in r0..r1 {
            let y = 90.0 - (r as f64 + 0.5) * dy;
            xs.clear();
            for ring in &rings {
                let next = ring.iter().skip(1).chain(ring.first());
                for (p, q) in ring.iter().zip(next) {
                    if (p[1] > y) != (q[1] > y) {
                        xs.push(p[0] + (y - p[1]) * (q[0] - p[0]) / (q[1] - p[1]));
                    }
                }
            }
            xs.sort_by(f64::total_cmp);
            for &[a, b] in xs.as_chunks::<2>().0 {
                for shift in [-360.0, 0.0, 360.0] {
                    let c0 = (((a + shift + 180.0) / dx - 0.5).ceil().max(0.0) as usize).min(w);
                    let c1 = (((b + shift + 180.0) / dx - 0.5).ceil().max(0.0) as usize).min(w);
                    if let Some(row) = mask.get_mut(r * w + c0..r * w + c1.max(c0)) {
                        row.fill(true);
                    }
                }
            }
        }
    }
    mask
}

fn unit(lat: f64, lon: f64) -> [f64; 3] {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()]
}

fn chord2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// Nye's perfectly plastic ice sheet: thickness (m) at `d` metres in from
/// the margin, capped.
fn nye(d: f64) -> f64 {
    (2.0 * TAU * d.max(0.0) / (RHO * G)).sqrt().min(ICE_CAP)
}

/// The great-circle distance (m) from each cell centre to the nearest
/// point of the margins, where the margin is the polygon edges that
/// separate ice from no ice on the grid (an outline inside another
/// polygon is not a margin). A vector distance transform: each cell keeps
/// its nearest margin point, handed on between neighbours in raster
/// sweeps (longitude wraps), so the distance is exact on the sphere up to
/// the transform's rare misses.
fn margin_distance(polys: &[Polygon], mask: &[bool], w: usize, h: usize) -> Vec<f64> {
    let (dx, dy) = (360.0 / w as f64, 180.0 / h as f64);
    let centre =
        |r: usize, c: usize| unit(90.0 - (r as f64 + 0.5) * dy, -180.0 + (c as f64 + 0.5) * dx);
    let inside = |r: usize, c: usize| mask.get(r * w + c % w).copied().unwrap_or(false);
    let edge_cell = |r: usize, c: usize| {
        let me = inside(r, c);
        inside(r.saturating_sub(1), c) != me
            || inside((r + 1).min(h - 1), c) != me
            || inside(r, c + w - 1) != me
            || inside(r, c + 1) != me
    };
    let mut seed: Vec<Option<[f64; 3]>> = vec![None; w * h];
    let mut best = vec![f64::INFINITY; w * h];
    for ring in polys.iter().flatten() {
        for [p, q] in unwrap_ring(ring).1 {
            let steps = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()) / (0.1 * dy))
                .ceil()
                .max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                let lon = wrap180(p[0] + t * (q[0] - p[0]));
                let lat = p[1] + t * (q[1] - p[1]);
                let c = (((lon + 180.0) / dx) as usize).min(w - 1);
                let r = (((90.0 - lat) / dy).max(0.0) as usize).min(h - 1);
                if !edge_cell(r, c) {
                    continue;
                }
                let u = unit(lat, lon);
                let d = chord2(u, centre(r, c));
                if let (Some(b), Some(s)) = (best.get_mut(r * w + c), seed.get_mut(r * w + c))
                    && d < *b
                {
                    *b = d;
                    *s = Some(u);
                }
            }
        }
    }
    let centres: Vec<[f64; 3]> = (0..h)
        .flat_map(|r| (0..w).map(move |c| (r, c)))
        .map(|(r, c)| centre(r, c))
        .collect();
    let mut relax = |r: usize, c: usize, nr: usize, nc: usize| {
        let (i, j) = (r * w + c, nr * w + nc % w);
        if let (Some(Some(s)), Some(&me)) = (seed.get(j).copied(), centres.get(i)) {
            let d = chord2(s, me);
            if let (Some(b), Some(slot)) = (best.get_mut(i), seed.get_mut(i))
                && d < *b
            {
                *b = d;
                *slot = Some(s);
            }
        }
    };
    for _ in 0..2 {
        for r in 0..h {
            for c in 0..w {
                if r > 0 {
                    for nc in [c + w - 1, c, c + 1] {
                        relax(r, c, r - 1, nc);
                    }
                }
                relax(r, c, r, c + w - 1);
            }
            for c in (0..w).rev() {
                relax(r, c, r, c + 1);
            }
        }
        for r in (0..h).rev() {
            for c in (0..w).rev() {
                if r + 1 < h {
                    for nc in [c + w - 1, c, c + 1] {
                        relax(r, c, r + 1, nc);
                    }
                }
                relax(r, c, r, c + 1);
            }
            for c in 0..w {
                relax(r, c, r, c + w - 1);
            }
        }
    }
    best.iter()
        .map(|&c2| {
            if c2.is_finite() {
                EARTH_R * 2.0 * (c2.sqrt() * 0.5).min(1.0).asin()
            } else {
                0.0
            }
        })
        .collect()
}

/// Nye thickness (m) over a w x h grid inside the polygons, 0 outside.
fn nye_thickness(polys: &[Polygon], w: usize, h: usize) -> Vec<f32> {
    let mask = rasterize(polys, w, h);
    let dist = margin_distance(polys, &mask, w, h);
    mask.iter()
        .zip(&dist)
        .map(|(&m, &d)| if m { nye(d) as f32 } else { 0.0 })
        .collect()
}

// ---------------------------------------------------------------- sea level

const SEA_URL: &str = "https://www.ncei.noaa.gov/pub/data/paleo/contributions_by_author/spratt2016/spratt2016-noaa.txt";
const SEA_KA: usize = 30;

/// Global mean sea level (m relative to today) at ages 0..=30 ka (ascending, [ka, m]), smoothed, 0 at 0 ka.
pub fn sea_level() -> Result<Vec<[f32; 2]>, String> {
    let bytes = cache().get("spratt2016-noaa.txt", SEA_URL)?;
    Ok(smooth_sea(&spratt(&String::from_utf8_lossy(&bytes))?))
}

/// The (ka, m) rows of Spratt & Lisiecki's short-PC1 sea-level stack.
fn spratt(text: &str) -> Result<Vec<[f32; 2]>, String> {
    let mut rows = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let header: Vec<&str> = rows
        .next()
        .ok_or("sea level: no header")?
        .split('\t')
        .map(str::trim)
        .collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|&h| h == name)
            .ok_or(format!("sea level: no column {name}"))
    };
    let (ca, cs) = (col("age_calkaBP")?, col("SeaLev_shortPC1")?);
    let mut out: Vec<[f32; 2]> = Vec::new();
    for row in rows {
        let f: Vec<&str> = row.split('\t').collect();
        if let (Some(Ok(a)), Some(Ok(s))) = (
            f.get(ca).map(|v| v.trim().parse()),
            f.get(cs).map(|v| v.trim().parse()),
        ) {
            out.push([a, s]);
        }
    }
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    Ok(out)
}

/// Sea level at 0..=30 ka: the stack's Holocene reads up to +8.5 m (noise
/// of a stack that is pinned to 0 at 5 ka), but sea level has been within
/// a few metres of today for 6 kyr, so values above 0 are clipped to 0;
/// then a 5-point binomial filter (1 4 6 4 1)/16 over the 1 kyr steps
/// (about +-1.4 kyr of smoothing), and 0 ka is pinned to exactly 0.
fn smooth_sea(raw: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let at = |ka: i64| {
        let ka = ka.max(0) as f32;
        raw.iter()
            .min_by(|a, b| (a[0] - ka).abs().total_cmp(&(b[0] - ka).abs()))
            .map_or(0.0, |p| p[1].min(0.0))
    };
    (0..=SEA_KA as i64)
        .map(|ka| {
            let v = (at(ka - 2) + 4.0 * at(ka - 1) + 6.0 * at(ka) + 4.0 * at(ka + 1) + at(ka + 2))
                / 16.0;
            [ka as f32, if ka == 0 { 0.0 } else { v.min(0.0) }]
        })
        .collect()
}

// ---------------------------------------------------------------- today

const EW: usize = 2048;
const EH: usize = 1024;

/// Today's elevation and bathymetry (m), 2048x1024, from Terrarium tiles at zoom 3 (engine::assets::elevation) reprojected from Web Mercator (beyond +-85 deg clamp to the edge rows).
pub fn elevation() -> Result<(Vec<f32>, [u32; 2]), String> {
    let size = [EW as u32, EH as u32];
    let file = dir().join(format!("elevation_z3_{EW}x{EH}.f32"));
    if let Some(v) = load_f32(&file, EW * EH) {
        return Ok((v, size));
    }
    let merc = engine::assets::elevation(3, 0, 0, 8, 8)?;
    let px: Vec<f32> = (0..EW)
        .map(|c| {
            engine::data::merc_x(-180.0 + (c as f32 + 0.5) * 360.0 / EW as f32, 3) * 256.0 - 0.5
        })
        .collect();
    let out: Vec<f32> = (0..EH)
        .flat_map(|r| {
            let py =
                engine::data::merc_y(90.0 - (r as f32 + 0.5) * 180.0 / EH as f32, 3) * 256.0 - 0.5;
            let merc = &merc;
            px.iter()
                .map(move |&x| engine::data::bilinear(merc, 2048, 2048, x, py))
        })
        .collect();
    save_f32(&file, &out)?;
    Ok((out, size))
}

pub struct Region {
    pub heights: Vec<f32>,
    pub size: [u32; 2],
    pub drape: Option<(Vec<u8>, [u32; 2])>,
    pub extent_m: [f32; 2],
    pub centre: (f64, f64),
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

/// Tiles x0..x0+nx (wrapping round the antimeridian), y0..y0+ny at `z`,
/// row by row.
fn tiles<T: Send + Sync + 'static>(
    p: &'static Pyramid<T>,
    z: u32,
    x0: u32,
    y0: u32,
    nx: u32,
    ny: u32,
) -> Result<Vec<Arc<T>>, String> {
    let n = 1u32 << z;
    let first = nx.min(n - x0);
    let a = p.tiles(z, x0, y0, first, ny)?;
    if first == nx {
        return Ok(a);
    }
    let b = p.tiles(z, 0, y0, nx - first, ny)?;
    Ok(a.chunks(first as usize)
        .zip(b.chunks((nx - first) as usize))
        .flat_map(|(ra, rb)| ra.iter().chain(rb).cloned())
        .collect())
}

/// Tiles of `px`-sample pixels (`ch` samples each) as one mosaic, nx tiles wide.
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

/// A square of terrain centred at (lat, lon): `tiles` x `tiles` Terrarium tiles at `zoom` (a mosaic, rows north first, metres), its ground size in metres (east, north; at the centre's latitude), and if `drape_zoom` is given the Sentinel-2 cloudless mosaic over exactly the same area (RGBA sRGB, rows north first, tiles at drape_zoom stitched and cropped/resampled to the same bounds; at most 4096 px a side).
///
/// The mosaic is aligned to the tile grid, so its centre (`centre`, lat
/// and lon) is the tile corner or centre nearest (lat, lon).
pub fn region(
    lat: f64,
    lon: f64,
    zoom: u32,
    tiles: u32,
    drape_zoom: Option<u32>,
) -> Result<Region, String> {
    if zoom > TERRARIUM.max_zoom || tiles == 0 || tiles > 1 << zoom {
        return Err(format!("region: {tiles} tiles at zoom {zoom} do not fit"));
    }
    let n = 1u32 << zoom;
    let nf = f64::from(n);
    let x0 =
        ((tile_x(lon, nf) - f64::from(tiles) * 0.5).round() as i64).rem_euclid(i64::from(n)) as u32;
    let y0 = ((tile_y(lat, nf) - f64::from(tiles) * 0.5).round().max(0.0) as u32).min(n - tiles);
    let t = self::tiles(&TERRARIUM, zoom, x0, y0, tiles, tiles)?;
    let slices: Vec<&[f32]> = t.iter().map(|v| v.as_slice()).collect();
    let heights = stitch(&slices, tiles as usize, tiles as usize, 1);
    let side = tiles * 256;
    let (cx, cy) = (
        f64::from(x0) + f64::from(tiles) * 0.5,
        f64::from(y0) + f64::from(tiles) * 0.5,
    );
    let centre = (tile_lat(cy, nf), wrap180(cx / nf * 360.0 - 180.0));
    let ground =
        f64::from(tiles) * 2.0 * std::f64::consts::PI * MERC_R * centre.0.to_radians().cos() / nf;
    let drape = match drape_zoom {
        Some(dz) => Some(drape(dz, zoom, x0, y0, tiles)?),
        None => None,
    };
    Ok(Region {
        heights,
        size: [side, side],
        drape,
        extent_m: [ground as f32, ground as f32],
        centre,
    })
}

/// The Sentinel-2 mosaic over tiles x0..x0+tiles, y0..y0+tiles at `zoom`,
/// from tiles at `dz`.
fn drape(dz: u32, zoom: u32, x0: u32, y0: u32, tiles: u32) -> Result<(Vec<u8>, [u32; 2]), String> {
    if dz > SENTINEL2.max_zoom {
        return Err(format!("region: Sentinel-2 has no zoom {dz}"));
    }
    let s = 2f64.powi(dz as i32 - zoom as i32);
    let (bx, by, span) = (f64::from(x0) * s, f64::from(y0) * s, f64::from(tiles) * s);
    let (tx0, ty0) = (bx.floor() as u32, by.floor() as u32);
    let ntx = ((bx + span).ceil() as u32 - tx0).max(1);
    let nty = ((by + span).ceil() as u32 - ty0).max(1);
    let imgs = self::tiles(&SENTINEL2, dz, tx0, ty0, ntx, nty)?;
    let slices: Vec<&[u8]> = imgs.iter().map(|i| i.pixels.as_slice()).collect();
    let src = stitch(&slices, ntx as usize, nty as usize, 4);
    let (sw, sh) = (ntx as usize * 256, nty as usize * 256);
    let out = ((span * 256.0).round() as usize).clamp(1, DRAPE_MAX);
    let ox = (bx - f64::from(tx0)) * 256.0;
    let oy = (by - f64::from(ty0)) * 256.0;
    Ok((
        resample_rgba(&src, sw, sh, [ox, oy], span * 256.0, out),
        [out as u32, out as u32],
    ))
}

/// The square [ox, ox+span) x [oy, oy+span) of an RGBA image (pixels)
/// resampled to out x out: a box filter when shrinking, bilinear otherwise.
fn resample_rgba(src: &[u8], sw: usize, sh: usize, o: [f64; 2], span: f64, out: usize) -> Vec<u8> {
    let f = span / out as f64;
    let px = |x: usize, y: usize, ch: usize| {
        f64::from(
            src.get((y.min(sh - 1) * sw + x.min(sw - 1)) * 4 + ch)
                .copied()
                .unwrap_or(0),
        )
    };
    let mut dst = vec![255u8; out * out * 4];
    for (j, line) in dst.chunks_mut(out * 4).enumerate() {
        let y0 = o[1] + j as f64 * f;
        for (i, p) in line.chunks_mut(4).enumerate() {
            let x0 = o[0] + i as f64 * f;
            for (ch, v) in p.iter_mut().enumerate().take(3) {
                let value = if f > 1.0 + 1e-9 {
                    let (xa, xb) = (
                        x0.floor() as usize,
                        ((x0 + f).ceil() as usize).max(x0.floor() as usize + 1),
                    );
                    let (ya, yb) = (
                        y0.floor() as usize,
                        ((y0 + f).ceil() as usize).max(y0.floor() as usize + 1),
                    );
                    let sum: f64 = (ya..yb)
                        .flat_map(|y| (xa..xb).map(move |x| (x, y)))
                        .map(|(x, y)| px(x, y, ch))
                        .sum();
                    sum / ((xb - xa) * (yb - ya)) as f64
                } else {
                    let (x, y) = ((x0 + f * 0.5 - 0.5).max(0.0), (y0 + f * 0.5 - 0.5).max(0.0));
                    let (xi, yi) = (x.floor() as usize, y.floor() as usize);
                    let (fx, fy) = (x - x.floor(), y - y.floor());
                    let a = px(xi, yi, ch) * (1.0 - fx) + px(xi + 1, yi, ch) * fx;
                    let b = px(xi, yi + 1, ch) * (1.0 - fx) + px(xi + 1, yi + 1, ch) * fx;
                    a * (1.0 - fy) + b * fy
                };
                *v = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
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

    fn elev_of(lon: i32, lat: i32) -> i32 {
        lon * 10 + lat
    }

    /// The three CSV layouts of the PaleoDEM archive.
    fn csv(header: &str, eol: &str, full: bool, decimals: bool) -> Vec<u8> {
        let (lon1, lat1) = if full { (180, -90) } else { (179, -89) };
        let mut s = format!("{header}{eol}");
        for lat in (lat1..=90).rev() {
            for lon in -180..=lon1 {
                let z = elev_of(lon, lat);
                if decimals {
                    s += &format!("{lon}.0,{lat}.0,{z}.0{eol}");
                } else {
                    s += &format!("{lon},{lat},{z}{eol}");
                }
            }
        }
        s.into_bytes()
    }

    #[test]
    fn csv_variants_parse() {
        for (text, full) in [
            (csv("# lon,lat,elev", "\n", true, true), true),
            (csv("# lon,lat,elev", "\r", false, false), false),
            (csv("longitude,latitude,elevation", "\n", true, false), true),
        ] {
            let n = csv_nodes(&text).unwrap();
            assert_eq!(n.len(), NW * NH);
            let at = |lon: i32, lat: i32| n[(90 - lat) as usize * NW + (lon + 180) as usize];
            assert_eq!(at(-180, 90), elev_of(-180, 90) as f32);
            assert_eq!(at(12, -34), elev_of(12, -34) as f32);
            // 360x180 files: lon 180 copies lon -180, lat -90 copies lat -89.
            let east = if full {
                elev_of(180, 0)
            } else {
                elev_of(-180, 0)
            };
            assert_eq!(at(180, 0), east as f32);
            let south = if full {
                elev_of(5, -90)
            } else {
                elev_of(5, -89)
            };
            assert_eq!(at(5, -90), south as f32);
        }
        assert!(
            csv_nodes(b"# lon,lat,elev\n0,0,1\n").is_err(),
            "a partial grid is refused"
        );
        assert_eq!(
            csv_age("PaleoDEMS_long_lat_elev_csv_v2.csv/Map43.5_205Ma.csv"),
            Some(205.0)
        );
        assert_eq!(
            csv_age("PaleoDEMS_long_lat_elev_csv_v2.csv/Map01_000Ma.csv"),
            Some(0.0)
        );
    }

    #[test]
    fn spikes_are_removed_and_cells_average_nodes() {
        let mut nodes = vec![100.0; NW * NH];
        nodes[0] = 10500.0;
        nodes[50 * NW + 70] = -11000.0;
        nodes[60 * NW + 80] = 2500.0;
        for c in 10..14 {
            nodes[179 * NW + c] = 10200.0;
            nodes[180 * NW + c] = 10200.0;
        }
        let d = despike(nodes);
        assert!(
            (10..14).all(|c| d[179 * NW + c] == 100.0 && d[180 * NW + c] == 100.0),
            "a cluster of placeholders"
        );
        assert_eq!(d[0], 100.0);
        assert_eq!(d[NW - 1], 100.0, "lon 180 follows lon -180");
        assert_eq!(d[50 * NW + 70], 100.0);
        assert_eq!(d[60 * NW + 80], 2500.0, "a 2.4 km rise is not a spike");
        let cells = node_cells(&d);
        assert_eq!(cells.len(), PW * PH);
        assert_eq!(cells[60 * PW + 80], (2500.0 + 300.0) / 4.0);
    }

    /// A stored and a deflated entry, with the archive's central directory.
    #[test]
    fn zip_parsing() {
        let files: [(&str, Vec<u8>, bool); 2] = [
            (
                "a/Map01_000Ma.csv",
                b"# lon,lat,elev\n1,2,3\n".repeat(50),
                true,
            ),
            ("b.txt", b"stored".to_vec(), false),
        ];
        let mut zip = Vec::new();
        let mut cd = Vec::new();
        for (name, data, deflate) in &files {
            let body = if *deflate {
                miniz_oxide::deflate::compress_to_vec(data, 6)
            } else {
                data.clone()
            };
            let offset = zip.len() as u32;
            let method: u16 = if *deflate { 8 } else { 0 };
            let crc = crc32(data);
            let mut local = 0x0403_4b50u32.to_le_bytes().to_vec();
            local.extend([20, 0, 0, 0]);
            local.extend(method.to_le_bytes());
            local.extend([0; 4]);
            local.extend(crc.to_le_bytes());
            local.extend((body.len() as u32).to_le_bytes());
            local.extend((data.len() as u32).to_le_bytes());
            local.extend((name.len() as u16).to_le_bytes());
            local.extend(3u16.to_le_bytes());
            local.extend(name.as_bytes());
            local.extend([1, 2, 3]);
            zip.extend(local);
            zip.extend(&body);
            let mut c = 0x0201_4b50u32.to_le_bytes().to_vec();
            c.extend([20, 0, 20, 0, 0, 0]);
            c.extend(method.to_le_bytes());
            c.extend([0; 4]);
            c.extend(crc.to_le_bytes());
            c.extend((body.len() as u32).to_le_bytes());
            c.extend((data.len() as u32).to_le_bytes());
            c.extend((name.len() as u16).to_le_bytes());
            c.extend([0; 12]);
            c.extend(offset.to_le_bytes());
            c.extend(name.as_bytes());
            cd.extend(c);
        }
        let cd_at = zip.len() as u32;
        zip.extend(&cd);
        let mut eocd = 0x0605_4b50u32.to_le_bytes().to_vec();
        eocd.extend([0; 4]);
        eocd.extend(2u16.to_le_bytes());
        eocd.extend(2u16.to_le_bytes());
        eocd.extend((cd.len() as u32).to_le_bytes());
        eocd.extend(cd_at.to_le_bytes());
        eocd.extend([0; 2]);
        zip.extend(eocd);

        let entries = zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 2);
        for (e, (name, data, _)) in entries.iter().zip(&files) {
            assert_eq!(e.name, *name);
            assert_eq!(&zip_read(&zip, e).unwrap(), data);
        }
        assert_eq!(entries[0].method, 8);
        let mut bad = zip.clone();
        bad[entries[1].offset as usize + 30 + 5 + 3] ^= 1;
        assert!(
            zip_read(&bad, &entries[1]).is_err(),
            "a CRC mismatch is caught"
        );
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn nye_profile_values() {
        assert_eq!(nye(0.0), 0.0);
        // sqrt(2 * 1e5 * 1e5 / (917 * 9.81)) = 1491.06 m at 100 km.
        assert!((nye(100_000.0) - 1491.06).abs() < 0.1, "{}", nye(100_000.0));
        assert!((nye(10_000.0) - 471.52).abs() < 0.1);
        assert_eq!(nye(1_000_000.0), 4000.0, "capped");
    }

    /// A spherical cap of radius 5 degrees: ice inside only, thickest at
    /// the centre by Nye's law of the distance to the rim.
    #[test]
    fn cap_gets_nye_dome() {
        let ring: Vec<[f64; 2]> = (0..360)
            .map(|i| {
                // Points 5 degrees (great circle) from (45 N, 10 E).
                let (b, d) = (f64::from(i).to_radians(), 5f64.to_radians());
                let (la, lo) = (45f64.to_radians(), 10f64.to_radians());
                let lat = (la.sin() * d.cos() + la.cos() * d.sin() * b.cos()).asin();
                let lon = lo + (b.sin() * d.sin() * la.cos()).atan2(d.cos() - la.sin() * lat.sin());
                [lon.to_degrees(), lat.to_degrees()]
            })
            .collect();
        let t = nye_thickness(&[vec![ring]], IW, IH);
        let at = |lat: f64, lon: f64| {
            t[((90.0 - lat) * 2.0) as usize * IW + ((lon + 180.0) * 2.0) as usize]
        };
        assert_eq!(at(55.0, 10.0), 0.0);
        assert_eq!(at(45.0, 20.0), 0.0);
        // The cell centred at (45.25 N, 10.25 E) is about 5 deg - 0.3 deg in.
        let d = EARTH_R * (5.0 - 0.3f64).to_radians();
        let want = nye(d);
        let got = f64::from(at(45.1, 10.1));
        assert!((got - want).abs() < 0.03 * want, "{got} vs {want}");
        let half = f64::from(at(42.6, 10.1));
        let want =
            nye(EARTH_R
                * (5.0 - (45.0f64 - 42.75).hypot(0.25 * 45f64.to_radians().cos())).to_radians());
        assert!((half - want).abs() < 0.05 * want, "{half} vs {want}");
    }

    /// A ring once round the south pole, crossing the antimeridian, covers
    /// everything south of it, at every longitude.
    #[test]
    fn pole_ring_covers_the_pole() {
        let ring: Vec<[f64; 2]> = (0..72)
            .map(|i| [wrap180(100.0 + f64::from(i) * 5.0), -70.0])
            .collect();
        let mask = rasterize(&[vec![ring]], IW, IH);
        let row = |lat: f64| &mask[((90.0 - lat) * 2.0) as usize * IW..][..IW];
        assert!(row(-89.9).iter().all(|&m| m));
        assert!(row(-75.0).iter().all(|&m| m));
        assert!(row(-65.0).iter().all(|&m| !m));
        let t = nye_thickness(
            &[vec![
                (0..72)
                    .map(|i| [wrap180(100.0 + f64::from(i) * 5.0), -70.0])
                    .collect(),
            ]],
            IW,
            IH,
        );
        let r = ((90.0 - -71.0) * 2.0) as usize * IW;
        let want = nye(EARTH_R * 1.25f64.to_radians()) as f32;
        assert!(
            t[r..r + IW].iter().all(|&h| (h - want).abs() < 0.03 * want),
            "{}",
            t[r]
        );
    }

    #[test]
    fn gmt_rings_and_holes() {
        let text = "# @VGMT1.0 @GPOLYGON\n>\n# @P\n0 0\n1 0\n1 1\n>\n# @H\n0.2 0.2\n0.4 0.2\n0.4 0.4\n>\n# @P\n5 5\n6 5\n6 6\n";
        let p = gmt(text);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].len(), 2, "the hole belongs to the first polygon");
        assert_eq!(p[1][0], vec![[5.0, 5.0], [6.0, 5.0], [6.0, 6.0]]);
    }

    #[test]
    fn sea_level_smoothing() {
        let mut text = String::from("# comment\nage_calkaBP\tSeaLev_shortPC1\tother\r\n");
        for ka in 0..=40 {
            let v = if ka < 5 {
                8.0
            } else {
                -4.0 * (ka as f32 - 5.0)
            };
            text += &format!("{ka}\t{v}\t1\r\n");
        }
        let s = smooth_sea(&spratt(&text).unwrap());
        assert_eq!(s.len(), 31);
        assert_eq!(s[0], [0.0, 0.0]);
        assert!(s.iter().all(|p| p[1] <= 0.0));
        assert!(
            (s[20][1] - -60.0).abs() < 1e-3,
            "a straight line stays straight: {}",
            s[20][1]
        );
        assert!(s.windows(2).all(|w| w[1][1] <= w[0][1]));
    }

    #[test]
    fn rgba_resample_crops_exactly_and_shrinks_by_box() {
        let (sw, sh) = (8, 8);
        let src: Vec<u8> = (0..sw * sh).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        let crop = resample_rgba(&src, sw, sh, [2.0, 3.0], 4.0, 4);
        assert_eq!(crop[0], (3 * sw + 2) as u8);
        assert_eq!(crop[(3 * 4 + 3) * 4], (6 * sw + 5) as u8);
        let half = resample_rgba(&src, sw, sh, [0.0, 0.0], 8.0, 4);
        assert_eq!(half[0], ((1 + 8 + 9) as f64 / 4.0).round() as u8);
    }

    // ------------------------------------------------ the real data (network on first run)

    fn timed<T>(name: &str, f: impl FnOnce() -> Result<T, String>) -> T {
        let t = std::time::Instant::now();
        let v = f().unwrap();
        eprintln!("{name}: {:.2} s", t.elapsed().as_secs_f64());
        v
    }

    #[test]
    #[ignore = "downloads Spratt & Lisiecki 2016"]
    fn real_sea_level() {
        let s = timed("sea_level", sea_level);
        eprintln!("{s:?}");
        assert_eq!(s.len(), 31);
        assert_eq!(s[0], [0.0, 0.0]);
        assert!((-130.0..=-115.0).contains(&s[21][1]), "{}", s[21][1]);
    }

    #[test]
    #[ignore = "downloads the PaleoDEMs (20 MB)"]
    fn real_paleo() {
        let p = timed("paleo", paleo);
        let n = (p.size[0] * p.size[1]) as usize;
        assert_eq!(p.ages.len(), 51);
        assert_eq!(p.ages[50], 250.0);
        assert_eq!(p.elev.len(), 51 * n);
        for (i, l) in p.elev.chunks(n).enumerate() {
            let (lo, hi) = l
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            let land = l.iter().filter(|&&v| v > 0.0).count() as f32 / n as f32;
            eprintln!(
                "{:>3} Ma: {lo:>7.0} .. {hi:>6.0} m, land {:.2} (cells)",
                p.ages[i], land
            );
            assert!(lo > -10000.0 && hi < 9000.0 && lo < -3000.0 && hi > 1500.0);
            assert!((0.2..0.45).contains(&land));
        }
        // Pangaea at 250 Ma: one continent, so its land is mostly in one
        // hemisphere of longitude; check that it is land-connected instead:
        // the biggest 4-connected land mass holds most land.
        let l = &p.elev[50 * n..];
        let (w, h) = (p.size[0] as usize, p.size[1] as usize);
        let mut seen = vec![false; n];
        let mut biggest = 0;
        let total = l.iter().filter(|&&v| v > 0.0).count();
        for s in 0..n {
            if seen[s] || l[s] <= 0.0 {
                continue;
            }
            let mut stack = vec![s];
            seen[s] = true;
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                let (r, c) = (i / w, i % w);
                let mut nb = vec![r * w + (c + 1) % w, r * w + (c + w - 1) % w];
                if r > 0 {
                    nb.push(i - w);
                }
                if r + 1 < h {
                    nb.push(i + w);
                }
                for j in nb {
                    if !seen[j] && l[j] > 0.0 {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            biggest = biggest.max(size);
        }
        eprintln!(
            "250 Ma: largest land mass {:.0}% of land",
            100.0 * biggest as f32 / total as f32
        );
        assert!(biggest as f32 > 0.8 * total as f32);
        // Today: Himalaya high, the Atlantic deep.
        let today =
            |lat: f32, lon: f32| p.elev[((90.0 - lat) as usize) * w + (lon + 180.0) as usize];
        assert!(today(31.0, 86.0) > 3000.0, "Tibet {}", today(31.0, 86.0));
        assert!(
            today(30.0, -40.0) < -2000.0,
            "Atlantic {}",
            today(30.0, -40.0)
        );
    }

    #[test]
    #[ignore = "downloads PaleoMIST margins by range requests"]
    fn real_ice() {
        let ice = timed("ice", ice);
        let (w, h) = (ice.size[0] as usize, ice.size[1] as usize);
        assert_eq!(ice.ages.len(), 11);
        assert_eq!(ice.ages[10], 25.0);
        let at = |k: usize, lat: f32, lon: f32| {
            ice.thickness
                [k * w * h + ((90.0 - lat) * 2.0) as usize * w + ((lon + 180.0) * 2.0) as usize]
        };
        let places = [
            ("Hudson Bay", 60.0, -85.0),
            ("Scandinavia", 63.0, 16.0),
            ("Greenland", 72.0, -40.0),
            ("Antarctica", -80.0, 30.0),
            ("South Pole", -89.9, 0.0),
            ("Iceland", 64.8, -18.5),
            ("Patagonia", -48.0, -73.0),
            ("Alps", 46.5, 10.0),
        ];
        for (k, age) in ice.ages.iter().enumerate() {
            let line: Vec<String> = places
                .iter()
                .map(|(n, la, lo)| format!("{n} {:.0}", at(k, *la, *lo)))
                .collect();
            let cells = ice.thickness[k * w * h..(k + 1) * w * h]
                .iter()
                .filter(|&&t| t > 0.0)
                .count();
            eprintln!("{age:>4} ka: {} | {cells} ice cells", line.join(", "));
        }
        for k in [8, 9] {
            assert!(at(k, 60.0, -85.0) > 2500.0);
            assert!(at(k, 63.0, 16.0) > 2000.0);
        }
        assert_eq!(at(0, 60.0, -85.0), 0.0);
        assert_eq!(at(0, 63.0, 16.0), 0.0);
        assert!(at(0, 72.0, -40.0) > 2500.0);
        assert!(at(0, -80.0, 30.0) > 2500.0);
    }

    #[test]
    #[ignore = "uses Terrarium tiles"]
    fn real_elevation() {
        let (e, size) = timed("elevation", elevation);
        assert_eq!(size, [2048, 1024]);
        let at = |lat: f32, lon: f32| {
            e[((90.0 - lat) / 180.0 * 1024.0) as usize * 2048
                + ((lon + 180.0) / 360.0 * 2048.0) as usize]
        };
        assert!(at(27.99, 86.93) > 5000.0, "Everest {}", at(27.99, 86.93));
        assert!(at(11.35, 142.2) < -7000.0, "Mariana {}", at(11.35, 142.2));
        assert!(
            at(-89.0, 0.0) > 2000.0,
            "the south pole clamps to the edge row"
        );
    }

    #[test]
    #[ignore = "downloads Terrarium and Sentinel-2 tiles"]
    fn real_regions() {
        let r = timed("region North Sea", || region(51.0, 2.0, 6, 4, Some(7)));
        assert_eq!(r.size, [1024, 1024]);
        let (img, size) = r.drape.as_ref().unwrap();
        assert_eq!(*size, [2048, 2048]);
        assert_eq!(img.len(), 2048 * 2048 * 4);
        eprintln!(
            "North Sea: centre {:?}, extent {:?} m",
            r.centre, r.extent_m
        );
        assert!((r.centre.0 - 51.0).abs() < 4.0 && (r.centre.1 - 2.0).abs() < 4.0);
        let sea = r.heights.iter().filter(|&&z| z < 0.0).count() as f32 / r.heights.len() as f32;
        assert!(sea > 0.2 && sea < 0.8, "sea fraction {sea}");
        let m = timed("region Manhattan", || {
            region(40.758, -73.9855, 13, 4, Some(15))
        });
        let (img, size) = m.drape.as_ref().unwrap();
        assert_eq!(*size, [4096, 4096]);
        assert_eq!(img.len(), 4096 * 4096 * 4);
        eprintln!(
            "Manhattan: centre {:?}, extent {:?} m",
            m.centre, m.extent_m
        );
        assert!((m.extent_m[0] - 4.0 * 4891.97 * 0.7578).abs() < 200.0);
        let (lo, hi) = m
            .heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        eprintln!("Manhattan heights {lo} .. {hi} m");
        assert!(lo < 0.0 && hi > 30.0 && hi < 200.0);
    }
}
