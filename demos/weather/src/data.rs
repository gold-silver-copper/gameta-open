//! The data, downloaded once into `data/`: NOAA's GFS analyses for the
//! week of Hurricane Ian (clouds, rain, pressure, winds at two levels),
//! decoded from GRIB2; Ian's best track from IBTrACS; and NASA's LIS/OTD
//! lightning climatology, read out of its HDF5 file.

use crate::grib;
use engine::data::Cache;
use std::path::{Path, PathBuf};

const AGENT: &str = "demoscene-demo/0.1";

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

fn get(url: &str, range: Option<(u64, u64)>) -> Result<Vec<u8>, String> {
    let call = || {
        let mut r = ureq::get(url).header("User-Agent", AGENT);
        if let Some((a, b)) = range {
            r = r.header("Range", format!("bytes={a}-{b}"));
        }
        r.call()
    };
    let mut resp = call();
    for wait in [1, 3, 8] {
        match resp {
            Err(ureq::Error::StatusCode(429 | 500 | 502 | 503 | 504)) | Err(ureq::Error::Io(_)) => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                resp = call();
            }
            _ => break,
        }
    }
    let mut resp = resp.map_err(|e| format!("{url}: {e}"))?;
    resp.body_mut()
        .with_config()
        .limit(256 << 20)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

// ---------------------------------------------------------------- GFS

/// The 0.5 degree grid of the GFS files: 720 columns from 0 E, 361 rows
/// from 90 N.
pub const NI: usize = 720;
pub const NJ: usize = 361;

/// An analysis time: day of September 2022 and hour UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Utc {
    pub day: u32,
    pub hour: u32,
}

impl Utc {
    /// Hours since 2022-09-23 00 UTC.
    pub fn hours(self) -> f64 {
        f64::from((self.day - 23) * 24 + self.hour)
    }
}

/// The sky: every six hours from 23 September 00 UTC to 29 September 18 UTC.
pub const SKY_TIMES: usize = 28;
/// The winds: every six hours through 28 September and 00 UTC on the 29th.
pub const WIND_TIMES: [Utc; 5] = [
    Utc { day: 28, hour: 0 },
    Utc { day: 28, hour: 6 },
    Utc { day: 28, hour: 12 },
    Utc { day: 28, hour: 18 },
    Utc { day: 29, hour: 0 },
];

pub fn sky_time(i: usize) -> Utc {
    let h = i as u32 * 6;
    Utc { day: 23 + h / 24, hour: h % 24 }
}

fn gfs_url(t: Utc) -> String {
    format!(
        "https://noaa-gfs-bdp-pds.s3.amazonaws.com/gfs.202209{:02}/{:02}/atmos/gfs.t{:02}z.pgrb2.0p50.f000",
        t.day, t.hour, t.hour
    )
}

/// The byte range of each wanted field in the index of time `t`.
fn index_ranges(idx: &str, fields: &[&str]) -> Result<Vec<(u64, u64)>, String> {
    let lines: Vec<&str> = idx.lines().collect();
    let start = |l: &str| l.split(':').nth(1).and_then(|s| s.parse::<u64>().ok());
    fields
        .iter()
        .map(|f| {
            let i = lines.iter().position(|l| l.contains(f)).ok_or_else(|| format!("gfs index: no {f}"))?;
            let a = lines.get(i).and_then(|l| start(l)).ok_or("gfs index: bad line")?;
            let b = lines.get(i + 1).and_then(|l| start(l)).ok_or("gfs index: last field")?;
            Ok((a, b - 1))
        })
        .collect()
}

/// The fields `fields` (index names) of the analysis at `t`, each cached
/// as its GRIB2 message.
fn gfs_fields(t: Utc, fields: &[(&str, &str)]) -> Result<Vec<grib::Field>, String> {
    let base = dir().join("gfs");
    let name = |tag: &str| base.join(format!("202209{:02}{:02}_{tag}.grb2", t.day, t.hour));
    let missing = fields.iter().any(|(tag, _)| !name(tag).exists());
    if missing {
        let url = gfs_url(t);
        let idx = String::from_utf8(get(&format!("{url}.idx"), None)?).map_err(|e| format!("gfs index: {e}"))?;
        let keys: Vec<&str> = fields.iter().map(|f| f.1).collect();
        for ((tag, _), r) in fields.iter().zip(index_ranges(&idx, &keys)?) {
            if !name(tag).exists() {
                let bytes = get(&url, Some(r))?;
                if bytes.len() as u64 != r.1 - r.0 + 1 {
                    return Err(format!("{url}: got {} bytes", bytes.len()));
                }
                store(&name(tag), &bytes)?;
            }
        }
    }
    fields
        .iter()
        .map(|(tag, _)| {
            let path = name(tag);
            let bytes = engine::data::read(&path)?;
            let f = grib::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            if (f.ni, f.nj) != (NI, NJ) {
                return Err(format!("{}: a {} x {} grid", path.display(), f.ni, f.nj));
            }
            Ok(f)
        })
        .collect()
}

/// Runs `f` over `0..n` on eight threads.
fn par<T: Send>(n: usize, f: impl Fn(usize) -> Result<T, String> + Sync) -> Result<Vec<T>, String> {
    let f = &f;
    let chunk = n.div_ceil(8).max(1);
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..n)
            .collect::<Vec<_>>()
            .chunks(chunk)
            .map(|c| {
                let c = c.to_vec();
                s.spawn(move || c.into_iter().map(f).collect::<Result<Vec<T>, String>>())
            })
            .collect();
        let mut out = Vec::with_capacity(n);
        for j in jobs {
            out.extend(j.join().map_err(|_| "a download thread failed".to_string())??);
        }
        Ok(out)
    })
}

/// The sky through the week: per time, per cell, total cloud (0..1),
/// rain (mm/h) and sea-level pressure (hPa), in rows from 90 N.
pub struct Sky {
    pub times: Vec<Utc>,
    pub cells: Vec<[f32; 3]>,
}

pub fn sky() -> Result<Sky, String> {
    let fields = [
        ("tcdc", ":TCDC:entire atmosphere:"),
        ("prate", ":PRATE:surface:"),
        ("prmsl", ":PRMSL:mean sea level:"),
    ];
    let per = par(SKY_TIMES, |i| gfs_fields(sky_time(i), &fields))?;
    let mut cells = Vec::with_capacity(SKY_TIMES * NI * NJ);
    for f in &per {
        let [c, r, p] = [f.first(), f.get(1), f.get(2)];
        let (Some(c), Some(r), Some(p)) = (c, r, p) else {
            return Err("gfs: fields missing".into());
        };
        for ((c, r), p) in c.values.iter().zip(&r.values).zip(&p.values) {
            cells.push([(c / 100.0).clamp(0.0, 1.0), (r * 3600.0).max(0.0), p / 100.0]);
        }
    }
    Ok(Sky {
        times: (0..SKY_TIMES).map(sky_time).collect(),
        cells,
    })
}

/// The winds on 28 September: per time, per cell, (u, v) at 250 hPa and
/// at 10 m (m/s, east and north), rows from 90 N.
pub struct Winds {
    pub times: Vec<Utc>,
    pub cells: Vec<[f32; 4]>,
}

pub fn winds() -> Result<Winds, String> {
    let fields = [
        ("u250", ":UGRD:250 mb:"),
        ("v250", ":VGRD:250 mb:"),
        ("u10", ":UGRD:10 m above ground:"),
        ("v10", ":VGRD:10 m above ground:"),
    ];
    let per = par(WIND_TIMES.len(), |i| gfs_fields(WIND_TIMES.get(i).copied().unwrap_or(Utc { day: 28, hour: 0 }), &fields))?;
    let mut cells = Vec::with_capacity(WIND_TIMES.len() * NI * NJ);
    for f in &per {
        let v: Vec<&[f32]> = f.iter().map(|x| x.values.as_slice()).collect();
        let [a, b, c, d] = v.as_slice() else {
            return Err("gfs: wind fields missing".into());
        };
        for i in 0..NI * NJ {
            let at = |s: &[f32]| s.get(i).copied().unwrap_or(0.0);
            cells.push([at(a), at(b), at(c), at(d)]);
        }
    }
    Ok(Winds {
        times: WIND_TIMES.to_vec(),
        cells,
    })
}

// ---------------------------------------------------------------- IBTrACS

/// One fix of the best track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    /// Hours since 2022-09-23 00 UTC.
    pub hours: f64,
    pub lat: f64,
    pub lon: f64,
    /// Maximum sustained wind (kt), central pressure (hPa), Saffir-Simpson
    /// category (-5..5), radius of maximum wind (nmi).
    pub wind: f64,
    pub pres: f64,
    pub cat: i32,
    pub rmw: f64,
    /// A landfall (the record is marked L).
    pub landfall: bool,
}

const IBTRACS: &str = "https://www.ncei.noaa.gov/data/international-best-track-archive-for-climate-stewardship-ibtracs/v04r01/access/csv/ibtracs.NA.list.v04r01.csv";
/// Ian's storm id in IBTrACS.
const IAN: &str = "2022266N12294";

/// "2022-09-28 19:05:00" as hours since 2022-09-23 00 UTC.
fn track_hours(s: &str) -> Option<f64> {
    let (date, time) = s.trim().split_once(' ')?;
    let mut d = date.split('-');
    let (_y, m, day) = (d.next()?, d.next()?.parse::<i32>().ok()?, d.next()?.parse::<f64>().ok()?);
    let mut t = time.split(':');
    let (h, min) = (t.next()?.parse::<f64>().ok()?, t.next()?.parse::<f64>().ok()?);
    let days = match m {
        9 => day - 23.0,
        10 => day + 7.0,
        _ => return None,
    };
    Some(days * 24.0 + h + min / 60.0)
}

/// The best-track rows of storm `sid` in IBTrACS CSV `text`.
pub fn parse_track(text: &str, sid: &str) -> Result<Vec<Fix>, String> {
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().ok_or("ibtracs: empty")?.split(',').map(str::trim).collect();
    let col = |n: &str| header.iter().position(|h| *h == n).ok_or_else(|| format!("ibtracs: no column {n}"));
    let (c_sid, c_time, c_lat, c_lon) = (col("SID")?, col("ISO_TIME")?, col("USA_LAT")?, col("USA_LON")?);
    let (c_wind, c_pres, c_cat, c_rmw, c_rec) = (col("USA_WIND")?, col("USA_PRES")?, col("USA_SSHS")?, col("USA_RMW")?, col("USA_RECORD")?);
    let mut out: Vec<Fix> = Vec::new();
    for line in lines {
        if !line.starts_with(sid) {
            continue;
        }
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let num = |c: usize| f.get(c).and_then(|s| s.parse::<f64>().ok());
        let (Some(hours), Some(lat), Some(lon)) = (f.get(c_time).and_then(|s| track_hours(s)), num(c_lat), num(c_lon)) else {
            continue;
        };
        if f.get(c_sid) != Some(&sid) {
            continue;
        }
        let last = out.last().copied();
        out.push(Fix {
            hours,
            lat,
            lon,
            wind: num(c_wind).or(last.map(|l| l.wind)).unwrap_or(30.0),
            pres: num(c_pres).or(last.map(|l| l.pres)).unwrap_or(1006.0),
            cat: num(c_cat).map(|c| c as i32).or(last.map(|l| l.cat)).unwrap_or(-1),
            rmw: num(c_rmw).or(last.map(|l| l.rmw)).unwrap_or(40.0),
            landfall: f.get(c_rec).is_some_and(|r| *r == "L"),
        });
    }
    if out.len() < 10 {
        return Err(format!("ibtracs: {} fixes for {sid}", out.len()));
    }
    Ok(out)
}

/// Hurricane Ian's best track. The North Atlantic file (about 60 MB) is
/// read once and Ian's rows kept in `data/ian.csv`.
pub fn ian() -> Result<Vec<Fix>, String> {
    let path = dir().join("ian.csv");
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(t) = parse_track(&text, IAN)
    {
        return Ok(t);
    }
    eprintln!("downloading {IBTRACS}");
    let all = String::from_utf8_lossy(&get(IBTRACS, None)?).into_owned();
    let mut keep = String::new();
    for (i, line) in all.lines().enumerate() {
        if i == 0 || line.starts_with(IAN) {
            keep.push_str(line);
            keep.push('\n');
        }
    }
    let track = parse_track(&keep, IAN)?;
    store(&path, keep.as_bytes())?;
    Ok(track)
}

// ---------------------------------------------------------------- LIS/OTD

/// The 0.5 degree high-resolution flash climatology (NASA GHRC), from a
/// public mirror of the file NASA distributes.
const HRFC: &str = "https://raw.githubusercontent.com/bausteine-der-datenanalyse/m-einlesen-strukturierter-datensaetze/main/aufgaben/01-daten/LISOTD_HRFC_V2.3.2015.nc";
pub const LI: usize = 720;
pub const LJ: usize = 360;

/// Flashes per square kilometre per year on a 720 x 360 grid, rows from
/// 90 N, columns east from 180 W.
pub struct Lightning {
    pub rate: Vec<f32>,
    /// Flashes a second over the whole Earth.
    pub per_second: f64,
}

fn le(b: &[u8], at: usize, n: usize) -> Option<u64> {
    let s = b.get(at..at + n)?;
    Some(s.iter().rev().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
}

/// The messages of an HDF5 version 2 object header at `o` (and its
/// continuation blocks): (type, start, size).
fn hdf5_messages(b: &[u8], o: usize) -> Option<Vec<(u8, usize, usize)>> {
    let flags = *b.get(o + 5)?;
    let mut p = o + 6;
    if flags & 0x20 != 0 {
        p += 16;
    }
    if flags & 0x10 != 0 {
        p += 4;
    }
    let sz = 1usize << (flags & 3);
    let len = le(b, p, sz)? as usize;
    p += sz;
    let parse = |start: usize, end: usize| {
        let mut out = Vec::new();
        let mut q = start;
        while q + 4 <= end {
            let (Some(&t), Some(size)) = (b.get(q), le(b, q + 1, 2)) else {
                break;
            };
            q += 4 + if flags & 4 != 0 { 2 } else { 0 };
            out.push((t, q, size as usize));
            q += size as usize;
        }
        out
    };
    let mut all = parse(p, p + len);
    let mut k = 0;
    while let Some(&(t, q, _)) = all.get(k) {
        k += 1;
        if t == 0x10
            && let (Some(addr), Some(n)) = (le(b, q, 8), le(b, q + 8, 8))
            && b.get(addr as usize..addr as usize + 4) == Some(b"OCHK")
        {
            let more = parse(addr as usize + 4, (addr + n) as usize - 4);
            all.extend(more);
        }
    }
    Some(all)
}

/// The dataset of `b` (an HDF5 file) whose attributes mention `name`:
/// 360 x 720 little-endian floats in one unfiltered chunk.
fn hdf5_grid(b: &[u8], name: &[u8]) -> Result<Vec<f32>, String> {
    let n = LI * LJ;
    let mut at = 0;
    while let Some(i) = b.get(at..).and_then(|s| s.windows(4).position(|w| w == b"OHDR")) {
        let o = at + i;
        at = o + 4;
        let Some(msgs) = hdf5_messages(b, o) else { continue };
        let attrs = msgs.iter().filter(|m| m.0 == 0x0C).any(|&(_, q, s)| b.get(q..q + s).is_some_and(|a| a.windows(name.len()).any(|w| w == name)));
        if !attrs {
            continue;
        }
        // Data layout version 3, chunked: the v1 B-tree of its chunks.
        let Some(&(_, q, _)) = msgs.iter().find(|m| m.0 == 0x08) else { continue };
        if b.get(q) != Some(&3) || b.get(q + 1) != Some(&2) {
            continue;
        }
        let tree = le(b, q + 3, 8).ok_or("hdf5: short layout")? as usize;
        if b.get(tree..tree + 4) != Some(b"TREE") {
            return Err("hdf5: no chunk tree".into());
        }
        let key = tree + 24;
        let size = le(b, key, 4).ok_or("hdf5: short key")? as usize;
        let mask = le(b, key + 4, 4).ok_or("hdf5: short key")?;
        let addr = le(b, key + 32, 8).ok_or("hdf5: short key")? as usize;
        if size != n * 4 || mask != 0 {
            return Err(format!("hdf5: a chunk of {size} bytes, filters {mask}"));
        }
        let raw = b.get(addr..addr + size).ok_or("hdf5: chunk outside the file")?;
        return Ok(raw.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect());
    }
    Err(format!("hdf5: no dataset {}", String::from_utf8_lossy(name)))
}

pub fn lightning() -> Result<Lightning, String> {
    let bytes = cache().get("LISOTD_HRFC_V2.3.2015.nc", HRFC)?;
    if !bytes.starts_with(b"\x89HDF") {
        return Err("lis/otd: not an HDF5 file".into());
    }
    let south_first = hdf5_grid(&bytes, b"Combined Flash Rate Climatology")?;
    let mut rate = vec![0f32; LI * LJ];
    let mut total = 0.0f64;
    for (j, row) in south_first.chunks(LI).enumerate() {
        let lat = -89.75 + 0.5 * j as f64;
        let north = LJ - 1 - j;
        // Cell area, km^2.
        let area = (0.5f64.to_radians() * 6371.0).powi(2) * lat.to_radians().cos();
        for (i, v) in row.iter().enumerate() {
            let v = if v.is_finite() && *v < 1e30 && *v >= 0.0 { *v } else { 0.0 };
            if let Some(d) = rate.get_mut(north * LI + i) {
                *d = v;
            }
            total += f64::from(v) * area;
        }
    }
    Ok(Lightning {
        rate,
        per_second: total / (365.25 * 86400.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_lines_give_ranges() {
        let idx = "1:0:d=2022092812:PRMSL:mean sea level:anl:\n2:292155:d=2022092812:CLWMR:1 hybrid level:anl:\n3:321613:d=x:TCDC:entire atmosphere:anl:\n4:400000:d=x:HGT:cloud ceiling:anl:\n";
        let r = index_ranges(idx, &[":PRMSL:mean sea level:", ":TCDC:entire atmosphere:"]).unwrap();
        assert_eq!(r, vec![(0, 292154), (321613, 399999)]);
        assert!(index_ranges(idx, &[":HGT:cloud ceiling:"]).is_err(), "the last field has no end");
    }

    #[test]
    fn track_times_and_rows() {
        assert_eq!(track_hours("2022-09-28 19:05:00"), Some(5.0 * 24.0 + 19.0 + 5.0 / 60.0));
        assert_eq!(track_hours("2022-10-01 00:00:00"), Some(8.0 * 24.0));
        let csv = "SID,ISO_TIME,USA_LAT,USA_LON,USA_WIND,USA_PRES,USA_SSHS,USA_RMW,USA_RECORD\n , , , , , , , , \n";
        let mut text = csv.to_string();
        for i in 0..12 {
            text.push_str(&format!("{IAN},2022-09-28 {:02}:00:00,26.{i},-82.0,140,937,5,20,{}\n", i, if i == 3 { "L" } else { " " }));
        }
        let t = parse_track(&text, IAN).unwrap();
        assert_eq!(t.len(), 12);
        assert!(t[3].landfall && !t[2].landfall);
        assert_eq!((t[0].wind, t[0].pres, t[0].cat), (140.0, 937.0, 5));
    }

    fn timed<T>(name: &str, f: impl FnOnce() -> Result<T, String>) -> T {
        let t0 = std::time::Instant::now();
        let v = f().unwrap();
        println!("{name}: {:.2}s", t0.elapsed().as_secs_f32());
        v
    }

    /// The real files (downloads on the first run).
    #[test]
    #[ignore]
    fn real_data() {
        let track = timed("ian", ian);
        let peak = track.iter().fold(0.0f64, |m, f| m.max(f.wind));
        let low = track.iter().fold(2000.0f64, |m, f| m.min(f.pres));
        println!("ian: {} fixes, peak {peak} kt, {low} hPa", track.len());
        assert!(peak >= 135.0 && low <= 940.0);
        assert!(track.iter().any(|f| f.landfall && f.lon > -83.0 && f.lat > 26.0));
        // The score's copy of the track is the file's.
        for (h, kt, hpa) in crate::story::IAN_TRACK {
            let f = track.iter().find(|f| (f.hours - h).abs() < 0.01);
            assert!(f.is_some_and(|f| f.wind == kt && f.pres == hpa), "{h}: {f:?}");
        }
        let l = timed("lightning", lightning);
        let at = |lat: f64, lon: f64| {
            let j = ((90.0 - lat) / 0.5) as usize;
            let i = ((lon + 180.0) / 0.5) as usize;
            l.rate[j * LI + i]
        };
        println!("flashes a second {:.1}, maracaibo {}, sahara {}, nyc {}", l.per_second, at(9.75, -71.6), at(23.0, 10.0), at(40.75, -73.99));
        assert!(at(9.75, -71.6) > 100.0 && at(23.0, 10.0) < 5.0);
        assert!((35.0..60.0).contains(&l.per_second));
        let s = timed("sky", sky);
        let at = |t: usize, lat: f64, lon: f64| {
            let j = ((90.0 - lat) / 0.5).round() as usize;
            let i = (lon.rem_euclid(360.0) / 0.5).round() as usize;
            s.cells[t * NI * NJ + j * NI + i]
        };
        // 28 September 12 UTC is time 22: Ian's low off south-west Florida.
        let ian = at(22, 26.0, -82.7);
        let calm = at(22, 30.0, -40.0);
        println!("ian {ian:?}, calm {calm:?}");
        assert!(ian[2] < 990.0 && ian[0] > 0.9);
        assert!(calm[2] > 1005.0);
        let w = timed("winds", winds);
        let fastest = w.cells.iter().map(|c| (c[0] * c[0] + c[1] * c[1]).sqrt()).fold(0.0f32, f32::max);
        println!("fastest jet {fastest:.1} m/s");
        assert!((50.0..120.0).contains(&fastest));
        let rain = s.cells.iter().map(|c| c[1]).fold(0.0f32, f32::max);
        println!("heaviest rain {rain:.1} mm/h");
        assert!(rain > 5.0);
    }
}
