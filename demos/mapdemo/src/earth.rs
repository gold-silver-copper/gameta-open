//! The real Earth, turned into the textures and tables the shaders read.
//!
//! From the engine's shared assets (downloaded once for every screen):
//! - Elevation and ocean depth: AWS Terrain Tiles (Terrarium encoding,
//!   from SRTM, GMTED, ETOPO1 and others), zoom 4 for the whole world,
//!   zoom 8 around Everest for the terrain flyover.
//! - Colour and night lights: NASA Blue Marble and DMSP city lights
//!   (public domain), via Wikimedia Commons.
//! - Sentinel-2 cloudless imagery (EOX).
//!
//! Only MERIDIAN's own data goes into its `data/`: countries and cities
//! (Natural Earth, public domain), earthquakes (USGS) and the airline
//! network (OpenFlights).

use engine::assets::{self, SENTINEL2};
use engine::data::{Cache, Image, bilinear, merc_x, merc_y};
use std::sync::Arc;
use std::collections::HashMap;

pub const WORLD_W: usize = 4096;
pub const WORLD_H: usize = 2048;
pub const DETAIL_N: usize = 2048;
pub const MAX_CITIES: usize = 48;
pub const MAX_COUNTRIES: usize = 256;

/// The flyover's high-resolution patch: lat 23.5..31.5, lon 83.5..90.5.
pub const DETAIL_BOUNDS: [f32; 4] = [23.5, 31.5, 83.5, 90.5];
/// Mount Everest.
pub const PEAK: (f32, f32) = (27.988, 86.925);

const WORLD_ZOOM: u32 = 4;
const DETAIL_ZOOM: u32 = 8;
const COUNTRIES: &str =
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_50m_admin_0_countries.geojson";
const PLACES: &str =
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_110m_populated_places_simple.geojson";

/// Cities the flight routes start from, if Natural Earth lists them.
const HUBS: [&str; 4] = ["London", "New York", "Tokyo", "Singapore"];

pub struct City {
    pub name: String,
    pub lat: f32,
    pub lon: f32,
    pub pop: f32,
}

/// An earthquake from the USGS catalogue.
pub struct Quake {
    pub lat: f32,
    pub lon: f32,
    pub depth_km: f32,
    pub mag: f32,
    /// When in the month it struck, 0..1.
    pub when: f32,
}

const AIRPORTS: &str = "https://raw.githubusercontent.com/jpatokal/openflights/master/data/airports.dat";
const ROUTES: &str = "https://raw.githubusercontent.com/jpatokal/openflights/master/data/routes.dat";
pub const MAX_ROUTES: usize = 14_000;

/// CSV fields, with double-quoted fields allowed to hold commas.
fn csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The world's airline network (OpenFlights, ODbL): each airport pair
/// flown by any airline, busiest first, as two unit directions with the
/// number of airlines flying it and a random seed.
fn routes(cache: &Cache) -> Vec<[[f32; 4]; 2]> {
    let load = || -> Result<Vec<[[f32; 4]; 2]>, String> {
        let airports = cache.get("airports.dat", AIRPORTS)?;
        let routes = cache.get("routes.dat", ROUTES)?;
        let mut at: HashMap<u32, (f32, f32)> = HashMap::new();
        for line in String::from_utf8_lossy(&airports).lines() {
            let f = csv(line);
            if let (Some(id), Some(lat), Some(lon)) = (f.first(), f.get(6), f.get(7))
                && let (Ok(id), Ok(lat), Ok(lon)) = (id.parse::<u32>(), lat.parse::<f32>(), lon.parse::<f32>())
            {
                at.insert(id, (lat, lon));
            }
        }
        let mut pairs: HashMap<(u32, u32), u32> = HashMap::new();
        for line in String::from_utf8_lossy(&routes).lines() {
            let f = csv(line);
            if let (Some(a), Some(b)) = (f.get(3).and_then(|s| s.parse::<u32>().ok()), f.get(5).and_then(|s| s.parse::<u32>().ok()))
                && a != b
            {
                *pairs.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let mut list: Vec<((u32, u32), u32)> = pairs.into_iter().collect();
        list.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        Ok(list
            .into_iter()
            .filter_map(|((a, b), n)| {
                let (pa, pb) = (at.get(&a)?, at.get(&b)?);
                let (da, db) = (dir_of(pa.0, pa.1), dir_of(pb.0, pb.1));
                let seed = ((a.wrapping_mul(2_654_435_761) ^ b) % 10_007) as f32 / 10_007.0;
                Some([[da[0], da[1], da[2], n as f32], [db[0], db[1], db[2], seed]])
            })
            .take(MAX_ROUTES)
            .collect())
    };
    match load() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("flights: {e}");
            Vec::new()
        }
    }
}

fn dir_of(lat: f32, lon: f32) -> [f32; 3] {
    dir(lat, lon)
}

// ---------------------------------------------------------------- Sentinel-2

/// The New York pyramid: zooms 3..=14, a 4x4 window of tiles each.
pub const PYR_LEVELS: usize = 12;
pub const PYR_SIZE: usize = 1024;
const PYR_TARGET: (f32, f32) = (40.75, -73.99);

/// Sentinel-2 cloudless tiles from the shared pyramid, eight downloads at
/// a time; a missing tile stays black.
fn s2_tiles(jobs: &[(u32, u32, u32)]) -> Vec<((u32, u32, u32), Arc<Image>)> {
    std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .chunks(jobs.len().div_ceil(8).max(1))
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|&(z, x, y)| {
                            let tile = SENTINEL2.tile(z, x, y).ok()?;
                            (tile.size == [256, 256]).then_some(((z, x, y), tile))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

/// Pastes a 256x256 RGBA tile into an RGBA image `w` wide at (ox, oy).
fn paste(img: &mut [u8], w: usize, tile: &[u8], ox: usize, oy: usize) {
    for row in 0..256 {
        let (s, d) = (row * 256 * 4, ((oy + row) * w + ox) * 4);
        if let (Some(src), Some(dst)) = (tile.get(s..s + 256 * 4), img.get_mut(d..d + 256 * 4)) {
            dst.copy_from_slice(src);
        }
    }
}

pub struct Pyramid {
    /// PYR_LEVELS layers of PYR_SIZE^2 RGBA.
    pub layers: Vec<u8>,
    /// Per level: zoom, tile x and y of the window's corner.
    pub origins: Vec<[f32; 4]>,
}

fn pyramid() -> Pyramid {
    let (lat, lon) = PYR_TARGET;
    let mut jobs = Vec::new();
    let mut origins = Vec::new();
    for level in 0..PYR_LEVELS as u32 {
        let z = level + 3;
        let cx = merc_x(lon, z).floor() as i64;
        let cy = merc_y(lat, z).floor() as i64;
        let n = 1i64 << z;
        let x0 = (cx - 1).clamp(0, (n - 4).max(0));
        let y0 = (cy - 1).clamp(0, (n - 4).max(0));
        origins.push([z as f32, x0 as f32, y0 as f32, 1.0]);
        for dy in 0..4 {
            for dx in 0..4 {
                jobs.push((z, (x0 + dx) as u32, (y0 + dy) as u32));
            }
        }
    }
    let mut layers = vec![0u8; PYR_LEVELS * PYR_SIZE * PYR_SIZE * 4];
    for ((z, x, y), px) in s2_tiles(&jobs) {
        let level = (z - 3) as usize;
        let Some(o) = origins.get(level) else { continue };
        let (ox, oy) = ((x as usize - o[1] as usize) * 256, (y as usize - o[2] as usize) * 256);
        let start = level * PYR_SIZE * PYR_SIZE * 4;
        if let Some(layer) = layers.get_mut(start..start + PYR_SIZE * PYR_SIZE * 4) {
            paste(layer, PYR_SIZE, &px.pixels, ox, oy);
        }
    }
    Pyramid { layers, origins }
}

/// Sentinel-2 at zoom 9 over the flyover patch, as RGBA on the patch's
/// plate carree grid (rows north to south).
fn drape() -> Vec<u8> {
    const Z: u32 = 9;
    let [la0, la1, lo0, lo1] = DETAIL_BOUNDS;
    let (tx0, tx1) = (merc_x(lo0, Z) as u32, merc_x(lo1, Z) as u32);
    let (ty0, ty1) = (merc_y(la1, Z) as u32, merc_y(la0, Z) as u32);
    let jobs: Vec<(u32, u32, u32)> = (ty0..=ty1).flat_map(|y| (tx0..=tx1).map(move |x| (Z, x, y))).collect();
    let (mw, mh) = (((tx1 - tx0 + 1) * 256) as usize, ((ty1 - ty0 + 1) * 256) as usize);
    let mut mosaic = vec![0u8; mw * mh * 4];
    for ((_, x, y), px) in s2_tiles(&jobs) {
        paste(&mut mosaic, mw, &px.pixels, ((x - tx0) * 256) as usize, ((y - ty0) * 256) as usize);
    }
    let mut out = vec![0u8; DETAIL_N * DETAIL_N * 4];
    for (i, px) in out.chunks_mut(4).enumerate() {
        let lon = lo0 + ((i % DETAIL_N) as f32 + 0.5) / DETAIL_N as f32 * (lo1 - lo0);
        let lat = la1 - ((i / DETAIL_N) as f32 + 0.5) / DETAIL_N as f32 * (la1 - la0);
        let x = ((merc_x(lon, Z) - tx0 as f32) * 256.0) as usize;
        let y = ((merc_y(lat, Z) - ty0 as f32) * 256.0) as usize;
        let s = (y.min(mh - 1) * mw + x.min(mw - 1)) * 4;
        if let Some(src) = mosaic.get(s..s + 4) {
            px.copy_from_slice(src);
        }
    }
    out
}

const USGS: &str = "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/4.5_month.geojson";

/// The 128 strongest earthquakes of the 30 days before the data was
/// downloaded; none (and a message) if the feed cannot be had.
fn quakes(cache: &Cache) -> Vec<Quake> {
    let parsed = cache.get("quakes.geojson", USGS)
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).map_err(|e| format!("quakes: {e}")));
    let json = match parsed {
        Ok(j) => j,
        Err(e) => {
            eprintln!("earthquakes: {e}");
            return Vec::new();
        }
    };
    let mut q: Vec<(Quake, f64)> = field(&json, "features")
        .as_array()
        .map(|fs| {
            fs.iter()
                .filter_map(|f| {
                    let c = field(field(f, "geometry"), "coordinates").as_array()?;
                    let p = field(f, "properties");
                    Some((
                        Quake {
                            lon: c.first()?.as_f64()? as f32,
                            lat: c.get(1)?.as_f64()? as f32,
                            depth_km: c.get(2).and_then(|v| v.as_f64()).unwrap_or(10.0) as f32,
                            mag: field(p, "mag").as_f64()? as f32,
                            when: 0.0,
                        },
                        field(p, "time").as_f64()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    q.sort_by(|a, b| b.0.mag.total_cmp(&a.0.mag));
    q.truncate(128);
    let (lo, hi) = q.iter().fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x.1), hi.max(x.1)));
    q.into_iter()
        .map(|(mut quake, t)| {
            quake.when = ((t - lo) / (hi - lo).max(1.0)) as f32;
            quake
        })
        .collect()
}

pub struct Earth {
    /// Per texel: elevation (km), unused, country id (0 = sea), border distance (radians).
    pub world: Vec<[f32; 4]>,
    /// Per texel: Blue Marble sRGB colour and night-light intensity.
    pub imagery: Vec<[u8; 4]>,
    pub imagery_size: [usize; 2],
    /// Elevation (km) of the flyover patch, rows north to south.
    pub detail: Vec<f32>,
    pub cities: Vec<City>,
    /// Per country (id - 1): choropleth value 0..1 (GDP per person, as a
    /// quantile), Natural Earth's 7-colour map colour.
    pub countries: Vec<[f32; 4]>,
    pub quakes: Vec<Quake>,
    pub routes: Vec<[[f32; 4]; 2]>,
    pub pyramid: Pyramid,
    /// Sentinel-2 RGBA over the flyover patch.
    pub drape: Vec<u8>,
}

fn cache() -> Cache {
    Cache::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"))
}

/// The Terrarium tiles x0..=x1, y0..=y1 at `zoom` as one mosaic of
/// metres, and its width and height.
fn mosaic(zoom: u32, x0: u32, x1: u32, y0: u32, y1: u32) -> Result<(Vec<f32>, usize, usize), String> {
    let (nx, ny) = (x1 - x0 + 1, y1 - y0 + 1);
    Ok((assets::elevation(zoom, x0, y0, nx, ny)?, nx as usize * 256, ny as usize * 256))
}

/// Every ring of a GeoJSON Polygon or MultiPolygon, grouped by polygon.
fn polygons(geom: &serde_json::Value) -> Vec<Vec<Vec<(f32, f32)>>> {
    let ring = |r: &serde_json::Value| -> Vec<(f32, f32)> {
        r.as_array()
            .map(|pts| {
                pts.iter()
                    .filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let poly = |p: &serde_json::Value| -> Vec<Vec<(f32, f32)>> {
        p.as_array().map(|rings| rings.iter().map(ring).collect()).unwrap_or_default()
    };
    let coords = field(geom, "coordinates");
    match field(geom, "type").as_str() {
        Some("Polygon") => vec![poly(coords)],
        Some("MultiPolygon") => coords.as_array().map(|ps| ps.iter().map(poly).collect()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Fills a polygon (even-odd over all its rings) into `ids` with `id`.
fn fill(ids: &mut [u16], rings: &[Vec<(f32, f32)>], id: u16) {
    let (w, h) = (WORLD_W as f32, WORLD_H as f32);
    let to_px = |&(lon, lat): &(f32, f32)| ((lon + 180.0) / 360.0 * w, (90.0 - lat) / 180.0 * h);
    let edges: Vec<((f32, f32), (f32, f32))> = rings
        .iter()
        .flat_map(|r| r.windows(2).filter_map(|p| Some((to_px(p.first()?), to_px(p.get(1)?)))))
        .collect();
    let (ymin, ymax) = edges
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), (a, b)| (lo.min(a.1).min(b.1), hi.max(a.1).max(b.1)));
    let y0 = (ymin - 0.5).ceil().max(0.0) as usize;
    let y1 = ((ymax - 0.5).floor().min(h - 1.0)).max(-1.0);
    if y1 < 0.0 {
        return;
    }
    let mut xs: Vec<f32> = Vec::new();
    for y in y0..=y1 as usize {
        let yc = y as f32 + 0.5;
        xs.clear();
        for ((ax, ay), (bx, by)) in &edges {
            if (*ay <= yc) != (*by <= yc) {
                xs.push(ax + (yc - ay) / (by - ay) * (bx - ax));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks(2) {
            if let [a, b] = pair {
                let x0 = (a - 0.5).ceil().max(0.0) as usize;
                let x1 = ((b - 0.5).floor()).min(w - 1.0);
                if x1 < 0.0 {
                    continue;
                }
                let row = y * WORLD_W;
                if let Some(span) = ids.get_mut(row + x0..=row + x1 as usize) {
                    span.fill(id);
                }
            }
        }
    }
}

/// Distance (pixels, chamfer 3-4) from each pixel to the nearest border
/// between two countries.
fn border_distance(ids: &[u16]) -> Vec<f32> {
    let (w, h) = (WORLD_W, WORLD_H);
    let id = |x: usize, y: usize| ids.get(y * w + x % w).copied().unwrap_or(0);
    let mut d = vec![f32::MAX; w * h];
    for y in 0..h {
        for x in 0..w {
            let c = id(x, y);
            let border = c != 0
                && [id(x + 1, y), id(x + w - 1, y), id(x, (y + 1).min(h - 1)), id(x, y.saturating_sub(1))]
                    .iter()
                    .any(|&n| n != 0 && n != c);
            if border && let Some(v) = d.get_mut(y * w + x) {
                *v = 0.5;
            }
        }
    }
    let get = |d: &[f32], x: isize, y: isize| -> f32 {
        if y < 0 || y >= h as isize {
            return f32::MAX;
        }
        let x = x.rem_euclid(w as isize) as usize;
        d.get(y as usize * w + x).copied().unwrap_or(f32::MAX)
    };
    for pass in 0..2 {
        let rows: Vec<usize> = if pass == 0 { (0..h).collect() } else { (0..h).rev().collect() };
        let s: isize = if pass == 0 { 1 } else { -1 };
        for y in rows {
            let cols: Vec<usize> = if pass == 0 { (0..w).collect() } else { (0..w).rev().collect() };
            for x in cols {
                let (xi, yi) = (x as isize, y as isize);
                let best = [
                    get(&d, xi - s, yi) + 1.0,
                    get(&d, xi, yi - s) + 1.0,
                    get(&d, xi - s, yi - s) + 1.414,
                    get(&d, xi + s, yi - s) + 1.414,
                ]
                .into_iter()
                .fold(f32::MAX, f32::min);
                if let Some(v) = d.get_mut(y * w + x) {
                    *v = v.min(best);
                }
            }
        }
    }
    d
}

/// `v[key]`, or null: JSON lookups that cannot panic.
fn field<'a>(v: &'a serde_json::Value, key: &str) -> &'a serde_json::Value {
    static NULL: serde_json::Value = serde_json::Value::Null;
    v.get(key).unwrap_or(&NULL)
}

fn prop_f64(p: &serde_json::Value, keys: &[&str]) -> f64 {
    keys.iter().find_map(|k| p.get(*k).and_then(|v| v.as_f64())).unwrap_or(0.0)
}

pub fn load() -> Result<Earth, String> {
    let cache = cache();
    let started = std::time::Instant::now();

    // Elevation: reproject the zoom-4 Mercator mosaic to plate carree.
    let n = (1u32 << WORLD_ZOOM) - 1;
    let (merc, mw, mh) = mosaic(WORLD_ZOOM, 0, n, 0, n)?;
    let mut elev = vec![0f32; WORLD_W * WORLD_H];
    for (i, e) in elev.iter_mut().enumerate() {
        let lon = ((i % WORLD_W) as f32 + 0.5) / WORLD_W as f32 * 360.0 - 180.0;
        let lat = 90.0 - ((i / WORLD_W) as f32 + 0.5) / WORLD_H as f32 * 180.0;
        let x = merc_x(lon, WORLD_ZOOM) * 256.0 - 0.5;
        let y = merc_y(lat, WORLD_ZOOM) * 256.0 - 0.5;
        *e = bilinear(&merc, mw, mh, x, y) / 1000.0;
    }

    // Countries.
    let countries_json: serde_json::Value = serde_json::from_slice(&cache.get("countries.geojson", COUNTRIES)?)
        .map_err(|e| format!("countries: {e}"))?;
    let features = field(&countries_json, "features").as_array().cloned().unwrap_or_default();
    let mut ids = vec![0u16; WORLD_W * WORLD_H];
    let mut wealth: Vec<(usize, f64)> = Vec::new();
    let mut countries = Vec::new();
    for (i, f) in features.iter().take(MAX_COUNTRIES).enumerate() {
        for rings in polygons(field(f, "geometry")) {
            fill(&mut ids, &rings, (i + 1) as u16);
        }
        let p = field(f, "properties");
        let pop = prop_f64(p, &["POP_EST", "pop_est"]);
        let gdp = prop_f64(p, &["GDP_MD", "GDP_MD_EST", "gdp_md_est"]);
        // Territories with almost nobody (Antarctica, small islands) get no value.
        if pop >= 1.0e5 && gdp > 0.0 {
            wealth.push((i, gdp / pop));
        }
        countries.push([-1.0, prop_f64(p, &["MAPCOLOR7", "mapcolor7"]) as f32, 0.0, 0.0]);
    }
    wealth.sort_by(|a, b| a.1.total_cmp(&b.1));
    let last = wealth.len().saturating_sub(1).max(1) as f32;
    for (rank, (i, _)) in wealth.iter().enumerate() {
        if let Some(c) = countries.get_mut(*i) {
            c[0] = rank as f32 / last;
        }
    }
    let border = border_distance(&ids);
    let px_rad = std::f32::consts::PI / WORLD_H as f32;
    let world: Vec<[f32; 4]> = elev
        .iter()
        .zip(&ids)
        .zip(&border)
        .map(|((e, id), b)| {
            // Natural Earth decides land and sea, so the Netherlands stay
            // dry and the Caspian stays wet.
            let km = if *id > 0 { e.max(0.002) } else { e.min(-0.002) };
            [km, 0.0, f32::from(*id), b.min(48.0) * px_rad]
        })
        .collect();

    // Cities: the most populous, hubs first.
    let places: serde_json::Value = serde_json::from_slice(&cache.get("places.geojson", PLACES)?)
        .map_err(|e| format!("places: {e}"))?;
    let mut cities: Vec<City> = field(&places, "features")
        .as_array()
        .map(|fs| {
            fs.iter()
                .filter_map(|f| {
                    let p = field(f, "properties");
                    let c = field(field(f, "geometry"), "coordinates").as_array()?;
                    Some(City {
                        name: field(p, "name").as_str().unwrap_or("").to_string(),
                        lon: c.first()?.as_f64()? as f32,
                        lat: c.get(1)?.as_f64()? as f32,
                        pop: prop_f64(p, &["pop_max", "POP_MAX"]) as f32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    cities.sort_by(|a, b| {
        let hub = |c: &City| HUBS.iter().position(|h| *h == c.name).unwrap_or(HUBS.len());
        hub(a).cmp(&hub(b)).then(b.pop.total_cmp(&a.pop))
    });
    cities.truncate(MAX_CITIES);
    let top = cities.iter().map(|c| c.pop).fold(1.0, f32::max);
    for c in &mut cities {
        c.pop = (c.pop / top).sqrt().clamp(0.2, 1.0);
    }

    // Imagery: Blue Marble colour, DMSP lights in alpha.
    let (day, night) = (assets::blue_marble(3840)?, assets::night_lights()?);
    let ([dw, dh], [nw, nh]) = (day.size.map(|v| v as usize), night.size.map(|v| v as usize));
    let imagery: Vec<[u8; 4]> = (0..dw * dh)
        .map(|i| {
            let (x, y) = (i % dw, i / dw);
            let j = (y * nh / dh.max(1)) * nw + x * nw / dw.max(1);
            let px = |img: &Image, k: usize, c: usize| img.pixels.get(k * 4 + c).copied().unwrap_or(0);
            // The lights are warm and bright; the dark land around them is blue.
            let (r, b) = (f32::from(px(&night, j, 0)), f32::from(px(&night, j, 2)));
            let light = ((r - 0.55 * b - 25.0) / 160.0).clamp(0.0, 1.0);
            [px(&day, i, 0), px(&day, i, 1), px(&day, i, 2), (light * 255.0) as u8]
        })
        .collect();

    // The flyover patch at zoom 8.
    let [la0, la1, lo0, lo1] = DETAIL_BOUNDS;
    let (tx0, tx1) = (merc_x(lo0, DETAIL_ZOOM) as u32, merc_x(lo1, DETAIL_ZOOM) as u32);
    let (ty0, ty1) = (merc_y(la1, DETAIL_ZOOM) as u32, merc_y(la0, DETAIL_ZOOM) as u32);
    let (dm, dmw, dmh) = mosaic(DETAIL_ZOOM, tx0, tx1, ty0, ty1)?;
    let detail = (0..DETAIL_N * DETAIL_N)
        .map(|i| {
            let lon = lo0 + ((i % DETAIL_N) as f32 + 0.5) / DETAIL_N as f32 * (lo1 - lo0);
            let lat = la1 - ((i / DETAIL_N) as f32 + 0.5) / DETAIL_N as f32 * (la1 - la0);
            let x = (merc_x(lon, DETAIL_ZOOM) - tx0 as f32) * 256.0 - 0.5;
            let y = (merc_y(lat, DETAIL_ZOOM) - ty0 as f32) * 256.0 - 0.5;
            bilinear(&dm, dmw, dmh, x, y) / 1000.0
        })
        .collect();

    eprintln!(
        "earth: {} countries, {} cities, loaded in {:.2}s",
        countries.len(),
        cities.len(),
        started.elapsed().as_secs_f32()
    );
    let quakes = quakes(&cache);
    eprintln!("earthquakes: {} (M4.5+, 30 days)", quakes.len());
    let routes = routes(&cache);
    eprintln!("flights: {} airport pairs", routes.len());
    let pyramid = pyramid();
    let drape = drape();
    Ok(Earth {
        world,
        imagery,
        imagery_size: [dw, dh],
        detail,
        cities,
        countries,
        quakes,
        routes,
        pyramid,
        drape,
    })
}

/// Unit vector for (lat, lon) in degrees, in the shaders' frame.
pub fn dir(lat: f32, lon: f32) -> [f32; 3] {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()]
}

/// What the CPU keeps after the textures go to the GPU.
#[derive(Default)]
pub struct Geo {
    pub cities: Vec<City>,
    detail: Vec<f32>,
}

impl From<Earth> for Geo {
    fn from(e: Earth) -> Self {
        Geo {
            cities: e.cities,
            detail: e.detail,
        }
    }
}

impl Geo {
    /// Elevation (km) in the flyover patch; 0 outside it.
    pub fn detail_km(&self, lat: f32, lon: f32) -> f32 {
        let [la0, la1, lo0, lo1] = DETAIL_BOUNDS;
        if !(la0..la1).contains(&lat) || !(lo0..lo1).contains(&lon) {
            return 0.0;
        }
        let x = (lon - lo0) / (lo1 - lo0) * DETAIL_N as f32 - 0.5;
        let y = (la1 - lat) / (la1 - la0) * DETAIL_N as f32 - 0.5;
        bilinear(&self.detail, DETAIL_N, DETAIL_N, x, y)
    }
}
