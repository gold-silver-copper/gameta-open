//! The asset service every screen and layer shares. Each dataset (Blue
//! Marble, the night lights (DMSP, and Black Marble tiles), Terrarium elevation, Sentinel-2 imagery, OSM
//! extracts, star catalogues) is downloaded once into the shared data
//! directory, decoded once while anything holds it, and uploaded to the GPU
//! only when a layer first asks for it, then shared by every layer that
//! does. What nothing holds any more is freed (a demo's data goes with the
//! demo), and decoded again from disk the next time it is wanted.
//!
//! Imagery and elevation come as tile pyramids ([`Pyramid`]): a tile is
//! fetched and decoded once, and [`Pyramid::best`] answers at once with the
//! finest tile already there while finer ones load in the background: the
//! start of streaming level of detail.

use crate::data::{self, Cache, Image};
use crate::gfx::Gpu;
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};

type Shared = Weak<dyn Any + Send + Sync>;

fn registry() -> &'static Mutex<HashMap<String, Shared>> {
    static R: OnceLock<Mutex<HashMap<String, Shared>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// The value under `key`, made by `load` if nothing holds one now. Two
/// screens asking at once may both load it; the first one stored wins.
pub fn shared<T: Any + Send + Sync>(
    key: &str,
    load: impl FnOnce() -> Result<T, String>,
) -> Result<Arc<T>, String> {
    let held = |map: &HashMap<String, Shared>| {
        map.get(key)
            .and_then(Weak::upgrade)
            .and_then(|a| a.downcast::<T>().ok())
    };
    if let Some(v) = registry().lock().ok().and_then(|m| held(&m)) {
        return Ok(v);
    }
    let v = Arc::new(load()?);
    let Ok(mut map) = registry().lock() else {
        return Ok(v);
    };
    if let Some(old) = held(&map) {
        return Ok(old);
    }
    map.retain(|_, w| w.strong_count() > 0);
    let any: Arc<dyn Any + Send + Sync> = v.clone();
    map.insert(key.to_string(), Arc::downgrade(&any));
    Ok(v)
}

/// The shared data directory, where every shared dataset is downloaded
/// once: `DEMOS_DATA` if set; else `data/` beside the launcher where this
/// was built, if it is there (the development checkout); else the
/// platform's data directory (`~/.local/share/demos`, `%APPDATA%\demos`,
/// `~/Library/Application Support/demos`), so a binary runs on another
/// machine.
pub fn data_root() -> std::path::PathBuf {
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("data");
    root(
        std::env::var_os("DEMOS_DATA").map(Into::into),
        built,
        dirs::data_dir(),
    )
}

/// [`data_root`]'s choice, given the override, the built-in directory and
/// the platform's data directory.
fn root(
    env: Option<std::path::PathBuf>,
    built: std::path::PathBuf,
    platform: Option<std::path::PathBuf>,
) -> std::path::PathBuf {
    if let Some(dir) = env.filter(|d| !d.as_os_str().is_empty()) {
        return dir;
    }
    if built.is_dir() {
        return built;
    }
    platform.map(|d| d.join("demos")).unwrap_or(built)
}

/// The shared data directory as a download cache.
pub fn cache() -> Cache {
    Cache::new(data_root())
}

// ---------------------------------------------------------------- images

/// A texture on the GPU, and its view.
pub struct Texture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub size: [u32; 2],
}

/// The texture under `key`, uploaded from `make` the first time a layer
/// asks for it while none holds it.
pub fn texture(
    gpu: &Gpu,
    key: &str,
    format: wgpu::TextureFormat,
    make: impl FnOnce() -> Result<(Vec<u8>, [u32; 2]), String>,
) -> Result<Arc<Texture>, String> {
    shared(&format!("gpu:{key}:{format:?}"), || {
        let (bytes, size) = make()?;
        let texture = gpu.upload(key, size, format, &bytes);
        let view = texture.create_view(&Default::default());
        Ok(Texture {
            texture,
            view,
            size,
        })
    })
}

/// A JPEG of the shared data directory as RGBA, decoded once.
fn jpeg(name: &str, url: &str) -> Result<Arc<Image>, String> {
    shared(&format!("jpeg:{name}"), || {
        data::jpeg(&cache().get(name, url)?, true)
    })
}

/// NASA's Blue Marble (public domain, via Wikimedia Commons), RGBA, at a
/// width of 2048 or 3840 pixels.
pub fn blue_marble(width: u32) -> Result<Arc<Image>, String> {
    let w = if width > 2048 { 3840 } else { 2048 };
    jpeg(
        &format!("blue_marble_{w}.jpg"),
        &format!(
            "https://commons.wikimedia.org/wiki/Special:FilePath/Whole_world_-_land_and_oceans.jpg?width={w}"
        ),
    )
}

/// The DMSP city lights at night, 1994-1995 (public domain, via Wikimedia
/// Commons), RGBA, 3840 pixels wide.
pub fn night_lights() -> Result<Arc<Image>, String> {
    jpeg(
        "night_3840.jpg",
        "https://commons.wikimedia.org/wiki/Special:FilePath/Earth's_City_Lights_by_DMSP,_1994-1995_(large).jpg?width=3840",
    )
}

/// Blue Marble on the GPU (sRGB), uploaded once for every layer.
pub fn blue_marble_texture(gpu: &Gpu, width: u32) -> Result<Arc<Texture>, String> {
    texture(
        gpu,
        &format!("blue marble {width}"),
        wgpu::TextureFormat::Rgba8UnormSrgb,
        || {
            let img = blue_marble(width)?;
            Ok((img.pixels.clone(), img.size))
        },
    )
}

/// The night lights on the GPU (sRGB), uploaded once for every layer.
pub fn night_lights_texture(gpu: &Gpu) -> Result<Arc<Texture>, String> {
    texture(
        gpu,
        "night lights",
        wgpu::TextureFormat::Rgba8UnormSrgb,
        || {
            let img = night_lights()?;
            Ok((img.pixels.clone(), img.size))
        },
    )
}

/// An OpenStreetMap extract: the Overpass API's answer to `query`, stored
/// as `name` in the shared data directory (ODbL).
pub fn overpass(name: &str, query: &str) -> Result<Arc<Vec<u8>>, String> {
    shared(&format!("osm:{name}"), || {
        cache().post(
            name,
            "https://overpass-api.de/api/interpreter",
            &[("data", query)],
        )
    })
}

// ---------------------------------------------------------------- tiles

static BLOCKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether streamed tiles are fetched at once, before the frame that
/// wants them (headless shots), instead of in the background.
pub fn blocking() -> bool {
    BLOCKING.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_blocking(on: bool) {
    BLOCKING.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// A Web Mercator tile pyramid: tile (z, x, y) downloaded once into the
/// shared data directory and decoded once by `decode`.
pub struct Pyramid<T: 'static> {
    pub name: &'static str,
    pub ext: &'static str,
    pub url: Url,
    pub decode: fn(&[u8]) -> Result<T, String>,
    /// The deepest zoom the source has.
    pub max_zoom: u32,
}

/// Where a pyramid's tile (z, x, y) is.
pub enum Url {
    Fn(fn(u32, u32, u32) -> String),
    /// `{z}`, `{x}` and `{y}` replaced (`{-y}`: rows counted from the
    /// south, as TMS servers do).
    Template(String),
}

impl Url {
    pub fn of(&self, z: u32, x: u32, y: u32) -> String {
        match self {
            Url::Fn(f) => f(z, x, y),
            Url::Template(t) => t
                .replace("{z}", &z.to_string())
                .replace("{x}", &x.to_string())
                .replace(
                    "{-y}",
                    &((1u32 << z) - 1 - y.min((1u32 << z) - 1)).to_string(),
                )
                .replace("{y}", &y.to_string()),
        }
    }
}

impl Pyramid<Image> {
    /// A pyramid of RGB(A) tiles (JPEG or PNG) from any XYZ server, made
    /// at run time (a layer of streamed radar or satellite imagery). It
    /// lives as long as the program: make one per source, not per frame.
    /// `name` is its directory in the data root (one per source: tiles
    /// that change, like radar, need a new name per time step).
    pub fn xyz(name: &str, template: &str, max_zoom: u32) -> &'static Pyramid<Image> {
        Box::leak(Box::new(Pyramid {
            name: Box::leak(name.to_string().into_boxed_str()),
            ext: "img",
            url: Url::Template(template.into()),
            decode: rgb_tile,
            max_zoom,
        }))
    }
}

fn terrarium_url(z: u32, x: u32, y: u32) -> String {
    format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png")
}

fn black_marble_url(z: u32, x: u32, y: u32) -> String {
    format!(
        "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_Black_Marble/default/2016-01-01/GoogleMapsCompatible_Level8/{z}/{y}/{x}.png"
    )
}

fn usgs_url(z: u32, x: u32, y: u32) -> String {
    format!(
        "https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}"
    )
}

fn s2_url(z: u32, x: u32, y: u32) -> String {
    format!("https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/{z}/{y}/{x}.jpg")
}

/// An imagery tile as RGBA: JPEG, or PNG (the source serves some tiles,
/// over open sea, as PNG).
fn rgb_tile(bytes: &[u8]) -> Result<Image, String> {
    if !bytes.starts_with(b"\x89PNG") {
        return data::jpeg(bytes, true);
    }
    let (img, samples) = data::png(bytes)?;
    let pixels = match samples {
        4 => img.pixels,
        3 => img
            .pixels
            .chunks(3)
            .flat_map(|p| {
                [
                    p.first().copied().unwrap_or(0),
                    p.get(1).copied().unwrap_or(0),
                    p.get(2).copied().unwrap_or(0),
                    255,
                ]
            })
            .collect(),
        _ => img.pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    };
    Ok(Image {
        size: img.size,
        pixels,
    })
}

/// Mapzen's Terrarium elevation (AWS Open Data): metres, 256 x 256 a tile.
pub static TERRARIUM: Pyramid<Vec<f32>> = Pyramid {
    name: "terrarium",
    ext: "png",
    url: Url::Fn(terrarium_url),
    decode: data::terrarium,
    max_zoom: 15,
};

/// EOX's Sentinel-2 cloudless mosaic (CC BY-NC-SA 4.0): RGBA, 256 x 256.
pub static SENTINEL2: Pyramid<Image> = Pyramid {
    name: "s2",
    ext: "jpg",
    url: Url::Fn(s2_url),
    decode: rgb_tile,
    max_zoom: 16,
};

/// NASA's Black Marble 2016 (VIIRS day/night band, public domain, through
/// GIBS): the Earth at night, about 500 m a texel at zoom 8, the lights
/// over a faint dark ground. RGBA, 256 x 256.
pub static BLACK_MARBLE: Pyramid<Image> = Pyramid {
    name: "black_marble",
    ext: "png",
    url: Url::Fn(black_marble_url),
    decode: rgb_tile,
    max_zoom: 8,
};

/// The USGS National Map's orthoimagery (public domain): NAIP aerial
/// photographs of the United States (about 1 m, mosaicked to zoom 16,
/// about 2 m a texel). Only over the US: [`usgs_covers`].
pub static USGS: Pyramid<Image> = Pyramid {
    name: "usgs",
    ext: "jpg",
    url: Url::Fn(usgs_url),
    decode: rgb_tile,
    max_zoom: 16,
};

/// Whether the USGS imagery covers (lat, lon) degrees: the US states and
/// Puerto Rico, roughly (tiles missing near a border fall back to the
/// coarser imagery).
pub fn usgs_covers(lat: f64, lon: f64) -> bool {
    const BOXES: [[f64; 4]; 4] = [
        // south, north, west, east
        [24.4, 49.4, -125.0, -66.9],
        [51.2, 71.5, -170.0, -129.9],
        [18.8, 22.3, -160.3, -154.7],
        [17.8, 18.6, -67.3, -65.2],
    ];
    BOXES
        .iter()
        .any(|b| lat >= b[0] && lat <= b[1] && lon >= b[2] && lon <= b[3])
}

/// The day imagery for a window at `zoom` round (lat, lon): the USGS
/// aerial photographs from zoom 13 over the US, Sentinel-2 elsewhere and
/// further out.
pub fn imagery_source(lat: f64, lon: f64, zoom: u32) -> &'static Pyramid<Image> {
    if zoom >= 13 && usgs_covers(lat, lon) {
        &USGS
    } else {
        &SENTINEL2
    }
}

fn loading() -> &'static Mutex<HashSet<String>> {
    static L: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// A tile to load (read, download, decode) on a tile worker.
type Job = Box<dyn FnOnce() + Send>;

/// Tiles waiting to load, newest last, and the signal for the workers.
#[derive(Default)]
struct Queue {
    jobs: Mutex<Vec<Job>>,
    ready: std::sync::Condvar,
}

/// How many tiles load at once.
const WORKERS: usize = 12;

fn queue() -> &'static Queue {
    static Q: OnceLock<Queue> = OnceLock::new();
    Q.get_or_init(Queue::default)
}

/// Queues a tile's load for the workers (started the first time), which
/// take the newest first: what the view wants now comes before what it
/// has moved on from. A burst of tiles costs the caller a push each, not
/// a thread each.
fn load(job: Job) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        for i in 0..WORKERS {
            let started = std::thread::Builder::new()
                .name(format!("tile {i}"))
                .spawn(|| {
                    let q = queue();
                    loop {
                        let job = {
                            let Ok(mut jobs) = q.jobs.lock() else { return };
                            loop {
                                if let Some(j) = jobs.pop() {
                                    break j;
                                }
                                let Ok(next) = q.ready.wait(jobs) else { return };
                                jobs = next;
                            }
                        };
                        job();
                    }
                });
            if let Err(e) = started {
                eprintln!("tiles: cannot start a worker: {e}");
            }
        }
    });
    let q = queue();
    if let Ok(mut jobs) = q.jobs.lock() {
        jobs.push(job);
    }
    q.ready.notify_one();
}

/// Tiles a source does not have (404 over the sea, past its coverage),
/// not asked for again while the program runs.
fn missing() -> &'static Mutex<HashSet<String>> {
    static M: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// A tile whose download failed for a reason that may pass (offline, a
/// timeout, a server error): asked for again after a wait that doubles
/// with each failure.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Retry {
    failures: u32,
    /// Seconds since [`epoch`] before which it is not asked for again.
    after: f64,
}

/// The wait after `failures` failures in a row: 5 s, doubling, at most 5
/// minutes.
fn backoff(failures: u32) -> f64 {
    (5.0 * 2f64.powi(failures.saturating_sub(1).min(16) as i32)).min(300.0)
}

impl Retry {
    fn after_failure(prev: Option<Retry>, now: f64) -> Retry {
        let failures = prev.map_or(0, |r| r.failures) + 1;
        Retry {
            failures,
            after: now + backoff(failures),
        }
    }
}

fn retries() -> &'static Mutex<HashMap<String, Retry>> {
    static R: OnceLock<Mutex<HashMap<String, Retry>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Seconds since the first call (the retry clock).
fn epoch() -> f64 {
    static E: OnceLock<std::time::Instant> = OnceLock::new();
    E.get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

/// What a failed tile load leaves: a final answer marks it missing for
/// good, anything else books its next try.
fn failed(key: &str, e: &data::Fetch) {
    match e {
        data::Fetch::Final(_) => {
            if let Ok(mut m) = missing().lock() {
                m.insert(key.to_string());
            }
        }
        data::Fetch::Again(_) => {
            if let Ok(mut r) = retries().lock() {
                let prev = r.get(key).copied();
                r.insert(key.to_string(), Retry::after_failure(prev, epoch()));
            }
        }
    }
}

/// Not to be asked for now: missing for good, or waiting out a back-off.
fn held_back(key: &str) -> bool {
    missing().lock().map(|m| m.contains(key)).unwrap_or(false)
        || retries()
            .lock()
            .ok()
            .and_then(|r| r.get(key).copied())
            .is_some_and(|r| epoch() < r.after)
}

fn loaded(key: &str) {
    if let Ok(mut r) = retries().lock() {
        r.remove(key);
    }
}

/// Decoded tiles held for [`Pyramid::best`]: the latest [`KEPT`], oldest
/// let go first (the GPU windows keep what they uploaded; a tile let go
/// comes back from the disk cache).
#[derive(Default)]
struct Kept {
    map: HashMap<String, Arc<dyn Any + Send + Sync>>,
    order: std::collections::VecDeque<String>,
}

const KEPT: usize = 1500;

impl Kept {
    fn get(&self, k: &str) -> Option<Arc<dyn Any + Send + Sync>> {
        self.map.get(k).cloned()
    }

    fn insert(&mut self, k: String, v: Arc<dyn Any + Send + Sync>) {
        if self.map.insert(k.clone(), v).is_none() {
            self.order.push_back(k);
        }
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
    }
}

fn kept() -> &'static Mutex<Kept> {
    static K: OnceLock<Mutex<Kept>> = OnceLock::new();
    K.get_or_init(Default::default)
}

impl<T: Send + Sync + 'static> Pyramid<T> {
    fn key(&self, z: u32, x: u32, y: u32) -> String {
        format!("{}/{z}/{x}/{y}", self.name)
    }

    /// Tile (z, x, y), downloaded and decoded if nothing holds it.
    pub fn tile(&self, z: u32, x: u32, y: u32) -> Result<Arc<T>, String> {
        self.load(z, x, y).map_err(String::from)
    }

    /// [`Pyramid::tile`], saying whether a failure is final (no such tile,
    /// or one that does not decode) or worth another try.
    fn load(&self, z: u32, x: u32, y: u32) -> Result<Arc<T>, data::Fetch> {
        if z > self.max_zoom {
            return Err(data::Fetch::Final(format!(
                "{}: zoom {z} is deeper than {}",
                self.name, self.max_zoom
            )));
        }
        let key = self.key(z, x, y);
        let mut again = false;
        shared(&key, || {
            let file = format!("{}/{z}_{x}_{y}.{}", self.name, self.ext);
            let bytes = cache().fetched(&file, &self.url.of(z, x, y)).map_err(|e| {
                again = matches!(e, data::Fetch::Again(_));
                String::from(e)
            })?;
            (self.decode)(&bytes)
        })
        .map_err(|e| {
            if again {
                data::Fetch::Again(e)
            } else {
                data::Fetch::Final(e)
            }
        })
    }

    /// Tile (z, x, y) loaded now and kept for [`Pyramid::best`] (a
    /// prefetch before a headless frame).
    pub fn fetch_now(&'static self, z: u32, x: u32, y: u32) -> Result<(), String> {
        let key = self.key(z, x, y);
        if held_back(&key) {
            return Ok(());
        }
        let t = self.load(z, x, y).map_err(|e| {
            failed(&key, &e);
            String::from(e)
        })?;
        loaded(&key);
        let any: Arc<dyn Any + Send + Sync> = t;
        if let Ok(mut m) = kept().lock() {
            m.insert(self.key(z, x, y), any);
        }
        Ok(())
    }

    /// The tiles x0..x0+nx, y0..y0+ny at `z`, eight downloads at a time,
    /// row by row.
    pub fn tiles(&self, z: u32, x0: u32, y0: u32, nx: u32, ny: u32) -> Result<Vec<Arc<T>>, String> {
        let jobs: Vec<(u32, u32)> = (y0..y0 + ny)
            .flat_map(|y| (x0..x0 + nx).map(move |x| (x, y)))
            .collect();
        let chunk = jobs.len().div_ceil(8).max(1);
        let parts: Vec<Result<Vec<Arc<T>>, String>> = std::thread::scope(|s| {
            let handles: Vec<_> = jobs
                .chunks(chunk)
                .map(|c| {
                    s.spawn(move || {
                        c.iter()
                            .map(|&(x, y)| self.tile(z, x, y))
                            .collect::<Result<Vec<_>, _>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("tile thread failed".into()))
                })
                .collect()
        });
        let mut out = Vec::with_capacity(jobs.len());
        for p in parts {
            out.extend(p?);
        }
        Ok(out)
    }

    /// The finest tile at or above (z, x, y) that is already decoded, with
    /// its zoom; asks for (z, x, y) itself in the background when it isn't.
    pub fn best(&'static self, z: u32, x: u32, y: u32) -> Option<(u32, Arc<T>)> {
        let key = self.key(z, x, y);
        let have = |k: &str| {
            kept()
                .lock()
                .ok()
                .and_then(|m| m.get(k))
                .and_then(|a| a.downcast::<T>().ok())
        };
        if let Some(t) = have(&key) {
            return Some((z, t));
        }
        let fresh = !held_back(&key)
            && loading()
                .lock()
                .map(|mut l| l.insert(key.clone()))
                .unwrap_or(false);
        if fresh {
            load(Box::new(move || {
                match self.load(z, x, y) {
                    Ok(t) => {
                        loaded(&key);
                        let any: Arc<dyn Any + Send + Sync> = t;
                        if let Ok(mut m) = kept().lock() {
                            m.insert(key.clone(), any);
                        }
                    }
                    Err(e) => {
                        failed(&key, &e);
                        eprintln!("{}", String::from(e));
                    }
                }
                if let Ok(mut l) = loading().lock() {
                    l.remove(&key);
                }
            }));
        }
        (0..z).rev().find_map(|zz| {
            let s = z - zz;
            have(&self.key(zz, x >> s, y >> s)).map(|t| (zz, t))
        })
    }
}

/// Terrarium tiles x0..x0+nx, y0..y0+ny at `zoom` as one mosaic of
/// metres, `nx * 256` wide.
pub fn elevation(zoom: u32, x0: u32, y0: u32, nx: u32, ny: u32) -> Result<Vec<f32>, String> {
    let tiles = TERRARIUM.tiles(zoom, x0, y0, nx, ny)?;
    let w = nx as usize * 256;
    let mut out = vec![0f32; w * ny as usize * 256];
    for (i, tile) in tiles.iter().enumerate() {
        let (tx, ty) = (i % nx as usize, i / nx as usize);
        for (row, line) in tile.chunks(256).enumerate() {
            let start = (ty * 256 + row) * w + tx * 256;
            if let Some(dst) = out.get_mut(start..start + 256) {
                dst.copy_from_slice(line);
            }
        }
    }
    Ok(out)
}

/// The world's elevation and ocean depth (metres) on an equirectangular
/// grid 4096 x 2048, from the Terrarium tiles at zoom 4 (Mercator stops at
/// 85 degrees; the poles take its last row).
pub fn world_elevation() -> Result<Arc<crate::geo::surface::Grid>, String> {
    shared("grid:world elevation", || {
        let merc = elevation(4, 0, 0, 16, 16)?;
        let (mw, w, h) = (16 * 256, 4096usize, 2048usize);
        let mut values = Vec::with_capacity(w * h);
        for y in 0..h {
            let lat = 90.0 - (y as f32 + 0.5) * 180.0 / h as f32;
            let my = data::merc_y(lat, 4) * 256.0 - 0.5;
            for x in 0..w {
                let lon = -180.0 + (x as f32 + 0.5) * 360.0 / w as f32;
                let mx = data::merc_x(lon, 4) * 256.0 - 0.5;
                values.push(data::bilinear(&merc, mw, mw, mx, my));
            }
        }
        Ok(crate::geo::surface::Grid::world(
            [w as u32, h as u32],
            1,
            values,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The override wins, then the built-in directory if it is there, then
    /// the platform's.
    #[test]
    fn the_data_root() {
        let here = std::env::temp_dir();
        let gone = here.join("no such demos dir");
        let p = Some(std::path::PathBuf::from("/plat"));
        assert_eq!(
            root(Some("/x".into()), here.clone(), p.clone()),
            std::path::PathBuf::from("/x")
        );
        assert_eq!(root(None, here.clone(), p.clone()), here);
        assert_eq!(
            root(None, gone.clone(), p),
            std::path::PathBuf::from("/plat/demos")
        );
        assert_eq!(root(Some("".into()), gone.clone(), None), gone);
    }

    /// A final answer (no such tile) keeps a tile from being asked for
    /// again; any other failure is asked for again after a back-off that
    /// doubles and stops growing at 5 minutes, and a success clears it.
    #[test]
    fn failed_tiles_retry_unless_final() {
        failed("test:t/404", &data::Fetch::Final("404".into()));
        assert!(held_back("test:t/404"));
        failed("test:t/off", &data::Fetch::Again("offline".into()));
        assert!(held_back("test:t/off"), "waits out its back-off first");
        let r = retries()
            .lock()
            .unwrap()
            .get("test:t/off")
            .copied()
            .unwrap();
        assert!(r.after - epoch() <= 5.0 && !missing().lock().unwrap().contains("test:t/off"));
        let waits: Vec<f64> = (1..=10).map(backoff).collect();
        assert_eq!(&waits[..4], &[5.0, 10.0, 20.0, 40.0]);
        assert_eq!(waits[9], 300.0);
        // Its wait over, it is asked for again.
        retries().lock().unwrap().insert(
            "test:t/off".into(),
            Retry {
                failures: 1,
                after: epoch() - 1.0,
            },
        );
        assert!(!held_back("test:t/off"));
        loaded("test:t/off");
        assert!(retries().lock().unwrap().get("test:t/off").is_none());
    }

    /// One value for as long as anything holds it; freed after.
    #[test]
    fn shared_values_live_while_held() {
        let mut loads = 0;
        let a = shared("test:a", || {
            loads += 1;
            Ok(vec![1u8, 2, 3])
        })
        .unwrap();
        let b = shared("test:a", || -> Result<Vec<u8>, String> {
            panic!("loaded twice")
        })
        .unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        drop((a, b));
        let c = shared("test:a", || Ok(vec![9u8])).unwrap();
        assert_eq!(*c, vec![9u8]);
        assert_eq!(loads, 1);
    }
}
