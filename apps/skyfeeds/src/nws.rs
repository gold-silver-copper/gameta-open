//! The US National Weather Service (api.weather.gov, public domain): the
//! alerts in force, as areas with plain words, and the forecast for a
//! point. Its terms ask for a User-Agent naming the application and a
//! contact; it limits nothing else but asks for no more than it needs.
//!
//! An alert drawn by the forecaster carries its own polygon; the rest
//! (most: freeze, wind, red flag...) name forecast zones, whose shapes
//! are fetched once and cached ([`zone_url`]).

use crate::astro::iso_unix;
use crate::geo::LatLon;
use serde_json::Value;

pub const API: &str = "https://api.weather.gov";
/// Every alert in force (about 2 MB); `?area=CA` for one state.
pub const ALERTS: &str = "https://api.weather.gov/alerts/active?status=actual";

/// One alert in force.
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub id: String,
    /// "Red Flag Warning".
    pub event: String,
    /// "Red Flag Warning issued November 14 at 9:08PM PST until ...".
    pub headline: Option<String>,
    /// "Extreme", "Severe", "Moderate", "Minor", "Unknown".
    pub severity: String,
    /// "Immediate", "Expected", "Future", "Past".
    pub urgency: String,
    pub certainty: String,
    /// "Coke, TX; Coleman, TX".
    pub area_desc: String,
    pub sender: String,
    pub onset: Option<f64>,
    /// When it ends (or, failing that, expires).
    pub ends: Option<f64>,
    pub description: String,
    pub instruction: Option<String>,
    /// Its own polygons, if it has any.
    pub areas: Vec<Vec<LatLon>>,
    /// The forecast zones it covers (their API URLs), for those without.
    pub zones: Vec<String>,
}

impl Alert {
    /// What it is in a few plain words, then where and until when:
    /// "Red Flag Warning: fire weather: strong wind and dry air, any fire
    /// spreads fast. San Diego County Mountains, until 18:00 UTC".
    pub fn plain(&self) -> String {
        let mut s = self.event.clone();
        if let Some(m) = meaning(&self.event) {
            s.push_str(": ");
            s.push_str(m);
        }
        s.push_str(". ");
        s.push_str(&self.area_desc);
        if let Some(e) = self.ends {
            s.push_str(&format!(
                ", until {} UTC",
                crate::astro::clock(e).get(..5).unwrap_or("")
            ));
        }
        s
    }

    /// Warnings first, then watches, advisories and the rest.
    pub fn rank(&self) -> u8 {
        let e = self.event.to_ascii_lowercase();
        if e.contains("warning") || e.contains("emergency") {
            0
        } else if e.contains("watch") {
            1
        } else if e.contains("advisory") {
            2
        } else {
            3
        }
    }

    /// Whether `p` is inside one of its own polygons (zone shapes are
    /// separate: see [`Zone::contains`]).
    pub fn covers(&self, p: LatLon) -> bool {
        self.areas.iter().any(|r| crate::geo::inside(p, r))
    }

    /// In force at `t`.
    pub fn active(&self, t: f64) -> bool {
        self.onset.is_none_or(|o| o <= t) && self.ends.is_none_or(|e| e > t)
    }
}

/// Plain words for the events that matter to someone watching the sky.
pub fn meaning(event: &str) -> Option<&'static str> {
    let e = event.to_ascii_lowercase();
    let table: [(&str, &str); 24] = [
        (
            "red flag",
            "fire weather: strong wind and dry air, any fire spreads fast",
        ),
        (
            "fire weather watch",
            "fire weather may come: strong wind and dry air",
        ),
        ("extreme fire", "extreme fire behaviour"),
        ("dense fog", "fog: a quarter of a mile or less to see"),
        ("freezing fog", "fog that freezes on contact"),
        ("dense smoke", "smoke: a quarter of a mile or less to see"),
        (
            "high wind",
            "damaging wind: 40 mph or more, or gusts of 58 mph",
        ),
        (
            "wind advisory",
            "strong wind: 30 to 40 mph, or gusts of 45 mph",
        ),
        (
            "extreme wind",
            "extreme wind: 115 mph or more, as in a strong hurricane",
        ),
        (
            "dust storm",
            "blowing dust: a quarter of a mile or less to see",
        ),
        ("blowing dust", "blowing dust: poor visibility"),
        (
            "tornado warning",
            "a tornado seen or on radar: take shelter now",
        ),
        ("tornado watch", "tornadoes may form"),
        (
            "severe thunderstorm warning",
            "a thunderstorm with hail an inch or more or gusts of 58 mph",
        ),
        ("severe thunderstorm watch", "severe thunderstorms may form"),
        ("flash flood", "flooding fast, within hours of heavy rain"),
        ("flood", "flooding"),
        ("winter storm", "heavy snow or ice"),
        (
            "blizzard",
            "snow and wind: a quarter of a mile or less to see",
        ),
        ("hurricane", "a hurricane: wind 74 mph or more"),
        ("tropical storm", "a tropical storm: wind 39 to 73 mph"),
        ("high surf", "large breaking waves"),
        ("excessive heat", "dangerous heat"),
        ("freeze", "below freezing"),
    ];
    table.iter().find(|(k, _)| e.contains(k)).map(|(_, m)| *m)
}

fn ring(v: &Value) -> Vec<LatLon> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some(LatLon::new(p.get(1)?.as_f64()?, p.first()?.as_f64()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The outer rings of a GeoJSON Polygon or MultiPolygon.
pub fn rings(geometry: Option<&Value>) -> Vec<Vec<LatLon>> {
    let Some(g) = geometry.filter(|g| !g.is_null()) else {
        return Vec::new();
    };
    let coords = g.get("coordinates");
    match g.get("type").and_then(Value::as_str) {
        Some("Polygon") => coords
            .and_then(|c| c.get(0))
            .map(ring)
            .into_iter()
            .collect(),
        Some("MultiPolygon") => coords
            .and_then(Value::as_array)
            .map(|ps| ps.iter().filter_map(|p| p.get(0)).map(ring).collect())
            .unwrap_or_default(),
        Some("GeometryCollection") => g
            .get("geometries")
            .and_then(Value::as_array)
            .map(|gs| gs.iter().flat_map(|g| rings(Some(g))).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
    .into_iter()
    .filter(|r: &Vec<LatLon>| r.len() >= 3)
    .collect()
}

/// The alerts in a GeoJSON answer of `/alerts/active`; tests and the
/// like are left out.
pub fn parse_alerts(bytes: &[u8]) -> Result<Vec<Alert>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nws alerts: {e}"))?;
    let features = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or("nws alerts: no features")?;
    Ok(features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
            if s("status").as_deref() != Some("Actual")
                || s("event").is_some_and(|e| e.contains("Test"))
            {
                return None;
            }
            let time = |k: &str| p.get(k).and_then(Value::as_str).and_then(iso_unix);
            Some(Alert {
                id: s("id")?,
                event: s("event")?,
                headline: s("headline"),
                severity: s("severity").unwrap_or_default(),
                urgency: s("urgency").unwrap_or_default(),
                certainty: s("certainty").unwrap_or_default(),
                area_desc: s("areaDesc").unwrap_or_default(),
                sender: s("senderName").unwrap_or_default(),
                onset: time("onset").or(time("effective")),
                ends: time("ends").or(time("expires")),
                description: s("description").unwrap_or_default(),
                instruction: s("instruction"),
                areas: rings(f.get("geometry")),
                zones: p
                    .get("affectedZones")
                    .and_then(Value::as_array)
                    .map(|z| {
                        z.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect())
}

/// A forecast zone's shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    /// "CAZ043".
    pub id: String,
    pub name: String,
    pub areas: Vec<Vec<LatLon>>,
}

impl Zone {
    pub fn contains(&self, p: LatLon) -> bool {
        self.areas.iter().any(|r| crate::geo::inside(p, r))
    }
}

/// The cache file name for a zone's URL ("zones/forecast-CAZ043.json").
pub fn zone_file(url: &str) -> String {
    let tail: Vec<&str> = url.rsplit('/').take(2).collect();
    let id = tail.first().copied().unwrap_or("");
    let kind = tail.get(1).copied().unwrap_or("zone");
    let safe = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
    };
    format!("nws/zones/{}-{}.json", safe(kind), safe(id))
}

/// A zone's URL, checked to be the NWS's own (alerts carry them).
pub fn zone_url(url: &str) -> Option<&str> {
    url.starts_with("https://api.weather.gov/zones/")
        .then_some(url)
}

pub fn parse_zone(bytes: &[u8]) -> Result<Zone, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nws zone: {e}"))?;
    let p = v.get("properties").ok_or("nws zone: no properties")?;
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Ok(Zone {
        id: s("id"),
        name: s("name"),
        areas: rings(v.get("geometry")),
    })
}

/// What `/points/{lat},{lon}` says about a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub forecast: String,
    pub hourly: String,
    /// "America/Los_Angeles".
    pub time_zone: Option<String>,
    /// The nearest town: "San Diego, CA".
    pub place: Option<String>,
    /// The forecast office: "SGX".
    pub office: Option<String>,
}

/// `/points` for `p` (four decimals is all it takes).
pub fn point_url(p: LatLon) -> String {
    format!("{API}/points/{:.4},{:.4}", p.lat, p.lon)
}

pub fn parse_point(bytes: &[u8]) -> Result<Point, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nws point: {e}"))?;
    let p = v
        .get("properties")
        .ok_or("nws point: no properties (outside the US?)")?;
    let s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
    let rel = p.pointer("/relativeLocation/properties");
    let place = rel.and_then(|r| {
        Some(format!(
            "{}, {}",
            r.get("city")?.as_str()?,
            r.get("state")?.as_str()?
        ))
    });
    Ok(Point {
        forecast: s("forecast").ok_or("nws point: no forecast")?,
        hourly: s("forecastHourly").unwrap_or_default(),
        time_zone: s("timeZone"),
        place,
        office: s("gridId"),
    })
}

/// One forecast period ("Tonight", "Sunday", or an hour).
#[derive(Clone, Debug, PartialEq)]
pub struct Period {
    pub name: String,
    pub start: f64,
    pub end: f64,
    pub daytime: bool,
    pub temperature_f: Option<f64>,
    /// "5 to 10 mph" and "NW".
    pub wind: String,
    pub wind_from: String,
    pub rain_chance: Option<f64>,
    /// "Chance Rain Showers".
    pub short: String,
    pub detailed: String,
}

pub fn parse_forecast(bytes: &[u8]) -> Result<Vec<Period>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nws forecast: {e}"))?;
    let periods = v
        .pointer("/properties/periods")
        .and_then(Value::as_array)
        .ok_or("nws forecast: no periods")?;
    Ok(periods
        .iter()
        .filter_map(|p| {
            let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let t = |k: &str| p.get(k).and_then(Value::as_str).and_then(iso_unix);
            let temp = p.get("temperature").and_then(Value::as_f64).map(|t| {
                if p.get("temperatureUnit").and_then(Value::as_str) == Some("C") {
                    t * 9.0 / 5.0 + 32.0
                } else {
                    t
                }
            });
            Some(Period {
                name: s("name"),
                start: t("startTime")?,
                end: t("endTime")?,
                daytime: p.get("isDaytime").and_then(Value::as_bool).unwrap_or(true),
                temperature_f: temp,
                wind: s("windSpeed"),
                wind_from: s("windDirection"),
                rain_chance: p
                    .pointer("/probabilityOfPrecipitation/value")
                    .and_then(Value::as_f64),
                short: s("shortForecast"),
                detailed: s("detailedForecast"),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_read_with_areas_or_zones() {
        let a = parse_alerts(include_bytes!("../samples/nws_alerts.json")).unwrap();
        assert!(a.len() >= 4, "{}", a.len());
        assert!(
            a.iter().all(|a| !a.event.contains("Test")),
            "test messages dropped"
        );
        assert!(a.iter().all(|a| !a.areas.is_empty() || !a.zones.is_empty()));
        let flood = a.iter().find(|a| !a.areas.is_empty()).unwrap();
        let r = flood.areas.first().unwrap();
        let mid = LatLon::new(
            r.iter().map(|p| p.lat).sum::<f64>() / r.len() as f64,
            r.iter().map(|p| p.lon).sum::<f64>() / r.len() as f64,
        );
        assert!(flood.covers(mid));
        assert!(flood.onset.unwrap() < flood.ends.unwrap());
        assert!(flood.active(flood.onset.unwrap() + 1.0));
        assert!(flood.plain().starts_with(&flood.event));
        let freeze = a.iter().find(|a| a.event == "Freeze Warning").unwrap();
        assert!(freeze.areas.is_empty() && freeze.zones.len() > 3);
        assert!(freeze.plain().contains("below freezing"));
        assert_eq!(freeze.rank(), 0);
    }

    #[test]
    fn zones_points_and_forecasts_read() {
        let z = parse_zone(include_bytes!("../samples/nws_zone.json")).unwrap();
        assert_eq!(z.id, "CAZ043");
        assert!(!z.areas.is_empty());
        assert_eq!(
            zone_file("https://api.weather.gov/zones/forecast/CAZ043"),
            "nws/zones/forecast-CAZ043.json"
        );
        let p = parse_point(include_bytes!("../samples/nws_point.json")).unwrap();
        assert!(p.forecast.starts_with(API));
        assert_eq!(p.place.as_deref(), Some("San Diego, CA"));
        let f = parse_forecast(include_bytes!("../samples/nws_forecast.json")).unwrap();
        assert!(f.len() >= 10);
        assert!(f.windows(2).all(|w| w[0].end <= w[1].start + 1.0));
        assert!(
            f.iter()
                .all(|p| p.temperature_f.is_some_and(|t| (-60.0..140.0).contains(&t)))
        );
    }

    #[test]
    fn plain_words_for_the_sky() {
        assert!(meaning("Red Flag Warning").unwrap().contains("fire"));
        assert!(meaning("Dense Fog Advisory").unwrap().contains("fog"));
        assert!(meaning("Special Weather Statement").is_none());
    }
}
