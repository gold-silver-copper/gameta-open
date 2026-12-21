//! VOYAGERS' data, downloaded once into the demo's `data/` directory:
//!
//! - [`logbooks`]: CLIWOC 2.1, the Climatological Database for the
//!   World's Oceans: 260,631 positions from 1,973 ships' logbooks, 1662 to
//!   1855 (García-Herrera et al. 2005, CC BY 3.0), as "CLIWOC Slim" (D.
//!   Arribas-Bel 2020, figshare 10.6084/m9.figshare.11941224, CC BY 4.0).
//! - [`horizons`]: JPL Horizons state vectors (public domain): the
//!   Voyagers and the planets round the Sun, the Voyagers past Jupiter and
//!   Saturn with their moons, and the Moon round the Earth in July 1969.
//! - [`moon_map`], [`jupiter_map`]: NASA's LROC colour map of the Moon
//!   (SVS 4720) and Cassini's map of Jupiter (PIA07782), public domain.
//!
//! Positions are in the engine's ecliptic axes: x to the vernal equinox,
//! y to the north ecliptic pole, z = -(ecliptic Y) (right-handed, y up).

use crate::voyagers::sqlite::{Db, Value};
use engine::data::Cache;
use glam::DVec3;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    crate::shared::cache::dir("voyagers")
}

fn cache() -> Cache {
    crate::shared::cache::cache("voyagers")
}

// ---------------------------------------------------------------- dates

/// Days since 1970-01-01 of a proleptic Gregorian date (H. Hinnant's
/// days-from-civil).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The Julian date of a UTC (or TDB: the demo does not tell them apart)
/// calendar moment.
pub fn jd(y: i64, m: i64, d: i64, hours: f64) -> f64 {
    days_from_civil(y, m, d) as f64 + 2_440_587.5 + hours / 24.0
}

/// The calendar date of Julian date `jd`: year, month, day, hours.
pub fn civil(jd: f64) -> (i64, i64, i64, f64) {
    let days = jd - 2_440_587.5;
    let z = days.floor() as i64 + 719_468;
    let hours = (days - days.floor()) * 24.0;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, hours)
}

/// A decimal year (negative is BC, astronomically: 1 BC is 0) as a
/// Julian date.
pub fn jd_of_year(year: f64) -> f64 {
    2_451_545.0 + (year - 2000.0) * 365.25
}

// ---------------------------------------------------------------- ephemerides

/// Positions at Julian dates, ascending.
#[derive(Clone, Debug, Default)]
pub struct Ephem {
    pub jd: Vec<f64>,
    pub pos: Vec<DVec3>,
}

impl Ephem {
    /// Where it is at `jd` (Catmull-Rom between the samples, held at the
    /// ends).
    pub fn at(&self, jd: f64) -> DVec3 {
        let n = self.jd.len();
        let i = self.jd.partition_point(|&x| x <= jd);
        if i == 0 {
            return self.pos.first().copied().unwrap_or(DVec3::ZERO);
        }
        if i >= n {
            return self.pos.last().copied().unwrap_or(DVec3::ZERO);
        }
        let get = |k: usize| self.pos.get(k.min(n - 1)).copied().unwrap_or(DVec3::ZERO);
        let (a, b) = (
            self.jd.get(i - 1).copied().unwrap_or(jd),
            self.jd.get(i).copied().unwrap_or(jd),
        );
        let u = ((jd - a) / (b - a).max(1e-12)).clamp(0.0, 1.0);
        let p1 = get(i - 1);
        let p2 = get(i);
        let p0 = if i >= 2 { get(i - 2) } else { p1 * 2.0 - p2 };
        let p3 = if i + 1 < n { get(i + 1) } else { p2 * 2.0 - p1 };
        let (u2, u3) = (u * u, u * u * u);
        (p1 * 2.0
            + (p2 - p0) * u
            + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * u2
            + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * u3)
            * 0.5
    }

    pub fn first_jd(&self) -> f64 {
        self.jd.first().copied().unwrap_or(0.0)
    }

    pub fn last_jd(&self) -> f64 {
        self.jd.last().copied().unwrap_or(0.0)
    }
}

/// Ecliptic J2000 (X, Y, Z) in the engine's y-up ecliptic axes.
pub fn ecl(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, z, -y)
}

/// The rows between `$$SOE` and `$$EOE` of a Horizons vector table in CSV
/// (JD, date, X, Y, Z, ...).
pub fn parse_horizons(text: &str) -> Result<Ephem, String> {
    let start = text
        .find("$$SOE")
        .ok_or("horizons: no $$SOE (an error from Horizons?)")?;
    let end = text.find("$$EOE").ok_or("horizons: no $$EOE")?;
    let body = text.get(start + 5..end).ok_or("horizons: bad table")?;
    let mut e = Ephem::default();
    for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let num = |i: usize| -> Result<f64, String> {
            f.get(i)
                .ok_or_else(|| format!("horizons: short row {line}"))?
                .parse::<f64>()
                .map_err(|err| format!("horizons: {err} in {line}"))
        };
        e.jd.push(num(0)?);
        e.pos.push(ecl(num(2)?, num(3)?, num(4)?));
    }
    if e.jd.len() < 2 {
        return Err("horizons: fewer than two rows".into());
    }
    Ok(e)
}

/// A Horizons request: the target, its centre, the span and step, and the
/// units ("AU-D" or "KM-S").
pub struct Query {
    pub name: &'static str,
    pub command: &'static str,
    pub center: &'static str,
    pub start: &'static str,
    pub stop: &'static str,
    pub step: &'static str,
    pub units: &'static str,
}

/// The positions `q` asks for, from JPL Horizons (cached as text).
pub fn horizons(q: &Query) -> Result<Ephem, String> {
    let enc = |s: &str| s.replace(' ', "%20");
    let url = format!(
        "https://ssd.jpl.nasa.gov/api/horizons.api?format=text&COMMAND=%27{}%27&OBJ_DATA=%27NO%27&MAKE_EPHEM=%27YES%27&EPHEM_TYPE=%27VECTORS%27&CENTER=%27{}%27&START_TIME=%27{}%27&STOP_TIME=%27{}%27&STEP_SIZE=%27{}%27&VEC_TABLE=%271%27&REF_PLANE=%27ECLIPTIC%27&CSV_FORMAT=%27YES%27&OUT_UNITS=%27{}%27",
        enc(q.command),
        enc(q.center),
        enc(q.start),
        enc(q.stop),
        enc(q.step),
        q.units
    );
    let name = format!("horizons_{}.txt", q.name);
    let bytes = cache().get(&name, &url)?;
    let text = String::from_utf8_lossy(&bytes);
    parse_horizons(&text).map_err(|e| {
        // Don't keep an answer that isn't a table.
        let _ = std::fs::remove_file(dir().join(&name));
        format!("{}: {e}", q.name)
    })
}

// ---------------------------------------------------------------- logbooks

/// One ship's log: its nation and its positions in date order.
pub struct Log {
    pub nation: Nation,
    /// (Julian date, latitude, longitude).
    pub fixes: Vec<(f64, f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nation {
    Britain,
    Netherlands,
    Spain,
    France,
    Other,
}

impl Nation {
    fn of(code: &str) -> Nation {
        match code.trim() {
            "UK" => Nation::Britain,
            "NL" => Nation::Netherlands,
            "ES" => Nation::Spain,
            "FR" => Nation::France,
            _ => Nation::Other,
        }
    }
}

const CLIWOC: &str = "https://ndownloader.figshare.com/files/21940248";

/// Every CLIWOC logbook position, grouped by ship (the `ID` column).
pub fn logbooks() -> Result<Vec<Log>, String> {
    let bytes = cache().get("cliwoc_slim.gpkg", CLIWOC)?;
    let db = Db::open(&bytes)?;
    let mut by_id: std::collections::BTreeMap<i64, Log> = std::collections::BTreeMap::new();
    // fid, geom, YR, MO, DY, HR, latitude, longitude, ID, C1, ...
    db.rows("cliwoc_slim", &mut |r: Vec<Value>| {
        let int = |i: usize| r.get(i).and_then(Value::int);
        let real = |i: usize| r.get(i).and_then(Value::real);
        let (Some(y), Some(m), Some(d), Some(lat), Some(lon), Some(id)) =
            (int(2), int(3), int(4), real(6), real(7), int(8))
        else {
            return Ok(());
        };
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) || lat.abs() > 90.0 || lon.abs() > 360.0
        {
            return Ok(());
        }
        let nation = Nation::of(r.get(9).and_then(Value::text).unwrap_or(""));
        let log = by_id.entry(id).or_insert_with(|| Log {
            nation,
            fixes: Vec::new(),
        });
        log.fixes.push((jd(y, m, d, 12.0), lat as f32, lon as f32));
        Ok(())
    })?;
    let mut logs: Vec<Log> = by_id.into_values().collect();
    for l in &mut logs {
        l.fixes.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    logs.retain(|l| l.fixes.len() >= 2);
    if logs.len() < 1000 {
        return Err(format!("CLIWOC: only {} logbooks read", logs.len()));
    }
    Ok(logs)
}

// ---------------------------------------------------------------- maps

const MOON_MAP: &str =
    "https://svs.gsfc.nasa.gov/vis/a000000/a004700/a004720/lroc_color_poles_1k.jpg";
const JUPITER_MAP: &str = "https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia07/pia07782/PIA07782.jpg";

/// An equirectangular map as RGBA and its size.
pub type Map = (Vec<u8>, [u32; 2]);

fn map(name: &str, url: &str) -> Result<Map, String> {
    let img = engine::data::jpeg(&cache().get(name, url)?, true)?;
    Ok((img.pixels, img.size))
}

/// The Moon in colour (LRO LROC WAC, NASA SVS 4720).
pub fn moon_map() -> Result<Map, String> {
    map("moon_lroc_1k.jpg", MOON_MAP)
}

/// Jupiter from Cassini, December 2000 (NASA/JPL/SSI, PIA07782).
pub fn jupiter_map() -> Result<Map, String> {
    map("jupiter_pia07782.jpg", JUPITER_MAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert!((jd(2000, 1, 1, 12.0) - 2_451_545.0).abs() < 1e-9);
        assert!((jd(1977, 9, 6, 0.0) - 2_443_392.5).abs() < 1e-9);
        assert_eq!(civil(2_443_392.5), (1977, 9, 6, 0.0));
        let (y, m, d, h) = civil(jd(1519, 9, 20, 6.0));
        assert_eq!((y, m, d), (1519, 9, 20));
        assert!((h - 6.0).abs() < 1e-6);
        assert!((jd_of_year(2000.0) - 2_451_545.0).abs() < 1e-9);
    }

    #[test]
    fn horizons_tables_parse() {
        let t = "junk\n$$SOE\n2443392.5, A.D. 1977-Sep-06, 1.0, 2.0, 3.0,\n2443422.5, A.D. 1977-Oct-06, 2.0, 2.0, 3.0,\n$$EOE\n";
        let e = parse_horizons(t).unwrap();
        assert_eq!(e.pos.first(), Some(&DVec3::new(1.0, 3.0, -2.0)));
        let mid = e.at(2_443_407.5);
        assert!((mid.x - 1.5).abs() < 1e-9, "{mid:?}");
        assert_eq!(e.at(0.0), DVec3::new(1.0, 3.0, -2.0));
    }
}
