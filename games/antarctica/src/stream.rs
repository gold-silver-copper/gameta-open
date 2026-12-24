//! The 32 m data where the walker goes. REMA's whole 100 km tiles (some
//! 85 MB each) are fetched from the public host as the walker nears them, on
//! a thread of their own, baked into the game's tiles there and kept on disk
//! ([`crate::terrain::cache_dir`]): the land the walker sees is 500 m at once
//! and sharpens when its 32 m tile arrives, and a second visit reads it from
//! the disk. Nothing waits on the network; with no network the cached tiles
//! and 500 m everywhere else are the land.
//!
//! What is sent: a plain request for the tile's file, saying only the
//! program's name ([`AGENT`]); no account, nothing of who runs it.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;
use web_time::Instant;

use antarctica::bake::fine::{self, Baked};
use antarctica::bake::geoid::Geoid;
use antarctica::bake::geotiff::Raster;
use antarctica::bake::rock::{self, Polygon};
use antarctica::tiles::{Level, Tile, quantise};
use sha2::{Digest, Sha256};

use crate::terrain::{Store, locked};

/// Where REMA v2.0's 32 m tiles are (the Polar Geospatial Center's public host).
pub const HOST: &str = "https://data.pgc.umn.edu/elev/dem/setsm/REMA/mosaic/v2.0/32m";
/// The user agent: the program's name, nothing more.
pub const AGENT: &str = "gameta-antarctica";
/// How far ahead of the walker, the way it goes, the tile there is fetched
/// before it is needed, metres (some minutes' walk; seconds at a run).
pub const AHEAD: f64 = 10_000.0;
/// How near the walker a tile's edge may be and the tile beyond it be
/// wanted, metres (the land within about this is drawn from 32 m data).
pub const NEAR: f64 = 3_000.0;
/// After a failed fetch, how long before that tile is tried again.
pub const RETRY: Duration = Duration::from_secs(60);
/// The most a download may be (REMA's 32 m tiles are 40 to 130 MB).
const MOST: u64 = 400 << 20;
/// The most pixels a side a tile's DEM may be (REMA's are 3,125: 100 km at 32 m).
const SIDE: usize = 3200;
/// The record of every tile fetched (its source and checksum), in the cache.
pub const MANIFEST: &str = "manifest.txt";
/// The tiles REMA has none of (open sea), so they are not asked for again.
const NONE: &str = "none.txt";

/// REMA's file for its 32 m tile `name` (row_column).
pub fn url_of(name: &str) -> String {
    format!("{HOST}/{name}/{name}_32m_v2.0.tar.gz")
}

/// A download under way: its body, and its length when the host says it.
pub struct Download {
    pub body: Box<dyn Read + Send>,
    pub len: Option<u64>,
}

/// Where files come from: the web ([`Http`]), or anything else (tests).
pub trait Fetch: Send + Sync {
    /// `url`'s body; `Ok(None)` where the host has no such file.
    fn open(&self, url: &str) -> Result<Option<Download>, String>;
}

/// Plain HTTPS requests saying only [`AGENT`] (rustls, with Mozilla's roots).
pub struct Http(ureq::Agent);

impl Http {
    pub fn new() -> Http {
        let config = ureq::Agent::config_builder()
            .user_agent(AGENT)
            // Only the host asked, only over HTTPS: a redirect is an error.
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_recv_body(Some(Duration::from_secs(3600)))
            .build();
        Http(config.into())
    }
}

impl Fetch for Http {
    fn open(&self, url: &str) -> Result<Option<Download>, String> {
        let r = self.0.get(url).call().map_err(|e| e.to_string())?;
        match r.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            s => return Err(format!("http {s}")),
        }
        let body = r.into_body();
        let len = body.content_length();
        Ok(Some(Download {
            body: Box::new(body.into_with_config().limit(MOST).reader()),
            len,
        }))
    }
}

/// What the streaming is doing, for the corner of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    Idle,
    /// Fetching REMA tile `name`: so many bytes of so many.
    Fetching {
        name: String,
        done: u64,
        of: Option<u64>,
    },
    Baking {
        name: String,
    },
    /// The last fetch failed (tried again after [`RETRY`]).
    Failed {
        name: String,
        why: String,
    },
}

/// What the game and the worker share.
struct Shared {
    /// The tiles wanted now, most wanted first, and whether to go on.
    wish: Mutex<Wish>,
    wake: Condvar,
    work: Mutex<Work>,
    /// Bytes of the download under way.
    done: AtomicU64,
    /// The game has let go: stop at the next chance.
    stop: AtomicBool,
}

#[derive(Default)]
struct Wish {
    tiles: Vec<(i32, i32)>,
    /// Tiles with nothing to fetch (open sea: REMA has none, or no land
    /// under it), and when each failed last.
    none: HashSet<(i32, i32)>,
    failed: HashMap<(i32, i32), Instant>,
}

/// What a tile is baked with: the geoid, the rock outlines.
pub struct Tools {
    pub geoid: Geoid,
    pub polys: Vec<Polygon>,
}

impl Tools {
    /// From the game's data folder (`sources/`).
    pub fn open(data: &Path) -> Result<Tools, String> {
        let p = data.join(antarctica::bake::GEOID_SOUTH);
        let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Tools {
            geoid: Geoid::decode(&bytes).map_err(|e| format!("{}: {e}", p.display()))?,
            polys: rock::read(&data.join(antarctica::bake::RINGS))?,
        })
    }
}

impl Shared {
    fn new(dir: &Path) -> Self {
        let none = std::fs::read_to_string(dir.join(NONE))
            .unwrap_or_default()
            .split_whitespace()
            .filter_map(|n| fine::key_of(n).ok())
            .collect();
        Self {
            wish: Mutex::new(Wish {
                none,
                ..Wish::default()
            }),
            wake: Condvar::new(),
            work: Mutex::new(Work::Idle),
            done: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        }
    }
}

/// Clip the straight grid course to each candidate square enlarged by the
/// walking margin. Sampling along the line can miss very short corner cuts.
fn course(a: (f64, f64), b: (f64, f64)) -> Vec<(i32, i32)> {
    let level = Level::Fine;
    let lo = level.tile_at(a.0.min(b.0) - NEAR, a.1.min(b.1) - NEAR);
    let hi = level.tile_at(a.0.max(b.0) + NEAR, a.1.max(b.1) + NEAR);
    let mut tiles = Vec::new();
    for x in lo.0..=hi.0 {
        for y in lo.1..=hi.1 {
            let (west, south) = level.corner(x, y);
            let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
            for (start, end, edge) in [(a.0, b.0, west), (a.1, b.1, south)] {
                if start == end {
                    continue; // Already inside this axis's bounding interval.
                }
                let t = (edge - NEAR - start) / (end - start);
                let u = (edge + level.span() + NEAR - start) / (end - start);
                enter = enter.max(t.min(u));
                exit = exit.min(t.max(u));
            }
            if enter <= exit {
                tiles.push((x, y));
            }
        }
    }
    tiles
}

/// Pre-bake with the same edge, cache and provenance rules as a walking trip.
/// Planning has no network handle. Interrupted installs resume by tile.
pub fn corridor(
    store: &Store,
    a: (f64, f64),
    b: (f64, f64),
    fetch: Option<&dyn Fetch>,
) -> Result<(), String> {
    let dir = store.full_dir().ok_or("no 32 m cache folder")?;
    let shared = Shared::new(dir);
    let mut pending = Vec::new();
    for key in course(a, b) {
        let name = fine::name_of(key.0, key.1);
        if store.has(Level::Fine, key.0, key.1) {
            // The index only knows filenames. Planning must not use the
            // runtime loader, which evicts unreadable cache files.
            let root = if store.committed(key.0, key.1) {
                store.dir()
            } else {
                dir
            };
            let path = root.join(Level::Fine.file(key.0, key.1));
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let tile = Tile::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            if tile.level != Level::Fine || (tile.tx, tile.ty) != key {
                return Err(format!("{}: expected REMA tile {name}", path.display()));
            }
            println!("{name} installed");
        } else if !locked(&shared.wish).none.contains(&key) && land_under(store, key) {
            println!("{name} needed");
            pending.push((key, name));
        }
    }
    let n = pending.len();
    println!(
        "{n} downloads; roughly {} MB transferred, not installed",
        n * 85
    );
    let Some(fetch) = fetch.filter(|_| n > 0) else {
        return Ok(());
    };
    let tools = Tools::open(store.dir())?;
    for (key, name) in pending {
        match one(&shared, store, fetch, dir, &tools, key, &name) {
            Ok(true) => println!("{name} installed"),
            Ok(false) => {
                nothing_there(&shared, dir, key, &name);
                println!("{name} unavailable at REMA");
            }
            Err(Fail::Fetch(e) | Fail::Bake(e)) => return Err(format!("{name}: {e}")),
        }
        store.forget(Level::Fine, |_, _| false);
    }
    Ok(())
}

#[test]
fn a_course_covers_corner_crossings_in_either_direction_without_filling_the_rectangle() {
    let a = (10_000., 10_000.);
    let b = (430_000., 430_000.);
    let tiles = course(a, b);
    assert_eq!(tiles, course(b, a));
    assert!(tiles.contains(&Level::Fine.tile_at(99_000., 101_000.)));
    assert!(!tiles.contains(&Level::Fine.tile_at(a.0, b.1)));
    assert_eq!(course(a, a), vec![Level::Fine.tile_at(a.0, a.1)]);
    for i in 0..=420 {
        let y = a.1 + f64::from(i) * 1000.;
        assert!(course(a, (a.0, b.1)).contains(&Level::Fine.tile_at(a.0, y)));
    }
}

/// The worker fetching and baking tiles for the walker (it stops when let go).
pub struct Stream {
    shared: Arc<Shared>,
}

impl Stream {
    /// Starts the worker: tiles come from `fetch`, are baked with `tools`
    /// (read when first needed) and are written to `store`'s
    /// [`Store::full_dir`], which it is told of.
    pub fn start(
        store: Arc<Store>,
        fetch: Arc<dyn Fetch>,
        tools: impl FnOnce() -> Result<Tools, String> + Send + 'static,
    ) -> Result<Stream, String> {
        let dir = store
            .full_dir()
            .ok_or("no folder for the 32 m tiles to be kept in")?
            .to_path_buf();
        let shared = Arc::new(Shared::new(&dir));
        let s = shared.clone();
        std::thread::Builder::new()
            .name("32 m tiles".into())
            .spawn(move || work(&s, &store, &*fetch, &dir, tools))
            .map_err(|e| format!("the 32 m tiles' worker did not start: {e}"))?;
        Ok(Stream { shared })
    }

    /// The walker is at `x`, `y` going `way` (a unit vector east, north,
    /// if moving): the 32 m tiles it stands on and is coming to are wanted,
    /// that one first. Never waits (the worker takes them in its own time).
    pub fn want(&self, store: &Store, x: f64, y: f64, way: Option<(f64, f64)>) {
        let level = Level::Fine;
        let mut tiles = vec![level.tile_at(x, y)];
        if let Some((dx, dy)) = way {
            tiles.push(level.tile_at(x + dx * AHEAD, y + dy * AHEAD));
        }
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            tiles.push(level.tile_at(x + dx * NEAR, y + dy * NEAR));
        }
        let mut seen = HashSet::new();
        tiles.retain(|&(tx, ty)| seen.insert((tx, ty)) && !store.has(level, tx, ty));
        let mut w = locked(&self.shared.wish);
        if w.tiles != tiles {
            w.tiles = tiles;
            self.shared.wake.notify_all();
        }
    }

    /// What it is doing.
    pub fn work(&self) -> Work {
        let mut w = locked(&self.shared.work).clone();
        if let Work::Fetching { done, .. } = &mut w {
            *done = self.shared.done.load(Ordering::Relaxed);
        }
        w
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // Not waited for: a download stops at its next read.
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
    }
}

fn set(shared: &Shared, w: Work) {
    *locked(&shared.work) = w;
}

/// The worker: the most wanted tile not had, fetched and baked, then the next.
fn work(
    shared: &Shared,
    store: &Store,
    fetch: &dyn Fetch,
    dir: &Path,
    tools: impl FnOnce() -> Result<Tools, String>,
) {
    // Read when the first tile is to be baked, once.
    let tools = std::cell::LazyCell::new(tools);
    loop {
        let next = {
            let mut w = locked(&shared.wish);
            loop {
                if shared.stop.load(Ordering::Relaxed) {
                    return;
                }
                let now = Instant::now();
                let pick = w.tiles.iter().copied().find(|k| {
                    !w.none.contains(k)
                        && !store.has(Level::Fine, k.0, k.1)
                        && w.failed.get(k).is_none_or(|t| now - *t >= RETRY)
                });
                if let Some(k) = pick {
                    break k;
                }
                w = shared
                    .wake
                    .wait_timeout(w, RETRY)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        };
        let name = fine::name_of(next.0, next.1);
        if !land_under(store, next) {
            nothing_there(shared, dir, next, &name);
            continue;
        }
        let t = match &*tools {
            Ok(t) => t,
            Err(e) => {
                eprintln!("antarctica: 32 m tiles cannot be baked: {e}");
                let why = "cannot bake".into();
                set(shared, Work::Failed { name, why });
                return;
            }
        };
        match one(shared, store, fetch, dir, t, next, &name) {
            Ok(true) => set(shared, Work::Idle),
            Ok(false) => {
                nothing_there(shared, dir, next, &name);
                set(shared, Work::Idle);
            }
            Err(fail) => {
                if shared.stop.load(Ordering::Relaxed) {
                    return;
                }
                let (why, again) = match fail {
                    Fail::Fetch(why) => (why, true),
                    Fail::Bake(why) => (why, false),
                };
                eprintln!("antarctica: 32 m tile {name}: {why}");
                let mut w = locked(&shared.wish);
                if again {
                    w.failed.insert(next, Instant::now());
                } else {
                    // Downloaded whole but not to be baked: fetching it again
                    // would only bring the same (not again this run).
                    w.none.insert(next);
                }
                drop(w);
                set(shared, Work::Failed { name, why });
            }
        }
    }
}

/// Whether the 500 m data has any land in Fine tile `key`'s square (REMA
/// has 32 m tiles only where there is).
fn land_under(store: &Store, key: (i32, i32)) -> bool {
    let (fine, coarse) = (Level::Fine, Level::Coarse);
    let (x0, y0) = fine.corner(key.0, key.1);
    let span = fine.span();
    let (cx, cy) = coarse.tile_at(x0 + span / 2.0, y0 + span / 2.0);
    let Some(t) = store.tile(coarse, cx, cy) else {
        return false;
    };
    let n = coarse.samples();
    let (c0, c1) = t.corner();
    t.heights.iter().enumerate().any(|(s, &q)| {
        let (x, y) = (
            c0 + (s % n) as f64 * coarse.cell(),
            c1 + (s / n) as f64 * coarse.cell(),
        );
        q != antarctica::tiles::SEA && x >= x0 && x < x0 + span && y >= y0 && y < y0 + span
    })
}

/// Tile `key` has nothing to fetch: kept so it is not asked for again.
fn nothing_there(shared: &Shared, dir: &Path, key: (i32, i32), name: &str) {
    locked(&shared.wish).none.insert(key);
    let _ = append(&dir.join(NONE), &format!("{name}\n"));
}

fn append(path: &Path, line: &str) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(line.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads through to `inner`, counting and hashing what passes, and stops
/// when the game lets go.
struct Tee<'a, R> {
    inner: R,
    hash: Sha256,
    count: u64,
    shared: &'a Shared,
}

impl<R: Read> Read for Tee<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.shared.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        let n = self.inner.read(buf)?;
        self.hash.update(buf.get(..n).unwrap_or_default());
        self.count += n as u64;
        self.shared.done.store(self.count, Ordering::Relaxed);
        Ok(n)
    }
}

/// Why a tile did not come: the fetch failed (tried again later), or what
/// was fetched whole would not bake (not fetched again this run).
enum Fail {
    Fetch(String),
    Bake(String),
}

/// Fetches, bakes and keeps tile `key` (REMA's `name`). `Ok(false)` where
/// the host has none.
fn one(
    shared: &Shared,
    store: &Store,
    fetch: &dyn Fetch,
    dir: &Path,
    tools: &Tools,
    key: (i32, i32),
    name: &str,
) -> Result<bool, Fail> {
    let url = url_of(name);
    // A clear of the kept tiles from now on means this one is not kept.
    let epoch = store.epoch();
    shared.done.store(0, Ordering::Relaxed);
    set(
        shared,
        Work::Fetching {
            name: name.into(),
            done: 0,
            of: None,
        },
    );
    let Some(d) = fetch.open(&url).map_err(Fail::Fetch)? else {
        return Ok(false);
    };
    set(
        shared,
        Work::Fetching {
            name: name.into(),
            done: 0,
            of: d.len,
        },
    );
    let mut tee = Tee {
        inner: d.body,
        hash: Sha256::new(),
        count: 0,
        shared,
    };
    let dem = {
        let mut gz = flate2::read::MultiGzDecoder::new(BufReader::new(&mut tee));
        let dem = member(&mut gz, |n| n.ends_with("_dem.tif"))
            .map_err(|e| Fail::Fetch(format!("{url}: {e}")))?
            .ok_or_else(|| Fail::Bake(format!("{url}: no _dem.tif in it")))?;
        io::copy(&mut gz, &mut io::sink()).map_err(|e| Fail::Fetch(format!("{url}: {e}")))?;
        dem
    };
    io::copy(&mut tee, &mut io::sink()).map_err(|e| Fail::Fetch(format!("{url}: {e}")))?;
    if let Some(len) = d.len
        && len != tee.count
    {
        return Err(Fail::Fetch(format!("{url}: {} bytes of {len}", tee.count)));
    }
    let (bytes, sum) = (tee.count, hex(&tee.hash.finalize()));
    set(shared, Work::Baking { name: name.into() });
    let raster = Raster::read_at_most(io::Cursor::new(dem), SIDE)
        .map_err(|e| Fail::Bake(format!("{url}: {e}")))?;
    fine::placed(&raster, key).map_err(|e| Fail::Bake(format!("{url}: {e}")))?;
    let raster =
        fine::above_sea(raster, &tools.geoid, 2).map_err(|e| Fail::Bake(format!("{url}: {e}")))?;
    let coarse = |x: f64, y: f64| {
        let (cx, cy) = Level::Coarse.tile_at(x, y);
        let t = store.tile(Level::Coarse, cx, cy)?;
        if t.sea_at(x, y)? {
            return None;
        }
        t.height(x, y).map(quantise)
    };
    let Baked { mut tile, .. } =
        fine::bake(key, |k| (k == key).then_some(&raster), coarse, &tools.polys);
    drop(raster);
    if shared.stop.load(Ordering::Relaxed) {
        return Err(Fail::Fetch("stopped".into()));
    }
    let rewritten = edges(store, &mut tile);
    let file = Level::Fine.file(key.0, key.1);
    store
        .publish(epoch, || {
            // The new tile is the installer's completion marker. If an
            // edge write fails or the process stops, a retry must still
            // discover this square missing and finish the join.
            let mut keys = vec![key];
            for t in &rewritten {
                keep(dir, t)?;
                keys.push((t.tx, t.ty));
            }
            keep(dir, &tile)?;
            // The record is the tile's account, not the tile: kept without it
            // if it cannot be written (said). Under the same lock, so a clear
            // never leaves a line for a tile it deleted.
            if let Err(e) = append(
                &dir.join(MANIFEST),
                &format!("{name} {url} {bytes} {sum} {file}\n"),
            ) {
                eprintln!("antarctica: 32 m tile {name} kept but not recorded: {e}");
            }
            Ok(keys)
        })
        .map_err(Fail::Fetch)?;
    Ok(true)
}

/// Makes `tile`'s edges and its neighbours' meet: its east and north edges
/// are theirs; their east and north edges are its, rewritten (the
/// neighbours returned), or, for the repository's own tiles, its west and
/// south edges are theirs.
fn edges(store: &Store, tile: &mut Tile) -> Vec<Tile> {
    let (tx, ty) = (tile.tx, tile.ty);
    let near = |x: i32, y: i32| store.tile(Level::Fine, x, y);
    let (east, north) = (near(tx + 1, ty), near(tx, ty + 1));
    fine::stitch(tile, east.as_deref(), north.as_deref());
    let mut out = Vec::new();
    for (x, y, west) in [(tx - 1, ty, true), (tx, ty - 1, false)] {
        let Some(n) = near(x, y) else {
            continue;
        };
        if store.committed(x, y) {
            let (w, s) = if west {
                (Some(&*n), None)
            } else {
                (None, Some(&*n))
            };
            fine::meet(tile, w, s);
        } else {
            let mut n = (*n).clone();
            let (e, no) = if west {
                (Some(&*tile), None)
            } else {
                (None, Some(&*tile))
            };
            if fine::stitch(&mut n, e, no) {
                out.push(n);
            }
        }
    }
    out
}

/// Writes `t` into the cache `dir` (whole, or not at all, each write its
/// own part file: two games may share the folder).
fn keep(dir: &Path, t: &Tile) -> Result<(), String> {
    let path = dir.join(t.level.file(t.tx, t.ty));
    window::data::write_whole(&path, &t.encode()).map_err(|e| format!("{}: {e}", path.display()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The first file in the tar stream `r` whose name `pick` likes, read to
/// its end (the rest of the stream is left); `None` if there is none.
fn member(r: &mut impl Read, pick: impl Fn(&str) -> bool) -> Result<Option<Vec<u8>>, String> {
    let mut head = [0u8; 512];
    loop {
        match r.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e.to_string()),
        }
        if head.iter().all(|&b| b == 0) {
            return Ok(None);
        }
        let text = |a: usize, b: usize| {
            let f = head.get(a..b).unwrap_or_default();
            let end = f.iter().position(|&c| c == 0).unwrap_or(f.len());
            String::from_utf8_lossy(f.get(..end).unwrap_or_default()).into_owned()
        };
        let size = u64::from_str_radix(text(124, 136).trim(), 8)
            .map_err(|e| format!("a tar header's size: {e}"))?;
        let padded = size.div_ceil(512) * 512;
        let kind = head.get(156).copied().unwrap_or(0);
        if matches!(kind, b'0' | 0) && pick(&text(0, 100)) {
            if size > MOST {
                return Err(format!("{} is {size} bytes", text(0, 100)));
            }
            let mut v = vec![0; size as usize];
            r.read_exact(&mut v).map_err(|e| e.to_string())?;
            let rest = padded - size;
            if io::copy(&mut r.take(rest), &mut io::sink()).map_err(|e| e.to_string())? != rest {
                return Err("the archive ends inside a file".into());
            }
            return Ok(Some(v));
        }
        if io::copy(&mut r.take(padded), &mut io::sink()).map_err(|e| e.to_string())? != padded {
            return Err("the archive ends inside a file".into());
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::mpsc;

    /// A ustar archive holding `files` (name, bytes).
    pub fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data) in files {
            let mut h = [0u8; 512];
            for (d, s) in h.iter_mut().zip(name.bytes()) {
                *d = s;
            }
            for (d, s) in h.iter_mut().skip(100).zip(b"0000644\0".iter()) {
                *d = *s;
            }
            let size = format!("{:011o}\0", data.len());
            for (d, s) in h.iter_mut().skip(124).zip(size.bytes()) {
                *d = s;
            }
            if let Some(k) = h.get_mut(156) {
                *k = b'0';
            }
            for (d, s) in h.iter_mut().skip(257).zip(b"ustar\x0000".iter()) {
                *d = *s;
            }
            // The checksum, counted with its own field as spaces.
            for d in h.iter_mut().skip(148).take(8) {
                *d = b' ';
            }
            let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
            for (d, s) in h.iter_mut().skip(148).zip(format!("{sum:06o}\0 ").bytes()) {
                *d = s;
            }
            out.extend_from_slice(&h);
            out.extend_from_slice(data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.resize(out.len() + 1024, 0);
        out
    }

    pub fn gzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(bytes).map_err(|e| e.to_string())?;
        e.finish().map_err(|e| e.to_string())
    }

    /// A REMA-like 32 m DEM: `n` x `n` pixels of `h` metres from the south-west
    /// corner of Fine tile `key` (the rest of the tile is not in it).
    pub fn dem(key: (i32, i32), n: u32, h: f32) -> Result<Vec<u8>, String> {
        dem_sized(key, n, n, h)
    }

    /// [`dem`], `w` pixels across and `rows` down.
    pub fn dem_sized(key: (i32, i32), w: u32, rows: u32, h: f32) -> Result<Vec<u8>, String> {
        dem_scaled(key, w, rows, h, 32.0)
    }

    /// [`dem_sized`] with pixels `scale` metres a side (as the file says).
    pub fn dem_scaled(
        key: (i32, i32),
        w: u32,
        rows: u32,
        h: f32,
        scale: f64,
    ) -> Result<Vec<u8>, String> {
        let n = rows;
        use tiff::encoder::{TiffEncoder, colortype::Gray32Float};
        use tiff::tags::Tag;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        let mut bytes = io::Cursor::new(Vec::new());
        let mut enc = TiffEncoder::new(&mut bytes).map_err(|e| e.to_string())?;
        let mut img = enc
            .new_image::<Gray32Float>(w, n)
            .map_err(|e| e.to_string())?;
        let e = img.encoder();
        e.write_tag(Tag::ModelPixelScaleTag, &[scale, 32.0, 0.0][..])
            .map_err(|e| e.to_string())?;
        // The top-left corner (rows run south).
        e.write_tag(
            Tag::ModelTiepointTag,
            &[0.0f64, 0.0, 0.0, x0, y0 + 32.0 * f64::from(n), 0.0][..],
        )
        .map_err(|e| e.to_string())?;
        img.write_data(&vec![h; (w * n) as usize])
            .map_err(|e| e.to_string())?;
        Ok(bytes.into_inner())
    }

    /// A geoid of 0 m everywhere.
    pub fn flat_geoid() -> Result<Geoid, String> {
        let mut b = b"GEOI".to_vec();
        for v in [4u32, 3] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [-180.0f64, 0.0, 90.0, -45.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.resize(b.len() + 12 * 4, 0);
        Geoid::decode(&b)
    }

    /// Serves REMA tile files from memory, counting the requests; a file
    /// can be held back until `release` lets it go.
    pub struct Stub {
        pub files: Mutex<HashMap<String, Vec<u8>>>,
        pub asked: AtomicU64,
        pub hold: Mutex<Option<mpsc::Receiver<()>>>,
    }

    impl Stub {
        pub fn new() -> Stub {
            Stub {
                files: Mutex::new(HashMap::new()),
                asked: AtomicU64::new(0),
                hold: Mutex::new(None),
            }
        }

        /// Serves Fine tile `key` as a DEM of `h` metres over its south-west `n` pixels.
        pub fn serve(&self, key: (i32, i32), n: u32, h: f32) -> Result<(), String> {
            self.serve_dem(key, &dem(key, n, h)?)
        }

        /// Serves Fine tile `key` with `dem` as its DEM.
        pub fn serve_dem(&self, key: (i32, i32), dem: &[u8]) -> Result<(), String> {
            let name = fine::name_of(key.0, key.1);
            let file = format!("{name}_32m_v2.0_dem.tif");
            let tgz = gzip(&tar(&[
                (&format!("{name}_32m_v2.0_browse.tif"), b"not this one"),
                (&file, dem),
            ]))?;
            self.files
                .lock()
                .map_err(|e| e.to_string())?
                .insert(url_of(&name), tgz);
            Ok(())
        }
    }

    /// A body that waits for a word before giving its bytes.
    struct Held(mpsc::Receiver<()>, io::Cursor<Vec<u8>>, bool);

    impl Read for Held {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.2 {
                self.0.recv().map_err(io::Error::other)?;
                self.2 = true;
            }
            self.1.read(buf)
        }
    }

    impl Fetch for Stub {
        fn open(&self, url: &str) -> Result<Option<Download>, String> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            let Some(bytes) = self
                .files
                .lock()
                .map_err(|e| e.to_string())?
                .get(url)
                .cloned()
            else {
                return Ok(None);
            };
            let len = Some(bytes.len() as u64);
            let body: Box<dyn Read + Send> =
                match self.hold.lock().map_err(|e| e.to_string())?.take() {
                    Some(rx) => Box::new(Held(rx, io::Cursor::new(bytes), false)),
                    None => Box::new(io::Cursor::new(bytes)),
                };
            Ok(Some(Download { body, len }))
        }
    }

    /// A store of one 500 m tile of land at `h` metres under Fine tile
    /// `key`, its 32 m tiles kept in a new folder.
    pub fn land(key: (i32, i32), h: f32, name: &str) -> Result<(Arc<Store>, PathBuf), String> {
        let dir =
            std::env::temp_dir().join(format!("antarctica-stream-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("32m")).map_err(|e| e.to_string())?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        let (cx, cy) = Level::Coarse.tile_at(x0 + 50_000.0, y0 + 50_000.0);
        let mut c = Tile::sea(Level::Coarse, cx, cy);
        for q in &mut c.heights {
            *q = quantise(h);
        }
        Ok((Arc::new(Store::holding(vec![c]).with_full(&dir)), dir))
    }

    fn tools() -> Result<Tools, String> {
        Ok(Tools {
            geoid: flat_geoid()?,
            polys: Vec::new(),
        })
    }

    /// Waits up to a minute for `ok`.
    pub fn until(mut ok: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            if ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn a_tar_member_is_found_by_name_past_the_others() -> Result<(), String> {
        let t = tar(&[("a.txt", b"first"), ("b_dem.tif", &[7u8; 700]), ("c", b"x")]);
        let got = member(&mut io::Cursor::new(&t), |n| n.ends_with("_dem.tif"))?;
        assert_eq!(got, Some(vec![7u8; 700]));
        assert_eq!(member(&mut io::Cursor::new(&t), |n| n == "zzz")?, None);
        // Cut short inside a file: said, not taken for the end.
        let cut = t.get(..900).unwrap_or_default();
        assert!(member(&mut io::Cursor::new(cut), |n| n == "c").is_err());
        Ok(())
    }

    #[test]
    fn planning_rejects_a_truncated_tile_without_deleting_it() -> Result<(), String> {
        let key = (21, 33);
        let (_, dir) = land(key, 1000., "corridor")?;
        let file = dir.join(Level::Fine.file(key.0, key.1));
        std::fs::write(&file, b"incomplete").map_err(|e| e.to_string())?;
        let store = Store::holding(vec![]).with_full(&dir);
        let (x, y) = Level::Fine.corner(key.0, key.1);
        let at = (x + 50_000., y + 50_000.);
        let result = corridor(&store, at, at, None);
        let kept = file.exists();
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        assert!(kept && result.is_err(), "{result:?}, kept={kept}");
        Ok(())
    }

    #[test]
    fn a_fetched_tile_is_baked_kept_and_recorded_and_its_land_read_at_32_m() -> Result<(), String> {
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "fetched")?;
        let stub = Arc::new(Stub::new());
        stub.serve(key, 64, 1500.0)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        // Before: 500 m. (The point is past the seam where 32 m data blends
        // into 500 m by a tile with none: ::world::terrain::SEAM.)
        let (px, py) = (x0 + 1800.0, y0 + 1800.0);
        let mut s = crate::terrain::Sampler::new(&store);
        let before = s.data(px, py, Level::Fine);
        assert_eq!(before.cell, Level::Coarse.cell() as f32);
        let st = Stream::start(store.clone(), stub.clone(), tools)?;
        st.want(&store, px, py, None);
        assert!(
            until(|| store.has(Level::Fine, key.0, key.1)),
            "never came: {:?}",
            st.work()
        );
        // Where the DEM is, its heights; beyond it in the tile, the 500 m data.
        let mut s = crate::terrain::Sampler::new(&store);
        let at = s.data(px, py, Level::Fine);
        assert!((at.h - 1500.0).abs() < 0.2 && at.cell == 32.0, "{at:?}");
        let far = s.data(x0 + 50_000.0, y0 + 50_000.0, Level::Fine);
        assert!((far.h - 1000.0).abs() < 0.2, "{far:?}");
        // Kept, and recorded with its source and checksum.
        let name = fine::name_of(key.0, key.1);
        assert!(dir.join(Level::Fine.file(key.0, key.1)).is_file());
        let m = std::fs::read_to_string(dir.join(MANIFEST)).map_err(|e| e.to_string())?;
        let want = {
            let files = stub.files.lock().map_err(|e| e.to_string())?;
            let tgz = files.get(&url_of(&name)).ok_or("served")?;
            format!(
                "{name} {} {} {} {}\n",
                url_of(&name),
                tgz.len(),
                hex(&Sha256::digest(tgz)),
                Level::Fine.file(key.0, key.1)
            )
        };
        assert!(m.starts_with(&want), "{m}");
        // The tile beside it the walker came near, which REMA has none of
        // (the stub serves only the one): asked for once, and remembered.
        let beside = (key.0 - 1, key.1);
        let none = || std::fs::read_to_string(dir.join(NONE)).unwrap_or_default();
        assert!(until(|| none().contains(&fine::name_of(beside.0, beside.1))));
        drop(st);
        let again = Arc::new(Stub::new());
        let st = Stream::start(store.clone(), again.clone(), tools)?;
        let (bx, by) = Level::Fine.corner(beside.0, beside.1);
        st.want(&store, bx + 50_000.0, by + 50_000.0, None);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(again.asked.load(Ordering::Relaxed), 0);
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_tile_coming_never_holds_up_the_game_and_a_second_visit_fetches_nothing()
    -> Result<(), String> {
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "held")?;
        let stub = Arc::new(Stub::new());
        stub.serve(key, 16, 1200.0)?;
        let (tx, rx) = mpsc::channel();
        *stub.hold.lock().map_err(|e| e.to_string())? = Some(rx);
        let st = Stream::start(store.clone(), stub.clone(), tools)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        // A thousand frames' asks and reads while the download hangs: each at once.
        let start = Instant::now();
        for k in 0..1000 {
            st.want(
                &store,
                x0 + 500.0 + f64::from(k),
                y0 + 500.0,
                Some((1.0, 0.0)),
            );
            let _ = st.work();
            let mut s = crate::terrain::Sampler::new(&store);
            let _ = s.ground(x0 + 500.0, y0 + 500.0, 3.0);
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert!(
            until(|| matches!(st.work(), Work::Fetching { .. })),
            "{:?}",
            st.work()
        );
        assert!(!store.has(Level::Fine, key.0, key.1));
        tx.send(()).map_err(|e| e.to_string())?;
        assert!(until(|| store.has(Level::Fine, key.0, key.1)));
        drop(st);
        // Started again on the same folder: the tile is there, and nothing is asked for.
        let fresh = Arc::new(Stub::new());
        let again = Arc::new(Store::holding(Vec::new()).with_full(&dir));
        assert!(again.has(Level::Fine, key.0, key.1));
        let st = Stream::start(again.clone(), fresh.clone(), tools)?;
        st.want(&again, x0 + 50_000.0, y0 + 50_000.0, None);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(fresh.asked.load(Ordering::Relaxed), 0);
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_failed_fetch_is_said_and_tried_again_later_not_at_once() -> Result<(), String> {
        struct Down(AtomicU64);
        impl Fetch for Down {
            fn open(&self, _: &str) -> Result<Option<Download>, String> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Err("no network".into())
            }
        }
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "down")?;
        let down = Arc::new(Down(AtomicU64::new(0)));
        let st = Stream::start(store.clone(), down.clone(), tools)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        // In the tile's middle: it alone is wanted.
        st.want(&store, x0 + 50_000.0, y0 + 50_000.0, None);
        assert!(until(|| matches!(st.work(), Work::Failed { .. })));
        for k in 0..50 {
            st.want(&store, x0 + 50_000.0 + f64::from(k), y0 + 50_000.0, None);
        }
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(down.0.load(Ordering::Relaxed), 1, "tried again at once");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn requests_go_only_to_the_host_asked_over_https() {
        let h = Http::new();
        assert_eq!(h.0.config().max_redirects(), 0);
        assert!(h.0.config().https_only());
    }

    #[test]
    fn a_dem_bigger_than_remas_is_refused_not_decoded() -> Result<(), String> {
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "big")?;
        let stub = Arc::new(Stub::new());
        // A row of 3,300 pixels: more than REMA's 3,125 a side.
        stub.serve_dem(key, &dem_sized(key, 3300, 1, 1500.0)?)?;
        let st = Stream::start(store.clone(), stub, tools)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        st.want(&store, x0 + 50_000.0, y0 + 50_000.0, None);
        assert!(until(
            || matches!(&st.work(), Work::Failed { why, .. } if why.contains("3300"))
        ));
        assert!(!store.has(Level::Fine, key.0, key.1));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_tile_is_kept_once_even_when_its_record_cannot_be_written() -> Result<(), String> {
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "unrecorded")?;
        // The manifest's name taken by a folder: it cannot be appended to.
        std::fs::create_dir_all(dir.join(MANIFEST)).map_err(|e| e.to_string())?;
        let stub = Arc::new(Stub::new());
        stub.serve(key, 16, 1500.0)?;
        let st = Stream::start(store.clone(), stub.clone(), tools)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        st.want(&store, x0 + 50_000.0, y0 + 50_000.0, None);
        assert!(
            until(|| store.has(Level::Fine, key.0, key.1)),
            "{:?}",
            st.work()
        );
        assert!(until(|| st.work() == Work::Idle));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(stub.asked.load(Ordering::Relaxed), 1, "fetched again");
        // No staging file is left beside it.
        let left: Vec<_> = std::fs::read_dir(dir.join("32m"))
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.file_name())
            .filter(|n| n.to_string_lossy().ends_with(".part"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_dem_placed_wrong_is_refused_and_the_worker_goes_on() -> Result<(), String> {
        let key = (21, 33);
        let (store, dir) = land(key, 1000.0, "placed")?;
        let stub = Arc::new(Stub::new());
        // Pixels 0 m wide: every point of the tile is infinitely far in.
        stub.serve_dem(key, &dem_scaled(key, 1, 1, 1500.0, 0.0)?)?;
        let beside = (key.0 - 1, key.1);
        stub.serve(beside, 16, 1500.0)?;
        let st = Stream::start(store.clone(), stub, tools)?;
        let (x0, y0) = Level::Fine.corner(key.0, key.1);
        st.want(&store, x0 + 50_000.0, y0 + 50_000.0, None);
        assert!(
            until(|| matches!(&st.work(), Work::Failed { why, .. } if why.contains("pixel"))),
            "{:?}",
            st.work()
        );
        assert!(!store.has(Level::Fine, key.0, key.1));
        // The worker is alive: the tile beside comes.
        let (bx, by) = Level::Fine.corner(beside.0, beside.1);
        st.want(&store, bx + 50_000.0, by + 50_000.0, None);
        assert!(
            until(|| store.has(Level::Fine, beside.0, beside.1)),
            "{:?}",
            st.work()
        );
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
