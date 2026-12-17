//! The restless Earth: earthquakes of the past day (USGS) and fires of the
//! past day (NASA FIRMS, VIIRS on NOAA-20, 375 m). Grown from `live`'s.

use crate::astro::iso_unix;
use crate::geo::LatLon;
use serde_json::Value;

pub const USGS: &str = "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson";
pub const FIRMS: &str = "https://firms.modaps.eosdis.nasa.gov/data/active_fire/noaa-20-viirs-c2/csv/J1_VIIRS_C2_Global_24h.csv";

#[derive(Clone, Debug, PartialEq)]
pub struct Quake {
    pub id: String,
    pub pos: LatLon,
    pub depth_km: f64,
    pub mag: f64,
    /// When it struck, Unix seconds.
    pub time: f64,
    pub place: String,
    pub tsunami: bool,
    /// USGS's PAGER alert ("green".."red").
    pub alert: Option<String>,
    /// How many people told USGS they felt it ("Did You Feel It?").
    pub felt: Option<u32>,
}

/// USGS's GeoJSON summary feed, oldest first.
pub fn parse_usgs(bytes: &[u8]) -> Result<Vec<Quake>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("usgs: {e}"))?;
    let features = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or("usgs: no features")?;
    let mut out: Vec<Quake> = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let c = f.pointer("/geometry/coordinates")?.as_array()?;
            let g = |i: usize| c.get(i).and_then(Value::as_f64);
            Some(Quake {
                id: f.get("id")?.as_str()?.to_string(),
                pos: LatLon::new(g(1)?, g(0)?),
                depth_km: g(2).unwrap_or(0.0),
                mag: p.get("mag")?.as_f64()?,
                time: p.get("time")?.as_f64()? / 1000.0,
                place: p
                    .get("place")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                tsunami: p.get("tsunami").and_then(Value::as_i64) == Some(1),
                alert: p.get("alert").and_then(Value::as_str).map(str::to_string),
                felt: p
                    .get("felt")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
            })
        })
        .collect();
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
    Ok(out)
}

/// A fire detection.
#[derive(Clone, Debug, PartialEq)]
pub struct Fire {
    pub pos: LatLon,
    /// Fire radiative power, MW.
    pub frp: f64,
    /// When the satellite saw it, Unix seconds.
    pub time: Option<f64>,
    /// "low", "nominal", "high" (VIIRS) or a percentage (MODIS).
    pub confidence: String,
    pub day: bool,
}

/// FIRMS's CSV, by the header's column names.
pub fn parse_firms(bytes: &[u8]) -> Result<Vec<Fire>, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("firms: {e}"))?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines
        .next()
        .ok_or("firms: empty")?
        .split(',')
        .map(str::trim)
        .collect();
    let col = |name: &str| head.iter().position(|h| *h == name);
    let need = |name: &str| col(name).ok_or(format!("firms: no {name} column"));
    let (la, lo, fr) = (need("latitude")?, need("longitude")?, need("frp")?);
    let (date, time, conf, dn) = (
        col("acq_date"),
        col("acq_time"),
        col("confidence"),
        col("daynight"),
    );
    let mut out = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        let s = |i: Option<usize>| i.and_then(|i| f.get(i)).map(|s| s.trim()).unwrap_or("");
        let n = |i: usize| s(Some(i)).parse::<f64>().ok();
        let (Some(lat), Some(lon), Some(frp)) = (n(la), n(lo), n(fr)) else {
            continue;
        };
        let hhmm = s(time);
        let at = iso_unix(s(date))
            .zip(hhmm.parse::<u32>().ok())
            .map(|(d, t)| d + f64::from(t / 100 * 3600 + t % 100 * 60));
        out.push(Fire {
            pos: LatLon::new(lat, lon),
            frp,
            time: at,
            confidence: s(conf).to_string(),
            day: s(dn) != "N",
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quakes_read() {
        let q = parse_usgs(include_bytes!("../samples/usgs.json")).unwrap();
        assert_eq!(q.len(), 6);
        assert!(q.windows(2).all(|w| w[0].time <= w[1].time));
        let i = q.iter().find(|x| x.id == "ci41362319").unwrap();
        assert_eq!(
            (i.mag, i.place.as_str(), i.time),
            (0.63, "10 km S of Idyllwild, CA", 1_794_707_521.41)
        );
        assert_eq!(i.felt, None);
        let utah = q.iter().find(|x| x.id == "uu80164656").unwrap();
        assert_eq!(utah.felt, Some(136), "people who said they felt it");
    }

    #[test]
    fn fires_read() {
        let f = parse_firms(include_bytes!("../samples/firms.csv")).unwrap();
        assert_eq!(f.len(), 20);
        let a = &f[0];
        assert_eq!(
            (a.pos.lat, a.frp, a.confidence.as_str(), a.day),
            (19.4086, 7.2, "low", true)
        );
        assert_eq!(a.time, Some(iso_unix("2026-11-13T00:15:00Z").unwrap()));
    }
}
