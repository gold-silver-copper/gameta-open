//! The sea: NOAA's buoys and coastal stations (the National Data Buoy
//! Center's latest observation of every station, one small text file),
//! and the tides (NOAA CO-OPS: predictions and the water level now, San
//! Diego Bay by default). Public domain.

use crate::geo::LatLon;
use serde_json::Value;

/// Every station's latest report (about 100 KB, refreshed every 5 min).
pub const NDBC: &str = "https://www.ndbc.noaa.gov/data/latest_obs/latest_obs.txt";
pub const COOPS: &str = "https://api.tidesandcurrents.noaa.gov/api/prod/datagetter";
/// San Diego, Quarantine Station (the bay).
pub const SAN_DIEGO_TIDES: &str = "9410170";
/// Where that station is (the Broadway Pier, San Diego Bay).
pub const SAN_DIEGO_TIDES_AT: LatLon = LatLon {
    lat: 32.7142,
    lon: -117.1736,
};

/// One station's latest report; every value may be missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Buoy {
    pub id: String,
    pub at: LatLon,
    pub time: f64,
    /// Wind from (degrees), speed and gust (m/s).
    pub wind_from: Option<f64>,
    pub wind: Option<f64>,
    pub gust: Option<f64>,
    /// Significant wave height (m), dominant period (s) and the direction
    /// the waves come from.
    pub waves_m: Option<f64>,
    pub period_s: Option<f64>,
    pub waves_from: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub air_c: Option<f64>,
    pub water_c: Option<f64>,
    pub visibility_nmi: Option<f64>,
}

impl Buoy {
    /// "Waves 2.6 m (8 ft) every 13 s from the west; water 24 C".
    pub fn plain(&self) -> String {
        let mut parts = Vec::new();
        if let Some(h) = self.waves_m {
            let mut s = format!("waves {h:.1} m ({:.0} ft)", h / 0.3048);
            if let Some(p) = self.period_s {
                s.push_str(&format!(" every {p:.0} s"));
            }
            if let Some(d) = self.waves_from {
                s.push_str(&format!(" from the {}", crate::words::direction(d)));
            }
            parts.push(s);
        }
        if let Some(w) = self.wind {
            let kt = w / 0.514_444;
            if let Some(w) =
                crate::words::wind(self.wind_from, Some(kt), self.gust.map(|g| g / 0.514_444))
            {
                parts.push(w);
            }
        }
        if let Some(t) = self.water_c {
            parts.push(format!("water {t:.0} C"));
        }
        if let Some(t) = self.air_c {
            parts.push(format!("air {t:.0} C"));
        }
        let mut s = parts.join("; ");
        if let Some(c) = s.get(..1) {
            s = c.to_uppercase() + s.get(1..).unwrap_or("");
        }
        s
    }
}

pub fn parse_ndbc(bytes: &[u8]) -> Result<Vec<Buoy>, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines();
    let head = lines.next().ok_or("ndbc: empty")?;
    let cols: Vec<&str> = head.trim_start_matches('#').split_whitespace().collect();
    let col = |name: &str| cols.iter().position(|c| *c == name);
    let need = |name: &str| col(name).ok_or_else(|| format!("ndbc: no {name} column"));
    let (stn, lat, lon) = (need("STN")?, need("LAT")?, need("LON")?);
    let (yy, mo, dd, hh, mi) = (
        need("YYYY")?,
        need("MM")?,
        need("DD")?,
        need("hh")?,
        need("mm")?,
    );
    Ok(lines
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let num = |c: Option<usize>| -> Option<f64> {
                f.get(c?)?.trim_start_matches('+').parse().ok()
            };
            let int = |c: usize| f.get(c)?.parse::<i64>().ok();
            let days = crate::astro::days_from_civil(
                int(yy)?,
                u32::try_from(int(mo)?).ok()?,
                u32::try_from(int(dd)?).ok()?,
            );
            let time = days as f64 * 86_400.0 + int(hh)? as f64 * 3600.0 + int(mi)? as f64 * 60.0;
            Some(Buoy {
                id: f.get(stn)?.to_string(),
                at: LatLon::new(num(Some(lat))?, num(Some(lon))?),
                time,
                wind_from: num(col("WDIR")),
                wind: num(col("WSPD")),
                gust: num(col("GST")),
                waves_m: num(col("WVHT")),
                period_s: num(col("DPD")).filter(|p| *p > 0.0),
                waves_from: num(col("MWD")),
                pressure_hpa: num(col("PRES")),
                air_c: num(col("ATMP")),
                water_c: num(col("WTMP")),
                visibility_nmi: num(col("VIS")),
            })
        })
        .collect())
}

/// A high or low tide.
#[derive(Clone, Debug, PartialEq)]
pub struct Tide {
    pub time: f64,
    pub high: bool,
    /// Above mean lower low water, feet.
    pub feet: f64,
}

/// The highs and lows from `now` over `hours` at `station`.
pub fn tides_url(station: &str, now: f64, hours: u32) -> String {
    let (y, m, d) = crate::astro::civil((now / 86_400.0).floor() as i64);
    format!(
        "{COOPS}?station={station}&product=predictions&datum=MLLW&interval=hilo&units=english&time_zone=gmt&format=json&begin_date={y:04}{m:02}{d:02}&range={hours}&application=skywatch"
    )
}

/// The water level now (metres above MLLW).
pub fn level_url(station: &str) -> String {
    format!(
        "{COOPS}?station={station}&product=water_level&datum=MLLW&units=metric&time_zone=gmt&format=json&date=latest&application=skywatch"
    )
}

fn coops_error(v: &Value) -> Option<String> {
    v.pointer("/error/message")
        .and_then(Value::as_str)
        .map(str::to_string)
}

pub fn parse_tides(bytes: &[u8]) -> Result<Vec<Tide>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("tides: {e}"))?;
    if let Some(e) = coops_error(&v) {
        return Err(format!("tides: {e}"));
    }
    let p = v
        .get("predictions")
        .and_then(Value::as_array)
        .ok_or("tides: no predictions")?;
    Ok(p.iter()
        .filter_map(|t| {
            Some(Tide {
                time: crate::astro::iso_unix(t.get("t")?.as_str()?)?,
                high: t.get("type")?.as_str()? == "H",
                feet: t.get("v")?.as_str()?.parse().ok()?,
            })
        })
        .collect())
}

/// The latest water level: (time, metres above MLLW, station name).
pub fn parse_level(bytes: &[u8]) -> Result<(f64, f64, String), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("water level: {e}"))?;
    if let Some(e) = coops_error(&v) {
        return Err(format!("water level: {e}"));
    }
    let d = v.pointer("/data/0").ok_or("water level: no data")?;
    let s = |k: &str| d.get(k).and_then(Value::as_str);
    let time = s("t")
        .and_then(crate::astro::iso_unix)
        .ok_or("water level: no time")?;
    let m = s("v")
        .and_then(|x| x.parse().ok())
        .ok_or("water level: no value")?;
    let name = v
        .pointer("/metadata/name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok((time, m, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buoys_read() {
        let b = parse_ndbc(include_bytes!("../samples/ndbc_latest.txt")).unwrap();
        assert!(b.len() >= 6);
        let t = b.iter().find(|b| b.id == "46225").unwrap();
        assert!(
            t.waves_m.is_some_and(|h| h > 0.0) && t.wind.is_none(),
            "a wave buoy: no wind"
        );
        assert!(
            t.plain()
                .starts_with("Waves 2.6 m (9 ft) every 13 s from the west; water 24 C"),
            "{}",
            t.plain()
        );
        let lj = b.iter().find(|b| b.id == "LJAC1").unwrap();
        assert!(
            lj.pressure_hpa
                .is_some_and(|p| (950.0..1060.0).contains(&p))
        );
        assert!(b.iter().all(|b| b.time > 1.7e9));
    }

    #[test]
    fn tides_read() {
        let t = parse_tides(include_bytes!("../samples/coops_tides.json")).unwrap();
        assert!(t.len() >= 2);
        assert!(t.iter().any(|t| t.high) && t.iter().any(|t| !t.high));
        let (time, m, name) = parse_level(include_bytes!("../samples/coops_level.json")).unwrap();
        assert!(time > 1.7e9 && (-1.0..4.0).contains(&m));
        assert_eq!(name, "San Diego");
        assert!(parse_tides(br#"{"error":{"message":"No data"}}"#).is_err());
        assert!(tides_url(SAN_DIEGO_TIDES, 0.0, 48).contains("begin_date=19700101&range=48"));
    }
}
