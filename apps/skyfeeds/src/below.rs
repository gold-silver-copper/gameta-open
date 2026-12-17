//! What is below a point: the towns (GeoNames' places of 5,000 people or
//! more, CC BY 4.0, downloaded once a month) for "over Chula Vista" or
//! "12 km north of Tijuana", and the landmarks Wikipedia has articles for
//! near it (geosearch, then the article's summary; text CC BY-SA 4.0).

use crate::geo::{self, LatLon};
use serde_json::Value;
use std::collections::HashMap;

pub const CITIES: &str = "https://download.geonames.org/export/dump/cities5000.zip";
pub const ADMIN1: &str = "https://download.geonames.org/export/dump/admin1CodesASCII.txt";
pub const WIKI_API: &str = "https://en.wikipedia.org/w/api.php";
pub const WIKI_SUMMARY: &str = "https://en.wikipedia.org/api/rest_v1/page/summary";

/// A town.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    /// ISO country code ("US") and the state or province ("California").
    pub country: String,
    pub region: String,
    pub at: LatLon,
    pub population: u64,
    /// "America/Los_Angeles".
    pub time_zone: String,
}

/// Every town, bucketed by whole degrees for nearby searches.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub all: Vec<Place>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

fn cell(p: LatLon) -> (i32, i32) {
    (p.lat.floor() as i32, p.lon.floor() as i32)
}

impl Places {
    pub fn new(all: Vec<Place>) -> Places {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, p) in all.iter().enumerate() {
            cells.entry(cell(p.at)).or_default().push(i);
        }
        Places { all, cells }
    }

    /// The towns within `km` of `p` (at most a few degrees), nearest
    /// first, with their distances (m).
    pub fn near(&self, p: LatLon, km: f64) -> Vec<(&Place, f64)> {
        let reach_lat = (km / 111.0).ceil() as i32;
        let reach_lon = (km / (111.0 * p.lat.to_radians().cos().max(0.05)))
            .ceil()
            .min(180.0) as i32;
        let (a, o) = cell(p);
        let mut out: Vec<(&Place, f64)> = Vec::new();
        for da in -reach_lat..=reach_lat {
            for d_o in -reach_lon..=reach_lon {
                let lon = (o + d_o + 180).rem_euclid(360) - 180;
                for &i in self.cells.get(&(a + da, lon)).into_iter().flatten() {
                    if let Some(q) = self.all.get(i) {
                        let d = geo::distance(p, q.at);
                        if d <= km * 1000.0 {
                            out.push((q, d));
                        }
                    }
                }
            }
        }
        out.sort_by(|x, y| x.1.total_cmp(&y.1));
        out
    }

    /// The towns whose name starts with `q` (any case), the one named
    /// exactly first, then the biggest; at most `n`.
    pub fn find(&self, q: &str, n: usize) -> Vec<&Place> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut v: Vec<&Place> = self
            .all
            .iter()
            .filter(|p| p.name.to_lowercase().starts_with(&q) || p.label().to_lowercase() == q)
            .collect();
        v.sort_by(|a, b| {
            let exact = |p: &Place| p.name.to_lowercase() != q && p.label().to_lowercase() != q;
            exact(a)
                .cmp(&exact(b))
                .then(b.population.cmp(&a.population))
        });
        v.truncate(n);
        v
    }

    /// Where `p` is, in words: "over Chula Vista, California" within a
    /// town's reach (bigger towns reach further), else "12 km north of
    /// Tijuana, Baja California" from the most notable town within 150 km;
    /// none in the empty places (the sea, the desert).
    pub fn describe(&self, p: LatLon) -> Option<String> {
        let near = self.near(p, 150.0);
        let reach = |q: &Place| 1500.0 + 25.0 * (q.population as f64).sqrt();
        if let Some((q, _)) = near.iter().find(|(q, d)| *d < reach(q).min(15_000.0)) {
            return Some(format!("over {}", q.label()));
        }
        // The most notable: big and close.
        let (q, d) = near
            .iter()
            .max_by(|x, y| score(x.0, x.1).total_cmp(&score(y.0, y.1)))?;
        let dir = crate::words::direction(geo::bearing(q.at, p));
        Some(format!("{:.0} km {dir} of {}", d / 1000.0, q.label()))
    }
}

fn score(q: &Place, d: f64) -> f64 {
    (q.population as f64).ln_1p() - 2.0 * (d / 10_000.0).ln_1p()
}

impl Place {
    /// "Chula Vista, California".
    pub fn label(&self) -> String {
        if self.region.is_empty() {
            self.name.clone()
        } else {
            format!("{}, {}", self.name, self.region)
        }
    }
}

/// GeoNames' first-level divisions: "US.CA" to "California".
pub fn parse_admin1(bytes: &[u8]) -> HashMap<String, String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some((f.next()?.to_string(), f.next()?.to_string()))
        })
        .collect()
}

/// The towns of a GeoNames cities dump (zipped or not), with the regions'
/// names from `admin1`.
pub fn parse_cities(bytes: &[u8], admin1: &HashMap<String, String>) -> Result<Places, String> {
    let text = if bytes.starts_with(b"PK") {
        crate::zip::find(bytes, ".txt")?
    } else {
        bytes.to_vec()
    };
    let text = String::from_utf8_lossy(&text);
    let all: Vec<Place> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let country = f.get(8)?.to_string();
            let region = admin1
                .get(&format!("{country}.{}", f.get(10)?))
                .cloned()
                .unwrap_or_default();
            Some(Place {
                name: f.get(1)?.to_string(),
                at: LatLon::new(f.get(4)?.parse().ok()?, f.get(5)?.parse().ok()?),
                population: f.get(14)?.parse().unwrap_or(0),
                time_zone: f.get(17).unwrap_or(&"").to_string(),
                country,
                region,
            })
        })
        .collect();
    if all.is_empty() {
        return Err("geonames: no places".into());
    }
    Ok(Places::new(all))
}

/// A Wikipedia article about a place near the point asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Landmark {
    pub title: String,
    pub page_id: u64,
    pub at: LatLon,
    /// From the point asked about, metres.
    pub distance_m: f64,
}

impl Landmark {
    pub fn link(&self) -> String {
        format!("https://en.wikipedia.org/?curid={}", self.page_id)
    }
}

/// The articles within `radius_m` (10 to 10,000) of `p`, at most `limit`
/// (up to 500).
pub fn geosearch_url(p: LatLon, radius_m: f64, limit: u32) -> String {
    format!(
        "{WIKI_API}?action=query&list=geosearch&gscoord={:.5}%7C{:.5}&gsradius={:.0}&gslimit={}&format=json",
        p.lat,
        p.lon,
        radius_m.clamp(10.0, 10_000.0),
        limit.clamp(1, 500)
    )
}

pub fn parse_geosearch(bytes: &[u8]) -> Result<Vec<Landmark>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("wikipedia: {e}"))?;
    if let Some(e) = v.pointer("/error/info").and_then(Value::as_str) {
        return Err(format!("wikipedia: {e}"));
    }
    let list = v
        .pointer("/query/geosearch")
        .and_then(Value::as_array)
        .ok_or("wikipedia: no geosearch")?;
    Ok(list
        .iter()
        .filter_map(|g| {
            Some(Landmark {
                title: g.get("title")?.as_str()?.to_string(),
                page_id: g.get("pageid")?.as_u64()?,
                at: LatLon::new(g.get("lat")?.as_f64()?, g.get("lon")?.as_f64()?),
                distance_m: g.get("dist").and_then(Value::as_f64).unwrap_or(0.0),
            })
        })
        .collect())
}

/// An article's summary.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub title: String,
    /// "Neighborhood in San Diego, California".
    pub description: Option<String>,
    /// The first paragraph, plain text.
    pub extract: String,
    /// A thumbnail's URL (Wikimedia Commons; its licence is on its page).
    pub thumbnail: Option<String>,
    pub link: String,
}

pub fn summary_url(title: &str) -> String {
    let t: String = title
        .replace(' ', "_")
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'(' | b')' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("{WIKI_SUMMARY}/{t}")
}

pub fn parse_summary(bytes: &[u8]) -> Result<Summary, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("wikipedia summary: {e}"))?;
    let s = |p: &str| v.pointer(p).and_then(Value::as_str).map(str::to_string);
    Ok(Summary {
        title: s("/title").ok_or("wikipedia summary: no title")?,
        description: s("/description"),
        extract: s("/extract").unwrap_or_default(),
        thumbnail: s("/thumbnail/source"),
        link: s("/content_urls/desktop/page").unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        let admin = parse_admin1(include_bytes!("../samples/geonames_admin1.txt"));
        parse_cities(include_bytes!("../samples/geonames_cities.zip"), &admin).unwrap()
    }

    /// A typed name finds the town: the one named exactly before bigger
    /// ones that only start with it; any case.
    #[test]
    fn towns_by_name() {
        let p = places();
        let f = p.find("chula", 3);
        assert_eq!(f.first().map(|x| x.name.as_str()), Some("Chula Vista"));
        let sd = p.find("san diego", 5);
        assert_eq!(
            sd.first().map(|x| x.label()).as_deref(),
            Some("San Diego, California")
        );
        let big = p.find("san", 20);
        assert!(
            big.windows(2)
                .all(|w| w[0].population >= w[1].population || w[0].name.to_lowercase() == "san")
        );
        assert!(p.find("  ", 5).is_empty());
        assert!(p.find("zzzqqq", 5).is_empty());
    }

    #[test]
    fn towns_below() {
        let p = places();
        let sd = p.all.iter().find(|p| p.name == "San Diego").unwrap();
        assert_eq!(sd.region, "California");
        assert!(sd.population > 1_000_000);
        assert_eq!(sd.time_zone, "America/Los_Angeles");
        let near = p.near(geo::SAN_DIEGO, 20.0);
        assert!(near.windows(2).all(|w| w[0].1 <= w[1].1));
        assert!(near.iter().all(|(_, d)| *d <= 20_000.0));
        assert_eq!(
            p.describe(LatLon::new(32.72, -117.16)).as_deref(),
            Some("over San Diego, California")
        );
        let tj = p.describe(LatLon::new(32.53, -117.02)).unwrap();
        assert!(tj.contains("Tijuana, Baja California"), "{tj}");
        let sea = p.describe(LatLon::new(32.7, -117.6)).unwrap();
        assert!(sea.contains("km west of"), "{sea}");
        assert_eq!(p.describe(LatLon::new(0.0, -140.0)), None);
        assert!(
            p.describe(LatLon::new(33.0, -118.9))
                .unwrap()
                .contains("west of"),
            "150 km out to sea"
        );
    }

    #[test]
    fn landmarks_and_summaries() {
        let l = parse_geosearch(include_bytes!("../samples/wiki_geosearch.json")).unwrap();
        assert!(l.len() >= 10);
        assert!(l.windows(2).all(|w| w[0].distance_m <= w[1].distance_m));
        assert!(l.iter().any(|l| l.title == "Cortez Hill, San Diego"));
        let s = parse_summary(include_bytes!("../samples/wiki_summary.json")).unwrap();
        assert_eq!(s.title, "Cortez Hill, San Diego");
        assert!(s.extract.len() > 50);
        assert!(summary_url("Cortez Hill, San Diego").ends_with("/Cortez_Hill%2C_San_Diego"));
        assert!(geosearch_url(geo::SAN_DIEGO, 1e6, 9999).contains("gsradius=10000&gslimit=500"));
    }
}
