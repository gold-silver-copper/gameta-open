//! antarctica-bake: the antarctica game's tiles and place names from their
//! public sources (fetched by `fetch.sh`).
//!
//! ```text
//! antarctica-bake --sources DIR --out games/antarctica/data [--only 4km|500m|32m|rings|geoid|names|flow|blue]
//! antarctica-bake --out games/antarctica/data [--sources DIR] --probe LAT,LON [--probe LAT,LON ...]
//! ```
//!
//! Heights are REMA v2.0's (above the WGS 84 ellipsoid) less the EGM96
//! geoid, so above sea level. Rock is read from `sources/rock-outcrop-v7.10.rings`
//! under the output folder, which `--only rings` writes from SCAR's pages.
//! The flow (`flow/`, from ITS_LIVE's velocity) is baked for the 500 m and
//! 32 m tiles already in the output folder, and so is the blue ice (`blue/`,
//! from Hui and Scambos's map) for the 500 m tiles.

mod flow;
mod names;
mod shp;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use antarctica::tiles::blue::Blue;
use antarctica::tiles::flow::{Flow, rate_of};
use antarctica::tiles::{Level, ORIGIN, SEA, Tile, proj, quantise};

use antarctica::bake::fine::{self as one, Baked};
use antarctica::bake::{GEOID_NORTH, GEOID_SOUTH, RINGS, geoid, geotiff, rock};
use geoid::Geoid;
use geotiff::Raster;
use rock::Polygon;

const MOSAIC_1KM: &str = "rema/rema_mosaic_1km_v2.0_filled_cop30_dem.tif";
const MOSAIC_500M: &str = "rema/rema_mosaic_500m_v2.0_filled_cop30_dem.tif";
const GEOID: &str = "geoid/us_nga_egm96_15.tif";
const GAZETTEER: &str = "gaz/cga.csv";
const BLUE_ICE: &str = "blueice/BlueIceAreas.shp";
/// REMA's 32 m tiles baked (row_column), each one Fine tile.
#[rustfmt::skip] // one line per place, its comment above it
const FINE: [&str; 21] = [
    // McMurdo Dry Valleys, Ross Island, the Royal Society Range.
    "17_33", "17_34", "17_35", "18_33", "18_34", "18_35",
    // Vinson Massif and the Sentinel Range.
    "31_18", "32_18",
    // Beardmore Glacier and the Queen Alexandra Range.
    "24_32", "25_32",
    // Queen Maud Land's spires: Ulvetanna and Fenriskjeften.
    "50_33", "50_34",
    // The Antarctic Peninsula at the Lemaire Channel.
    "42_06", "43_06",
    // Byrd Glacier: its mouth on the Ross Ice Shelf and its trough up through the mountains.
    "20_34", "21_34", "21_35",
    // Pine Island Glacier: its trunk and its floating tongue to the front and the sea.
    "27_14", "27_15", "28_15",
    // The Heritage Range's "pyramid" peak, by the Patriot Hills and Union Glacier.
    "32_20",
];
/// Lines across each cell along which rock cover is measured, per level
/// (125 m, 31 m and 8 m apart).
fn rock_lines(level: Level) -> usize {
    match level {
        Level::Continent => 32,
        Level::Coarse => 16,
        Level::Fine => one::ROCK_LINES,
    }
}
/// Threads a step uses (`--threads`; 8 unless said).
static THREADS: AtomicUsize = AtomicUsize::new(8);

fn threads() -> usize {
    THREADS.load(Ordering::Relaxed).max(1)
}
const MAX_FILE: u64 = 50 << 20;

fn main() {
    if let Err(e) = run(std::env::args().skip(1).collect()) {
        eprintln!("antarctica-bake: {e}");
        std::process::exit(1);
    }
}

struct Out {
    dir: PathBuf,
    /// Where the 500 m tiles and the rock outlines the 32 m tiles are made
    /// with are read (`--data`; the output folder unless said).
    data: PathBuf,
    total: u64,
}

impl Out {
    fn put(&mut self, rel: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.dir.join(rel);
        let size = bytes.len() as u64;
        if size >= MAX_FILE {
            return Err(format!(
                "{rel} would be {}, over the 50 MB a file may be",
                mb(size)
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        self.total += size;
        println!("{rel}\t{}", mb(size));
        Ok(())
    }
}

fn mb(bytes: u64) -> String {
    format!("{:.2} MB", bytes as f64 / 1e6)
}

fn run(args: Vec<String>) -> Result<(), String> {
    let usage = "usage: antarctica-bake --sources DIR --out DIR [--data DIR] [--threads N] [--only 4km|500m|32m|rings|geoid|names|flow|blue|land32|stitch|reencode] [--tile ROW_COL ...] | --out DIR [--sources DIR] --probe LAT,LON ...";
    let (mut sources, mut out, mut only, mut probes) = (None, None, None, Vec::new());
    let (mut data, mut tiles) = (None, Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .ok_or_else(|| format!("{a} needs a value; {usage}"))
        };
        match a.as_str() {
            "--sources" => sources = Some(PathBuf::from(value()?)),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--only" => only = Some(value()?),
            "--probe" => probes.push(value()?),
            "--data" => data = Some(PathBuf::from(value()?)),
            "--tile" => tiles.push(value()?),
            "--threads" => THREADS.store(
                value()?.parse().map_err(|e| format!("--threads: {e}"))?,
                Ordering::Relaxed,
            ),
            _ => return Err(format!("unknown argument {a:?}; {usage}")),
        }
    }
    let out = out.ok_or(usage)?;
    let data = data.unwrap_or_else(|| out.clone());
    match only.as_deref() {
        // The REMA 32 m tiles with land under them, one a line.
        Some("land32") => {
            for name in land32(&read_coarse(&data)?) {
                println!("{name}");
            }
            return Ok(());
        }
        Some("stitch") => return stitch(&out),
        Some("reencode") => return reencode(&out),
        _ => {}
    }
    if !probes.is_empty() {
        let src = sources.map(Sources);
        return probes.iter().try_for_each(|p| probe(&out, src.as_ref(), p));
    }
    let src = Sources(sources.ok_or(usage)?);
    let steps = match only.as_deref() {
        None => vec![
            "rings", "geoid", "names", "4km", "500m", "32m", "flow", "blue",
        ],
        Some(s @ ("rings" | "geoid" | "names" | "4km" | "500m" | "32m" | "flow" | "blue")) => {
            vec![s]
        }
        Some(s) => {
            return Err(format!(
                "--only {s:?}: not one of 4km, 500m, 32m, rings, geoid, names, flow, blue"
            ));
        }
    };
    let mut o = Out {
        dir: out,
        data,
        total: 0,
    };
    let mut coarse = None;
    for step in steps {
        match step {
            "rings" => rings(&src, &mut o)?,
            // The geoid south of 50 S, for the game's own bakes of the 32 m tiles it fetches.
            "geoid" => o.put(
                GEOID_SOUTH,
                &Geoid::open(&src.need(GEOID)?)?.south_of(GEOID_NORTH),
            )?,
            "names" => {
                let csv = std::fs::read_to_string(src.need(GAZETTEER)?)
                    .map_err(|e| format!("{GAZETTEER}: {e}"))?;
                let (tsv, n) = names::tsv(&csv)?;
                o.put("names.tsv", tsv.as_bytes())?;
                println!("\t{n} places");
            }
            "4km" => continent(&src, &mut o)?,
            // The flow at 500 m only: crevasse fields are kilometres across,
            // and at 32 m the layer was 228 MB for no difference seen.
            "flow" => flows(&src, &mut o, Level::Coarse)?,
            // Blue ice at 500 m: its areas are kilometres across.
            "blue" => blues(&src, &mut o, Level::Coarse)?,
            "500m" => coarse = Some(coarse_level(&src, &mut o)?),
            _ => {
                let c = match coarse.take() {
                    Some(c) => c,
                    None => read_coarse(&o.data)?,
                };
                let names: Vec<String> = if tiles.is_empty() {
                    FINE.iter().map(|t| (*t).to_string()).collect()
                } else {
                    tiles.clone()
                };
                fine(&src, &mut o, &c, &names)?;
            }
        }
    }
    println!("total\t{}", mb(o.total));
    Ok(())
}

struct Sources(PathBuf);

impl Sources {
    /// A source file, refused by name when it is not there.
    fn need(&self, rel: &str) -> Result<PathBuf, String> {
        let p = self.0.join(rel);
        if p.is_file() {
            Ok(p)
        } else {
            Err(format!(
                "missing source {} (fetch.sh {} downloads it)",
                p.display(),
                self.0.display()
            ))
        }
    }
}

impl Sources {
    /// ITS_LIVE's velocity and floating-ice files.
    fn flow(&self) -> Result<flow::Paths, String> {
        let [vx, vy, floating] = [flow::VX, flow::VY, flow::FLOATING].map(|f| self.need(f));
        Ok((vx?, vy?, floating?))
    }
}

fn rings(src: &Sources, o: &mut Out) -> Result<(), String> {
    let pages: Vec<PathBuf> = (0..=30_000)
        .step_by(2000)
        .map(|k| src.need(&format!("rock/p{k}.json")))
        .collect::<Result<_, _>>()?;
    let polys = rock::from_arcgis(&pages)?;
    o.put(RINGS, &rock::write(&polys))?;
    println!("\t{} polygons", polys.len());
    Ok(())
}

fn polygons(o: &Out) -> Result<Vec<Polygon>, String> {
    let p = o.data.join(RINGS);
    if !p.is_file() {
        return Err(format!(
            "missing {} (antarctica-bake --only rings writes it)",
            p.display()
        ));
    }
    rock::read(&p)
}

/// Runs `f` for 0..n on [`threads`] threads, keeping the results that are `Some`, in order.
fn par<T: Send>(
    n: usize,
    f: impl Fn(usize) -> Result<Option<T>, String> + Sync,
) -> Result<Vec<T>, String> {
    let parts: Vec<Result<Vec<(usize, T)>, String>> = std::thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = (0..threads())
            .map(|w| {
                s.spawn(move || {
                    let mut v = Vec::new();
                    for k in (w..n).step_by(threads()) {
                        if let Some(t) = f(k)? {
                            v.push((k, t));
                        }
                    }
                    Ok(v)
                })
            })
            .collect();
        hs.into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("a worker thread failed".into()))
            })
            .collect()
    });
    let mut all = Vec::new();
    for p in parts {
        all.extend(p?);
    }
    all.sort_by_key(|(k, _)| *k);
    Ok(all.into_iter().map(|(_, t)| t).collect())
}

/// A REMA raster (heights above the WGS 84 ellipsoid) opened with its heights
/// made heights above the geoid, and the ocean no data ([`one::above_sea`]).
fn open_dem(path: &Path, geoid: &Geoid) -> Result<Raster, String> {
    one::above_sea(Raster::open(path)?, geoid, threads())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Sample `i`, `j` of a tile with its corner at `x0`, `y0`.
fn at(level: Level, (x0, y0): (f64, f64), i: usize, j: usize) -> (f64, f64) {
    (x0 + i as f64 * level.cell(), y0 + j as f64 * level.cell())
}

fn continent(src: &Sources, o: &mut Out) -> Result<(), String> {
    let level = Level::Continent;
    let geoid = Geoid::open(&src.need(GEOID)?)?;
    let r = open_dem(&src.need(MOSAIC_1KM)?, &geoid)?;
    let polys = polygons(o)?;
    let n = level.samples();
    let half = level.cell() / 2.0;
    let rows = par(n, |j| {
        let mut row = Vec::with_capacity(n);
        for i in 0..n {
            let (x, y) = at(level, (ORIGIN, ORIGIN), i, j);
            row.push(cell_mean(&r, x, y, half).map_or(SEA, quantise));
        }
        Ok(Some(row))
    })?;
    let mut t = Tile::sea(level, 0, 0);
    t.heights = rows.concat();
    t.rock = rock::cover(&polys, ORIGIN, ORIGIN, level.cell(), n, rock_lines(level));
    o.put(&level.file(0, 0), &t.encode())
}

/// The mean of the pixels whose centres are in the square `half` around
/// `x`, `y`, `None` if under half of them have data.
fn cell_mean(r: &Raster, x: f64, y: f64, half: f64) -> Option<f32> {
    let (ua, va) = r.uv(x - half, y + half);
    let (ub, vb) = r.uv(x + half, y - half);
    let (c0, c1) = (ua.min(ub).ceil() as i64, ua.max(ub).ceil() as i64);
    let (r0, r1) = (va.min(vb).ceil() as i64, va.max(vb).ceil() as i64);
    let (mut sum, mut valid, mut all) = (0.0f64, 0usize, 0usize);
    for row in r0..r1 {
        for c in c0..c1 {
            all += 1;
            if let Some(v) = r.get(c, row) {
                sum += f64::from(v);
                valid += 1;
            }
        }
    }
    (valid > 0 && valid * 2 >= all).then_some((sum / valid as f64) as f32)
}

fn coarse_level(src: &Sources, o: &mut Out) -> Result<HashMap<(i32, i32), Tile>, String> {
    let level = Level::Coarse;
    let geoid = Geoid::open(&src.need(GEOID)?)?;
    let r = open_dem(&src.need(MOSAIC_500M)?, &geoid)?;
    let polys = polygons(o)?;
    let side = (-2.0 * ORIGIN / level.span()).round() as usize;
    let n = level.samples();
    let tiles = par(side * side, |k| {
        let (tx, ty) = ((k % side) as i32, (k / side) as i32);
        let mut t = Tile::sea(level, tx, ty);
        let corner = t.corner();
        for (s, q) in t.heights.iter_mut().enumerate() {
            let (x, y) = at(level, corner, s % n, s / n);
            if let Some(h) = r.at(x, y) {
                *q = quantise(h);
            }
        }
        if !t.any_land() {
            return Ok(None);
        }
        t.rock = rock::cover(
            &polys,
            corner.0,
            corner.1,
            level.cell(),
            n,
            rock_lines(level),
        );
        Ok(Some(t))
    })?;
    let mut out = HashMap::new();
    for t in tiles {
        o.put(&level.file(t.tx, t.ty), &t.encode())?;
        out.insert((t.tx, t.ty), t);
    }
    println!("\t{} coarse tiles", out.len());
    Ok(out)
}

fn read_coarse(dir: &Path) -> Result<HashMap<(i32, i32), Tile>, String> {
    let d = dir.join(Level::Coarse.dir());
    let entries = std::fs::read_dir(&d).map_err(|e| {
        format!(
            "{}: {e} (the 32 m level needs the 500 m level baked first)",
            d.display()
        )
    })?;
    let mut out = HashMap::new();
    for e in entries {
        let p = e.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|x| x == "tile") {
            let (_, t) = read_tile(&p)?;
            out.insert((t.tx, t.ty), t);
        }
    }
    if out.is_empty() {
        return Err(format!(
            "no 500 m tiles in {} (bake --only 500m first)",
            d.display()
        ));
    }
    Ok(out)
}

/// A baked height tile: the file's bytes and what they hold.
fn read_tile(p: &Path) -> Result<(Vec<u8>, Tile), String> {
    let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let tile = Tile::decode(&bytes).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok((bytes, tile))
}

/// The Coarse level's height at `x`, `y`, `None` where it is sea.
fn coarse_at(coarse: &HashMap<(i32, i32), Tile>, x: f64, y: f64) -> Option<u16> {
    let t = coarse.get(&Level::Coarse.tile_at(x, y))?;
    if t.sea_at(x, y)? {
        return None;
    }
    t.height(x, y).map(quantise)
}

/// Bakes REMA's 32 m tiles `names` (row_column). A sample on a tile's east
/// or north edge belongs to the tile beyond: from its source when that is
/// baked in the same run, else from 500 m until `--only stitch` copies it
/// from the tile beyond, once both are baked.
fn fine(
    src: &Sources,
    o: &mut Out,
    coarse: &HashMap<(i32, i32), Tile>,
    names: &[String],
) -> Result<(), String> {
    let geoid = Geoid::open(&src.need(GEOID)?)?;
    let polys = polygons(o)?;
    let mut rasters = HashMap::new();
    for name in names {
        let path = src.need(&format!("rema/32m/{name}_32m_v2.0_dem.tif"))?;
        rasters.insert(one::key_of(name)?, open_dem(&path, &geoid)?);
    }
    let keys: Vec<(i32, i32)> = {
        let mut k: Vec<_> = rasters.keys().copied().collect();
        k.sort();
        k
    };
    let tiles = par(keys.len(), |k| {
        Ok(keys.get(k).map(|&key| {
            one::bake(
                key,
                |k| rasters.get(&k),
                |x, y| coarse_at(coarse, x, y),
                &polys,
            )
        }))
    })?;
    for Baked { tile, filled, edge } in tiles {
        o.put(&Level::Fine.file(tile.tx, tile.ty), &tile.encode())?;
        println!("\t{filled} void samples from 500 m, {edge} edge samples from 500 m");
    }
    Ok(())
}

/// REMA's 32 m tiles (row_column) whose square holds any land in the
/// 500 m data `coarse`, south-west first.
fn land32(coarse: &HashMap<(i32, i32), Tile>) -> Vec<String> {
    let (fine, c) = (Level::Fine, Level::Coarse);
    let mut out = std::collections::BTreeSet::new();
    for t in coarse.values() {
        let n = c.samples();
        let corner = t.corner();
        for (s, q) in t.heights.iter().enumerate() {
            if *q == antarctica::tiles::SEA {
                continue;
            }
            let (x, y) = at(c, corner, s % n, s / n);
            let (tx, ty) = fine.tile_at(x, y);
            // This game's Fine tile tx, ty is REMA's row ty - 1, column tx - 1.
            out.insert((ty - 1, tx - 1));
        }
    }
    out.into_iter()
        .map(|(r, c)| one::name_of(c + 1, r + 1))
        .collect()
}

/// Gives each 32 m tile in `out` the samples on its east and north edges
/// from the tiles beyond (whose own they are), where those are baked.
fn stitch(out: &Path) -> Result<(), String> {
    let level = Level::Fine;
    let keys = baked(out, level)?;
    let have: std::collections::HashSet<_> = keys.iter().copied().collect();
    let read = |tx: i32, ty: i32| -> Result<Option<Tile>, String> {
        if !have.contains(&(tx, ty)) {
            return Ok(None);
        }
        read_tile(&out.join(level.file(tx, ty))).map(|(_, t)| Some(t))
    };
    let mut changed = 0;
    for &(tx, ty) in &keys {
        let Some(mut t) = read(tx, ty)? else {
            continue;
        };
        if one::stitch(
            &mut t,
            read(tx + 1, ty)?.as_ref(),
            read(tx, ty + 1)?.as_ref(),
        ) {
            let p = out.join(level.file(tx, ty));
            std::fs::write(&p, t.encode()).map_err(|e| format!("{}: {e}", p.display()))?;
            changed += 1;
        }
    }
    println!("stitched {changed} of {} tiles", keys.len());
    Ok(())
}

/// Rewrites every height tile in `out` in the format this program writes
/// (what it reads, an older version among them, it writes as the current):
/// a format change rebuilt from the baked tiles, nothing downloaded.
fn reencode(out: &Path) -> Result<(), String> {
    let (mut seen, mut changed) = (0, 0);
    for level in Level::ALL {
        let Ok(keys) = baked(out, level) else {
            continue;
        };
        for (tx, ty) in keys {
            let p = out.join(level.file(tx, ty));
            let (bytes, tile) = read_tile(&p)?;
            let now = tile.encode();
            seen += 1;
            if now != bytes {
                std::fs::write(&p, now).map_err(|e| format!("{}: {e}", p.display()))?;
                changed += 1;
            }
        }
    }
    println!("reencoded {changed} of {seen} tiles");
    Ok(())
}

/// The tiles of `level` in the output folder.
fn baked(dir: &Path, level: Level) -> Result<Vec<(i32, i32)>, String> {
    let d = dir.join(level.dir());
    let entries = std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let mut out = Vec::new();
    for e in entries {
        let name = e.map_err(|e| e.to_string())?.file_name();
        let name = name.to_string_lossy();
        if let Some((tx, ty)) = name.strip_suffix(".tile").and_then(|n| n.split_once('_')) {
            let parse = |s: &str| s.parse::<i32>().map_err(|e| format!("{name}: {e}"));
            out.push((parse(tx)?, parse(ty)?));
        }
    }
    out.sort();
    Ok(out)
}

/// Stretching faster than this (per year) cracks the ice.
const CRACKS: f32 = 0.01;

/// The blue ice of every baked tile of `level`: a sample is blue ice where
/// more than half its cell is in one of the map's areas. Old files go only
/// once every tile is made.
fn blues(src: &Sources, o: &mut Out, level: Level) -> Result<(), String> {
    let polys = shp::polygons(&src.need(BLUE_ICE)?)?;
    let keys = baked(&o.dir, level)?;
    if keys.is_empty() {
        return Err(format!("no {} tiles to bake the blue ice of", level.dir()));
    }
    let n = level.samples();
    let tiles = par(keys.len(), |k| {
        let Some(&(tx, ty)) = keys.get(k) else {
            return Ok(None);
        };
        let (x0, y0) = level.corner(tx, ty);
        let share = rock::cover(&polys, x0, y0, level.cell(), n, rock_lines(level));
        let mut b = Blue::none(level, tx, ty);
        for (ice, s) in b.ice.iter_mut().zip(share) {
            *ice = u8::from(s >= 128);
        }
        Ok(b.any().then_some(b))
    })?;
    clear(&o.dir, "blue", level, "blue")?;
    // Samples on the tiles' shared edges are counted once.
    let mut area = 0usize;
    for b in &tiles {
        o.put(&Blue::file(level, b.tx, b.ty), &b.encode())?;
        area += b
            .ice
            .iter()
            .enumerate()
            .filter(|(k, i)| **i != 0 && k % n != n - 1 && k / n != n - 1)
            .count();
    }
    let km2 = area as f64 * level.cell() * level.cell() / 1e6;
    println!(
        "\t{} polygons; {} tiles with blue ice; {km2:.0} km2 of it (the map's own count: 234,549 km2)",
        polys.len(),
        tiles.len()
    );
    Ok(())
}

/// Removes every `ext` file of `level` under `dir`'s folder `layer`, so a
/// bake leaves only what it writes (a tile whose ice no longer moves keeps
/// no old flow file).
fn clear(dir: &Path, layer: &str, level: Level, ext: &str) -> Result<usize, String> {
    let folder = dir.join(layer).join(level.dir());
    let mut gone = 0;
    for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == ext) {
            std::fs::remove_file(&p).map_err(|err| format!("{}: {err}", p.display()))?;
            gone += 1;
        }
    }
    Ok(gone)
}

/// The flow of every baked tile of `level`, and how much of its land moves and cracks.
fn flows(src: &Sources, o: &mut Out, level: Level) -> Result<(), String> {
    let paths = src.flow()?;
    let keys = baked(&o.dir, level)?;
    if keys.is_empty() {
        return Err(format!("no {} tiles to bake the flow of", level.dir()));
    }
    let dir = o.dir.clone();
    let tiles = par(keys.len(), |k| {
        let Some(&(tx, ty)) = keys.get(k) else {
            return Ok(None);
        };
        let (_, t) = read_tile(&dir.join(level.file(tx, ty)))?;
        let ground = flow::Ground::under(&paths, level, tx, ty)?;
        let f = ground.flow(level, tx, ty);
        // Land samples; of them, those stretching or afloat and those
        // cracking; then mostly bare rock (which doesn't flow: what reads
        // as stretch there is the velocity's noise), and of it, cracking.
        let mut counts = [0u64; 5];
        let samples = t
            .heights
            .iter()
            .zip(&t.rock)
            .zip(&f.stretch)
            .zip(&f.floating);
        for (((&h, &r), &s), &fl) in samples {
            if h != SEA {
                let cracks = rate_of(s) >= CRACKS;
                let rock = r >= 128;
                let each = [true, s != 0 || fl != 0, cracks, rock, rock && cracks];
                for (c, yes) in counts.iter_mut().zip(each) {
                    *c += u64::from(yes);
                }
            }
        }
        Ok(Some((f, counts)))
    })?;
    // Every tile is computed: only now replace the old files.
    clear(&o.dir, "flow", level, "flow")?;
    let mut all = [0u64; 5];
    let mut written = 0;
    for (f, counts) in tiles {
        for (a, c) in all.iter_mut().zip(counts) {
            *a += c;
        }
        if f.any() {
            o.put(&Flow::file(level, f.tx, f.ty), &f.encode())?;
            written += 1;
        }
    }
    let [land, moving, cracking, rock, rock_cracking] = all;
    let pct = |n: u64, of: u64| 100.0 * n as f64 / of.max(1) as f64;
    println!(
        "\t{written} of {} {} tiles move; of {land} land samples {:.1}% stretch or float, \
         {:.2}% stretch over {CRACKS} a year; of {rock} mostly rock {:.2}% (noise)",
        keys.len(),
        level.dir(),
        pct(moving, land),
        pct(cracking, land),
        pct(rock_cracking, rock),
    );
    Ok(())
}

/// Prints each level's height, rock and flow at `lat,lon` from the baked
/// tiles, and with the sources ITS_LIVE's velocity there.
fn probe(dir: &Path, src: Option<&Sources>, p: &str) -> Result<(), String> {
    let parse = |s: &str| {
        s.trim()
            .parse::<f64>()
            .map_err(|e| format!("--probe {p:?}: {e}"))
    };
    let (lat, lon) = p
        .split_once(',')
        .ok_or_else(|| format!("--probe {p:?}: LAT,LON wanted"))?;
    let (lat, lon) = (parse(lat)?, parse(lon)?);
    let (x, y) = proj::to_map(lat, lon);
    println!("{lat},{lon} (x {x:.0}, y {y:.0}):");
    for level in Level::ALL {
        let (tx, ty) = level.tile_at(x, y);
        let rel = level.file(tx, ty);
        match std::fs::read(dir.join(&rel)) {
            Ok(bytes) => {
                let t = Tile::decode(&bytes).map_err(|e| format!("{rel}: {e}"))?;
                let h = t.height(x, y).unwrap_or(f32::NAN);
                let r = t.rock(x, y).unwrap_or(f32::NAN);
                let sea = match t.sea_at(x, y) {
                    Some(true) => " (sea)",
                    _ if t.locate(x, y).and_then(|(i, j, _, _)| t.raw(i, j)) == Some(SEA) => {
                        " (by the sea)"
                    }
                    _ => "",
                };
                println!("  {rel}\theight {h:.1} m{sea}\trock {:.0}%", r * 100.0);
            }
            Err(_) => println!("  {rel}\tnot baked"),
        }
        if level == Level::Continent {
            continue;
        }
        let rel = Flow::file(level, tx, ty);
        match std::fs::read(dir.join(&rel)) {
            Ok(bytes) => {
                let f = Flow::decode(&bytes).map_err(|e| format!("{rel}: {e}"))?;
                if let Some(a) = f.at(x, y) {
                    println!(
                        "  {rel}\tstretch {:.4} a year at {:.0} degrees from east{}",
                        a.stretch,
                        a.angle.to_degrees(),
                        if a.floating { ", afloat" } else { "" }
                    );
                }
            }
            Err(_) => println!("  {rel}\tno flow"),
        }
    }
    if let Some(src) = src {
        let g = flow::Ground::over(&src.flow()?, (x, x), (y, y))?;
        match g.raw(x, y) {
            Some((vx, vy)) => println!(
                "  ITS_LIVE\t{:.1} m a year (east {vx:.1}, north {vy:.1})",
                vx.hypot(vy)
            ),
            None => println!("  ITS_LIVE\tno velocity"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rebake_leaves_no_old_flow_file_behind() -> Result<(), String> {
        // A folder beside the test program (never the system's /tmp).
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe
            .parent()
            .ok_or("no folder")?
            .join(format!("bake-test-{}", std::process::id()));
        let folder = dir.join("flow").join(Level::Coarse.dir());
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let old = folder.join("07_14.flow");
        std::fs::write(&old, b"old").map_err(|e| e.to_string())?;
        std::fs::write(folder.join("keep.txt"), b"not a flow").map_err(|e| e.to_string())?;
        // A bake that can't run (no ITS_LIVE sources) leaves the old files.
        let mut out = Out {
            dir: dir.clone(),
            data: dir.clone(),
            total: 0,
        };
        let none = Sources(dir.join("no-sources"));
        assert!(flows(&none, &mut out, Level::Coarse).is_err());
        assert!(old.exists(), "a failed bake deleted the old flow files");
        assert_eq!(clear(&dir, "flow", Level::Coarse, "flow")?, 1);
        assert!(!old.exists() && folder.join("keep.txt").exists());
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(())
    }
}
