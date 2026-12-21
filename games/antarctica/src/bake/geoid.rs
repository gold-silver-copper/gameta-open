//! The EGM96 geoid: how far sea level stands above the WGS 84 ellipsoid.

use std::path::Path;

use crate::bake::geotiff::Raster;

/// A whole-world latitude and longitude grid of geoid undulations, metres.
pub struct Geoid(Raster);

/// What starts the file [`Geoid::south_of`] writes.
const MAGIC: &[u8; 4] = b"GEOI";

impl Geoid {
    /// NGA's grid as a GeoTIFF (`us_nga_egm96_15.tif`).
    pub fn open(path: &Path) -> Result<Geoid, String> {
        Geoid::of(Raster::open(path)?).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn of(r: Raster) -> Result<Geoid, String> {
        if r.dx <= 0.0 || 360.0 / r.dx - (r.width as f64) > 1e-6 {
            return Err(format!(
                "not a whole-world grid ({} columns of {} degrees)",
                r.width, r.dx
            ));
        }
        Ok(Geoid(r))
    }

    /// The grid's rows from latitude `lat` south (and one more), as
    /// [`Geoid::decode`] reads them: the part Antarctica needs, small
    /// enough to commit (the game bakes the 32 m tiles it fetches with it).
    pub fn south_of(&self, lat: f64) -> Vec<u8> {
        let g = &self.0;
        let first = (g.uv(0.0, lat).1.floor().max(0.0) as usize).min(g.height);
        let data = g.data.get(first * g.width..).unwrap_or_default();
        let mut out = Vec::with_capacity(44 + data.len() * 4);
        out.extend_from_slice(MAGIC);
        for v in [g.width, g.height - first] {
            out.extend_from_slice(&(v as u32).to_le_bytes());
        }
        for v in [g.x0, g.y0 + first as f64 * g.dy, g.dx, g.dy] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in data {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// The grid [`Geoid::south_of`] wrote.
    pub fn decode(bytes: &[u8]) -> Result<Geoid, String> {
        let (head, data) = bytes
            .split_at_checked(4 + 8 + 32)
            .ok_or("a geoid file too short for its header")?;
        if head.get(..4) != Some(MAGIC) {
            return Err("not a geoid file".into());
        }
        let u = |k: usize| -> Result<usize, String> {
            let b = head
                .get(k..k + 4)
                .and_then(|b| b.try_into().ok())
                .ok_or("header")?;
            Ok(u32::from_le_bytes(b) as usize)
        };
        let f = |k: usize| -> Result<f64, String> {
            let b = head
                .get(k..k + 8)
                .and_then(|b| b.try_into().ok())
                .ok_or("header")?;
            Ok(f64::from_le_bytes(b))
        };
        let (width, height) = (u(4)?, u(8)?);
        let data: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        if data.len() != width * height {
            return Err(format!("{} values for {width} x {height}", data.len()));
        }
        Geoid::of(Raster {
            width,
            height,
            x0: f(12)?,
            y0: f(20)?,
            dx: f(28)?,
            dy: f(36)?,
            data,
            nodata: None,
        })
    }

    /// The undulation N at `lat`, `lon` (degrees), bilinear, wrapping in longitude.
    pub fn n(&self, lat: f64, lon: f64) -> Option<f32> {
        let g = &self.0;
        let (u, v) = g.uv(lon, lat);
        let w = g.width as i64;
        let (c, r) = (u.floor(), v.floor().clamp(0.0, g.height as f64 - 2.0));
        let (fu, fv) = (u - c, (v - r).clamp(0.0, 1.0));
        let c0 = (c as i64).rem_euclid(w);
        let c1 = (c0 + 1).rem_euclid(w);
        let r = r as i64;
        let f = |c, r| g.get(c, r).map(f64::from);
        let top = f(c0, r)? * (1.0 - fu) + f(c1, r)? * fu;
        let bottom = f(c0, r + 1)? * (1.0 - fu) + f(c1, r + 1)? * fu;
        Some((top * (1.0 - fv) + bottom * fv) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real grid, if fetched: ANTARCTICA_SOURCES names the folder fetch.sh filled.
    #[test]
    #[ignore = "needs the EGM96 grid: ANTARCTICA_SOURCES=DIR cargo test -- --ignored"]
    fn the_geoid_is_where_it_is_known_to_be() -> Result<(), String> {
        let dir =
            std::env::var("ANTARCTICA_SOURCES").map_err(|e| format!("ANTARCTICA_SOURCES: {e}"))?;
        let g = Geoid::open(&Path::new(&dir).join("geoid/us_nga_egm96_15.tif"))?;
        let at = |lat, lon| g.n(lat, lon).ok_or(format!("no N at {lat} {lon}"));
        // NGA's EGM96 tables: +17.16 m at 0 N 0 E, -29.53 m at the South Pole.
        let n = at(0.0, 0.0)?;
        assert!((n - 17.16).abs() < 0.1, "0N 0E: {n}");
        let n = at(-90.0, 0.0)?;
        assert!((n + 29.53).abs() < 0.1, "South Pole: {n}");
        // Across the date line the grid wraps.
        let (a, b) = (at(-77.0, 179.99)?, at(-77.0, -179.99)?);
        assert!((a - b).abs() < 0.05, "{a} {b}");
        Ok(())
    }

    #[test]
    fn the_southern_part_reads_back_the_same_south_of_where_it_was_cut() -> Result<(), String> {
        // A made-up whole-world grid of 30 degrees, rows from 90 N.
        let (w, h) = (12, 7);
        let g = Geoid::of(Raster {
            width: w,
            height: h,
            x0: 0.0,
            y0: 90.0,
            dx: 30.0,
            dy: -30.0,
            data: (0..w * h).map(|k| k as f32 * 0.5).collect(),
            nodata: None,
        })?;
        let south = Geoid::decode(&g.south_of(-50.0))?;
        assert_eq!(south.0.height, 3, "-30, -60 and -90");
        for lat in [-55.0, -60.0, -75.0, -89.0, -90.0] {
            for lon in [-179.0, -45.0, 0.0, 100.0, 179.9] {
                assert_eq!(south.n(lat, lon), g.n(lat, lon), "{lat} {lon}");
            }
        }
        assert!(Geoid::decode(b"GEOI").is_err() && Geoid::decode(&[0; 60]).is_err());
        Ok(())
    }
}
