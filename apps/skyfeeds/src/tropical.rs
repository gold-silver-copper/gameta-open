//! Tropical storms: the National Hurricane Center's active storms
//! (Atlantic, East and Central Pacific: `CurrentStorms.json`, with each
//! storm's forecast cone and track as KMZ) and the Joint Typhoon Warning
//! Center's warnings for the West Pacific, Indian Ocean and Southern
//! Hemisphere (its RSS feed, each warning with a KMZ). Both are US
//! government works, public domain.

use crate::geo::LatLon;
use crate::kml::{self, Shape};
use serde_json::Value;

pub const NHC: &str = "https://www.nhc.noaa.gov/CurrentStorms.json";
pub const JTWC: &str = "https://www.metoc.navy.mil/jtwc/rss/jtwc.rss";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Centre {
    Nhc,
    Jtwc,
}

/// One storm and its forecast.
#[derive(Clone, Debug, PartialEq)]
pub struct Storm {
    pub centre: Centre,
    /// "al082025", "wp1225".
    pub id: String,
    /// "Humberto", "Krosa".
    pub name: String,
    /// "HU", "TS", "TY"...: see [`kind`].
    pub class: String,
    pub wind_kt: Option<f64>,
    pub pressure_mb: Option<f64>,
    pub at: Option<LatLon>,
    /// Heading towards (degrees) and speed (knots).
    pub moving: Option<(f64, f64)>,
    pub updated: Option<f64>,
    /// "Advisory 28".
    pub advisory: Option<String>,
    /// Text of the latest advisory or warning (a web page).
    pub advisory_url: Option<String>,
    pub cone_kmz: Option<String>,
    pub track_kmz: Option<String>,
    /// Filled from the KMZs: the cone of uncertainty (or JTWC's danger
    /// area), the forecast track, and its points with their labels.
    pub cone: Vec<Vec<LatLon>>,
    pub track: Vec<Vec<LatLon>>,
    pub points: Vec<(LatLon, String)>,
}

impl Storm {
    /// "Hurricane Erin, 95 knots, 942 mb, moving north at 12 knots".
    pub fn plain(&self) -> String {
        let mut s = format!("{} {}", kind(&self.class), self.name);
        if let Some(w) = self.wind_kt {
            s.push_str(&format!(", {w:.0} knots"));
        }
        if let Some(p) = self.pressure_mb {
            s.push_str(&format!(", {p:.0} mb"));
        }
        if let Some((d, v)) = self.moving {
            s.push_str(&format!(
                ", moving {} at {v:.0} knots",
                crate::words::direction(d)
            ));
        }
        s
    }
}

/// The classification in words.
pub fn kind(class: &str) -> &'static str {
    match class.to_ascii_uppercase().as_str() {
        "TD" => "Tropical Depression",
        "TS" => "Tropical Storm",
        "HU" => "Hurricane",
        "MH" => "Major Hurricane",
        "STD" => "Subtropical Depression",
        "STS" => "Subtropical Storm",
        "PTC" => "Potential Tropical Cyclone",
        "PC" | "PTS" => "Post-tropical Cyclone",
        "TY" => "Typhoon",
        "STY" => "Super Typhoon",
        "TC" => "Tropical Cyclone",
        "DB" | "LO" | "INVEST" => "Disturbance",
        _ => "Storm",
    }
}

/// NHC's active storms (cones and tracks still to fetch).
pub fn parse_nhc(bytes: &[u8]) -> Result<Vec<Storm>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nhc: {e}"))?;
    let list = v
        .get("activeStorms")
        .and_then(Value::as_array)
        .ok_or("nhc: no activeStorms")?;
    Ok(list
        .iter()
        .filter_map(|s| {
            let st = |p: &str| s.pointer(p).and_then(Value::as_str).map(str::to_string);
            let num = |p: &str| {
                s.pointer(p)
                    .and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()))
            };
            let at = num("/latitudeNumeric")
                .zip(num("/longitudeNumeric"))
                .map(|(a, o)| LatLon::new(a, o));
            Some(Storm {
                centre: Centre::Nhc,
                id: st("/id")?,
                name: st("/name")?,
                class: st("/classification").unwrap_or_default(),
                wind_kt: num("/intensity"),
                pressure_mb: num("/pressure"),
                at,
                moving: num("/movementDir").zip(num("/movementSpeed")),
                updated: st("/lastUpdate").and_then(|t| crate::astro::iso_unix(&t)),
                advisory: st("/publicAdvisory/advNum")
                    .map(|n| format!("Advisory {}", n.trim_start_matches('0'))),
                advisory_url: st("/publicAdvisory/url"),
                cone_kmz: st("/trackCone/kmzFile"),
                track_kmz: st("/forecastTrack/kmzFile"),
                cone: Vec::new(),
                track: Vec::new(),
                points: Vec::new(),
            })
        })
        .collect())
}

/// A KMZ (or plain KML) as its placemarks.
pub fn kmz_placemarks(bytes: &[u8]) -> Result<Vec<kml::Placemark>, String> {
    let doc = if bytes.starts_with(b"PK") {
        crate::zip::find(bytes, ".kml")?
    } else {
        bytes.to_vec()
    };
    Ok(kml::placemarks(&String::from_utf8_lossy(&doc)))
}

/// Fills a storm's cone, track and points from a forecast KMZ (NHC's cone
/// or track, or JTWC's overlay, which has both).
pub fn add_kmz(storm: &mut Storm, bytes: &[u8]) -> Result<(), String> {
    for p in kmz_placemarks(bytes)? {
        let label = p
            .description
            .as_deref()
            .map(kml::plain)
            .or(p.name.clone())
            .unwrap_or_default();
        for s in p.shapes {
            match s {
                Shape::Polygon(r) => storm.cone.push(r),
                Shape::Line(l) if l.len() > 1 => storm.track.push(l),
                Shape::Line(_) => {}
                Shape::Point(at) => storm.points.push((at, label.clone())),
            }
        }
    }
    Ok(())
}

/// JTWC's warnings in force: one storm per warning, with its overlay's
/// URL in `track_kmz`.
pub fn parse_jtwc(bytes: &[u8]) -> Result<Vec<Storm>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("<rss") {
        return Err("jtwc: not RSS".into());
    }
    let mut out = Vec::new();
    for (_, item, _) in kml::elements(&text, "item") {
        let desc = kml::text(item, "description").unwrap_or_default();
        // One "<p><b>Tropical Storm 12W (Krosa) Warning #14 </b>" a storm,
        // followed by its links.
        for part in desc.split("<p>").skip(1) {
            let Some(title) = kml::text(part, "b") else {
                continue;
            };
            let Some((head, warning)) = title.split_once(" Warning") else {
                continue;
            };
            let links: Vec<String> = part
                .split("href='")
                .skip(1)
                .filter_map(|l| l.split('\'').next().map(str::to_string))
                .collect();
            let link = |end: &str| links.iter().find(|l| l.ends_with(end)).cloned();
            let Some(kmz) = link(".kmz") else { continue };
            let words: Vec<&str> = head.split_whitespace().collect();
            // "Tropical Storm 12W (Krosa)": the class is the words before
            // the number, the name in brackets.
            let num_at = words
                .iter()
                .position(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()));
            let class_words = num_at.and_then(|i| words.get(..i)).unwrap_or(&[]);
            let class = match class_words.join(" ").to_ascii_lowercase().as_str() {
                "tropical depression" => "TD",
                "tropical storm" => "TS",
                "typhoon" => "TY",
                "super typhoon" => "STY",
                "tropical cyclone" => "TC",
                "hurricane" => "HU",
                _ => "TC",
            };
            let name = head
                .split_once('(')
                .and_then(|(_, r)| r.split_once(')'))
                .map(|(n, _)| n.trim().to_string())
                .or_else(|| num_at.and_then(|i| words.get(i)).map(|w| w.to_string()))
                .unwrap_or_else(|| head.trim().to_string());
            let id = kmz
                .rsplit('/')
                .next()
                .and_then(|f| f.strip_suffix(".kmz"))
                .unwrap_or("")
                .to_string();
            out.push(Storm {
                centre: Centre::Jtwc,
                id,
                name,
                class: class.into(),
                wind_kt: None,
                pressure_mb: None,
                at: None,
                moving: None,
                updated: None,
                advisory: Some(format!("Warning{}", warning.trim_end())),
                advisory_url: link("web.txt"),
                cone_kmz: None,
                track_kmz: Some(kmz),
                cone: Vec::new(),
                track: Vec::new(),
                points: Vec::new(),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhc_storms_with_cones_and_tracks() {
        let mut s = parse_nhc(include_bytes!("../samples/nhc_storms.json")).unwrap();
        assert!(!s.is_empty());
        let h = s.iter_mut().find(|s| s.name == "Humberto").unwrap();
        assert_eq!(h.id, "al082025");
        assert_eq!(h.wind_kt, Some(60.0));
        assert_eq!(h.advisory.as_deref(), Some("Advisory 28"));
        assert!(h.cone_kmz.as_deref().unwrap().ends_with("CONE.kmz"));
        add_kmz(h, include_bytes!("../samples/nhc_cone.kmz")).unwrap();
        add_kmz(h, include_bytes!("../samples/nhc_track.kmz")).unwrap();
        let cone = h.cone.first().unwrap();
        assert!(cone.len() > 20);
        let at = h.at.unwrap();
        assert!(
            cone.iter()
                .any(|p| crate::geo::distance(*p, at) < 200_000.0),
            "the cone starts at the storm"
        );
        assert!(!h.points.is_empty());
        assert!(h.points.iter().any(|(_, l)| l.contains("Humberto")));
        assert!(
            h.plain()
                .starts_with("Potential Tropical Cyclone Humberto, 60 knots")
        );
        assert!(parse_nhc(br#"{"activeStorms": []}"#).unwrap().is_empty());
    }

    #[test]
    fn jtwc_warnings_read() {
        let s = parse_jtwc(include_bytes!("../samples/jtwc.rss")).unwrap();
        let names: Vec<&str> = s.iter().map(|s| s.name.as_str()).collect();
        assert!(
            names.contains(&"Krosa") && names.contains(&"Co-may"),
            "{names:?}"
        );
        let k = s.iter().find(|s| s.name == "Krosa").unwrap();
        assert_eq!(k.class, "TS");
        assert_eq!(k.id, "wp1225");
        assert!(
            k.advisory_url
                .as_deref()
                .unwrap()
                .ends_with("wp1225web.txt")
        );
        assert!(k.advisory.as_deref().unwrap().contains("14"));
    }
}
