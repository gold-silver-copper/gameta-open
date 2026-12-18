//! Airspace as 3D shells: outlines with floors and ceilings.
//! - US Class B, C and D and special-use airspace (restricted, prohibited,
//!   warning, alert, MOA) from the FAA's public aeronautical data (ADDS,
//!   the 28-day NASR cycle as feature services), fetched by 2-degree tiles
//!   round the view and kept a cycle.
//! - Everywhere else from OpenAIP (CC BY-NC 4.0), only with a free key
//!   (`OPENAIP_API_KEY`); its US airspace is dropped for the FAA's.

use super::parse::{features, num, polygons, string};
use crate::geo::{FT, LatLon};
use serde_json::Value;

pub const ADDS: &str = "https://services6.arcgis.com/ssFJjBXIUyZDrSYZ/arcgis/rest/services";
pub const OPENAIP: &str = "https://api.core.openaip.net/api/airspaces";
/// The FAA's cycle is 28 days; a tile is kept that long.
pub const EVERY: f64 = 28.0 * 86_400.0;
/// Tiles are this many degrees square.
pub const TILE: f64 = 2.0;
/// No more tiles than this round one view.
pub const MAX_TILES: usize = 16;

/// What a height is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datum {
    /// Above the ground below.
    Ground,
    /// Above mean sea level.
    Msl,
    /// A flight level (pressure altitude, `feet` is FL x 100).
    Standard,
}

/// A floor or ceiling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub feet: f64,
    pub datum: Datum,
}

impl Limit {
    pub const SURFACE: Limit = Limit {
        feet: 0.0,
        datum: Datum::Ground,
    };

    /// Metres above sea level over ground `ground_m` high (a flight level
    /// taken as its pressure altitude).
    pub fn msl_m(&self, ground_m: f64) -> f64 {
        match self.datum {
            Datum::Ground => ground_m + self.feet * FT,
            Datum::Msl | Datum::Standard => self.feet * FT,
        }
    }

    /// "the ground", "1,000 feet above the ground", "10,000 feet", "FL180".
    pub fn plain(&self) -> String {
        match self.datum {
            Datum::Ground if self.feet <= 0.0 => "the ground".into(),
            Datum::Ground => format!(
                "{} feet above the ground",
                crate::words::thousands(self.feet)
            ),
            Datum::Msl => format!("{} feet", crate::words::thousands(self.feet)),
            Datum::Standard => format!("FL{:03.0}", self.feet / 100.0),
        }
    }
}

/// What kind of airspace.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A controlled class ('A'..='G').
    Class(char),
    Restricted,
    Prohibited,
    Danger,
    Warning,
    Alert,
    /// Military operations area.
    Moa,
    /// A control zone round an airport (outside the US).
    ControlZone,
    /// A terminal area (outside the US).
    TerminalArea,
    /// Any other kind, by its own name.
    Other(String),
}

impl Kind {
    pub fn plain(&self) -> String {
        match self {
            Kind::Class(c) => format!("Class {c} airspace"),
            Kind::Restricted => "restricted area".into(),
            Kind::Prohibited => "prohibited area".into(),
            Kind::Danger => "danger area".into(),
            Kind::Warning => "warning area (military, over the sea)".into(),
            Kind::Alert => "alert area (busy training)".into(),
            Kind::Moa => "military operations area".into(),
            Kind::ControlZone => "control zone".into(),
            Kind::TerminalArea => "terminal control area".into(),
            Kind::Other(s) => s.clone(),
        }
    }
}

/// One volume of airspace.
#[derive(Clone, Debug, PartialEq)]
pub struct Airspace {
    /// The source's own id, unique within it.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Polygons: each its outer ring then its holes.
    pub shape: Vec<Vec<Vec<LatLon>>>,
    pub floor: Limit,
    pub ceiling: Limit,
    /// When it is in use, as written ("INTERMITTENT BY NOTAM").
    pub hours: Option<String>,
    /// Who controls it ("FAA, LOS ANGELES ARTCC").
    pub controller: Option<String>,
    /// "FAA" or "OpenAIP".
    pub source: &'static str,
}

impl Airspace {
    /// Whether `p` at `alt_m` (metres above sea level, ground `ground_m`)
    /// is inside it.
    pub fn contains(&self, p: LatLon, alt_m: f64, ground_m: f64) -> bool {
        alt_m >= self.floor.msl_m(ground_m) - 1.0
            && alt_m <= self.ceiling.msl_m(ground_m) + 1.0
            && self.shape.iter().any(|poly| {
                let mut rings = poly.iter();
                rings
                    .next()
                    .is_some_and(|outer| crate::geo::inside(p, outer))
                    && !rings.any(|hole| crate::geo::inside(p, hole))
            })
    }

    /// "San Diego Class B airspace, 3,000 to 10,000 feet".
    pub fn plain(&self) -> String {
        format!(
            "{}: {}, from {} to {}",
            title(&self.name),
            self.kind.plain(),
            self.floor.plain(),
            self.ceiling.plain()
        )
    }
}

/// "SAN DIEGO CLASS B" as "San Diego Class B".
pub fn title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, w) in s.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if w.len() <= 1
            || w.chars().any(|c| c.is_ascii_digit())
            || w.contains('-') && w.len() <= 6
        {
            out.push_str(w);
        } else {
            let mut c = w.chars();
            if let Some(f) = c.next() {
                out.extend(f.to_uppercase());
                for ch in c {
                    out.extend(ch.to_lowercase());
                }
            }
        }
    }
    out
}

/// The tiles round `centre` within `radius_nm`, nearest first, at most
/// [`MAX_TILES`]: (south-west corner lat, lon) in whole tiles.
pub fn tiles(centre: LatLon, radius_nm: f64) -> Vec<(i32, i32)> {
    let dlat = radius_nm / 60.0;
    let dlon = dlat / centre.lat.to_radians().cos().max(0.1);
    let t = |x: f64| (x / TILE).floor() as i32;
    let mut v = Vec::new();
    for a in t((centre.lat - dlat).max(-89.0))..=t((centre.lat + dlat).min(89.0)) {
        for o in t(centre.lon - dlon)..=t(centre.lon + dlon) {
            let o = (o + 90).rem_euclid(180) - 90;
            if !v.contains(&(a, o)) {
                v.push((a, o));
            }
        }
    }
    let mid =
        |(a, o): (i32, i32)| LatLon::new((f64::from(a) + 0.5) * TILE, (f64::from(o) + 0.5) * TILE);
    v.sort_by(|x, y| {
        crate::geo::distance(centre, mid(*x)).total_cmp(&crate::geo::distance(centre, mid(*y)))
    });
    v.truncate(MAX_TILES);
    v
}

/// The bounding box of a tile: west, south, east, north.
pub fn tile_box((a, o): (i32, i32)) -> (f64, f64, f64, f64) {
    let s = f64::from(a) * TILE;
    let w = f64::from(o) * TILE;
    (w, s, w + TILE, s + TILE)
}

/// An ADDS feature service query for a tile, as GeoJSON.
pub fn adds_url(service: &str, filter: &str, fields: &str, tile: (i32, i32)) -> String {
    let (w, s, e, n) = tile_box(tile);
    format!(
        "{ADDS}/{service}/FeatureServer/0/query?where={filter}&outFields={fields}\
         &geometry={w},{s},{e},{n}&geometryType=esriGeometryEnvelope&inSR=4326\
         &spatialRel=esriSpatialRelIntersects&outSR=4326&geometryPrecision=5&f=geojson"
    )
}

/// The FAA's Class B, C and D in a tile.
pub fn class_url(tile: (i32, i32)) -> String {
    adds_url(
        "Class_Airspace",
        "CLASS+IN+('B','C','D')",
        "GLOBAL_ID,NAME,CLASS,LOWER_VAL,LOWER_UOM,LOWER_CODE,UPPER_VAL,UPPER_UOM,UPPER_CODE,WKHR_RMK",
        tile,
    )
}

/// The FAA's special-use airspace in a tile.
pub fn sua_url(tile: (i32, i32)) -> String {
    adds_url(
        "Special_Use_Airspace",
        "1%3D1",
        "GLOBAL_ID,NAME,TYPE_CODE,LOWER_VAL,LOWER_UOM,LOWER_CODE,UPPER_VAL,UPPER_UOM,UPPER_CODE,TIMESOFUSE,CONT_AGENT",
        tile,
    )
}

fn str_prop<'a>(p: &'a Value, key: &str) -> Option<&'a str> {
    p.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn faa_limit(p: &Value, (k_val, k_uom, k_code): (&str, &str, &str)) -> Limit {
    let val = num(p.get(k_val)).unwrap_or(0.0);
    let uom = str_prop(p, k_uom);
    let code = str_prop(p, k_code);
    // -9998: up to (not including) Class A, which starts at 18,000 feet.
    if val <= -9000.0 {
        return Limit {
            feet: 18_000.0,
            datum: Datum::Msl,
        };
    }
    match (uom, code) {
        (Some("FL"), _) => Limit {
            feet: val * 100.0,
            datum: Datum::Standard,
        },
        (_, Some("SFC" | "AGL")) => Limit {
            feet: val,
            datum: Datum::Ground,
        },
        (_, Some("STD")) => Limit {
            feet: val,
            datum: Datum::Standard,
        },
        _ => Limit {
            feet: val,
            datum: Datum::Msl,
        },
    }
}

fn faa(
    bytes: &[u8],
    what: &str,
    kind: impl Fn(&Value) -> Option<Kind>,
) -> Result<Vec<Airspace>, String> {
    Ok(features(bytes, what)?
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let shape = polygons(f.get("geometry")?);
            if shape.is_empty() {
                return None;
            }
            Some(Airspace {
                id: string(p.get("GLOBAL_ID")).or_else(|| f.get("id").map(Value::to_string))?,
                name: string(p.get("NAME")).unwrap_or_default(),
                kind: kind(p)?,
                shape,
                floor: faa_limit(p, ("LOWER_VAL", "LOWER_UOM", "LOWER_CODE")),
                ceiling: faa_limit(p, ("UPPER_VAL", "UPPER_UOM", "UPPER_CODE")),
                hours: string(p.get("TIMESOFUSE")).or_else(|| string(p.get("WKHR_RMK"))),
                controller: string(p.get("CONT_AGENT")),
                source: "FAA",
            })
        })
        .collect())
}

/// The FAA's class airspace answer.
pub fn parse_class(bytes: &[u8]) -> Result<Vec<Airspace>, String> {
    faa(bytes, "faa class airspace", |p| {
        str_prop(p, "CLASS")?.chars().next().map(Kind::Class)
    })
}

/// The FAA's special-use airspace answer.
pub fn parse_sua(bytes: &[u8]) -> Result<Vec<Airspace>, String> {
    faa(bytes, "faa special use airspace", |p| {
        Some(match str_prop(p, "TYPE_CODE")? {
            "R" => Kind::Restricted,
            "P" => Kind::Prohibited,
            "W" => Kind::Warning,
            "A" => Kind::Alert,
            "MOA" => Kind::Moa,
            "D" => Kind::Danger,
            "NSA" => Kind::Other("national security area".into()),
            o => Kind::Other(o.to_lowercase()),
        })
    })
}

/// An OpenAIP request for a tile (send the key as `x-openaip-api-key`).
pub fn openaip_url(tile: (i32, i32), page: u32) -> String {
    let (w, s, e, n) = tile_box(tile);
    format!("{OPENAIP}?bbox={w},{s},{e},{n}&limit=500&page={page}")
}

fn openaip_limit(v: Option<&Value>) -> Limit {
    let Some(v) = v else {
        return Limit::SURFACE;
    };
    let val = num(v.get("value")).unwrap_or(0.0);
    let feet = match num(v.get("unit")).map(|u| u as i64) {
        Some(0) => val / FT,
        Some(6) => val * 100.0,
        _ => val,
    };
    let datum = match num(v.get("referenceDatum")).map(|u| u as i64) {
        Some(0) => Datum::Ground,
        Some(2) => Datum::Standard,
        _ => Datum::Msl,
    };
    Limit { feet, datum }
}

/// OpenAIP's airspace answer: the airspace outside the US, and whether
/// there are more pages.
pub fn parse_openaip(bytes: &[u8]) -> Result<(Vec<Airspace>, bool), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("openaip: {e}"))?;
    let items = v
        .get("items")
        .and_then(Value::as_array)
        .ok_or("openaip: no items")?;
    let more = num(v.get("page"))
        .zip(num(v.get("totalPages")))
        .is_some_and(|(p, t)| p < t);
    let out = items
        .iter()
        .filter(|i| i.get("country").and_then(Value::as_str) != Some("US"))
        .filter_map(|i| {
            let shape = polygons(i.get("geometry")?);
            if shape.is_empty() {
                return None;
            }
            let class = num(i.get("icaoClass")).map(|c| c as i64);
            let kind = match num(i.get("type")).map(|t| t as i64) {
                Some(1) => Kind::Restricted,
                Some(2) => Kind::Danger,
                Some(3) => Kind::Prohibited,
                Some(4) => Kind::ControlZone,
                Some(7) => Kind::TerminalArea,
                Some(17) => Kind::Alert,
                Some(18) => Kind::Warning,
                // FIRs, UIRs and sectors aren't shells worth drawing.
                Some(10 | 11 | 27 | 33) => return None,
                _ => match class {
                    Some(c @ 0..=6) => Kind::Class(char::from(b'A' + c as u8)),
                    _ => Kind::Other("airspace".into()),
                },
            };
            Some(Airspace {
                id: string(i.get("_id"))?,
                name: string(i.get("name")).unwrap_or_default(),
                kind,
                shape,
                floor: openaip_limit(i.get("lowerLimit")),
                ceiling: openaip_limit(i.get("upperLimit")),
                hours: None,
                controller: None,
                source: "OpenAIP",
            })
        })
        .collect();
    Ok((out, more))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn san_diego_class_b_is_a_stack_of_shelves() {
        let v = parse_class(include_bytes!("../../samples/air/faa_class.json")).unwrap();
        let b: Vec<&Airspace> = v.iter().filter(|a| a.kind == Kind::Class('B')).collect();
        assert!(b.len() >= 5);
        assert!(
            b.iter()
                .all(|a| a.ceiling.feet <= 10_000.0 && a.name == "SAN DIEGO CLASS B")
        );
        assert!(b.iter().any(|a| a.floor == Limit::SURFACE));
        assert!(
            b.iter()
                .any(|a| a.floor.feet >= 3000.0 && a.floor.datum == Datum::Msl)
        );
        // Over the airport at 2,000 feet is inside the surface area.
        let ksan = LatLon::new(32.7336, -117.1897);
        assert!(b.iter().any(|a| a.contains(ksan, 2000.0 * FT, 5.0)));
        assert!(!b.iter().any(|a| a.contains(ksan, 12_000.0 * FT, 5.0)));
        let d = v.iter().find(|a| a.kind == Kind::Class('D')).unwrap();
        assert_eq!(d.floor, Limit::SURFACE);
        assert_eq!(
            b.first().map(|a| title(&a.name)).as_deref(),
            Some("San Diego Class B")
        );
        let sua = parse_sua(include_bytes!("../../samples/air/faa_sua.json")).unwrap();
        let w = sua.first().unwrap();
        assert_eq!(
            (w.kind.clone(), w.ceiling.plain()),
            (Kind::Warning, "FL800".to_string())
        );
        assert_eq!(w.hours.as_deref(), Some("INTERMITTENT BY NOTAM"));
    }

    /// OpenAIP's documented answer shape (written by hand: no key here).
    #[test]
    fn openaip_reads() {
        let b = br#"{"limit":500,"totalCount":3,"totalPages":2,"page":1,"items":[
          {"_id":"a1","name":"LONDON CTR","type":4,"icaoClass":3,"country":"GB",
           "geometry":{"type":"Polygon","coordinates":[[[-0.6,51.3],[0.1,51.3],[0.1,51.7],[-0.6,51.7],[-0.6,51.3]]]},
           "upperLimit":{"value":2500,"unit":1,"referenceDatum":1},"lowerLimit":{"value":0,"unit":1,"referenceDatum":0}},
          {"_id":"a2","name":"LONDON TMA","type":7,"icaoClass":0,"country":"GB",
           "geometry":{"type":"Polygon","coordinates":[[[-1,51],[1,51],[1,52],[-1,52],[-1,51]]]},
           "upperLimit":{"value":195,"unit":6,"referenceDatum":2},"lowerLimit":{"value":2500,"unit":1,"referenceDatum":1}},
          {"_id":"a3","name":"US ONE","type":0,"icaoClass":1,"country":"US",
           "geometry":{"type":"Polygon","coordinates":[[[-117,32],[-116,32],[-116,33],[-117,32]]]}}]}"#;
        let (v, more) = parse_openaip(b).unwrap();
        assert!(more);
        assert_eq!(v.len(), 2, "the US is the FAA's");
        let tma = v.get(1).unwrap();
        assert_eq!(
            (tma.kind.clone(), tma.ceiling.plain(), tma.floor.plain()),
            (Kind::TerminalArea, "FL195".into(), "2,500 feet".into())
        );
    }

    #[test]
    fn tiles_cover_the_view_nearest_first() {
        let t = tiles(LatLon::new(32.72, -117.16), 60.0);
        assert_eq!(t.first(), Some(&(16, -59)));
        assert!(t.len() <= MAX_TILES && t.len() >= 2);
        assert_eq!(tile_box((16, -59)), (-118.0, 32.0, -116.0, 34.0));
    }
}
