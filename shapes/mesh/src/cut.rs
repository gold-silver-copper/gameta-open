//! Cutting a face where another covers it, so two surfaces that meet never
//! fight for depth: what of a convex polygon stands outside a convex solid
//! (or a triangle's own prism, for a face laid on another in one plane), as
//! convex polygons, and those as triangles the checks in [`crate::check`]
//! accept.

use crate::check::{PLANE, WELD};
use glam::Vec3;

/// How far outside a covering surface a cut keeps a face: faces fight
/// within [`PLANE`], and welding may bring a corner up to twice [`WELD`]
/// nearer.
pub const GAP: f32 = PLANE + 2.0 * WELD;

/// Corners of a cut nearer than this are one corner, and a cut triangle
/// thinner than this is not drawn: welding (each corner moved up to
/// [`WELD`]) can bring two corners together, or a corner onto its
/// triangle's far side.
pub const SLIVER: f32 = 2.0 * WELD;

/// Convex polygon `poly` where `side` is positive (cut along where it is 0).
pub fn clip(poly: &[Vec3], side: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (k, &a) in poly.iter().enumerate() {
        let b = poly.get((k + 1) % poly.len()).copied().unwrap_or(a);
        let (sa, sb) = (side(a), side(b));
        if sa > 0.0 {
            out.push(a);
        }
        if (sa > 0.0) != (sb > 0.0) {
            out.push(a + (b - a) * (sa / (sa - sb)));
        }
    }
    out
}

/// The parts of convex polygon `poly` outside the convex solid of `planes`
/// (each an outward unit normal and how far along it the plane stands) by
/// more than [`GAP`], as convex polygons; what is within is left out.
pub fn outside(poly: Vec<Vec3>, planes: &[(Vec3, f32)]) -> Vec<Vec<Vec3>> {
    outside_by(poly, planes, GAP)
}

/// [`outside`], by more than `gap`.
pub fn outside_by(poly: Vec<Vec3>, planes: &[(Vec3, f32)], gap: f32) -> Vec<Vec<Vec3>> {
    let mut out = Vec::new();
    let mut rest = poly;
    for &(n, d) in planes {
        let beyond = clip(&rest, |p| n.dot(p) - d - gap);
        if beyond.len() >= 3 {
            out.push(beyond);
        }
        rest = clip(&rest, |p| d + gap - n.dot(p));
        if rest.len() < 3 {
            return out;
        }
    }
    out
}

/// Whether triangles `a` and `b` lie in one plane, near enough to fight
/// for depth (each one's corners within [`GAP`] of the other's plane),
/// facing either way.
pub fn in_one_plane(a: [Vec3; 3], b: [Vec3; 3]) -> bool {
    let on = |t: [Vec3; 3], q: [Vec3; 3]| {
        let [p0, p1, p2] = t;
        let n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
        n != Vec3::ZERO && q.iter().all(|c| n.dot(*c - p0).abs() <= GAP)
    };
    on(a, b) && on(b, a)
}

/// The planes of triangle `over`'s edges, square to its plane, each
/// facing out of it: its prism.
fn prism(over: [Vec3; 3]) -> Vec<(Vec3, f32)> {
    let [a, b, c] = over;
    let n = (b - a).cross(c - a);
    let middle = (a + b + c) / 3.0;
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .filter_map(|(p, q)| {
            let out = (q - p).cross(n).try_normalize()?;
            let out = if out.dot(middle - p) > 0.0 { -out } else { out };
            Some((out, out.dot(p)))
        })
        .collect()
}

/// The parts of convex polygon `poly`, lying in triangle `over`'s plane,
/// that `over` does not cover, as convex polygons: cut along `over`'s
/// edges, square to its plane.
pub fn uncovered(poly: Vec<Vec3>, over: [Vec3; 3]) -> Vec<Vec<Vec3>> {
    let planes = prism(over);
    if planes.len() < 3 {
        return vec![poly];
    }
    outside_by(poly, &planes, 0.0)
}

/// The part of convex polygon `poly`, lying in triangle `over`'s plane,
/// that `over` covers (empty where it covers none).
pub fn covered(poly: &[Vec3], over: [Vec3; 3]) -> Vec<Vec3> {
    let planes = prism(over);
    if planes.len() < 3 {
        return Vec::new();
    }
    planes
        .iter()
        .fold(poly.to_vec(), |rest, &(n, d)| clip(&rest, |p| d - n.dot(p)))
}

/// The triangles convex polygon `poly` is drawn as after a cut: a fan from
/// its first corner, its corners within [`SLIVER`] made one, and any
/// triangle thinner than that left out.
pub fn fan(poly: &[Vec3]) -> Vec<[Vec3; 3]> {
    let mut kept: Vec<Vec3> = Vec::with_capacity(poly.len());
    for &p in poly {
        if kept.iter().all(|q| q.distance(p) >= SLIVER) {
            kept.push(p);
        }
    }
    let Some(&first) = kept.first() else {
        return Vec::new();
    };
    kept.windows(2)
        .skip(1)
        .filter_map(|w| {
            let (&q, &r) = (w.first()?, w.get(1)?);
            let longest = [q - first, r - q, first - r]
                .iter()
                .map(|e| e.length())
                .fold(0.0f32, f32::max);
            (longest > 0.0 && (q - first).cross(r - first).length() / longest >= SLIVER)
                .then_some([first, q, r])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square half inside a unit cube's solid keeps exactly its outer
    /// half, and one inside it keeps nothing.
    #[test]
    fn a_face_keeps_what_stands_outside_a_solid() {
        let cube: Vec<(Vec3, f32)> = crate::AXES.iter().map(|&n| (n, 0.5)).collect();
        let square = vec![
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(1.5, -0.25, 0.0),
            Vec3::new(1.5, 0.25, 0.0),
            Vec3::new(0.0, 0.25, 0.0),
        ];
        let area = |polys: &[Vec<Vec3>]| -> f32 {
            polys
                .iter()
                .flat_map(|p| fan(p))
                .map(|[a, b, c]| (b - a).cross(c - a).length() * 0.5)
                .sum()
        };
        let kept = outside(square, &cube);
        assert!(kept.iter().flatten().all(|p| p.x >= 0.5 + GAP - 1e-6));
        assert!(
            (area(&kept) - (1.0 - GAP) * 0.5).abs() < 1e-4,
            "{}",
            area(&kept)
        );
        let inner = vec![
            Vec3::new(-0.2, -0.2, 0.0),
            Vec3::new(0.2, -0.2, 0.0),
            Vec3::new(0.0, 0.2, 0.0),
        ];
        assert!(outside(inner, &cube).is_empty());
    }

    /// A triangle laid half over another in its plane leaves the rest of
    /// it uncovered, and the two are found to lie in one plane.
    #[test]
    fn a_face_laid_on_another_leaves_the_rest() {
        let under = [
            Vec3::ZERO,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        ];
        let over = [
            Vec3::new(1.0, 0.0, 0.0005),
            Vec3::new(3.0, 0.0, 0.0005),
            Vec3::new(1.0, 2.0, 0.0005),
        ];
        assert!(in_one_plane(under, over));
        let area: f32 = uncovered(under.to_vec(), over)
            .iter()
            .flat_map(|p| fan(p))
            .map(|[a, b, c]| (b - a).cross(c - a).length() * 0.5)
            .sum();
        // (The under triangle, 2, less the over's part on it, 0.5.)
        assert!((area - 1.5).abs() < 1e-3, "{area}");
        let on: f32 = fan(&covered(&under, over))
            .iter()
            .map(|[a, b, c]| (*b - *a).cross(*c - *a).length() * 0.5)
            .sum();
        assert!((on - 0.5).abs() < 1e-3, "{on}");
        let beside = over.map(|p| p + Vec3::X * 5.0);
        assert!(fan(&covered(&under, beside)).is_empty());
        let apart = over.map(|p| p + Vec3::Z * 0.01);
        assert!(!in_one_plane(under, apart));
    }

    /// A fan merges corners nearer than a sliver and leaves out triangles
    /// thinner than one.
    #[test]
    fn a_fan_draws_no_sliver() {
        let poly = [
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, SLIVER * 0.5, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let tris = fan(&poly);
        assert_eq!(tris.len(), 1);
        let thin = [
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.5, SLIVER * 0.5, 0.0),
        ];
        assert!(fan(&thin).is_empty());
    }
}
