//! Navigation: US airways and named waypoints from the FAA's public data
//! (ADDS, the 28-day NASR cycle), by tile round the view; radio beacons
//! (VOR, NDB, DME, TACAN) and airport radio frequencies worldwide from
//! OurAirports (public domain), weekly.

use super::airspace::adds_url;
use super::parse::{features, geo_point, lines, num, string};
use crate::geo::LatLon;
use crate::reference::csv_fields;
use std::collections::HashMap;

pub const NAVAIDS: &str = "https://davidmegginson.github.io/ourairports-data/navaids.csv";
pub const FREQUENCIES: &str =
    "https://davidmegginson.github.io/ourairports-data/airport-frequencies.csv";
/// OurAirports is fetched weekly.
pub const EVERY: f64 = 7.0 * 86_400.0;

/// One airway segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Airway {
    /// "V25", "J1", "T326", "Q120".
    pub ident: String,
    /// "CONV" (beacon to beacon) or "RNAV" (GPS).
    pub kind: String,
    /// "L" low (below 18,000 feet), "H" high.
    pub level: Option<String>,
    /// The lowest altitude for it, feet (none when the FAA gives none).
    pub min_ft: Option<f64>,
    /// The highest, feet.
    pub max_ft: Option<f64>,
    pub path: Vec<LatLon>,
}

/// A named point ("HAILE"): a waypoint or reporting point.
#[derive(Clone, Debug, PartialEq)]
pub struct Waypoint {
    pub ident: String,
    /// "WPT", "RPT" (reporting point), "CNF" (computer navigation fix)...
    pub kind: String,
    pub pos: LatLon,
}

/// The FAA's airways in a tile.
pub fn airways_url(tile: (i32, i32)) -> String {
    adds_url(
        "ATS_Route",
        "1%3D1",
        "GLOBAL_ID,IDENT,TYPE_CODE,LEVEL_,MEA_E_VAL,MEA_E_UOM,MAA_VAL,MAA_UOM",
        tile,
    )
}

/// The FAA's named points in a tile.
pub fn waypoints_url(tile: (i32, i32)) -> String {
    adds_url(
        "DesignatedPoints",
        "1%3D1",
        "GLOBAL_ID,IDENT,TYPE_CODE",
        tile,
    )
}

pub fn parse_airways(bytes: &[u8]) -> Result<Vec<Airway>, String> {
    let feet = |p: &serde_json::Value, k: &str| {
        // 999999: none published (RNAV routes often have none).
        num(p.get(k)).filter(|v| *v > 0.0 && *v < 99_999.0)
    };
    Ok(features(bytes, "faa airways")?
        .iter()
        .flat_map(|f| {
            let p = f.get("properties").cloned().unwrap_or_default();
            let g = f.get("geometry").cloned().unwrap_or_default();
            lines(&g)
                .into_iter()
                .filter_map(|path| {
                    Some(Airway {
                        ident: string(p.get("IDENT"))?,
                        kind: string(p.get("TYPE_CODE")).unwrap_or_default(),
                        level: string(p.get("LEVEL_")),
                        min_ft: feet(&p, "MEA_E_VAL"),
                        max_ft: feet(&p, "MAA_VAL"),
                        path,
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect())
}

pub fn parse_waypoints(bytes: &[u8]) -> Result<Vec<Waypoint>, String> {
    Ok(features(bytes, "faa waypoints")?
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            Some(Waypoint {
                ident: string(p.get("IDENT"))?,
                kind: string(p.get("TYPE_CODE")).unwrap_or_default(),
                pos: geo_point(f.get("geometry")?)?,
            })
        })
        .collect())
}

/// A radio beacon.
#[derive(Clone, Debug, PartialEq)]
pub struct Navaid {
    pub ident: String,
    pub name: String,
    /// "VOR", "VOR-DME", "VORTAC", "NDB", "DME", "TACAN"...
    pub kind: String,
    /// Kilohertz.
    pub frequency_khz: Option<f64>,
    pub pos: LatLon,
    pub elevation_ft: Option<f64>,
    pub country: String,
    /// The airport it serves, if one.
    pub airport: Option<String>,
}

impl Navaid {
    /// "Mission Bay VORTAC (MZB), 117.80 MHz".
    pub fn plain(&self) -> String {
        let f = match self.frequency_khz {
            Some(k) if k >= 10_000.0 => format!(", {:.2} MHz", k / 1000.0),
            Some(k) => format!(", {k:.0} kHz"),
            None => String::new(),
        };
        format!("{} {} ({}){f}", self.name, self.kind, self.ident)
    }
}

/// One airport radio frequency.
#[derive(Clone, Debug, PartialEq)]
pub struct Frequency {
    /// "TWR", "GND", "ATIS", "APP", "DEP", "CTAF", "UNIC", "CLD"...
    pub kind: String,
    pub description: Option<String>,
    pub mhz: f64,
}

impl Frequency {
    /// "tower (LINDBERGH TWR) 118.300 MHz".
    pub fn plain(&self) -> String {
        let what = match self.kind.as_str() {
            "TWR" => "tower",
            "GND" => "ground",
            "ATIS" => "weather and runway recording (ATIS)",
            "APP" | "A/D" | "APP/DEP" => "approach",
            "DEP" => "departure",
            "CLD" | "CLNC DEL" => "clearance delivery",
            "CTAF" => "common traffic frequency",
            "UNIC" | "UNICOM" => "unicom",
            "AWOS" | "ASOS" => "automated weather",
            "FSS" => "flight service",
            other => other,
        };
        let d = self
            .description
            .as_ref()
            .filter(|d| !d.eq_ignore_ascii_case(&self.kind))
            .map(|d| format!(" ({d})"))
            .unwrap_or_default();
        format!("{what}{d} {:.3} MHz", self.mhz)
    }
}

/// A CSV's rows as maps of column to value.
/// Columns by name, and rows.
type Table = (HashMap<String, usize>, Vec<Vec<String>>);

fn table(bytes: &[u8]) -> Result<Table, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut l = text.lines();
    let head = csv_fields(l.next().ok_or("csv: empty")?);
    let cols = head.into_iter().enumerate().map(|(i, h)| (h, i)).collect();
    Ok((cols, l.filter(|x| !x.is_empty()).map(csv_fields).collect()))
}

fn field<'a>(cols: &HashMap<String, usize>, row: &'a [String], k: &str) -> Option<&'a str> {
    let v = row.get(*cols.get(k)?)?.trim();
    (!v.is_empty()).then_some(v)
}

/// OurAirports' navaids.
pub fn parse_navaids(bytes: &[u8]) -> Result<Vec<Navaid>, String> {
    let (c, rows) = table(bytes)?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let f = |k: &str| field(&c, r, k);
            let n = |k: &str| f(k).and_then(|v| v.parse::<f64>().ok());
            Some(Navaid {
                ident: f("ident")?.to_string(),
                name: f("name").unwrap_or("").to_string(),
                kind: f("type").unwrap_or("").to_string(),
                frequency_khz: n("frequency_khz"),
                pos: LatLon::new(n("latitude_deg")?, n("longitude_deg")?),
                elevation_ft: n("elevation_ft"),
                country: f("iso_country").unwrap_or("").to_string(),
                airport: f("associated_airport").map(str::to_string),
            })
        })
        .collect())
}

/// OurAirports' frequencies, by airport ident ("KSAN").
pub fn parse_frequencies(bytes: &[u8]) -> Result<HashMap<String, Vec<Frequency>>, String> {
    let (c, rows) = table(bytes)?;
    let mut out: HashMap<String, Vec<Frequency>> = HashMap::new();
    for r in &rows {
        let f = |k: &str| field(&c, r, k);
        let (Some(a), Some(mhz)) = (
            f("airport_ident"),
            f("frequency_mhz").and_then(|v| v.parse::<f64>().ok()),
        ) else {
            continue;
        };
        // OurAirports carries a few non-aviation channels (coast guard).
        if !(108.0..=137.0).contains(&mhz) && !(225.0..=400.0).contains(&mhz) {
            continue;
        }
        out.entry(a.to_uppercase()).or_default().push(Frequency {
            kind: f("type").unwrap_or("").to_uppercase(),
            description: f("description").map(str::to_string),
            mhz,
        });
    }
    Ok(out)
}

/// The navaids within `radius_m` of `p`, nearest first.
pub fn near(list: &[Navaid], p: LatLon, radius_m: f64) -> Vec<(&Navaid, f64)> {
    let mut v: Vec<(&Navaid, f64)> = list
        .iter()
        .map(|n| (n, crate::geo::distance(p, n.pos)))
        .filter(|(_, d)| *d <= radius_m)
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faa_and_ourairports_read() {
        let a = parse_airways(include_bytes!("../../samples/air/faa_routes.json")).unwrap();
        let v25 = a.iter().find(|w| w.ident == "V25").unwrap();
        assert_eq!(
            (v25.kind.as_str(), v25.min_ft, v25.max_ft),
            ("CONV", Some(3000.0), Some(17_500.0))
        );
        let t = a.iter().find(|w| w.ident == "T326").unwrap();
        assert_eq!(t.min_ft, None, "999999 is none published");
        let w = parse_waypoints(include_bytes!("../../samples/air/faa_points.json")).unwrap();
        assert!(w.iter().any(|p| p.ident == "HAILE" && p.kind == "RPT"));
        let n = parse_navaids(include_bytes!("../../samples/air/navaids.csv")).unwrap();
        let mzb = n.iter().find(|x| x.ident == "MZB").unwrap();
        assert_eq!(mzb.plain(), "Mission Bay VORTAC (MZB), 117.80 MHz");
        let near_home = near(&n, crate::geo::SAN_DIEGO, 30_000.0);
        assert_eq!(near_home.first().map(|x| x.0.ident.as_str()), Some("MZB"));
        let f =
            parse_frequencies(include_bytes!("../../samples/air/airport_frequencies.csv")).unwrap();
        let san = f.get("KSAN").unwrap();
        assert_eq!(san.len(), 7, "the coast guard's channels dropped");
        assert!(
            san.iter()
                .any(|x| x.plain() == "tower (LINDBERGH TWR) 118.300 MHz")
        );
    }
}
