//! Plane geometry for the city builder: polygon area, ear clipping with
//! holes, joining multipolygon members into rings, and an even-odd
//! scanline rasterizer for the ground mask.

pub type P = (f64, f64);

pub fn area2(p: &[P]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| match (p.get(i), p.get((i + 1) % n)) {
            (Some(a), Some(b)) => a.0 * b.1 - b.0 * a.1,
            _ => 0.0,
        })
        .sum()
}

fn cross(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn inside_tri(p: P, a: P, b: P, c: P) -> bool {
    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
}

pub fn point_in_ring(p: P, ring: &[P]) -> bool {
    let n = ring.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        if let (Some(a), Some(b)) = (ring.get(i), ring.get(j))
            && (a.1 > p.1) != (b.1 > p.1)
            && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Joins open member ways (multipolygon relations) into closed rings by
/// their shared end points. Rings that cannot be closed are dropped.
pub fn join_rings(parts: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let near = |a: P, b: P| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    let closed =
        |r: &Vec<P>| r.len() >= 4 && r.first().zip(r.last()).is_some_and(|(a, b)| near(*a, *b));
    let mut open: Vec<Vec<P>> = Vec::new();
    let mut done = Vec::new();
    for p in parts {
        if closed(&p) {
            done.push(p);
        } else if p.len() >= 2 {
            open.push(p);
        }
    }
    while let Some(mut cur) = open.pop() {
        while !closed(&cur) {
            let (Some(&first), Some(&last)) = (cur.first(), cur.last()) else {
                break;
            };
            let found = open.iter().position(|o| {
                let (Some(&of), Some(&ol)) = (o.first(), o.last()) else {
                    return false;
                };
                near(last, of) || near(last, ol) || near(first, ol) || near(first, of)
            });
            let Some(i) = found else { break };
            let o = open.swap_remove(i);
            let (Some(&of), Some(&ol)) = (o.first(), o.last()) else {
                break;
            };
            if near(last, of) {
                cur.extend(o.into_iter().skip(1));
            } else if near(last, ol) {
                cur.extend(o.into_iter().rev().skip(1));
            } else if near(first, ol) {
                let mut o = o;
                o.extend(cur.into_iter().skip(1));
                cur = o;
            } else {
                let mut o: Vec<P> = o.into_iter().rev().collect();
                o.extend(cur.into_iter().skip(1));
                cur = o;
            }
        }
        if closed(&cur) {
            done.push(cur);
        }
    }
    done
}

/// Ring without the repeated closing point.
pub fn open_ring(mut r: Vec<P>) -> Vec<P> {
    if r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    r
}

/// Ear clipping of a counter-clockwise ring; falls back to a fan when the
/// ring is not simple. Indices into `p`.
pub fn triangulate(p: &[P]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut tris = Vec::with_capacity(p.len());
    let at = |i: usize| p.get(i).copied().unwrap_or((0.0, 0.0));
    let mut start = 0;
    let mut stalls = 0;
    while idx.len() > 3 && stalls < idx.len() {
        let n = idx.len();
        let i = start % n;
        let (ia, ib, ic) = (
            idx.get((i + n - 1) % n).copied().unwrap_or(0),
            idx.get(i).copied().unwrap_or(0),
            idx.get((i + 1) % n).copied().unwrap_or(0),
        );
        let (a, b, c) = (at(ia), at(ib), at(ic));
        let convex = cross(a, b, c) > 1e-9;
        let blocked = convex
            && idx.iter().any(|&j| {
                j != ia && j != ib && j != ic && {
                    let q = at(j);
                    // Bridge duplicates sit exactly on a corner: not blocking.
                    q != a && q != b && q != c && inside_tri(q, a, b, c)
                }
            });
        if convex && !blocked {
            tris.push([ia, ib, ic]);
            idx.remove(i);
            stalls = 0;
            start = i.saturating_sub(1);
        } else {
            start = i + 1;
            stalls += 1;
        }
    }
    if idx.len() == 3 {
        if let [a, b, c] = idx.as_slice() {
            tris.push([*a, *b, *c]);
        }
    } else if idx.len() > 3 {
        for w in 1..idx.len() - 1 {
            if let (Some(&a), Some(&b), Some(&c)) = (idx.first(), idx.get(w), idx.get(w + 1)) {
                tris.push([a, b, c]);
            }
        }
    }
    tris
}

/// Merges clockwise holes into a counter-clockwise outer ring with bridge
/// edges (Eberly), so ear clipping can fill it.
pub fn bridge_holes(outer: &[P], holes: &[Vec<P>]) -> Vec<P> {
    let mut poly: Vec<P> = outer.to_vec();
    let mut hs: Vec<&Vec<P>> = holes.iter().filter(|h| h.len() >= 3).collect();
    let max_x = |h: &Vec<P>| h.iter().map(|p| p.0).fold(f64::MIN, f64::max);
    hs.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for h in hs {
        let Some((mi, &m)) = h.iter().enumerate().max_by(|a, b| a.1.0.total_cmp(&b.1.0)) else {
            continue;
        };
        // Nearest edge hit by the ray from m towards +x.
        let n = poly.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let (Some(&a), Some(&b)) = (poly.get(i), poly.get((i + 1) % n)) else {
                continue;
            };
            if (a.1 > m.1) == (b.1 > m.1) {
                continue;
            }
            let x = a.0 + (m.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
            if x >= m.0 && best.is_none_or(|(bx, _)| x < bx) {
                let pick = if a.0 > b.0 { i } else { (i + 1) % n };
                best = Some((x, pick));
            }
        }
        let Some((_, vi)) = best else { continue };
        let Some(&v) = poly.get(vi) else { continue };
        // A reflex vertex inside the triangle (m, hit, v) would block the
        // bridge: take the one closest in angle to the ray instead.
        let mut target = vi;
        let mut best_ang = f64::MAX;
        for (i, &q) in poly.iter().enumerate() {
            if i == vi || q.0 < m.0 {
                continue;
            }
            let in_tri = inside_tri(q, m, (v.0.max(m.0 + 1e-6), m.1), v)
                || inside_tri(q, m, v, (v.0.max(m.0 + 1e-6), m.1));
            if in_tri {
                let ang = ((q.1 - m.1).abs()).atan2(q.0 - m.0);
                if ang < best_ang {
                    best_ang = ang;
                    target = i;
                }
            }
        }
        let Some(&t) = poly.get(target) else { continue };
        let mut merged = Vec::with_capacity(poly.len() + h.len() + 2);
        merged.extend_from_slice(poly.get(..=target).unwrap_or(&[]));
        for k in 0..=h.len() {
            if let Some(&q) = h.get((mi + k) % h.len()) {
                merged.push(q);
            }
        }
        merged.push(t);
        merged.extend_from_slice(poly.get(target + 1..).unwrap_or(&[]));
        poly = merged;
    }
    poly
}

/// An even-odd scanline fill of every ring in `rings` (any orientation,
/// holes included) into `mask` (n x n, one byte per pixel) at `value`
/// with max-blending; `to_px` maps plane points to pixel space.
pub fn fill(
    mask: &mut [u8],
    n: usize,
    rings: &[Vec<P>],
    value: u8,
    to_px: impl Fn(P) -> (f64, f64),
) {
    let mut edges: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let (mut y0, mut y1) = (f64::MAX, f64::MIN);
    for r in rings {
        let px: Vec<(f64, f64)> = r.iter().map(|&p| to_px(p)).collect();
        let m = px.len();
        for i in 0..m {
            if let (Some(&a), Some(&b)) = (px.get(i), px.get((i + 1) % m)) {
                if a == b {
                    continue;
                }
                edges.push((a, b));
                y0 = y0.min(a.1.min(b.1));
                y1 = y1.max(a.1.max(b.1));
            }
        }
    }
    if edges.is_empty() {
        return;
    }
    let ys = (y0.floor().max(0.0)) as usize;
    let ye = (y1.ceil().min(n as f64)) as usize;
    let mut xs: Vec<f64> = Vec::new();
    for y in ys..ye {
        let yc = y as f64 + 0.5;
        xs.clear();
        for &(a, b) in &edges {
            if (a.1 > yc) != (b.1 > yc) {
                xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(f64::total_cmp);
        for pair in xs.chunks(2) {
            if let [xa, xb] = pair {
                let a = (xa + 0.5).floor().max(0.0) as usize;
                let b = ((xb + 0.5).floor().max(0.0) as usize).min(n);
                for x in a..b {
                    if let Some(px) = mask.get_mut(y * n + x) {
                        *px = (*px).max(value);
                    }
                }
            }
        }
    }
}

/// A box blur of radius `r` pixels, separable, in place.
pub fn blur(mask: &mut [u8], n: usize, r: usize) {
    let mut tmp = vec![0u8; mask.len()];
    let k = 2 * r + 1;
    for y in 0..n {
        let mut acc: u32 = 0;
        for x in 0..(r + 1).min(n) {
            acc += u32::from(mask.get(y * n + x).copied().unwrap_or(0));
        }
        for x in 0..n {
            if let Some(t) = tmp.get_mut(y * n + x) {
                *t = (acc / k as u32) as u8;
            }
            if x + r + 1 < n {
                acc += u32::from(mask.get(y * n + x + r + 1).copied().unwrap_or(0));
            }
            if x >= r {
                acc -= u32::from(mask.get(y * n + x - r).copied().unwrap_or(0));
            }
        }
    }
    for x in 0..n {
        let mut acc: u32 = 0;
        for y in 0..(r + 1).min(n) {
            acc += u32::from(tmp.get(y * n + x).copied().unwrap_or(0));
        }
        for y in 0..n {
            if let Some(m) = mask.get_mut(y * n + x) {
                *m = (acc / k as u32) as u8;
            }
            if y + r + 1 < n {
                acc += u32::from(tmp.get((y + r + 1) * n + x).copied().unwrap_or(0));
            }
            if y >= r {
                acc -= u32::from(tmp.get((y - r) * n + x).copied().unwrap_or(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri_area(p: &[P], t: &[[usize; 3]]) -> f64 {
        t.iter()
            .map(|[a, b, c]| {
                let g = |i: &usize| p.get(*i).copied().unwrap_or((0.0, 0.0));
                cross(g(a), g(b), g(c)) * 0.5
            })
            .sum()
    }

    /// A square courtyard block: the triangles cover the block minus the yard.
    #[test]
    fn holes_are_left_open() {
        let outer = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let hole = vec![(3.0, 3.0), (3.0, 7.0), (7.0, 7.0), (7.0, 3.0)];
        let merged = bridge_holes(&outer, &[hole]);
        let t = triangulate(&merged);
        let a = tri_area(&merged, &t);
        assert!((a - 84.0).abs() < 1e-6, "area {a}");
    }

    #[test]
    fn concave_ring_area_is_kept() {
        let l = vec![
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 1.0),
            (1.0, 1.0),
            (1.0, 4.0),
            (0.0, 4.0),
        ];
        let t = triangulate(&l);
        assert!((tri_area(&l, &t) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn members_join_into_a_ring() {
        let a = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)];
        let b = vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
        let r = join_rings(vec![a, b]);
        assert_eq!(r.len(), 1);
        assert_eq!(r.first().map(Vec::len), Some(5));
    }

    #[test]
    fn fill_is_even_odd() {
        let n = 16;
        let mut m = vec![0u8; n * n];
        let outer = vec![(0.0, 0.0), (16.0, 0.0), (16.0, 16.0), (0.0, 16.0)];
        let hole = vec![(4.0, 4.0), (12.0, 4.0), (12.0, 12.0), (4.0, 12.0)];
        fill(&mut m, n, &[outer, hole], 255, |p| p);
        let filled = m.iter().filter(|v| **v == 255).count();
        assert_eq!(filled, 256 - 64);
    }
}
