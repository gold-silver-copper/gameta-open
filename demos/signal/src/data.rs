//! The data, downloaded once into `signal/data/` (and the shared tiles into
//! the demos' `data/`), and its parsers: TeleGeography's submarine cables
//! and landing points, OpenStreetMap's data centres, Natural Earth's
//! populated places, CelesTrak's Starlink elements and the seafloor off
//! Bilbao from Mapzen's Terrarium tiles.

use engine::data::Cache;
use serde_json::Value;
use std::collections::HashMap;

const CABLES: &str = "https://www.submarinecablemap.com/api/v3/cable/cable-geo.json";
const LANDINGS: &str = "https://www.submarinecablemap.com/api/v3/landing-point/landing-point-geo.json";
const CABLE_INFO: &str = "https://www.submarinecablemap.com/api/v3/cable/";
const PLACES: &str = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_populated_places_simple.geojson";
const STARLINK: &str = "https://celestrak.org/NORAD/elements/gp.php?GROUP=starlink&FORMAT=json";
const OVERPASS: &str = "https://overpass-api.de/api/interpreter";
const DATA_CENTRES: &str = "[out:json][timeout:240];nwr[\"telecom\"=\"data_center\"];out center;";

/// The demo's own download directory.
pub fn cache() -> Cache {
    Cache::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))
}

fn json(bytes: &[u8], what: &str) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{what}: {e}"))
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// The great-circle distance in km between two (lat, lon) in degrees.
pub fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, la2) = (a.0.to_radians(), b.0.to_radians());
    let dla = la2 - la1;
    let dlo = (b.1 - a.1).to_radians();
    let h = (dla * 0.5).sin().powi(2) + la1.cos() * la2.cos() * (dlo * 0.5).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

// ---------------------------------------------------------------- cables

/// A submarine cable: its route on the map (polylines of (lat, lon)), the
/// year it was ready for service and its length as TeleGeography gives it.
#[derive(Clone, Debug)]
pub struct Cable {
    pub id: String,
    pub name: String,
    pub lines: Vec<Vec<(f64, f64)>>,
    /// Ready for service (0 when unknown).
    pub year: f32,
    pub planned: bool,
    /// TeleGeography's stated length, km (0 when not given).
    pub length_km: f64,
    pub owners: String,
}

impl Cable {
    /// The length of its drawn route, km.
    pub fn route_km(&self) -> f64 {
        self.lines.iter().flat_map(|l| l.windows(2)).map(|w| match w {
            [a, b] => haversine_km(*a, *b),
            _ => 0.0,
        }).sum()
    }
}

/// A cable landing point.
#[derive(Clone, Debug)]
pub struct Landing {
    pub lat: f64,
    pub lon: f64,
}

type CableGeo = (String, String, Vec<Vec<(f64, f64)>>);

/// The cables' routes (one feature per route, several per cable).
fn parse_cable_geo(bytes: &[u8]) -> Result<Vec<CableGeo>, String> {
    let v = json(bytes, "cable-geo.json")?;
    let mut by_id: Vec<CableGeo> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for feat in v
        .get("features")
        .and_then(Value::as_array)
        .ok_or("cable-geo.json: no features")?
    {
        let props = feat.get("properties");
        let id = props
            .and_then(|p| p.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let name = props
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut lines = Vec::new();
        for line in feat
            .get("geometry")
            .and_then(|g| g.get("coordinates"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let pts: Vec<(f64, f64)> = line
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some((f(p.get(1)?)?, f(p.get(0)?)?)))
                .collect();
            if pts.len() >= 2 {
                lines.push(pts);
            }
        }
        if id.is_empty() || lines.is_empty() {
            continue;
        }
        match index.get(&id) {
            Some(&i) => {
                if let Some(c) = by_id.get_mut(i) {
                    c.2.extend(lines);
                }
            }
            None => {
                index.insert(id.clone(), by_id.len());
                by_id.push((id, name, lines));
            }
        }
    }
    Ok(by_id)
}

/// One cable's facts from TeleGeography: (year, planned, length km, owners).
fn parse_info(v: &Value) -> (f32, bool, f64, String) {
    let year = v.get("rfs_year").and_then(f).unwrap_or(0.0) as f32;
    let planned = v.get("is_planned").and_then(Value::as_bool).unwrap_or(false);
    let length = v
        .get("length")
        .and_then(Value::as_str)
        .map(|s| s.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let owners = v
        .get("owners")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    (year, planned, length, owners)
}

/// Every cable's facts, fetched once (one small file each, eight at a
/// time) and kept together in `cable-info.json`.
fn cable_info(ids: &[String]) -> Result<HashMap<String, Value>, String> {
    let c = cache();
    let path = c.dir.join("cable-info.json");
    if let Ok(bytes) = std::fs::read(&path) {
        let v = json(&bytes, "cable-info.json")?;
        if let Some(m) = v.as_object() {
            return Ok(m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        }
    }
    eprintln!("signal: fetching the facts of {} cables (once)", ids.len());
    let fetch = |id: &str| -> Result<Value, String> {
        let url = format!("{CABLE_INFO}{id}.json");
        let mut last = String::new();
        for _ in 0..3 {
            match ureq::get(&url).header("User-Agent", "demoscene-demo/0.1").call() {
                Ok(mut r) => match r.body_mut().read_to_vec() {
                    Ok(b) => return json(&b, id),
                    Err(e) => last = e.to_string(),
                },
                Err(e) => last = e.to_string(),
            }
        }
        Err(format!("{url}: {last}"))
    };
    let mut out = HashMap::new();
    for chunk in ids.chunks(8) {
        let got: Vec<(String, Result<Value, String>)> = std::thread::scope(|s| {
            let hs: Vec<_> = chunk.iter().map(|id| (id.clone(), s.spawn(move || fetch(id)))).collect();
            hs.into_iter()
                .map(|(id, h)| (id, h.join().unwrap_or_else(|_| Err("fetch failed".into()))))
                .collect()
        });
        for (id, r) in got {
            out.insert(id, r?);
        }
    }
    let all: serde_json::Map<String, Value> = out.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let bytes = serde_json::to_vec(&Value::Object(all)).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&c.dir).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(out)
}

pub fn cables() -> Result<Vec<Cable>, String> {
    let geo = parse_cable_geo(&cache().get("cable-geo.json", CABLES)?)?;
    let ids: Vec<String> = geo.iter().map(|g| g.0.clone()).collect();
    let info = cable_info(&ids)?;
    Ok(geo
        .into_iter()
        .map(|(id, name, lines)| {
            let (year, planned, length_km, owners) = info.get(&id).map(parse_info).unwrap_or((0.0, false, 0.0, String::new()));
            Cable {
                id,
                name,
                lines,
                year,
                planned,
                length_km,
                owners,
            }
        })
        .collect())
}

pub fn landings() -> Result<Vec<Landing>, String> {
    let v = json(&cache().get("landing-point-geo.json", LANDINGS)?, "landing-point-geo.json")?;
    Ok(v.get("features")
        .and_then(Value::as_array)
        .ok_or("landing points: no features")?
        .iter()
        .filter_map(|feat| {
            let c = feat.get("geometry")?.get("coordinates")?.as_array()?;
            Some(Landing {
                lon: f(c.first()?)?,
                lat: f(c.get(1)?)?,
            })
        })
        .collect())
}

// ---------------------------------------------------------------- people and buildings

/// A populated place and how many people live there.
#[derive(Clone, Debug)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
    pub pop: f64,
    pub name: String,
}

pub fn parse_places(bytes: &[u8]) -> Result<Vec<Place>, String> {
    let v = json(bytes, "places")?;
    Ok(v.get("features")
        .and_then(Value::as_array)
        .ok_or("places: no features")?
        .iter()
        .filter_map(|feat| {
            let p = feat.get("properties")?;
            Some(Place {
                lat: p.get("latitude").and_then(f)?,
                lon: p.get("longitude").and_then(f)?,
                pop: p.get("pop_max").and_then(f).unwrap_or(0.0).max(0.0),
                name: p
                    .get("nameascii")
                    .and_then(Value::as_str)
                    .or_else(|| p.get("name").and_then(Value::as_str))
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect())
}

pub fn places() -> Result<Vec<Place>, String> {
    parse_places(&cache().get("ne_10m_populated_places_simple.geojson", PLACES)?)
}

/// Data centres mapped in OpenStreetMap (lat, lon).
pub fn parse_data_centres(bytes: &[u8]) -> Result<Vec<(f64, f64)>, String> {
    let v = json(bytes, "data centres")?;
    Ok(v.get("elements")
        .and_then(Value::as_array)
        .ok_or("data centres: no elements")?
        .iter()
        .filter_map(|e| {
            let lat = e
                .get("lat")
                .and_then(f)
                .or_else(|| e.get("center")?.get("lat").and_then(f))?;
            let lon = e
                .get("lon")
                .and_then(f)
                .or_else(|| e.get("center")?.get("lon").and_then(f))?;
            Some((lat, lon))
        })
        .collect())
}

pub fn data_centres() -> Result<Vec<(f64, f64)>, String> {
    let c = cache();
    let bytes = c.post("data-centres.json", OVERPASS, &[("data", DATA_CENTRES)])?;
    let parsed = parse_data_centres(&bytes);
    if parsed.is_err() {
        // A busy server answers with a page, not data: try again next run.
        let _ = std::fs::remove_file(c.dir.join("data-centres.json"));
    }
    parsed
}

// ---------------------------------------------------------------- satellites

/// A satellite's mean elements (CelesTrak's OMM, as SGP4 would take them).
#[derive(Clone, Copy, Debug)]
pub struct Elements {
    /// Julian date of the epoch.
    pub epoch: f64,
    /// Revolutions a day.
    pub mean_motion: f64,
    pub ecc: f64,
    /// Degrees.
    pub inc: f64,
    pub raan: f64,
    pub argp: f64,
    pub mean_anomaly: f64,
}

/// The Julian date of an ISO time "2026-11-13T15:40:32.105568".
pub fn julian(iso: &str) -> Option<f64> {
    let (date, time) = iso.split_once('T').unwrap_or((iso, "0:0:0"));
    let mut d = date.split('-').map(|s| s.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.trim_end_matches('Z').split(':').map(|s| s.parse::<f64>().ok());
    let (hh, mm, ss) = (t.next().flatten().unwrap_or(0.0), t.next().flatten().unwrap_or(0.0), t.next().flatten().unwrap_or(0.0));
    let (y2, m2) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let a = y2.div_euclid(100);
    let b = 2 - a + a.div_euclid(4);
    let jd0 = (365.25 * (y2 + 4716) as f64).floor() + (30.6001 * (m2 + 1) as f64).floor() + day as f64 + b as f64 - 1524.5;
    Some(jd0 + (hh + mm / 60.0 + ss / 3600.0) / 24.0)
}

pub fn parse_elements(bytes: &[u8]) -> Result<Vec<Elements>, String> {
    let v = json(bytes, "satellites")?;
    Ok(v.as_array()
        .ok_or("satellites: not a list")?
        .iter()
        .filter_map(|s| {
            Some(Elements {
                epoch: julian(s.get("EPOCH")?.as_str()?)?,
                mean_motion: s.get("MEAN_MOTION").and_then(f)?,
                ecc: s.get("ECCENTRICITY").and_then(f)?,
                inc: s.get("INCLINATION").and_then(f)?,
                raan: s.get("RA_OF_ASC_NODE").and_then(f)?,
                argp: s.get("ARG_OF_PERICENTER").and_then(f)?,
                mean_anomaly: s.get("MEAN_ANOMALY").and_then(f)?,
            })
        })
        // Still in orbit, not decaying: low Earth orbit with a sane motion.
        .filter(|e| (10.0..17.0).contains(&e.mean_motion) && e.ecc < 0.05)
        .collect())
}

pub fn starlink() -> Result<Vec<Elements>, String> {
    let c = cache();
    let bytes = c.get("starlink.json", STARLINK)?;
    let parsed = parse_elements(&bytes);
    if parsed.as_ref().map_or(true, |v| v.is_empty()) {
        let _ = std::fs::remove_file(c.dir.join("starlink.json"));
        return Err("starlink: no elements in CelesTrak's answer (try again later)".into());
    }
    parsed
}

// ---------------------------------------------------------------- the seafloor

/// The seafloor where MAREA comes ashore: Terrarium heights (metres, rows
/// north first) over a block of tiles, its ground size and centre.
pub struct Seafloor {
    pub heights: Vec<f32>,
    pub size: [u32; 2],
    /// Metres east and south.
    pub extent_m: [f64; 2],
    /// The block's centre (lat, lon): the local space's origin.
    pub centre: (f64, f64),
    zoom: u32,
    x0: u32,
    y0: u32,
}

pub const FLOOR_ZOOM: u32 = 10;
/// The block: north-west and south-east corners (lat, lon).
pub const FLOOR_BOUNDS: ((f64, f64), (f64, f64)) = ((44.95, -5.15), (43.2, -2.7));

fn tile_x(lon: f64, n: f64) -> f64 {
    (lon + 180.0) / 360.0 * n
}
fn tile_y(lat: f64, n: f64) -> f64 {
    let l = lat.to_radians();
    (1.0 - (l.tan() + 1.0 / l.cos()).ln() / std::f64::consts::PI) * 0.5 * n
}
fn tile_lat(y: f64, n: f64) -> f64 {
    let k = std::f64::consts::PI * (1.0 - 2.0 * y / n);
    k.sinh().atan().to_degrees()
}

impl Seafloor {
    /// Local metres (x east, z south) of (lat, lon), on the mosaic's own
    /// Mercator grid so the cable lies where the heights are.
    pub fn local(&self, lat: f64, lon: f64) -> (f64, f64) {
        let n = f64::from(1u32 << self.zoom);
        let tx = tile_x(lon, n) - f64::from(self.x0);
        let ty = tile_y(lat, n) - f64::from(self.y0);
        let (w, h) = (f64::from(self.size[0]) / 256.0, f64::from(self.size[1]) / 256.0);
        ((tx / w - 0.5) * self.extent_m[0], (ty / h - 0.5) * self.extent_m[1])
    }

    /// The seafloor's height (m) at local (x, z), between texels.
    pub fn height(&self, x: f64, z: f64) -> f32 {
        let (w, h) = (self.size[0] as usize, self.size[1] as usize);
        let u = (x / self.extent_m[0] + 0.5) * w as f64 - 0.5;
        let v = (z / self.extent_m[1] + 0.5) * h as f64 - 0.5;
        engine::data::bilinear(&self.heights, w, h, u as f32, v as f32)
    }
}

pub fn seafloor() -> Result<Seafloor, String> {
    let ((n_lat, w_lon), (s_lat, e_lon)) = FLOOR_BOUNDS;
    let z = FLOOR_ZOOM;
    let n = f64::from(1u32 << z);
    let x0 = tile_x(w_lon, n).floor() as u32;
    let x1 = tile_x(e_lon, n).ceil() as u32;
    let y0 = tile_y(n_lat, n).floor() as u32;
    let y1 = tile_y(s_lat, n).ceil() as u32;
    let (nx, ny) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
    let heights = engine::assets::elevation(z, x0, y0, nx, ny)?;
    let mid_y = f64::from(y0) + f64::from(ny) * 0.5;
    let mid_x = f64::from(x0) + f64::from(nx) * 0.5;
    let centre = (tile_lat(mid_y, n), mid_x / n * 360.0 - 180.0);
    let tile_m = 2.0 * std::f64::consts::PI * 6_378_137.0 * centre.0.to_radians().cos() / n;
    Ok(Seafloor {
        heights,
        size: [nx * 256, ny * 256],
        extent_m: [f64::from(nx) * tile_m, f64::from(ny) * tile_m],
        centre,
        zoom: z,
        x0,
        y0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn julian_dates() {
        let j = julian("2000-01-01T12:00:00").unwrap_or(0.0);
        assert!((j - 2451545.0).abs() < 1e-6, "{j}");
        let k = julian("2026-11-13T15:40:32.105568").unwrap_or(0.0);
        assert!(k > 2461000.0 && k < 2462000.0);
    }

    #[test]
    fn distances() {
        let d = haversine_km((51.51, -0.13), (-33.87, 151.21));
        assert!((d - 16_990.0).abs() < 60.0, "London to Sydney {d}");
    }

    #[test]
    fn parsers_read_their_formats() {
        let geo = br#"{"features":[{"properties":{"id":"a","name":"A"},"geometry":{"coordinates":[[[0,0],[1,1]]]}},
            {"properties":{"id":"a","name":"A"},"geometry":{"coordinates":[[[2,2],[3,3]]]}}]}"#;
        let g = parse_cable_geo(geo).unwrap_or_default();
        assert_eq!(g.len(), 1);
        assert_eq!(g.first().map(|c| c.2.len()), Some(2));
        let (y, p, l, _) = parse_info(&serde_json::json!({"rfs_year": 2018, "length": "6,605 km", "is_planned": false}));
        assert_eq!((y, p, l), (2018.0, false, 6605.0));
        let dc = parse_data_centres(br#"{"elements":[{"lat":1,"lon":2},{"center":{"lat":3,"lon":4}}]}"#).unwrap_or_default();
        assert_eq!(dc, vec![(1.0, 2.0), (3.0, 4.0)]);
        let el = parse_elements(br#"[{"EPOCH":"2026-11-13T15:40:32","MEAN_MOTION":15.7,"ECCENTRICITY":0.0001,"INCLINATION":53.1,"RA_OF_ASC_NODE":60.9,"ARG_OF_PERICENTER":342.6,"MEAN_ANOMALY":17.4}]"#).unwrap_or_default();
        assert_eq!(el.len(), 1);
    }

    /// The real downloads parse (needs the network the first time).
    #[test]
    #[ignore]
    fn the_data_loads() {
        let c = cables().unwrap();
        assert!(c.len() > 500);
        assert!(c.iter().filter(|c| c.year > 1980.0).count() > 400);
        assert!(landings().unwrap().len() > 1000);
        assert!(places().unwrap().len() > 5000);
        assert!(data_centres().unwrap().len() > 1000);
        assert!(starlink().unwrap().len() > 5000);
        let s = seafloor().unwrap();
        assert!(s.heights.iter().any(|h| *h < -4000.0));
    }
}
