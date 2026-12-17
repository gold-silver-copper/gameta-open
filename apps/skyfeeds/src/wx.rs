//! Airport weather and hazards from NOAA's Aviation Weather Center: every
//! METAR in the world (its gzip'd cache file, rebuilt each minute and
//! meant for bulk use), TAFs round the view (its data API), and SIGMETs,
//! AIRMETs (G-AIRMETs) and international SIGMETs as polygons.

use crate::astro::iso_unix;
use crate::geo::{self, LatLon};
use crate::reference::csv_fields;
use serde_json::Value;

pub const METARS: &str = "https://aviationweather.gov/data/cache/metars.cache.csv.gz";
pub const API: &str = "https://aviationweather.gov/api/data";

/// One observation.
#[derive(Clone, Debug, PartialEq)]
pub struct Metar {
    pub station: String,
    /// Observed, Unix seconds.
    pub time: f64,
    pub pos: LatLon,
    pub elevation_m: Option<f64>,
    pub temp_c: Option<f64>,
    pub dewpoint_c: Option<f64>,
    /// Degrees the wind blows from; none when variable or calm.
    pub wind_dir: Option<f64>,
    pub wind_kt: Option<f64>,
    pub gust_kt: Option<f64>,
    /// Statute miles ("6+" read as 6, 10+ as 10).
    pub visibility_mi: Option<f64>,
    /// Altimeter setting, hPa.
    pub altimeter_hpa: Option<f64>,
    /// Present weather ("-RA BR").
    pub weather: Option<String>,
    /// Cloud layers: cover ("FEW", "BKN", "OVC") and base, feet above
    /// ground.
    pub clouds: Vec<(String, Option<f64>)>,
    /// VFR, MVFR, IFR or LIFR.
    pub category: Option<String>,
    pub raw: String,
}

fn number(s: &str) -> Option<f64> {
    s.trim().trim_end_matches('+').parse().ok()
}

/// The METAR cache CSV (gunzip'd).
pub fn parse_metars(text: &[u8]) -> Result<Vec<Metar>, String> {
    let text = String::from_utf8_lossy(text);
    let mut lines = text.lines().skip_while(|l| !l.starts_with("raw_text"));
    let head = csv_fields(lines.next().ok_or("metars: no header")?);
    let col = |n: &str| head.iter().position(|h| h == n);
    let all = |n: &str| {
        head.iter()
            .enumerate()
            .filter(|(_, h)| *h == n)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    let need = |n: &str| col(n).ok_or(format!("metars: no {n} column"));
    let (raw, id, time, lat, lon) = (
        need("raw_text")?,
        need("station_id")?,
        need("observation_time")?,
        need("latitude")?,
        need("longitude")?,
    );
    let (covers, bases) = (all("sky_cover"), all("cloud_base_ft_agl"));
    let mut out = Vec::new();
    for l in lines {
        let f = csv_fields(l);
        let g = |i: Option<usize>| {
            i.and_then(|i| f.get(i))
                .map(String::as_str)
                .filter(|s| !s.is_empty())
        };
        let n = |name: &str| g(col(name)).and_then(number);
        let (Some(station), Some(t), Some(la), Some(lo)) = (
            g(Some(id)),
            g(Some(time)).and_then(iso_unix),
            g(Some(lat)).and_then(number),
            g(Some(lon)).and_then(number),
        ) else {
            continue;
        };
        // Unplaced stations come at -99.99.
        if la.abs() > 90.0 || lo.abs() > 180.0 {
            continue;
        }
        let speed = n("wind_speed_kt");
        let clouds = covers
            .iter()
            .zip(&bases)
            .filter_map(|(&c, &b)| Some((g(Some(c))?.to_string(), g(Some(b)).and_then(number))))
            .collect();
        out.push(Metar {
            station: station.to_string(),
            time: t,
            pos: LatLon::new(la, lo),
            elevation_m: n("elevation_m"),
            temp_c: n("temp_c"),
            dewpoint_c: n("dewpoint_c"),
            // 0 is calm or variable; a north wind is 360.
            wind_dir: n("wind_dir_degrees").filter(|d| *d > 0.0),
            wind_kt: speed,
            gust_kt: n("wind_gust_kt"),
            visibility_mi: n("visibility_statute_mi"),
            altimeter_hpa: n("altim_in_hg").map(|x| x * 33.8639),
            weather: g(col("wx_string")).map(str::to_string),
            clouds,
            category: g(col("flight_category")).map(str::to_string),
            raw: g(Some(raw)).unwrap_or("").to_string(),
        });
    }
    if out.is_empty() {
        return Err("metars: none".into());
    }
    Ok(out)
}

/// The METAR nearest `p` (a fresh one: observed within `max_age`
/// seconds of `now`), and its distance in metres.
pub fn nearest_metar(list: &[Metar], p: LatLon, now: f64, max_age: f64) -> Option<(&Metar, f64)> {
    list.iter()
        .filter(|m| now - m.time < max_age)
        .map(|m| (m, geo::distance(p, m.pos)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

impl Metar {
    /// "KSAN 17C, wind 280 at 8 kt, 10 mi, FEW 3000 ft, VFR".
    pub fn summary(&self) -> String {
        let mut v = vec![self.station.clone()];
        if let Some(t) = self.temp_c {
            v.push(format!("{t:.0}C"));
        }
        match (self.wind_dir, self.wind_kt) {
            (_, Some(s)) if s < 0.5 => v.push("calm".into()),
            (Some(d), Some(s)) => v.push(format!(
                "wind {d:03.0} at {s:.0} kt{}",
                self.gust_kt
                    .map(|g| format!(" gusting {g:.0}"))
                    .unwrap_or_default()
            )),
            (None, Some(s)) => v.push(format!("wind variable at {s:.0} kt")),
            _ => {}
        }
        if let Some(x) = self.visibility_mi {
            v.push(format!("{x:.0} mi"));
        }
        if let Some(w) = &self.weather {
            v.push(w.clone());
        }
        if let Some((c, b)) = self.clouds.first() {
            v.push(b.map_or(c.clone(), |b| format!("{c} {b:.0} ft")));
        }
        if let Some(c) = &self.category {
            v.push(c.clone());
        }
        v.join(", ")
    }
}

// ---------------------------------------------------------------- TAFs

#[derive(Clone, Debug, PartialEq)]
pub struct TafPeriod {
    pub from: f64,
    pub to: f64,
    /// "FM", "BECMG", "TEMPO", "PROB"; none for the first.
    pub change: Option<String>,
    pub probability: Option<f64>,
    pub wind_dir: Option<f64>,
    pub wind_kt: Option<f64>,
    pub gust_kt: Option<f64>,
    pub visibility_mi: Option<f64>,
    pub weather: Option<String>,
    pub clouds: Vec<(String, Option<f64>)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Taf {
    pub station: String,
    pub name: Option<String>,
    pub pos: LatLon,
    pub issued: Option<f64>,
    pub from: f64,
    pub to: f64,
    pub periods: Vec<TafPeriod>,
    pub raw: String,
}

/// A number that may come as a string.
fn num(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    v.as_f64().or_else(|| v.as_str().and_then(number))
}

fn string(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn clouds(v: Option<&Value>) -> Vec<(String, Option<f64>)> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| Some((string(c.get("cover"))?, num(c.get("base")))))
                .collect()
        })
        .unwrap_or_default()
}

/// The data API's TAFs (`/taf?format=json`).
pub fn parse_tafs(bytes: &[u8]) -> Result<Vec<Taf>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("tafs: {e}"))?;
    let list = v.as_array().ok_or("tafs: not a list")?;
    Ok(list
        .iter()
        .filter_map(|t| {
            Some(Taf {
                station: string(t.get("icaoId"))?,
                name: string(t.get("name")),
                pos: LatLon::new(num(t.get("lat"))?, num(t.get("lon"))?),
                issued: t
                    .get("issueTime")
                    .and_then(Value::as_str)
                    .and_then(iso_unix),
                from: num(t.get("validTimeFrom"))?,
                to: num(t.get("validTimeTo"))?,
                raw: string(t.get("rawTAF")).unwrap_or_default(),
                periods: t
                    .get("fcsts")
                    .and_then(Value::as_array)
                    .map(|fs| {
                        fs.iter()
                            .filter_map(|f| {
                                Some(TafPeriod {
                                    from: num(f.get("timeFrom"))?,
                                    to: num(f.get("timeTo"))?,
                                    change: string(f.get("fcstChange")),
                                    probability: num(f.get("probability")),
                                    wind_dir: num(f.get("wdir")),
                                    wind_kt: num(f.get("wspd")),
                                    gust_kt: num(f.get("wgst")),
                                    visibility_mi: num(f.get("visib")),
                                    weather: string(f.get("wxString")),
                                    clouds: clouds(f.get("clouds")),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect())
}

// ---------------------------------------------------------------- hazards

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    /// A US SIGMET (convective, turbulence, icing...).
    Sigmet,
    /// A US AIRMET in the old text form.
    Airmet,
    /// A graphical AIRMET (US).
    GAirmet,
    /// An international SIGMET.
    IntlSigmet,
}

/// A hazard area.
#[derive(Clone, Debug, PartialEq)]
pub struct Hazard {
    pub kind: HazardKind,
    /// "CONVECTIVE", "TURB", "ICE", "IFR", "MT_OBSC", "VA", "TS", "TC"...
    pub hazard: String,
    pub severity: Option<String>,
    /// The polygon (or line), lat/lon.
    pub area: Vec<LatLon>,
    /// Feet; none for "from the surface" or unknown.
    pub base_ft: Option<f64>,
    pub top_ft: Option<f64>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Where it's issued ("SEFG GUAYAQUIL").
    pub region: Option<String>,
    pub raw: String,
}

fn coords(v: Option<&Value>) -> Vec<LatLon> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| Some(LatLon::new(num(c.get("lat"))?, num(c.get("lon"))?)))
                .collect()
        })
        .unwrap_or_default()
}

/// `/airsigmet?format=json`: US SIGMETs and AIRMETs.
pub fn parse_airsigmets(bytes: &[u8]) -> Result<Vec<Hazard>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("airsigmet: {e}"))?;
    let list = v.as_array().ok_or("airsigmet: not a list")?;
    Ok(list
        .iter()
        .filter_map(|h| {
            let kind = match h.get("airSigmetType").and_then(Value::as_str) {
                Some("AIRMET") => HazardKind::Airmet,
                _ => HazardKind::Sigmet,
            };
            let area = coords(h.get("coords"));
            (area.len() >= 2).then(|| Hazard {
                kind,
                hazard: string(h.get("hazard")).unwrap_or_default(),
                severity: num(h.get("severity")).map(|s| format!("{s:.0}")),
                area,
                base_ft: num(h.get("altitudeLow1")).or(num(h.get("altitudeLow2"))),
                top_ft: num(h.get("altitudeHi2")).or(num(h.get("altitudeHi1"))),
                from: num(h.get("validTimeFrom")),
                to: num(h.get("validTimeTo")),
                region: string(h.get("icaoId")),
                raw: string(h.get("rawAirSigmet")).unwrap_or_default(),
            })
        })
        .collect())
}

/// `/isigmet?format=json`: international SIGMETs.
pub fn parse_isigmets(bytes: &[u8]) -> Result<Vec<Hazard>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("isigmet: {e}"))?;
    let list = v.as_array().ok_or("isigmet: not a list")?;
    Ok(list
        .iter()
        .filter_map(|h| {
            let area = coords(h.get("coords"));
            (area.len() >= 2).then(|| Hazard {
                kind: HazardKind::IntlSigmet,
                hazard: string(h.get("hazard")).unwrap_or_default(),
                severity: string(h.get("qualifier")),
                area,
                base_ft: num(h.get("base")).filter(|b| *b > 0.0),
                top_ft: num(h.get("top")),
                from: num(h.get("validTimeFrom")),
                to: num(h.get("validTimeTo")),
                region: string(h.get("firName")),
                raw: string(h.get("rawSigmet")).unwrap_or_default(),
            })
        })
        .collect())
}

/// A G-AIRMET level: hundreds of feet ("100" is 10,000 ft), "SFC" the
/// surface, "FZL" the freezing level (unknown here).
fn level(v: Option<&Value>) -> Option<f64> {
    num(v).map(|x| x * 100.0)
}

/// `/gairmet?format=json`: graphical AIRMETs (each forecast hour its own
/// area; the freezing-level contours are left out).
pub fn parse_gairmets(bytes: &[u8]) -> Result<Vec<Hazard>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("gairmet: {e}"))?;
    let list = v.as_array().ok_or("gairmet: not a list")?;
    Ok(list
        .iter()
        .filter(|h| {
            !h.get("hazard")
                .and_then(Value::as_str)
                .unwrap_or("")
                .contains("FZLVL")
        })
        .filter_map(|h| {
            let area = coords(h.get("coords"));
            let valid = h
                .get("validTime")
                .and_then(Value::as_str)
                .and_then(iso_unix);
            (area.len() >= 2).then(|| Hazard {
                kind: HazardKind::GAirmet,
                hazard: string(h.get("hazard")).unwrap_or_default(),
                severity: string(h.get("severity")),
                area,
                base_ft: level(h.get("base")),
                top_ft: level(h.get("top")),
                from: valid,
                to: num(h.get("expireTime")),
                region: string(h.get("product")),
                raw: String::new(),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metars_read() {
        let m = parse_metars(
            &crate::net::gunzip(include_bytes!("../samples/metars.cache.csv.gz")).unwrap(),
        )
        .unwrap();
        assert!(
            m.iter().all(|x| x.pos.lat.abs() <= 90.0),
            "unplaced stations dropped"
        );
        let c = m.iter().find(|x| x.station == "CYAH").unwrap();
        assert_eq!(
            (c.temp_c, c.wind_dir, c.wind_kt, c.visibility_mi),
            (Some(-3.0), Some(10.0), Some(5.0), Some(2.5))
        );
        assert_eq!(c.clouds, vec![("OVC".to_string(), Some(1100.0))]);
        assert_eq!(
            (c.category.as_deref(), c.weather.as_deref()),
            (Some("IFR"), Some("-SN"))
        );
        assert!((c.altimeter_hpa.unwrap() - 1015.9).abs() < 0.1);
        let k = m.iter().find(|x| x.station == "KSAN").unwrap();
        let (n, d) = nearest_metar(&m, geo::SAN_DIEGO, k.time, 7200.0).unwrap();
        assert_eq!(n.station, "KSAN");
        assert!(d < 5000.0);
        assert!(n.summary().starts_with("KSAN"));
    }

    #[test]
    fn tafs_read() {
        let t = parse_tafs(include_bytes!("../samples/taf.json")).unwrap();
        let san = &t[0];
        assert_eq!(san.station, "KSAN");
        assert!(san.periods.len() > 3 && san.to > san.from);
        assert_eq!(san.periods[1].change.as_deref(), Some("FM"));
        assert_eq!(san.periods[1].wind_dir, None, "VRB");
        assert_eq!(san.periods[0].clouds[0], ("SCT".to_string(), Some(3000.0)));
    }

    #[test]
    fn hazards_read() {
        let a = parse_airsigmets(include_bytes!("../samples/airsigmet.json")).unwrap();
        let turb = a.iter().find(|h| h.hazard == "TURB").unwrap();
        assert_eq!(
            (turb.kind, turb.base_ft, turb.top_ft),
            (HazardKind::Sigmet, Some(20000.0), Some(31000.0))
        );
        assert!(turb.area.len() >= 4);
        assert!(geo::inside(LatLon::new(39.0, -108.0), &turb.area));
        let i = parse_isigmets(include_bytes!("../samples/isigmet.json")).unwrap();
        assert!(
            i.iter()
                .any(|h| h.hazard == "VA" && h.region.as_deref() == Some("SEFG GUAYAQUIL"))
        );
        let g = parse_gairmets(include_bytes!("../samples/gairmet.json")).unwrap();
        let lo = g.iter().find(|h| h.hazard == "TURB-LO").unwrap();
        assert_eq!((lo.base_ft, lo.top_ft), (None, Some(10000.0)));
        assert!(g.iter().all(|h| !h.hazard.contains("FZLVL")));
    }
}
