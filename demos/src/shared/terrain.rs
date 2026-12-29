//! Terrain from map tiles: Terrarium heights and the Sentinel-2 mosaic over
//! them, as one square or as the whole world.

use engine::assets::{Pyramid, SENTINEL2, TERRARIUM};
use std::sync::Arc;

/// Web Mercator's sphere (m), for tile ground sizes.
const MERC_R: f64 = 6_378_137.0;

/// Heights and depths (m) of the whole world, `w` x `h`, rows north first, from
/// Terrarium tiles at `zoom` reprojected from Web Mercator (beyond +-85 deg clamped).
pub fn world(zoom: u32, w: usize, h: usize) -> Result<Vec<f32>, String> {
    let n = 1 << zoom;
    let side = 256 * n as usize;
    let merc = engine::assets::elevation(zoom, 0, 0, n, n)?;
    let px: Vec<f32> = (0..w)
        .map(|c| {
            engine::data::merc_x(-180.0 + (c as f32 + 0.5) * 360.0 / w as f32, zoom) * 256.0 - 0.5
        })
        .collect();
    Ok((0..h)
        .flat_map(|r| {
            let py =
                engine::data::merc_y(90.0 - (r as f32 + 0.5) * 180.0 / h as f32, zoom) * 256.0 - 0.5;
            let merc = &merc;
            px.iter()
                .map(move |&x| engine::data::bilinear(merc, side, side, x, py))
        })
        .collect())
}

/// A longitude (degrees) in -180..180.
pub fn wrap180(d: f64) -> f64 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// A square of terrain: heights (m, rows north first), its drape, its
/// ground size (m, east and north) and its centre (lat, lon).
pub struct Region {
    pub heights: Vec<f32>,
    pub size: [u32; 2],
    pub drape: Option<(Vec<u8>, [u32; 2])>,
    pub extent_m: [f32; 2],
    pub centre: (f64, f64),
    /// Its west and north edges in Web Mercator (0..1 over the world), and
    /// its span there.
    pub merc: [f64; 3],
}

const DRAPE_MAX: usize = 4096;

pub fn tile_x(lon: f64, n: f64) -> f64 {
    (lon + 180.0) / 360.0 * n
}

pub fn tile_y(lat: f64, n: f64) -> f64 {
    let l = lat.clamp(-85.051_128, 85.051_128).to_radians();
    (1.0 - (std::f64::consts::FRAC_PI_4 + l * 0.5).tan().ln() / std::f64::consts::PI) * 0.5 * n
}

pub fn tile_lat(y: f64, n: f64) -> f64 {
    (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees()
}

/// Tiles x0..x0+nx (wrapping round the antimeridian), y0..y0+ny at `z`,
/// row by row.
fn tiles<T: Send + Sync + 'static>(
    p: &'static Pyramid<T>,
    z: u32,
    x0: u32,
    y0: u32,
    nx: u32,
    ny: u32,
) -> Result<Vec<Arc<T>>, String> {
    let n = 1u32 << z;
    let first = nx.min(n - x0);
    let a = p.tiles(z, x0, y0, first, ny)?;
    if first == nx {
        return Ok(a);
    }
    let b = p.tiles(z, 0, y0, nx - first, ny)?;
    Ok(a.chunks(first as usize)
        .zip(b.chunks((nx - first) as usize))
        .flat_map(|(ra, rb)| ra.iter().chain(rb).cloned())
        .collect())
}

/// Tiles of `px`-sample pixels (`ch` samples each) as one mosaic, nx tiles wide.
fn stitch<T: Copy + Default>(tiles: &[&[T]], nx: usize, ny: usize, ch: usize) -> Vec<T> {
    let row = 256 * ch;
    let w = nx * row;
    let mut out = vec![T::default(); w * ny * 256];
    for (i, tile) in tiles.iter().enumerate() {
        let (tx, ty) = (i % nx, i / nx);
        for (y, line) in tile.chunks(row).take(256).enumerate() {
            let start = (ty * 256 + y) * w + tx * row;
            if let Some(dst) = out.get_mut(start..start + line.len()) {
                dst.copy_from_slice(line);
            }
        }
    }
    out
}

/// A square of terrain centred at (lat, lon): `tiles` x `tiles` Terrarium tiles at `zoom` (a mosaic, rows north first, metres), its ground size in metres (east, north; at the centre's latitude), and if `drape_zoom` is given the Sentinel-2 cloudless mosaic over exactly the same area (RGBA sRGB, rows north first, tiles at drape_zoom stitched and cropped/resampled to the same bounds; at most 4096 px a side).
///
/// The mosaic is aligned to the tile grid, so its centre (`centre`, lat
/// and lon) is the tile corner or centre nearest (lat, lon).
pub fn region(
    lat: f64,
    lon: f64,
    zoom: u32,
    tiles: u32,
    drape_zoom: Option<u32>,
) -> Result<Region, String> {
    if zoom > TERRARIUM.max_zoom || tiles == 0 || tiles > 1 << zoom {
        return Err(format!("region: {tiles} tiles at zoom {zoom} do not fit"));
    }
    let n = 1u32 << zoom;
    let nf = f64::from(n);
    let x0 =
        ((tile_x(lon, nf) - f64::from(tiles) * 0.5).round() as i64).rem_euclid(i64::from(n)) as u32;
    let y0 = ((tile_y(lat, nf) - f64::from(tiles) * 0.5).round().max(0.0) as u32).min(n - tiles);
    let t = self::tiles(&TERRARIUM, zoom, x0, y0, tiles, tiles)?;
    let slices: Vec<&[f32]> = t.iter().map(|v| v.as_slice()).collect();
    let heights = stitch(&slices, tiles as usize, tiles as usize, 1);
    let side = tiles * 256;
    let (cx, cy) = (
        f64::from(x0) + f64::from(tiles) * 0.5,
        f64::from(y0) + f64::from(tiles) * 0.5,
    );
    let centre = (tile_lat(cy, nf), wrap180(cx / nf * 360.0 - 180.0));
    let ground =
        f64::from(tiles) * 2.0 * std::f64::consts::PI * MERC_R * centre.0.to_radians().cos() / nf;
    let drape = match drape_zoom {
        Some(dz) => Some(drape(dz, zoom, x0, y0, tiles)?),
        None => None,
    };
    Ok(Region {
        heights,
        size: [side, side],
        drape,
        extent_m: [ground as f32, ground as f32],
        centre,
        merc: [
            f64::from(x0) / nf,
            f64::from(y0) / nf,
            f64::from(tiles) / nf,
        ],
    })
}

/// The Sentinel-2 mosaic over tiles x0..x0+tiles, y0..y0+tiles at `zoom`,
/// from tiles at `dz`.
fn drape(dz: u32, zoom: u32, x0: u32, y0: u32, tiles: u32) -> Result<(Vec<u8>, [u32; 2]), String> {
    if dz > SENTINEL2.max_zoom {
        return Err(format!("region: Sentinel-2 has no zoom {dz}"));
    }
    let s = 2f64.powi(dz as i32 - zoom as i32);
    let (bx, by, span) = (f64::from(x0) * s, f64::from(y0) * s, f64::from(tiles) * s);
    let (tx0, ty0) = (bx.floor() as u32, by.floor() as u32);
    let ntx = ((bx + span).ceil() as u32 - tx0).max(1);
    let nty = ((by + span).ceil() as u32 - ty0).max(1);
    let imgs = self::tiles(&SENTINEL2, dz, tx0, ty0, ntx, nty)?;
    let slices: Vec<&[u8]> = imgs.iter().map(|i| i.pixels.as_slice()).collect();
    let src = stitch(&slices, ntx as usize, nty as usize, 4);
    let (sw, sh) = (ntx as usize * 256, nty as usize * 256);
    let out = ((span * 256.0).round() as usize).clamp(1, DRAPE_MAX);
    let ox = (bx - f64::from(tx0)) * 256.0;
    let oy = (by - f64::from(ty0)) * 256.0;
    Ok((
        resample_rgba(&src, sw, sh, [ox, oy], span * 256.0, out),
        [out as u32, out as u32],
    ))
}

/// The square [ox, ox+span) x [oy, oy+span) of an RGBA image (pixels)
/// resampled to out x out: a box filter when shrinking, bilinear otherwise.
fn resample_rgba(src: &[u8], sw: usize, sh: usize, o: [f64; 2], span: f64, out: usize) -> Vec<u8> {
    let f = span / out as f64;
    let px = |x: usize, y: usize, ch: usize| {
        f64::from(
            src.get((y.min(sh - 1) * sw + x.min(sw - 1)) * 4 + ch)
                .copied()
                .unwrap_or(0),
        )
    };
    let mut dst = vec![255u8; out * out * 4];
    for (j, line) in dst.chunks_mut(out * 4).enumerate() {
        let y0 = o[1] + j as f64 * f;
        for (i, p) in line.chunks_mut(4).enumerate() {
            let x0 = o[0] + i as f64 * f;
            for (ch, v) in p.iter_mut().enumerate().take(3) {
                let value = if f > 1.0 + 1e-9 {
                    let (xa, xb) = (
                        x0.floor() as usize,
                        ((x0 + f).ceil() as usize).max(x0.floor() as usize + 1),
                    );
                    let (ya, yb) = (
                        y0.floor() as usize,
                        ((y0 + f).ceil() as usize).max(y0.floor() as usize + 1),
                    );
                    let sum: f64 = (ya..yb)
                        .flat_map(|y| (xa..xb).map(move |x| (x, y)))
                        .map(|(x, y)| px(x, y, ch))
                        .sum();
                    sum / ((xb - xa) * (yb - ya)) as f64
                } else {
                    let (x, y) = ((x0 + f * 0.5 - 0.5).max(0.0), (y0 + f * 0.5 - 0.5).max(0.0));
                    let (xi, yi) = (x.floor() as usize, y.floor() as usize);
                    let (fx, fy) = (x - x.floor(), y - y.floor());
                    let a = px(xi, yi, ch) * (1.0 - fx) + px(xi + 1, yi, ch) * fx;
                    let b = px(xi, yi + 1, ch) * (1.0 - fx) + px(xi + 1, yi + 1, ch) * fx;
                    a * (1.0 - fy) + b * fy
                };
                *v = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn rgba_resample_crops_exactly_and_shrinks_by_box() {
        let (sw, sh) = (8, 8);
        let src: Vec<u8> = (0..sw * sh).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        let crop = resample_rgba(&src, sw, sh, [2.0, 3.0], 4.0, 4);
        assert_eq!(crop[0], (3 * sw + 2) as u8);
        assert_eq!(crop[(3 * 4 + 3) * 4], (6 * sw + 5) as u8);
        let half = resample_rgba(&src, sw, sh, [0.0, 0.0], 8.0, 4);
        assert_eq!(half[0], ((1 + 8 + 9) as f64 / 4.0).round() as u8);
    }
}
