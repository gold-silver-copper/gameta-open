//! Smoke and fire: NOAA's Hazard Mapping System (analysts drawing the
//! smoke plumes and checking the fires seen from satellites, each day,
//! public domain) and the US wildfire perimeters (WFIGS, the National
//! Interagency Fire Center's open data, public domain).

use crate::astro;
use crate::geo::LatLon;
use crate::kml;
use serde_json::Value;

pub const HMS: &str = "https://satepsanone.nesdis.noaa.gov/pub/FIRE/web/HMS";
pub const WFIGS: &str = "https://services3.arcgis.com/T4QMspbfLg3qTGWY/arcgis/rest/services/WFIGS_Interagency_Perimeters_Current/FeatureServer/0/query?where=1%3D1&outFields=poly_IncidentName,poly_GISAcres,attr_IncidentSize,attr_PercentContained,attr_IncidentTypeCategory,poly_DateCurrent,attr_FireDiscoveryDateTime&geometryPrecision=4&maxAllowableOffset=0.002&f=geojson";

/// "2026", "11", "20261113" of the UTC day `unix` is in.
fn day(unix: f64) -> (String, String, String) {
    let (y, m, d) = astro::civil((unix / 86_400.0).floor() as i64);
    (
        format!("{y:04}"),
        format!("{m:02}"),
        format!("{y:04}{m:02}{d:02}"),
    )
}

/// The day's smoke polygons (KML).
pub fn smoke_url(unix: f64) -> String {
    let (y, m, ymd) = day(unix);
    format!("{HMS}/Smoke_Polygons/KML/{y}/{m}/hms_smoke{ymd}.kml")
}

/// The day's checked fire detections (CSV).
pub fn fires_url(unix: f64) -> String {
    let (y, m, ymd) = day(unix);
    format!("{HMS}/Fire_Points/Text/{y}/{m}/hms_fire{ymd}.txt")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Density {
    Light,
    Medium,
    Heavy,
}

impl Density {
    pub fn plain(self) -> &'static str {
        match self {
            Density::Light => "light smoke, high up: a hazy sky",
            Density::Medium => "medium smoke: hazy, the sun dimmed",
            Density::Heavy => "thick smoke: poor visibility, the air unhealthy near the ground",
        }
    }
}

/// One smoke plume as an analyst drew it.
#[derive(Clone, Debug, PartialEq)]
pub struct Smoke {
    pub density: Density,
    pub area: Vec<LatLon>,
    /// The satellite images it was drawn from: their span (Unix).
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub satellite: Option<String>,
}

/// "2026317 1300UTC" (year, day of the year, time).
fn yday_time(s: &str) -> Option<f64> {
    let mut it = s.split_whitespace();
    let yd = it.next()?;
    let hm = it.next()?.trim_end_matches("UTC");
    let y: i64 = yd.get(..4)?.parse().ok()?;
    let doy: i64 = yd.get(4..)?.parse().ok()?;
    let h: f64 = hm.get(..2)?.parse().ok()?;
    let m: f64 = hm.get(2..4)?.parse().ok()?;
    let days = astro::days_from_civil(y, 1, 1) + doy - 1;
    Some(days as f64 * 86_400.0 + h * 3600.0 + m * 60.0)
}

pub fn parse_smoke(bytes: &[u8]) -> Result<Vec<Smoke>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("<kml") {
        return Err("hms smoke: not KML".into());
    }
    Ok(kml::placemarks(&text)
        .into_iter()
        .filter_map(|p| {
            let d = kml::plain(p.description.as_deref().unwrap_or(""));
            let field = |k: &str| {
                d.lines()
                    .find_map(|l| l.strip_prefix(k))
                    .map(|v| v.trim().to_string())
            };
            let density = match field("Density:")
                .or(p.style.clone())
                .unwrap_or_default()
                .to_ascii_lowercase()
            {
                s if s.contains("heavy") => Density::Heavy,
                s if s.contains("medium") => Density::Medium,
                s if s.contains("light") => Density::Light,
                _ => return None,
            };
            let area = p.shapes.into_iter().find_map(|s| match s {
                kml::Shape::Polygon(r) if r.len() >= 3 => Some(r),
                _ => None,
            })?;
            Some(Smoke {
                density,
                area,
                start: field("Start Time:").and_then(|t| yday_time(&t)),
                end: field("End Time:").and_then(|t| yday_time(&t)),
                satellite: field("Satellite:"),
            })
        })
        .collect())
}

/// A fire the analysts kept.
#[derive(Clone, Debug, PartialEq)]
pub struct HmsFire {
    pub at: LatLon,
    pub time: f64,
    pub satellite: String,
    /// Fire radiative power, megawatts (none when not measured).
    pub frp_mw: Option<f64>,
}

pub fn parse_hms_fires(bytes: &[u8]) -> Result<Vec<HmsFire>, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines();
    let head = lines.next().ok_or("hms fires: empty")?;
    if !head.contains("Lon") || !head.contains("FRP") {
        return Err("hms fires: not the fire points file".into());
    }
    Ok(lines
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let lon: f64 = f.first()?.parse().ok()?;
            let lat: f64 = f.get(1)?.parse().ok()?;
            let time = yday_time(&format!("{} {}", f.get(2)?, f.get(3)?))?;
            Some(HmsFire {
                at: LatLon::new(lat, lon),
                time,
                satellite: f.get(4)?.to_string(),
                frp_mw: f
                    .get(7)
                    .and_then(|v| v.parse().ok())
                    .filter(|v: &f64| *v >= 0.0),
            })
        })
        .collect())
}

/// A wildfire's mapped perimeter.
#[derive(Clone, Debug, PartialEq)]
pub struct Perimeter {
    pub name: String,
    pub acres: Option<f64>,
    pub contained_pct: Option<f64>,
    /// A planned burn ("RX"), not a wildfire.
    pub prescribed: bool,
    pub discovered: Option<f64>,
    /// When the perimeter was mapped.
    pub mapped: Option<f64>,
    pub areas: Vec<Vec<LatLon>>,
}

impl Perimeter {
    /// "Buck Creek fire, 805 acres, 20% contained".
    pub fn plain(&self) -> String {
        let name = self.name.trim_start_matches("RX ").trim();
        let mut s = if self.prescribed {
            format!("{name} (a planned burn)")
        } else {
            format!("{name} fire")
        };
        if let Some(a) = self.acres {
            s.push_str(&format!(", {} acres", crate::words::thousands(a)));
        }
        if let Some(c) = self.contained_pct {
            s.push_str(&format!(", {c:.0}% contained"));
        }
        s
    }
}

pub fn parse_wfigs(bytes: &[u8]) -> Result<Vec<Perimeter>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("wfigs: {e}"))?;
    if let Some(e) = v.get("error") {
        return Err(format!("wfigs: {e}"));
    }
    let features = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or("wfigs: no features")?;
    Ok(features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let n = |k: &str| p.get(k).and_then(Value::as_f64);
            let name = p
                .get("poly_IncidentName")
                .and_then(Value::as_str)?
                .to_string();
            let prescribed = p.get("attr_IncidentTypeCategory").and_then(Value::as_str)
                == Some("RX")
                || name.starts_with("RX ");
            Some(Perimeter {
                acres: n("poly_GISAcres").or(n("attr_IncidentSize")),
                contained_pct: n("attr_PercentContained"),
                prescribed,
                discovered: n("attr_FireDiscoveryDateTime").map(|ms| ms / 1000.0),
                mapped: n("poly_DateCurrent").map(|ms| ms / 1000.0),
                areas: crate::nws::rings(f.get("geometry")),
                name,
            })
        })
        .filter(|p| !p.areas.is_empty())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_plumes_read() {
        let s = parse_smoke(include_bytes!("../samples/hms_smoke.kml")).unwrap();
        assert!(!s.is_empty());
        assert!(s.iter().all(|s| s.area.len() >= 3));
        let a = s.first().unwrap();
        assert_eq!(a.density, Density::Light);
        let (start, end) = (a.start.unwrap(), a.end.unwrap());
        assert_eq!(end - start, 3.0 * 3600.0);
        assert_eq!(astro::date(start), "13 NOV 2026", "day 317 of 2026");
        assert_eq!(a.satellite.as_deref(), Some("GOES-WEST"));
        assert!(smoke_url(start).ends_with("2026/11/hms_smoke20261113.kml"));
    }

    #[test]
    fn fire_points_and_perimeters_read() {
        let f = parse_hms_fires(include_bytes!("../samples/hms_fire.txt")).unwrap();
        assert!(f.len() > 30);
        assert!(
            f.iter()
                .all(|f| (-90.0..=90.0).contains(&f.at.lat) && f.at.lon < 0.0)
        );
        let p = parse_wfigs(include_bytes!("../samples/wfigs.json")).unwrap();
        assert_eq!(p.len(), 3);
        let b = p.iter().find(|p| p.name == "RX Buck Creek").unwrap();
        assert!(b.prescribed);
        assert!(b.plain().starts_with("Buck Creek (a planned burn), 8"));
        assert!(p.iter().all(|p| p.areas.iter().all(|r| r.len() >= 3)));
    }
}
