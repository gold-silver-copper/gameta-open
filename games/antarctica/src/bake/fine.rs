//! One REMA 32 m tile made into the game's Fine tile, and the edges two such
//! tiles share: what the bake program does for a list of tiles and the game
//! does for each tile it fetches.

use crate::tiles::{Level, Tile, proj, quantise};

use crate::bake::geoid::Geoid;
use crate::bake::geotiff::Raster;
use crate::bake::rock::{self, Polygon};

/// Lines across each 32 m cell along which rock cover is measured (8 m apart).
pub const ROCK_LINES: usize = 4;

/// How near the geoid a filled mosaic's pixel is when it is open sea:
/// REMA v2.0's filled mosaics set the ocean to the EGM96 geoid, which this
/// grid's bilinear undulation matches to within 0.3 m (1 km mosaic: 30.6 M
/// pixels with data, 18.1 M within 0.3 m of the geoid, 17 k from 0.3 to 1 m,
/// the rest, the land and ice, further).
const OCEAN_FILL: f32 = 0.5;

/// The game's Fine tile for REMA's 32 m tile `name` (row_column): REMA row
/// r, column c is the game's tile c + 1, r + 1.
pub fn key_of(name: &str) -> Result<(i32, i32), String> {
    let (r, c) = name
        .split_once('_')
        .ok_or_else(|| format!("tile {name:?}: not row_column"))?;
    let parse = |s: &str| s.parse::<i32>().map_err(|e| format!("tile {name:?}: {e}"));
    Ok((parse(c)? + 1, parse(r)? + 1))
}

/// REMA's name (row_column) for the game's Fine tile `tx`, `ty`.
pub fn name_of(tx: i32, ty: i32) -> String {
    format!("{:02}_{:02}", ty - 1, tx - 1)
}

/// A REMA raster (heights above the WGS 84 ellipsoid) made heights above the
/// geoid, the ocean (no data, or the geoid itself) no data, on `threads`.
pub fn above_sea(mut r: Raster, geoid: &Geoid, threads: usize) -> Result<Raster, String> {
    let (w, x0, y0, dx, dy, nodata) = (r.width, r.x0, r.y0, r.dx, r.dy, r.nodata);
    let rows = r.height.div_ceil(threads.max(1)).max(1);
    let fails = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for (k, part) in r.data.chunks_mut(rows * w.max(1)).enumerate() {
            let fails = &fails;
            s.spawn(move || {
                for (p, v) in part.iter_mut().enumerate() {
                    if !v.is_finite() || Some(*v) == nodata {
                        *v = f32::NAN;
                        continue;
                    }
                    let (c, row) = (p % w, k * rows + p / w);
                    let (lat, lon) = proj::to_geo(x0 + c as f64 * dx, y0 + row as f64 * dy);
                    match geoid.n(lat, lon) {
                        Some(n) if (*v - n).abs() < OCEAN_FILL => *v = f32::NAN,
                        Some(n) => *v -= n,
                        None => {
                            fails.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    match fails.into_inner() {
        0 => Ok(r),
        k => Err(format!("{k} pixels with no geoid")),
    }
}

/// How far past its tile's square a REMA 32 m DEM may reach, metres: REMA's
/// tiles carry a border of 3 pixels (3,131 pixels from 96 m outside).
const BORDER: f64 = 4.0 * 32.0;

/// Whether `r` can be REMA's 32 m DEM of Fine tile `key`: pixels of 32 m,
/// north up, lying within the tile and its [`BORDER`]. Said otherwise (a
/// download is checked before it is baked).
pub fn placed(r: &Raster, key: (i32, i32)) -> Result<(), String> {
    let level = Level::Fine;
    let cell = level.cell();
    if (r.dx - cell).abs() > 0.01 || (r.dy + cell).abs() > 0.01 {
        return Err(format!("pixels of {} x {} m, not {cell} m", r.dx, -r.dy));
    }
    let (x0, y0) = level.corner(key.0, key.1);
    let span = level.span();
    // The pixels' outer edges (a centre is half a pixel in).
    let (left, top) = (r.x0 - cell / 2.0, r.y0 + cell / 2.0);
    let (right, bottom) = (left + r.width as f64 * cell, top - r.height as f64 * cell);
    let inside = left >= x0 - BORDER
        && right <= x0 + span + BORDER
        && bottom >= y0 - BORDER
        && top <= y0 + span + BORDER;
    if !inside {
        return Err(format!(
            "pixels from {left}, {bottom} to {right}, {top}: not within tile {key:?} ({x0}, {y0} to {}, {})",
            x0 + span,
            y0 + span
        ));
    }
    Ok(())
}

/// What baking one tile came to.
pub struct Baked {
    pub tile: Tile,
    /// Samples in a void of the 32 m data, taken from 500 m.
    pub filled: usize,
    /// Samples on the east or north edge with no 32 m raster for them
    /// (from 500 m until [`stitch`] gives them the tile beyond's).
    pub edge: usize,
}

/// Fine tile `tx`, `ty` from the 32 m rasters (`raster` of a tile key; above
/// sea level, [`above_sea`]), voids and edges with no raster from the 500 m
/// data `coarse` (its height at a point, `None` at sea), and the rock from
/// `polys`. A sample on the east or north edge belongs to the tile there:
/// it is read from that tile's raster where `raster` has it.
pub fn bake<'r>(
    (tx, ty): (i32, i32),
    raster: impl Fn((i32, i32)) -> Option<&'r Raster>,
    coarse: impl Fn(f64, f64) -> Option<u16>,
    polys: &[Polygon],
) -> Baked {
    let level = Level::Fine;
    let n = level.samples();
    let cells = level.cells() as usize;
    let mut t = Tile::sea(level, tx, ty);
    let corner = t.corner();
    let (mut filled, mut edge) = (0usize, 0usize);
    for (s, q) in t.heights.iter_mut().enumerate() {
        let (i, j) = (s % n, s / n);
        let (x, y) = (
            corner.0 + i as f64 * level.cell(),
            corner.1 + j as f64 * level.cell(),
        );
        let owner = (tx + i32::from(i == cells), ty + i32::from(j == cells));
        let h = match raster(owner) {
            Some(r) => r.at(x, y).map(quantise).or_else(|| {
                // A void in the 32 m tile: the level below, where it has land.
                let c = coarse(x, y);
                filled += usize::from(c.is_some());
                c
            }),
            None => {
                edge += 1;
                coarse(x, y)
            }
        };
        if let Some(h) = h {
            *q = h;
        }
    }
    t.rock = rock::cover(polys, corner.0, corner.1, level.cell(), n, ROCK_LINES);
    Baked {
        tile: t,
        filled,
        edge,
    }
}

/// Gives `t` the samples on its east and north edges from the tiles there
/// (whose own they are). Whether anything changed.
pub fn stitch(t: &mut Tile, east: Option<&Tile>, north: Option<&Tile>) -> bool {
    let (n, cells) = (t.level.samples(), t.level.cells() as usize);
    let before = t.heights.clone();
    if let Some(east) = east {
        for j in 0..n {
            if let (Some(q), Some(h)) = (east.raw(0, j), t.heights.get_mut(j * n + cells)) {
                *h = q;
            }
        }
    }
    if let Some(north) = north {
        for i in 0..n {
            if let (Some(q), Some(h)) = (north.raw(i, 0), t.heights.get_mut(cells * n + i)) {
                *h = q;
            }
        }
    }
    t.heights != before
}

/// Gives `t` the samples on its west and south edges from the tiles there,
/// their east and north edges: for a neighbour that cannot be [`stitch`]ed
/// (one of the repository's), so the two meet all the same. Whether
/// anything changed.
pub fn meet(t: &mut Tile, west: Option<&Tile>, south: Option<&Tile>) -> bool {
    let (n, cells) = (t.level.samples(), t.level.cells() as usize);
    let before = t.heights.clone();
    if let Some(west) = west {
        for j in 0..n {
            if let (Some(q), Some(h)) = (west.raw(cells, j), t.heights.get_mut(j * n)) {
                *h = q;
            }
        }
    }
    if let Some(south) = south {
        for i in 0..n {
            if let (Some(q), Some(h)) = (south.raw(i, cells), t.heights.get_mut(i)) {
                *h = q;
            }
        }
    }
    t.heights != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rema_names_and_the_games_tiles_are_one_another() -> Result<(), String> {
        assert_eq!(key_of("32_20")?, (21, 33));
        assert_eq!(name_of(21, 33), "32_20");
        assert_eq!(name_of(7, 43), "42_06");
        assert!(key_of("3220").is_err() && key_of("a_b").is_err());
        Ok(())
    }

    #[test]
    fn a_stitched_edge_is_the_tile_beyonds_own() {
        let level = Level::Fine;
        let (n, cells) = (level.samples(), level.cells() as usize);
        let mut west = Tile::sea(level, 5, 5);
        let mut east = Tile::sea(level, 6, 5);
        for (s, h) in east.heights.iter_mut().enumerate() {
            *h = 1000 + (s / n) as u16;
        }
        assert!(stitch(&mut west, Some(&east), None));
        for j in 0..n {
            assert_eq!(west.raw(cells, j), east.raw(0, j), "row {j}");
        }
        assert!(
            !stitch(&mut west, Some(&east), None),
            "a second stitch changes nothing"
        );
    }

    #[test]
    fn a_dem_is_taken_only_with_32_m_pixels_within_its_tile() {
        let (x0, y0) = Level::Fine.corner(21, 33);
        let dem = |x: f64, y: f64, d: f64, n: usize| Raster {
            width: n,
            height: n,
            x0: x + d / 2.0,
            y0: y - d / 2.0,
            dx: d,
            dy: -d,
            data: Vec::new(),
            nodata: None,
        };
        // REMA's own (39_46 as downloaded: 3,131 pixels from 96 m outside
        // the tile's top-left corner), and its square alone.
        assert!(placed(&dem(x0 - 96.0, y0 + 100_096.0, 32.0, 3131), (21, 33)).is_ok());
        assert!(placed(&dem(x0, y0 + 100_000.0, 32.0, 3125), (21, 33)).is_ok());
        assert!(placed(&dem(x0 - 200.0, y0 + 100_200.0, 32.0, 3138), (21, 33)).is_err());
        assert!(placed(&dem(x0, y0 + 2048.0, 32.0, 64), (21, 33)).is_ok());
        assert!(placed(&dem(x0, y0 + 100_000.0, 32.0, 3125), (22, 33)).is_err());
        assert!(placed(&dem(x0, y0 + 100_000.0, 31.0, 3125), (21, 33)).is_err());
        assert!(placed(&dem(x0, y0 + 100_000.0, 32.0, 3200), (21, 33)).is_err());
    }
}
