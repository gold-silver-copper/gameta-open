//! Polygons from an ESRI shapefile (`.shp`, polygon shapes with or without
//! z and m, whose z and m are left), as the rock's [`Polygon`]s: the blue
//! ice areas' map (Hui and Scambos), in EPSG:3031 metres.

use antarctica::bake::rock::Polygon;
use std::path::Path;

/// Every polygon in the shapefile at `path`.
pub fn polygons(path: &Path) -> Result<Vec<Polygon>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn int(bytes: &[u8], at: usize, big: bool) -> Result<i32, String> {
    let w: [u8; 4] = bytes
        .get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .ok_or("ends inside a number")?;
    Ok(if big {
        i32::from_be_bytes(w)
    } else {
        i32::from_le_bytes(w)
    })
}

fn count(bytes: &[u8], at: usize, big: bool) -> Result<usize, String> {
    usize::try_from(int(bytes, at, big)?).map_err(|_| format!("a negative count at {at}"))
}

fn float(bytes: &[u8], at: usize) -> Result<f64, String> {
    let w: [u8; 8] = bytes
        .get(at..at + 8)
        .and_then(|s| s.try_into().ok())
        .ok_or("ends inside a point")?;
    Ok(f64::from_le_bytes(w))
}

fn parse(bytes: &[u8]) -> Result<Vec<Polygon>, String> {
    if int(bytes, 0, true)? != 9994 {
        return Err("not a shapefile (no file code 9994)".into());
    }
    let mut out = Vec::new();
    let mut at = 100;
    while at + 8 <= bytes.len() {
        let len = count(bytes, at + 4, true)? * 2;
        let rec = bytes
            .get(at + 8..at + 8 + len)
            .ok_or("a record runs past the end")?;
        at += 8 + len;
        match int(rec, 0, false)? {
            0 => continue,
            5 | 15 | 25 => {}
            t => return Err(format!("shape type {t}, not a polygon")),
        }
        let (parts, points) = (count(rec, 36, false)?, count(rec, 40, false)?);
        let starts: Vec<usize> = (0..parts)
            .map(|k| count(rec, 44 + 4 * k, false))
            .collect::<Result<_, _>>()?;
        let first = 44 + 4 * parts;
        let point = |k: usize| -> Result<(f32, f32), String> {
            Ok((
                float(rec, first + 16 * k)? as f32,
                float(rec, first + 16 * k + 8)? as f32,
            ))
        };
        let mut rings = Vec::with_capacity(parts);
        for (i, &s) in starts.iter().enumerate() {
            let e = starts.get(i + 1).copied().unwrap_or(points);
            if s > e || e > points {
                return Err(format!("a ring from point {s} to {e} of {points}"));
            }
            rings.push((s..e).map(point).collect::<Result<Vec<_>, _>>()?);
        }
        out.push(Polygon::new(rings));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shapefile of one polygon: a 4 km square with a 2 km hole in its middle.
    fn square_with_hole() -> Vec<u8> {
        let ring = |c: f64, h: f64| {
            vec![
                (c - h, c - h),
                (c - h, c + h),
                (c + h, c + h),
                (c + h, c - h),
                (c - h, c - h),
            ]
        };
        let rings = [ring(10_000.0, 2000.0), ring(10_000.0, 1000.0)];
        let mut rec = Vec::new();
        rec.extend_from_slice(&5i32.to_le_bytes());
        for b in [8000.0f64, 8000.0, 12_000.0, 12_000.0] {
            rec.extend_from_slice(&b.to_le_bytes());
        }
        rec.extend_from_slice(&2i32.to_le_bytes());
        rec.extend_from_slice(&10i32.to_le_bytes());
        rec.extend_from_slice(&0i32.to_le_bytes());
        rec.extend_from_slice(&5i32.to_le_bytes());
        for (x, y) in rings.iter().flatten() {
            rec.extend_from_slice(&x.to_le_bytes());
            rec.extend_from_slice(&y.to_le_bytes());
        }
        let mut f = 9994i32.to_be_bytes().to_vec();
        f.resize(100, 0);
        f.extend_from_slice(&1i32.to_be_bytes());
        f.extend_from_slice(&((rec.len() / 2) as i32).to_be_bytes());
        f.extend_from_slice(&rec);
        f
    }

    #[test]
    fn a_polygon_with_a_hole_reads_and_covers_as_drawn() -> Result<(), String> {
        let polys = parse(&square_with_hole())?;
        assert_eq!(polys.len(), 1);
        assert_eq!(polys.first().map(|p| p.rings.len()), Some(2));
        // 500 m samples from 7,000 m: inside the square, in its hole, outside.
        let share = antarctica::bake::rock::cover(&polys, 7000.0, 7000.0, 500.0, 13, 16);
        let at = |x: f64, y: f64| {
            let (i, j) = (
                ((x - 7000.0) / 500.0) as usize,
                ((y - 7000.0) / 500.0) as usize,
            );
            share.get(j * 13 + i).copied().unwrap_or(0)
        };
        assert_eq!(at(8500.0, 8500.0), 255);
        assert_eq!(at(10_000.0, 10_000.0), 0);
        assert_eq!(at(7000.0, 7000.0), 0);
        assert!(parse(b"not a shapefile at all, not one bit of it, no").is_err());
        Ok(())
    }
}
