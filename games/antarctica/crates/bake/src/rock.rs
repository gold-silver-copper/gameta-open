//! Rock outcrop polygons: read from SCAR's ArcGIS JSON pages, kept in a
//! compact file of rings, and turned into each sample's share of rock.
//!
//! The rings file (`data/sources/rock-outcrop-v7.10.rings`), all little-endian:
//! the bytes `ROCK`, a u32 polygon count, then per polygon a u32 ring count,
//! and per ring a u32 point count and its points as f32 x, f32 y (EPSG:3031
//! metres). A polygon's rings are filled by the even-odd rule, so holes are
//! simply rings inside others, whichever way they wind.

use std::path::Path;

const MAGIC: &[u8; 4] = b"ROCK";

pub type Ring = Vec<(f32, f32)>;

pub struct Polygon {
    pub rings: Vec<Ring>,
    /// x min, y min, x max, y max.
    pub bounds: [f32; 4],
}

impl Polygon {
    pub fn new(rings: Vec<Ring>) -> Polygon {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for &(x, y) in rings.iter().flatten() {
            let [x0, y0, x1, y1] = b;
            b = [x0.min(x), y0.min(y), x1.max(x), y1.max(y)];
        }
        Polygon { rings, bounds: b }
    }
}

/// The polygons in ArcGIS JSON pages (`features[].geometry.rings`).
pub fn from_arcgis(pages: &[std::path::PathBuf]) -> Result<Vec<Polygon>, String> {
    let mut out = Vec::new();
    for page in pages {
        let text = std::fs::read_to_string(page).map_err(|e| format!("{}: {e}", page.display()))?;
        let mut rest = text.as_str();
        while let Some(at) = rest.find("\"rings\"") {
            let after = rest.get(at + 7..).unwrap_or("");
            let after = after
                .trim_start()
                .strip_prefix(':')
                .ok_or_else(|| format!("{}: \"rings\" not followed by a value", page.display()))?;
            let mut p = Parser {
                s: after.as_bytes(),
                at: 0,
            };
            let rings = p.rings().map_err(|e| format!("{}: {e}", page.display()))?;
            rest = after.get(p.at..).unwrap_or("");
            out.push(Polygon::new(rings));
        }
    }
    Ok(out)
}

/// Just enough JSON for `[[[x, y], ...], ...]`.
struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn skip(&mut self) {
        while self.s.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.skip();
        let yes = self.s.get(self.at) == Some(&c);
        if yes {
            self.at += 1;
        }
        yes
    }
    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.eat(c) {
            Ok(())
        } else {
            Err(format!(
                "'{}' wanted at byte {} of the rings",
                c as char, self.at
            ))
        }
    }
    /// A comma-separated list of `item` in brackets.
    fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        self.expect(b'[')?;
        let mut v = Vec::new();
        if self.eat(b']') {
            return Ok(v);
        }
        loop {
            v.push(item(self)?);
            if self.eat(b']') {
                return Ok(v);
            }
            self.expect(b',')?;
        }
    }
    fn number(&mut self) -> Result<f64, String> {
        self.skip();
        let start = self.at;
        while self
            .s
            .get(self.at)
            .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
        {
            self.at += 1;
        }
        let t = std::str::from_utf8(self.s.get(start..self.at).unwrap_or(b"")).unwrap_or("");
        t.parse()
            .map_err(|e| format!("number {t:?} at byte {start}: {e}"))
    }
    fn rings(&mut self) -> Result<Vec<Ring>, String> {
        self.list(|p| {
            p.list(|p| {
                let xy = p.list(Parser::number)?;
                match xy.as_slice() {
                    [x, y, ..] => Ok((*x as f32, *y as f32)),
                    _ => Err(format!("a point with {} numbers", xy.len())),
                }
            })
        })
    }
}

pub fn write(polys: &[Polygon]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let n = |v: usize| (v as u32).to_le_bytes();
    out.extend_from_slice(&n(polys.len()));
    for p in polys {
        out.extend_from_slice(&n(p.rings.len()));
        for r in &p.rings {
            out.extend_from_slice(&n(r.len()));
            for &(x, y) in r {
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&y.to_le_bytes());
            }
        }
    }
    out
}

pub fn read(path: &Path) -> Result<Vec<Polygon>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse(bytes: &[u8]) -> Result<Vec<Polygon>, String> {
    if bytes.get(..4) != Some(MAGIC.as_slice()) {
        return Err("not a rings file (no ROCK at its start)".into());
    }
    let words: &[[u8; 4]] = bytes.get(4..).unwrap_or_default().as_chunks::<4>().0;
    let mut at = 0usize;
    let mut word = || -> Result<[u8; 4], String> {
        let w = words.get(at).copied().ok_or("ends early")?;
        at += 1;
        Ok(w)
    };
    // A count is believed only if the words after it could hold that many of
    // the smallest thing counted (`size` words each): nothing is made for more.
    let count = |w: [u8; 4], what: &str, size: usize, left: usize| {
        let n = u32::from_le_bytes(w) as usize;
        if n.saturating_mul(size) > left {
            Err(format!("{n} {what}: more than the file holds"))
        } else {
            Ok(n)
        }
    };
    let total = words.len();
    let polys = count(word()?, "polygons", 1, total.saturating_sub(1))?;
    let mut out = Vec::with_capacity(polys);
    let mut read = 1usize;
    for _ in 0..polys {
        let rings = count(word()?, "rings", 1, total.saturating_sub(read + 1))?;
        read += 1;
        let mut rs = Vec::with_capacity(rings);
        for _ in 0..rings {
            let points = count(word()?, "points", 2, total.saturating_sub(read + 1))?;
            read += 1 + 2 * points;
            let mut r = Vec::with_capacity(points);
            for _ in 0..points {
                let x = f32::from_le_bytes(word()?);
                let y = f32::from_le_bytes(word()?);
                r.push((x, y));
            }
            rs.push(r);
        }
        out.push(Polygon::new(rs));
    }
    if word().is_ok() {
        return Err("bytes left after the last polygon".into());
    }
    Ok(out)
}

/// The share of rock (0 to 255) of each of `n` x `n` samples `cell` metres
/// apart, the first at `x0`, `y0`, rows from the south: each sample's own
/// square cell, centred on it, covered by the polygons. Coverage is exact
/// across each of `rows` lines per cell and summed down them.
pub fn cover(polys: &[Polygon], x0: f64, y0: f64, cell: f64, n: usize, rows: usize) -> Vec<u8> {
    let (gx0, gy0) = (x0 - cell / 2.0, y0 - cell / 2.0);
    let (gx1, gy1) = (gx0 + cell * n as f64, gy0 + cell * n as f64);
    let step = cell / rows as f64;
    let lines = n * rows;
    let mut acc = vec![0.0f32; n * n];
    let mut hits: Vec<(usize, f64)> = Vec::new();
    for p in polys {
        let [bx0, by0, bx1, by1] = p.bounds.map(f64::from);
        if bx1 < gx0 || bx0 > gx1 || by1 < gy0 || by0 > gy1 {
            continue;
        }
        hits.clear();
        for r in &p.rings {
            for (k, &(ax, ay)) in r.iter().enumerate() {
                let Some(&(bx, by)) = r.get(k + 1).or(r.first()) else {
                    continue;
                };
                let (ax, ay, bx, by) = (f64::from(ax), f64::from(ay), f64::from(bx), f64::from(by));
                if ay == by {
                    continue;
                }
                let (lo, hi) = (ay.min(by), ay.max(by));
                // Lines with lo <= y < hi, y = gy0 + (s + 0.5) * step.
                let s0 = ((lo - gy0) / step - 0.5).ceil().max(0.0);
                let s1 = ((hi - gy0) / step - 0.5).ceil().min(lines as f64);
                let mut s = s0;
                while s < s1 {
                    let y = gy0 + (s + 0.5) * step;
                    hits.push((s as usize, ax + (y - ay) * (bx - ax) / (by - ay)));
                    s += 1.0;
                }
            }
        }
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let w = (1.0 / rows as f64) as f32;
        for &[(s, xa), (s2, xb)] in hits.as_chunks::<2>().0 {
            if s != s2 {
                continue; // an odd count on a line cannot happen with closed rings
            }
            let row = s / rows;
            let (ua, ub) = (
                ((xa - gx0) / cell).max(0.0),
                ((xb - gx0) / cell).min(n as f64),
            );
            if ua >= ub {
                continue;
            }
            let (ia, ib) = (ua.floor() as usize, ub.floor() as usize);
            let mut add = |i: usize, len: f64| {
                if let Some(a) = acc.get_mut(row * n + i).filter(|_| i < n) {
                    *a += len as f32 * w;
                }
            };
            if ia == ib {
                add(ia, ub - ua);
            } else {
                add(ia, (ia + 1) as f64 - ua);
                for i in ia + 1..ib {
                    add(i, 1.0);
                }
                add(ib, ub - ib as f64);
            }
        }
    }
    acc.iter()
        .map(|&a| (a.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_larger_than_the_file_are_refused_before_anything_is_made() {
        // A polygon count of four billion in an eight-byte file: refused as
        // a count the file cannot hold (not found out by running off its end
        // after reserving room for four billion polygons).
        let mut b = MAGIC.to_vec();
        b.extend_from_slice(&u32::MAX.to_le_bytes());
        let e = parse(&b).err().unwrap_or_default();
        assert!(e.contains("more than the file holds"), "{e}");
        // A ring count, then a point count, too large for what follows.
        for tail in [[1u32, u32::MAX].as_slice(), [1u32, 1, u32::MAX].as_slice()] {
            let mut b = MAGIC.to_vec();
            for w in tail {
                b.extend_from_slice(&w.to_le_bytes());
            }
            let e = parse(&b).err().unwrap_or_default();
            assert!(e.contains("more than the file holds"), "{e}");
        }
    }

    #[test]
    fn a_square_with_a_hole_covers_its_ring() {
        let square = |a: f32, b: f32| vec![(a, a), (b, a), (b, b), (a, b), (a, a)];
        // 0..100 m with a hole 40..60 m, the hole wound the same way (even-odd needs no winding).
        let polys = [Polygon::new(vec![square(0.0, 100.0), square(40.0, 60.0)])];
        // Samples every 10 m from -20 m: sample k is at -20 + 10 k.
        let r = cover(&polys, -20.0, -20.0, 10.0, 15, 4);
        let at = |x: usize, y: usize| r.get(y * 15 + x).copied().unwrap_or(1);
        assert_eq!(at(4, 4), 255, "inside");
        assert_eq!(at(7, 7), 0, "in the hole");
        assert_eq!(at(0, 0), 0, "outside");
        // Samples on an edge have half their cell on rock.
        for (x, y) in [(2, 7), (12, 7), (7, 2), (7, 12), (6, 7)] {
            let v = at(x, y);
            assert!((120..=135).contains(&v), "edge {x},{y}: {v}");
        }
        // Coverage is no more than full where polygons overlap.
        let twice = [
            Polygon::new(vec![square(0.0, 100.0)]),
            Polygon::new(vec![square(0.0, 100.0)]),
        ];
        assert_eq!(cover(&twice, 50.0, 50.0, 10.0, 1, 4), vec![255]);
    }

    #[test]
    fn rings_read_back_as_written() -> Result<(), String> {
        let polys = vec![
            Polygon::new(vec![vec![(1.5, -2.0), (3.0, 4.25), (0.0, 0.0)]]),
            Polygon::new(vec![vec![(10.0, 10.0)], vec![]]),
        ];
        let bytes = write(&polys);
        let back = parse(&bytes)?;
        let rings = |ps: &[Polygon]| ps.iter().map(|p| p.rings.clone()).collect::<Vec<_>>();
        assert_eq!(rings(&back), rings(&polys));
        assert!(parse(bytes.get(..bytes.len() - 1).unwrap_or(&[])).is_err());
        Ok(())
    }
}
