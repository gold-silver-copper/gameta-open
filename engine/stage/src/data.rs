//! Public data, downloaded once into a demo's `data/` directory, and the
//! decoders the demos share: Terrarium elevation tiles, JPEG and PNG.

use std::path::{Path, PathBuf};

/// The largest download accepted.
const LIMIT: u64 = 256 << 20;
/// The User-Agent every download sends: the program and a contact, as
/// public data services ask ([`set_contact`] changes the contact).
#[cfg(not(target_family = "wasm"))]
fn agent() -> String {
    let contact = CONTACT
        .get()
        .cloned()
        .unwrap_or_else(|| "https://github.com/gold-silver-copper/gameta-open".into());
    format!("demos/0.1 (+{contact})")
}

static CONTACT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The contact (a URL or an email) downloads name in their User-Agent;
/// the first call wins.
pub fn set_contact(contact: &str) {
    let _ = CONTACT.set(contact.to_string());
}

/// A directory of downloads, each fetched the first time it is asked for.
#[derive(Clone)]
pub struct Cache {
    pub dir: PathBuf,
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Cache {
        Cache { dir: dir.into() }
    }

    /// The file `name` in the cache, downloading `url` into it first if
    /// it isn't there. A web page instead of data is refused.
    pub fn path(&self, name: &str, url: &str) -> Result<PathBuf, String> {
        self.fetched_path(name, url).map_err(String::from)
    }

    /// [`Cache::path`], saying whether a failure is worth another try
    /// later ([`Fetch::Again`]: offline, a timeout, a server error) or is
    /// the source's answer ([`Fetch::Final`]: it has no such file).
    pub fn fetched_path(&self, name: &str, url: &str) -> Result<PathBuf, Fetch> {
        let path = self.dir.join(name);
        if path.exists() {
            return Ok(path);
        }
        eprintln!("downloading {url}");
        // A stalled connection gives up (timeouts) and is tried again a
        // few times; an answer that says no (404) is not.
        let mut tries = 0;
        let bytes = loop {
            tries += 1;
            match fetch(url) {
                Ok(b) => break b,
                Err(Fetch::Final(e)) => return Err(Fetch::Final(e)),
                Err(Fetch::Again(e)) if tries >= TRIES => {
                    return Err(Fetch::Again(format!("{e} (gave up after {TRIES} tries)")));
                }
                Err(Fetch::Again(_)) => {
                    std::thread::sleep(std::time::Duration::from_secs(tries));
                }
            }
        };
        // A full disk or a locked file may clear: worth another try.
        store(&path, &bytes).map_err(Fetch::Again)?;
        Ok(path)
    }

    /// The bytes of `name`, downloading `url` into it first if needed.
    pub fn get(&self, name: &str, url: &str) -> Result<Vec<u8>, String> {
        read(&self.path(name, url)?)
    }

    /// [`Cache::get`], saying whether a failure is final ([`Fetch`]).
    pub fn fetched(&self, name: &str, url: &str) -> Result<Vec<u8>, Fetch> {
        read(&self.fetched_path(name, url)?).map_err(Fetch::Again)
    }

    /// The bytes of `name`, or of a form POSTed to `url` (stored as
    /// `name`) if it isn't there yet.
    pub fn post(&self, name: &str, url: &str, form: &[(&str, &str)]) -> Result<Vec<u8>, String> {
        let path = self.dir.join(name);
        if let Ok(b) = std::fs::read(&path) {
            return Ok(b);
        }
        let bytes = send(url, form)?;
        store(&path, &bytes)?;
        Ok(bytes)
    }
}

#[cfg(target_family = "wasm")]
fn send(url: &str, _: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    Err(format!("{url}: {DESKTOP}"))
}

/// The answer to a form POSTed to `url`.
#[cfg(not(target_family = "wasm"))]
fn send(url: &str, form: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let mut resp = post_agent()
        .post(url)
        .header("User-Agent", agent())
        .send_form(form.iter().copied())
        .map_err(|e| format!("{url}: {e}"))?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))?;
    RECEIVED.fetch_add(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
    Ok(bytes)
}

/// Tries a download gets.
const TRIES: u64 = 3;

/// A download that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetch {
    /// Worth another try: a timeout, a dropped connection, a server error,
    /// no network.
    Again(String),
    /// The source's answer: it has no such file (a 404), or sent a page.
    Final(String),
}

impl From<Fetch> for String {
    fn from(f: Fetch) -> String {
        match f {
            Fetch::Again(s) | Fetch::Final(s) => s,
        }
    }
}

#[cfg(not(target_family = "wasm"))]
/// Downloads give up on a connection that doesn't open in 10 s, a read
/// that stalls for 20 s, or a whole answer that takes over 3 minutes.
fn get_agent() -> &'static ureq::Agent {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .timeout_per_read(Some(std::time::Duration::from_secs(20)))
            .timeout_global(Some(std::time::Duration::from_secs(180)))
            .build()
            .into()
    })
}

#[cfg(not(target_family = "wasm"))]
/// Queries (Overpass) answer only once they are done: a longer wait.
fn post_agent() -> &'static ureq::Agent {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .timeout_global(Some(std::time::Duration::from_secs(240)))
            .build()
            .into()
    })
}

#[cfg(target_family = "wasm")]
fn fetch(url: &str) -> Result<Vec<u8>, Fetch> {
    Err(Fetch::Final(format!("{url}: {DESKTOP}")))
}

/// Why a browser has no downloads of its own.
#[cfg(target_family = "wasm")]
pub(crate) const DESKTOP: &str = "downloaded only by the program on a computer";

#[cfg(target_family = "wasm")]
pub fn get_range(url: &str, _: Option<(u64, u64)>) -> Result<Vec<u8>, String> {
    Err(format!("{url}: {DESKTOP}"))
}

#[cfg(not(target_family = "wasm"))]
fn fetch(url: &str) -> Result<Vec<u8>, Fetch> {
    let again = |e: ureq::Error| {
        let msg = format!("download {url}: {e}");
        match e {
            ureq::Error::StatusCode(c) if c < 500 && c != 429 => Fetch::Final(msg),
            _ => Fetch::Again(msg),
        }
    };
    let mut resp = get_agent()
        .get(url)
        .header("User-Agent", agent())
        .call()
        .map_err(again)?;
    // A moved page answers with HTML: refuse it rather than cache it.
    if let Some(kind) = resp.headers().get("content-type")
        && kind.to_str().unwrap_or("").starts_with("text/html")
    {
        return Err(Fetch::Final(format!(
            "download {url}: got a web page, not data"
        )));
    }
    let body = resp
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(again)?;
    RECEIVED.fetch_add(body.len() as u64, std::sync::atomic::Ordering::Relaxed);
    FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(body)
}

/// Downloads finished since the start.
static FILES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many downloads the engine finished since the start (a progress
/// line counts them with [`received`]'s bytes).
pub fn files() -> u64 {
    FILES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Bytes downloaded (imagery, terrain, buildings) since the start.
static RECEIVED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Bytes the engine's downloads received since the start, for a profiler.
pub fn received() -> u64 {
    RECEIVED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Writes `bytes` to `path` whole or not at all.
/// Writes `bytes` to `path` whole or not at all.
pub fn store(path: &Path, bytes: &[u8]) -> Result<(), String> {
    window::data::write_whole(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------- images

/// Decoded pixels, `channels` bytes each, rows top first.
pub struct Image {
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

/// A JPEG as RGB (`rgba` false) or RGBA pixels.
pub fn jpeg(bytes: &[u8], rgba: bool) -> Result<Image, String> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    let space = if rgba {
        ColorSpace::RGBA
    } else {
        ColorSpace::RGB
    };
    let opts =
        zune_jpeg::zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(space);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(bytes),
        opts,
    );
    let pixels = dec.decode().map_err(|e| format!("jpeg: {e:?}"))?;
    let info = dec.info().ok_or("jpeg: no header")?;
    let size = [u32::from(info.width), u32::from(info.height)];
    let want = size[0] as usize * size[1] as usize * if rgba { 4 } else { 3 };
    if pixels.len() != want {
        return Err(format!(
            "jpeg: {} bytes for {}x{}",
            pixels.len(),
            size[0],
            size[1]
        ));
    }
    Ok(Image { size, pixels })
}

/// A PNG as 8-bit samples (palettes expanded, 16 bits stripped), and how
/// many samples a pixel has.
pub fn png(bytes: &[u8]) -> Result<(Image, usize), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("png: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("png: size")?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("png: {e}"))?;
    buf.truncate(info.buffer_size());
    Ok((
        Image {
            size: [info.width, info.height],
            pixels: buf,
        },
        info.color_type.samples(),
    ))
}

// ---------------------------------------------------------------- elevation

/// A Terrarium PNG in metres: R * 256 + G + B / 256 - 32768.
pub fn terrarium(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let (img, ch) = png(bytes).map_err(|e| format!("tile: {e}"))?;
    if img.size != [256, 256] || ch < 3 {
        return Err("tile: not 256x256 RGB".into());
    }
    let mut h: Vec<f32> = img
        .pixels
        .chunks(ch)
        .take(256 * 256)
        .map(|p| match p {
            [r, g, b, ..] => {
                f32::from(*r) * 256.0 + f32::from(*g) + f32::from(*b) / 256.0 - 32768.0
            }
            _ => 0.0,
        })
        .collect();
    despike(&mut h, 256);
    Ok(h)
}

/// Terrarium has clumps of garbage in places (San Diego's shore holds a
/// 3 x 3 clump from 1903 m to -3356 m among texels of 0 to 4 m): each
/// texel more than max(80 m, 6 x the spread) from the median of the 5 x 5
/// round it takes that median. Real cliffs stay: across one the texels
/// round it spread as far as the cliff is high. Passes repeat (to three)
/// while they change anything: a clump's lesser texels show once its
/// worst are gone.
pub fn despike(h: &mut [f32], w: usize) {
    for _ in 0..3 {
        if !despike_pass(h, w) {
            break;
        }
    }
}

fn despike_pass(h: &mut [f32], w: usize) -> bool {
    let mut changed = false;
    let rows = h.len() / w.max(1);
    let src = h.to_vec();
    let at = |x: usize, y: usize| src.get(y * w + x).copied().unwrap_or(0.0);
    let mut win = Vec::with_capacity(25);
    for y in 0..rows {
        for x in 0..w {
            let v = at(x, y);
            // Quick: like its four neighbours' mean, it is no spike.
            let (xl, xr, yu, yd) = (
                x.saturating_sub(1),
                (x + 1).min(w - 1),
                y.saturating_sub(1),
                (y + 1).min(rows - 1),
            );
            let mean = (at(xl, y) + at(xr, y) + at(x, yu) + at(x, yd)) * 0.25;
            if (v - mean).abs() <= 80.0 {
                continue;
            }
            win.clear();
            for yy in y.saturating_sub(2)..=(y + 2).min(rows - 1) {
                for xx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                    win.push(at(xx, yy));
                }
            }
            win.sort_by(f32::total_cmp);
            let med = win.get(win.len() / 2).copied().unwrap_or(v);
            let mut dev: Vec<f32> = win.iter().map(|u| (u - med).abs()).collect();
            dev.sort_by(f32::total_cmp);
            let mad = dev.get(dev.len() / 2).copied().unwrap_or(0.0);
            if (v - med).abs() > (6.0 * mad).max(80.0)
                && let Some(o) = h.get_mut(y * w + x)
            {
                *o = med;
                changed = true;
            }
        }
    }
    changed
}

/// Web Mercator tile coordinates of a longitude and latitude at `zoom`.
pub fn merc_x(lon: f32, zoom: u32) -> f32 {
    (lon + 180.0) / 360.0 * (1u32 << zoom) as f32
}

pub fn merc_y(lat: f32, zoom: u32) -> f32 {
    let l = lat.clamp(-85.05, 85.05).to_radians();
    (1.0 - (std::f32::consts::FRAC_PI_4 + l * 0.5).tan().ln() / std::f32::consts::PI)
        * 0.5
        * (1u32 << zoom) as f32
}

/// `img` (w x h) sampled between texels at (x, y), clamped to its edges.
pub fn bilinear(img: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| img.get(y * w + x).copied().unwrap_or(0.0);
    let a = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let b = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    a * (1.0 - fy) + b * fy
}


#[cfg(not(target_family = "wasm"))]
/// HTTP GET with optional byte range `(start, end)` and exponential retry on
/// transient 429/5xx/I/O errors.
pub fn get_range(url: &str, range: Option<(u64, u64)>) -> Result<Vec<u8>, String> {
    let ua = agent();
    let call = || {
        let mut r = ureq::get(url).header("User-Agent", &ua);
        if let Some((a, b)) = range {
            r = r.header("Range", format!("bytes={a}-{b}"));
        }
        r.call()
    };
    let mut resp = call();
    for wait in [1, 3, 8] {
        match resp {
            Err(ureq::Error::StatusCode(429 | 500 | 502 | 503 | 504)) | Err(ureq::Error::Io(_)) => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                resp = call();
            }
            _ => break,
        }
    }
    let resp = resp.map_err(|e| format!("{url}: {e}"))?;
    let bytes = resp
        .into_body()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))?;
    Ok(bytes)
}

/// Reads a little-endian `u16` at byte offset `at`, or `None` if out of range.
pub fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

/// Reads a little-endian `u32` at byte offset `at`, or `None` if out of range.
pub fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Reads a little-endian `i32` at byte offset `at`, or `None` if out of range.
pub fn i32le(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Reads a big-endian `i32` at byte offset `at`, or `None` if out of range.
pub fn i32be(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Reads a little-endian `f64` at byte offset `at`, or `None` if out of range.
pub fn f64le(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    /// The clump Terrarium holds on San Diego's shore (z11 357/826, texels
    /// 81..87 x 225..231) in a flat tile: gone, within a few metres of the
    /// ground round it. A 500 m cliff and a sharp peak stay as they are.
    #[test]
    fn despike_removes_garbage_and_keeps_cliffs() {
        let clump: [[f32; 7]; 7] = [
            [3.0, 1.0, 1.0, 0.0, 0.0, -0.0, 0.0],
            [3.0, 4.0, 1.0, 1.0, 0.0, 0.0, -0.0],
            [3.0, 4.0, 3.0, 1.0, 1.0, 0.0, -0.0],
            [3.0, 4.0, 4.0, 1903.0, 1479.0, 0.0, -0.0],
            [3.0, 4.0, 3.0, 1.0, -3356.0, 0.0, -0.0],
            [3.0, 4.0, 3.0, -202.0, -134.0, 0.0, 0.0],
            [4.0, 3.0, 179.0, 838.0, 646.0, 0.0, -0.0],
        ];
        let w = 32;
        let mut h = vec![2.0f32; w * w];
        for (dy, row) in clump.iter().enumerate() {
            for (dx, v) in row.iter().enumerate() {
                h[(10 + dy) * w + 10 + dx] = *v;
            }
        }
        despike(&mut h, w);
        let worst = h.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(worst < 10.0, "left {worst}");

        // A cliff: 500 m to the east of x = 16, and a cone peaking at 900 m.
        let mut c: Vec<f32> = (0..w * w)
            .map(|i| if i % w >= 16 { 500.0 } else { 0.0 })
            .collect();
        for y in 0..w {
            for x in 0..8 {
                let d = ((x as f32 - 4.0).powi(2) + (y as f32 - 20.0).powi(2)).sqrt();
                c[y * w + x] = (900.0 - d * 150.0).max(0.0);
            }
        }
        let before = c.clone();
        despike(&mut c, w);
        assert_eq!(c, before);
    }

    use super::*;

    #[test]
    fn mercator_tiles() {
        assert_eq!(merc_x(-180.0, 3), 0.0);
        assert_eq!(merc_x(0.0, 3), 4.0);
        assert!((merc_y(0.0, 3) - 4.0).abs() < 1e-4);
        assert!(merc_y(60.0, 3) < merc_y(0.0, 3), "north is up");
    }

    #[test]
    fn bilinear_blends_between_texels() {
        let img = [0.0, 1.0, 2.0, 3.0];
        assert_eq!(bilinear(&img, 2, 2, 0.5, 0.5), 1.5);
        assert_eq!(bilinear(&img, 2, 2, 9.0, -1.0), 1.0);
    }
}
