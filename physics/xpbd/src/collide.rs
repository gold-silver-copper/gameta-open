//! Narrow phase: the touching points between two shapes, or a shape and the ground.
//!
//! Spheres and capsules are "round": a core point or segment swollen by a radius. A touch keeps
//! the core points and radii rather than surface points, so a rolling wheel's contact stays under
//! its axle through a step instead of turning away with the rim. Hulls touch through their corners
//! and faces (radius zero). Hull pairs use the separating axis test and clip the incident face
//! against the reference face, giving up to four points so boxes rest flat.

use glam::{DQuat, DVec2, DVec3};

use crate::math::{segment_point, segment_segment};
use crate::shape::{Face, Hull, Shape};

/// A touch between core points `pa` (on a) and `pb` (on b), with normal `n` from b to a.
/// Separation is `(pa - n·ra - (pb + n·rb))·n`, negative when they overlap.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Touch {
    pub pa: DVec3,
    pub pb: DVec3,
    pub ra: f64,
    pub rb: f64,
    pub n: DVec3,
}

impl Touch {
    fn flipped(self) -> Touch {
        Touch {
            pa: self.pb,
            pb: self.pa,
            ra: self.rb,
            rb: self.ra,
            n: -self.n,
        }
    }
}

enum Core<'a> {
    Round(DVec3, DVec3, f64),
    Hull(&'a Hull, DVec3, DQuat),
}

fn core(shape: &Shape, pos: DVec3, rot: DQuat) -> Core<'_> {
    match shape {
        Shape::Sphere { radius } => Core::Round(pos, pos, *radius),
        Shape::Capsule {
            half_height,
            radius,
        } => {
            let d = rot * DVec3::Y * *half_height;
            Core::Round(pos - d, pos + d, *radius)
        }
        Shape::Hull(h) => Core::Hull(h, pos, rot),
    }
}

/// The core of a placed ball or capsule: its centre twice, or its segment's ends. A hull has
/// none, and gives its place.
pub(crate) fn core_segment(shape: &Shape, pos: DVec3, rot: DQuat) -> (DVec3, DVec3) {
    match core(shape, pos, rot) {
        Core::Round(p0, p1, _) => (p0, p1),
        Core::Hull(..) => (pos, pos),
    }
}

/// Reusable buffers for narrow-phase hull-hull tests, avoiding per-pair heap allocations.
#[derive(Default)]
pub(crate) struct Scratch {
    a: PlacedBuf,
    b: PlacedBuf,
    poly_a: Vec<DVec3>,
    poly_b: Vec<DVec3>,
    ref_loop: Vec<DVec3>,
    pts: Vec<(DVec3, f64)>,
}

#[derive(Default)]
struct PlacedBuf {
    verts: Vec<DVec3>,
    normals: Vec<DVec3>,
    offsets: Vec<f64>,
}

impl PlacedBuf {
    fn fill<'a>(&'a mut self, hull: &'a Hull, pos: DVec3, rot: DQuat) -> Placed<'a> {
        self.verts.clear();
        self.verts.extend(hull.verts.iter().map(|v| pos + rot * *v));
        self.normals.clear();
        self.normals.extend(hull.faces.iter().map(|f| rot * f.normal));
        self.offsets.clear();
        self.offsets.extend(
            hull.faces
                .iter()
                .zip(&self.normals)
                .map(|(f, n)| f.offset + n.dot(pos)),
        );
        Placed {
            hull,
            verts: &self.verts,
            normals: &self.normals,
            offsets: &self.offsets,
            centre: pos,
        }
    }
}

/// Touches between two placed shapes closer than `margin`.
pub(crate) fn shapes(
    a: (&Shape, DVec3, DQuat),
    b: (&Shape, DVec3, DQuat),
    margin: f64,
    out: &mut Vec<Touch>,
    scratch: &mut Scratch,
) {
    match (core(a.0, a.1, a.2), core(b.0, b.1, b.2)) {
        (Core::Round(a0, a1, ra), Core::Round(b0, b1, rb)) => {
            round_round(a0, a1, ra, b0, b1, rb, margin, out)
        }
        (Core::Round(p0, p1, r), Core::Hull(h, pos, rot)) => {
            round_hull(p0, p1, r, h, pos, rot, margin, out)
        }
        (Core::Hull(h, pos, rot), Core::Round(p0, p1, r)) => {
            let start = out.len();
            round_hull(p0, p1, r, h, pos, rot, margin, out);
            for t in out.iter_mut().skip(start) {
                *t = t.flipped();
            }
        }
        (Core::Hull(ha, pa, qa), Core::Hull(hb, pb, qb)) => {
            let pa = scratch.a.fill(ha, pa, qa);
            let pb = scratch.b.fill(hb, pb, qb);
            hull_hull(
                &pa,
                &pb,
                margin,
                out,
                (&mut scratch.poly_a, &mut scratch.poly_b, &mut scratch.ref_loop, &mut scratch.pts),
            );
        }
    }
}

/// Core points of a placed shape to test against the ground, each with its radius.
pub(crate) fn ground_points(shape: &Shape, pos: DVec3, rot: DQuat, out: &mut Vec<(DVec3, f64)>) {
    match shape {
        Shape::Sphere { radius } => out.push((pos, *radius)),
        Shape::Capsule {
            half_height,
            radius,
        } => {
            let d = rot * DVec3::Y * *half_height;
            out.push((pos - d, *radius));
            out.push((pos + d, *radius));
            // A long capsule could straddle a bump between its ends.
            if *half_height > *radius {
                out.push((pos, *radius));
            }
        }
        Shape::Hull(h) => out.extend(h.verts.iter().map(|v| (pos + rot * *v, 0.0))),
    }
}

fn push_round(p: DVec3, q: DVec3, ra: f64, rb: f64, margin: f64, out: &mut Vec<Touch>) {
    let d = p - q;
    let dist = d.length();
    if dist - ra - rb > margin {
        return;
    }
    // Coincident centres have no direction to separate in; pick one rather than divide by zero.
    let n = if dist > 1e-9 { d / dist } else { DVec3::Y };
    out.push(Touch {
        pa: p,
        pb: q,
        ra,
        rb,
        n,
    });
}

#[allow(clippy::too_many_arguments)]
fn round_round(
    a0: DVec3,
    a1: DVec3,
    ra: f64,
    b0: DVec3,
    b1: DVec3,
    rb: f64,
    margin: f64,
    out: &mut Vec<Touch>,
) {
    let (da, db) = (a1 - a0, b1 - b0);
    // Two capsules lying along each other touch along a line: hold them at both ends of the overlap
    // so they cannot rock about a single point.
    if da.length_squared() > 1e-12
        && db.length_squared() > 1e-12
        && da.normalize().dot(db.normalize()).abs() > 0.995
    {
        let t = |p: DVec3| (p - a0).dot(da) / da.length_squared();
        let (t0, t1) = (t(b0), t(b1));
        let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
        if hi - lo > 1e-3 {
            for s in [lo, hi] {
                let p = a0 + da * s;
                push_round(p, b0 + db * segment_point(b0, b1, p), ra, rb, margin, out);
            }
            return;
        }
    }
    let (s, t) = segment_segment(a0, a1, b0, b1);
    push_round(a0 + da * s, b0 + db * t, ra, rb, margin, out);
}

/// Index and signed distance of the face whose plane `p` is farthest outside (or least inside).
fn deepest_face(h: &Hull, p: DVec3) -> Option<(f64, &Face)> {
    h.faces
        .iter()
        .map(|f| (f.normal.dot(p) - f.offset, f))
        .max_by(|x, y| x.0.total_cmp(&y.0))
}

pub(crate) fn inside_face(h: &Hull, f: &Face, q: DVec3) -> bool {
    let n = f.verts.len();
    f.verts.iter().enumerate().all(|(k, &i)| {
        let j = f.verts.get((k + 1) % n.max(1)).copied().unwrap_or(i);
        let (a, b) = (h.vert(i), h.vert(j));
        (b - a).cross(q - a).dot(f.normal) >= -1e-6
    })
}

/// The most steps along an edge or across a face the ground is looked for at.
pub(crate) const MOST_ACROSS: f64 = 16.0;

/// A grid over face `f` of `h` (in the hull's frame), its points at most `step` apart and at most
/// `MOST_ACROSS` each way, row by row: each point, or None where it falls outside the face. Its
/// size across and along.
pub(crate) fn face_grid(
    h: &Hull,
    f: &Face,
    step: f64,
    out: &mut Vec<Option<DVec3>>,
) -> (usize, usize) {
    out.clear();
    let (Some(&first), Some(&second)) = (f.verts.first(), f.verts.get(1)) else {
        return (0, 0);
    };
    let o = h.vert(first);
    let Some(e1) = (h.vert(second) - o).try_normalize() else {
        return (0, 0);
    };
    let e2 = f.normal.cross(e1);
    let (mut lo, mut hi) = (DVec2::ZERO, DVec2::ZERO);
    for &k in &f.verts {
        let d = h.vert(k) - o;
        let uv = DVec2::new(d.dot(e1), d.dot(e2));
        (lo, hi) = (lo.min(uv), hi.max(uv));
    }
    let count = |len: f64| (len / step).ceil().clamp(1.0, MOST_ACROSS) as u32;
    let (nu, nv) = (count(hi.x - lo.x), count(hi.y - lo.y));
    for j in 0..=nv {
        for i in 0..=nu {
            let uv = lo
                + (hi - lo)
                    * DVec2::new(f64::from(i) / f64::from(nu), f64::from(j) / f64::from(nv));
            let q = o + e1 * uv.x + e2 * uv.y;
            out.push(inside_face(h, f, q).then_some(q));
        }
    }
    (nu as usize + 1, nv as usize + 1)
}

/// Nearest hull point to local `p`, the signed distance (negative inside), and the outward normal.
pub(crate) fn closest_on_hull(h: &Hull, p: DVec3) -> Option<(DVec3, f64, DVec3)> {
    let (sep, face) = deepest_face(h, p)?;
    if sep <= 0.0 {
        return Some((p - face.normal * sep, sep, face.normal));
    }
    // Above a face and over its polygon: the hull lies wholly below that plane, so this is nearest.
    for f in &h.faces {
        let s = f.normal.dot(p) - f.offset;
        if s > 0.0 && inside_face(h, f, p - f.normal * s) {
            return Some((p - f.normal * s, s, f.normal));
        }
    }
    let q = h
        .edges
        .iter()
        .map(|&(i, j)| {
            let (a, b) = (h.vert(i), h.vert(j));
            a + (b - a) * segment_point(a, b, p)
        })
        .min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p)))?;
    let d = p - q;
    let dist = d.length();
    Some((q, dist, if dist > 1e-9 { d / dist } else { face.normal }))
}

/// The part of segment p0→p1 (as parameters in [lo, hi]) inside the hull, if any.
pub(crate) fn clip_segment(
    h: &Hull,
    p0: DVec3,
    d: DVec3,
    lo: f64,
    hi: f64,
) -> Option<(f64, f64, DVec3)> {
    let (mut t0, mut t1) = (lo, hi);
    let mut entry_normal = DVec3::ZERO;
    for f in &h.faces {
        let denom = f.normal.dot(d);
        let dist = f.offset - f.normal.dot(p0);
        if denom.abs() < 1e-12 {
            if dist < 0.0 {
                return None;
            }
        } else {
            let t = dist / denom;
            if denom < 0.0 {
                if t > t0 {
                    t0 = t;
                    entry_normal = f.normal;
                }
            } else {
                t1 = t1.min(t);
            }
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, t1, entry_normal))
}

#[allow(clippy::too_many_arguments)]
fn round_hull(
    p0: DVec3,
    p1: DVec3,
    r: f64,
    h: &Hull,
    pos: DVec3,
    rot: DQuat,
    margin: f64,
    out: &mut Vec<Touch>,
) {
    let inv = rot.inverse();
    let local = |p: DVec3| inv * (p - pos);
    let world = |p: DVec3| pos + rot * p;
    let (l0, l1) = (local(p0), local(p1));
    let ends: &[DVec3] = if l0.distance_squared(l1) < 1e-12 {
        &[l0]
    } else {
        &[l0, l1]
    };
    let mut touch = |l: DVec3, q: DVec3, n: DVec3| {
        out.push(Touch {
            pa: world(l),
            pb: world(q),
            ra: r,
            rb: 0.0,
            n: rot * n,
        })
    };

    if clip_segment(h, l0, l1 - l0, 0.0, 1.0).is_some() {
        // The core reaches inside: push it out through the face that needs the least travel.
        let face = h.faces.iter().min_by(|f, g| {
            let travel = |f: &Face| f.offset - f.normal.dot(l0).min(f.normal.dot(l1));
            travel(f).total_cmp(&travel(g))
        });
        if let Some(f) = face {
            for &l in ends {
                let s = f.normal.dot(l) - f.offset;
                if s - r < margin {
                    touch(l, l - f.normal * s, f.normal);
                }
            }
        }
        return;
    }
    let mut nearest_end = f64::INFINITY;
    for &l in ends {
        if let Some((q, dist, n)) = closest_on_hull(h, l) {
            nearest_end = nearest_end.min(dist);
            if dist - r < margin {
                touch(l, q, n);
            }
        }
    }
    if ends.len() < 2 {
        return;
    }
    // A capsule lying across a ridge touches it between its ends.
    let mid = h
        .edges
        .iter()
        .filter_map(|&(i, j)| {
            let (a, b) = (h.vert(i), h.vert(j));
            let (s, t) = segment_segment(l0, l1, a, b);
            (0.02..0.98)
                .contains(&s)
                .then(|| (l0 + (l1 - l0) * s, a + (b - a) * t))
        })
        .min_by(|x, y| {
            x.0.distance_squared(x.1)
                .total_cmp(&y.0.distance_squared(y.1))
        });
    if let Some((l, q)) = mid {
        let dist = l.distance(q);
        if dist > 1e-9 && dist - r < margin && dist < nearest_end - 1e-4 {
            touch(l, q, (l - q) / dist);
        }
    }
}

/// A hull placed in the world, its corners and planes transformed once per test.
struct Placed<'a> {
    hull: &'a Hull,
    verts: &'a [DVec3],
    normals: &'a [DVec3],
    offsets: &'a [f64],
    centre: DVec3,
}

impl<'a> Placed<'a> {

    fn vert(&self, i: u16) -> DVec3 {
        self.verts.get(i as usize).copied().unwrap_or(self.centre)
    }

    fn min_along(&self, n: DVec3) -> f64 {
        self.verts
            .iter()
            .map(|v| n.dot(*v))
            .fold(f64::INFINITY, f64::min)
    }

    fn planes(&self) -> impl Iterator<Item = (usize, DVec3, f64)> + '_ {
        self.normals
            .iter()
            .zip(self.offsets)
            .enumerate()
            .map(|(i, (n, o))| (i, *n, *o))
    }

    /// The face of `self` whose plane `other` sinks least below (largest separation).
    fn face_query(&self, other: &Placed) -> Option<(f64, usize)> {
        self.planes()
            .map(|(i, n, o)| (other.min_along(n) - o, i))
            .max_by(|x, y| x.0.total_cmp(&y.0))
    }

    fn fill_face_loop(&self, i: usize, out: &mut Vec<DVec3>) {
        out.clear();
        if let Some(f) = self.hull.faces.get(i) {
            out.extend(f.verts.iter().map(|&v| self.vert(v)));
        }
    }
}

type ClipBufs<'a> = (&'a mut Vec<DVec3>, &'a mut Vec<DVec3>, &'a mut Vec<DVec3>, &'a mut Vec<(DVec3, f64)>);

fn hull_hull(a: &Placed, b: &Placed, margin: f64, out: &mut Vec<Touch>, bufs: ClipBufs<'_>) {
    let (Some((sa, fa)), Some((sb, fb))) = (a.face_query(b), b.face_query(a)) else {
        return;
    };
    if sa > margin || sb > margin {
        return;
    }
    // Edge-edge axes, used only if they separate more than both faces do.
    let edge = best_edge(a, b);
    if edge.as_ref().is_some_and(|e| e.sep > margin) {
        return;
    }
    const FACE_BIAS: f64 = 1e-3;
    if let Some(EdgeAxis {
        sep: se,
        axis,
        a: (a0, a1),
        b: (b0, b1),
    }) = edge
        && se > sa.max(sb) + FACE_BIAS
    {
        let (s, t) = segment_segment(a0, a1, b0, b1);
        out.push(Touch {
            pa: a0 + (a1 - a0) * s,
            pb: b0 + (b1 - b0) * t,
            ra: 0.0,
            rb: 0.0,
            n: -axis,
        });
        return;
    }
    if sb > sa + FACE_BIAS {
        face_contact(b, fb, a, margin, out, false, bufs);
    } else {
        face_contact(a, fa, b, margin, out, true, bufs);
    }
}

/// A pair of edges, one of each hull, and the axis across them (out of `a`), with how far apart
/// the hulls are along it.
struct EdgeAxis {
    sep: f64,
    axis: DVec3,
    a: (DVec3, DVec3),
    b: (DVec3, DVec3),
}

/// The pair of edges, one of each hull, that sets the hulls farthest apart. Only a pair of edges
/// that are each their hull's farthest along the axis across them meets across it: parallel to
/// them lie other edges of the same hulls, as far apart along the axis as the hulls are wide, and
/// the points between those touch nowhere (a bumper inside a building's corner was held 4.8 m
/// from the wall, and went on in). Those are the pairs whose arcs cross on the Gauss map (a face
/// of the hulls' Minkowski difference: Gregorius, GDC 2013), so only those are looked at, and
/// their distance along the axis is the hulls'.
fn best_edge(a: &Placed, b: &Placed) -> Option<EdgeAxis> {
    let mut best: Option<EdgeAxis> = None;
    for (&(i, j), &(fa1, fa2)) in a.hull.edges.iter().zip(&a.hull.edge_faces) {
        let (a0, a1) = (a.vert(i), a.vert(j));
        let (Some(&u1), Some(&v1)) = (a.normals.get(fa1 as usize), a.normals.get(fa2 as usize))
        else {
            continue;
        };
        for (&(k, l), &(fb1, fb2)) in b.hull.edges.iter().zip(&b.hull.edge_faces) {
            let (Some(&u2), Some(&v2)) = (b.normals.get(fb1 as usize), b.normals.get(fb2 as usize))
            else {
                continue;
            };
            if !minkowski_face(u1, v1, -u2, -v2) {
                continue;
            }
            let (b0, b1) = (b.vert(k), b.vert(l));
            let axis = (a1 - a0).cross(b1 - b0);
            let len = axis.length();
            if len < 1e-6 * (a1 - a0).length() * (b1 - b0).length() + 1e-12 {
                continue;
            }
            // Out of `a`: the way its edge faces, between its two faces' normals.
            let mut axis = axis / len;
            if axis.dot(u1 + v1) < 0.0 {
                axis = -axis;
            }
            let sep = axis.dot(b0 - a0);
            if best.as_ref().is_none_or(|e| sep > e.sep) {
                best = Some(EdgeAxis {
                    sep,
                    axis,
                    a: (a0, a1),
                    b: (b0, b1),
                });
            }
        }
    }
    best
}

/// Whether the arc between unit normals `a` and `b` and the arc between `c` and `d` cross on the
/// unit sphere (for an edge of one hull, between its faces' normals, and an edge of the other,
/// between its faces' normals turned round).
fn minkowski_face(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> bool {
    let (ba, dc) = (b.cross(a), d.cross(c));
    let (cba, dba) = (c.dot(ba), d.dot(ba));
    let (adc, bdc) = (a.dot(dc), b.dot(dc));
    cba * dba < 0.0 && adc * bdc < 0.0 && cba * bdc > 0.0
}

/// Clips the incident face of `inc` against reference face `f` of `rf`; `ref_is_a` says which
/// body the reference hull belongs to.
fn face_contact(
    rf: &Placed,
    f: usize,
    inc: &Placed,
    margin: f64,
    out: &mut Vec<Touch>,
    ref_is_a: bool,
    (poly, next, ref_loop, pts): ClipBufs<'_>,
) {
    let (Some(&nr), Some(&or)) = (rf.normals.get(f), rf.offsets.get(f)) else {
        return;
    };
    let Some(incident) = inc
        .planes()
        .min_by(|x, y| x.1.dot(nr).total_cmp(&y.1.dot(nr)))
        .map(|p| p.0)
    else {
        return;
    };
    inc.fill_face_loop(incident, poly);
    rf.fill_face_loop(f, ref_loop);
    for (k, &v) in ref_loop.iter().enumerate() {
        let w = ref_loop
            .get(k + 1)
            .or(ref_loop.first())
            .copied()
            .unwrap_or(v);
        let side = (w - v).cross(nr).normalize_or_zero();
        clip_into(poly, side, side.dot(v), next);
        std::mem::swap(poly, next);
    }
    pts.clear();
    pts.extend(
        poly.iter()
            .map(|&p| (p, nr.dot(p) - or))
            .filter(|(_, s)| *s <= margin),
    );
    reduce(pts, nr);
    for &(p, s) in pts.iter() {
        let on_ref = p - nr * s;
        out.push(if ref_is_a {
            Touch {
                pa: on_ref,
                pb: p,
                ra: 0.0,
                rb: 0.0,
                n: -nr,
            }
        } else {
            Touch {
                pa: p,
                pb: on_ref,
                ra: 0.0,
                rb: 0.0,
                n: nr,
            }
        });
    }
}

/// Keeps the part of a polygon where `n·p <= o`.
fn clip_into(poly: &[DVec3], n: DVec3, o: f64, out: &mut Vec<DVec3>) {
    out.clear();
    for (k, &p) in poly.iter().enumerate() {
        let q = poly.get(k + 1).or(poly.first()).copied().unwrap_or(p);
        let (dp, dq) = (n.dot(p) - o, n.dot(q) - o);
        if dp <= 0.0 {
            out.push(p);
        }
        if (dp < 0.0 && dq > 0.0) || (dp > 0.0 && dq < 0.0) {
            out.push(p + (q - p) * (dp / (dp - dq)));
        }
    }
}

/// Cuts a clipped manifold to four points: the deepest, the farthest from it, and the two that
/// span the most area on either side of the line between them.
fn reduce(pts: &mut Vec<(DVec3, f64)>, n: DVec3) {
    if pts.len() <= 4 {
        return;
    }
    let by = |f: &dyn Fn(&(DVec3, f64)) -> f64| {
        pts.iter()
            .enumerate()
            .max_by(|x, y| f(x.1).total_cmp(&f(y.1)))
            .map(|(i, p)| (i, *p))
    };
    let Some((i1, p1)) = by(&|p| -p.1) else {
        return;
    };
    let Some((i2, p2)) = by(&|p| p.0.distance_squared(p1.0)) else {
        return;
    };
    let area = |p: &(DVec3, f64)| (p2.0 - p1.0).cross(p.0 - p1.0).dot(n);
    let Some((i3, _)) = by(&|p| area(p)) else {
        return;
    };
    let Some((i4, _)) = by(&|p| -area(p)) else {
        return;
    };
    let keep = [i1, i2, i3, i4];
    let mut k = 0;
    pts.retain(|_| {
        let kept = keep.contains(&k);
        k += 1;
        kept
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use crate::seq::Seq;
    use std::f64::consts::FRAC_PI_4;

    fn hull(seq: &mut Seq) -> Result<Hull, Error> {
        let points: Vec<DVec3> = (0..6 + seq.below(8)).map(|_| seq.point(1.0)).collect();
        Hull::new(&points)
    }

    /// How far outside the hull's planes `p` is at most: negative inside.
    fn outside(h: &Hull, p: DVec3) -> f64 {
        let planes = h.faces.iter().map(|f| f.normal.dot(p) - f.offset);
        planes.fold(f64::NEG_INFINITY, f64::max)
    }

    fn separation(t: &Touch) -> f64 {
        (t.pa - t.pb).dot(t.n) - t.ra - t.rb
    }

    fn cube(half: DVec3) -> Result<Shape, Error> {
        Shape::cuboid(half)
    }

    fn touches(a: (&Shape, DVec3, DQuat), b: (&Shape, DVec3, DQuat), margin: f64) -> Vec<Touch> {
        let mut out = Vec::new();
        shapes(a, b, margin, &mut out, &mut Scratch::default());
        out
    }

    #[test]
    fn the_nearest_point_of_a_hull_is_on_it_and_no_other_is_nearer() -> Result<(), Error> {
        let mut seq = Seq(7);
        for case in 0..80 {
            let h = hull(&mut seq)?;
            for _ in 0..25 {
                let p = seq.point(1.6);
                let Some((q, dist, n)) = closest_on_hull(&h, p) else {
                    panic!("case {case}: a hull has a nearest point");
                };
                assert!(
                    (n.length() - 1.0).abs() < 1e-9 && outside(&h, q) < 1e-9,
                    "case {case}"
                );
                let deepest = outside(&h, p);
                if deepest <= 0.0 {
                    // Inside: out through the nearest face.
                    assert!((dist - deepest).abs() < 1e-12 && (q - p).dot(n) >= 0.0);
                    continue;
                }
                assert!((dist - p.distance(q)).abs() < 1e-9, "case {case}");
                assert!((p - q).normalize().distance(n) < 1e-6, "case {case}: {n}");
                for f in &h.faces {
                    // Points all over the face: its corners, and mixes of them.
                    let corners: Vec<DVec3> = f.verts.iter().map(|&i| h.vert(i)).collect();
                    for k in 0..corners.len() + 6 {
                        let on_face = corners.get(k).copied().unwrap_or_else(|| {
                            let weights: Vec<f64> = corners.iter().map(|_| seq.unit()).collect();
                            let total: f64 = weights.iter().sum();
                            corners
                                .iter()
                                .zip(&weights)
                                .map(|(c, w)| *c * (*w / total))
                                .sum()
                        });
                        assert!(p.distance(on_face) >= dist - 1e-9, "case {case}");
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_segment_is_cut_to_the_part_of_it_inside_a_hull() -> Result<(), Error> {
        let mut seq = Seq(8);
        for case in 0..200 {
            let h = hull(&mut seq)?;
            let (p0, p1) = (seq.point(1.5), seq.point(1.5));
            let cut = clip_segment(&h, p0, p1 - p0, 0.0, 1.0);
            for k in 0..=50 {
                let t = k as f64 / 50.0;
                let depth = outside(&h, p0 + (p1 - p0) * t);
                if depth.abs() < 1e-6 {
                    continue;
                }
                let kept = cut.is_some_and(|(t0, t1, _)| (t0..=t1).contains(&t));
                assert_eq!(kept, depth < 0.0, "case {case} at {t}: {cut:?}");
            }
            if let Some((t0, _, normal)) = cut
                && t0 > 0.0
            {
                // It comes in through a face it is heading into, at that face's plane.
                let entry = p0 + (p1 - p0) * t0;
                assert!(normal.dot(p1 - p0) < 0.0 && outside(&h, entry).abs() < 1e-9);
            }
        }
        Ok(())
    }

    #[test]
    fn touches_measure_the_gap_whichever_shape_is_named_first() -> Result<(), Error> {
        let mut seq = Seq(9);
        for case in 0..400 {
            let shape = |seq: &mut Seq| -> Result<Shape, Error> {
                Ok(match seq.below(4) {
                    0 => Shape::Sphere {
                        radius: seq.range(0.05, 0.6),
                    },
                    1 => Shape::Capsule {
                        half_height: seq.range(0.0, 0.8),
                        radius: seq.range(0.05, 0.4),
                    },
                    2 => cube(DVec3::new(
                        seq.range(0.1, 0.7),
                        seq.range(0.1, 0.7),
                        seq.range(0.1, 0.7),
                    ))?,
                    _ => Shape::Hull(std::sync::Arc::new(hull(seq)?)),
                })
            };
            let (sa, sb) = (shape(&mut seq)?, shape(&mut seq)?);
            let a = (&sa, seq.point(0.8), seq.turn());
            let b = (&sb, seq.point(0.8), seq.turn());
            let margin = seq.range(0.0, 0.3);
            let (ab, ba) = (touches(a, b, margin), touches(b, a, margin));
            for t in ab.iter().chain(&ba) {
                assert!(t.pa.is_finite() && t.pb.is_finite(), "case {case}");
                assert!((t.n.length() - 1.0).abs() < 1e-9, "case {case}: {}", t.n);
                assert!(
                    separation(t) <= margin + 1e-9,
                    "case {case}: {}",
                    separation(t)
                );
            }
            assert!(ab.len() <= 4 && ba.len() <= 4, "case {case}");
            // Shapes too far apart to touch do not.
            let apart = a.1.distance(b.1) - sa.bounding_radius() - sb.bounding_radius();
            if apart > margin {
                assert!(ab.is_empty() && ba.is_empty(), "case {case}");
            }
            // With a round side the two orders are the same touches seen from the other body.
            if !matches!((&sa, &sb), (Shape::Hull(_), Shape::Hull(_))) {
                assert_eq!(ab.len(), ba.len(), "case {case}");
                for (t, u) in ab.iter().zip(&ba) {
                    let same = t.pa.distance(u.pb) + t.pb.distance(u.pa) + t.n.distance(-u.n);
                    assert!(same < 1e-9 && t.ra == u.rb && t.rb == u.ra, "case {case}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_ball_touches_a_box_at_its_true_distance_from_it() -> Result<(), Error> {
        let mut seq = Seq(10);
        for case in 0..400 {
            let half = DVec3::new(
                seq.range(0.1, 1.0),
                seq.range(0.1, 1.0),
                seq.range(0.1, 1.0),
            );
            let (shape, pos, rot) = (cube(half)?, seq.point(3.0), seq.turn());
            let radius = seq.range(0.01, 0.5);
            let local = seq.point(1.6);
            // The distance to a box, in its own frame (negative inside).
            let q = local.abs() - half;
            let distance = q.max(DVec3::ZERO).length() + q.max_element().min(0.0);
            let margin = seq.range(0.0, 0.2);
            let ball = Shape::Sphere { radius };
            let centre = pos + rot * local;
            let found = touches((&ball, centre, DQuat::IDENTITY), (&shape, pos, rot), margin);
            if distance - radius > margin + 1e-9 {
                assert!(found.is_empty(), "case {case}");
            } else if distance - radius < margin - 1e-9 {
                let [t] = found.as_slice() else {
                    panic!("case {case}: {} touches", found.len());
                };
                assert!(
                    (separation(t) - (distance - radius)).abs() < 1e-9,
                    "case {case}"
                );
                // The ball's side is its centre, the box's a point on it; the normal from the box.
                assert!(t.pa.distance(centre) < 1e-12 && t.ra == radius && t.rb == 0.0);
                if distance > 1e-6 {
                    assert!(
                        (centre - t.pb).normalize().distance(t.n) < 1e-6,
                        "case {case}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn round_shapes_touch_along_the_line_between_their_cores() {
        let ball = |radius| Shape::Sphere { radius };
        let at = |x: f64, y: f64| (DVec3::new(x, y, 0.0), DQuat::IDENTITY);
        let (a, b) = (ball(0.3), ball(0.2));
        let found = touches(
            (&a, at(1.0, 0.0).0, at(1.0, 0.0).1),
            (&b, DVec3::ZERO, DQuat::IDENTITY),
            0.6,
        );
        let [t] = found.as_slice() else {
            panic!("{} touches", found.len());
        };
        assert!(t.n.distance(DVec3::X) < 1e-12 && (separation(t) - 0.5).abs() < 1e-12);
        assert!(
            touches(
                (&a, at(1.0, 0.0).0, DQuat::IDENTITY),
                (&b, DVec3::ZERO, DQuat::IDENTITY),
                0.4
            )
            .is_empty()
        );
        // One exactly on another has no direction to part in: up is chosen, not a NaN.
        let found = touches(
            (&a, DVec3::ZERO, DQuat::IDENTITY),
            (&b, DVec3::ZERO, DQuat::IDENTITY),
            0.0,
        );
        assert!(found.len() == 1 && found.iter().all(|t| t.n == DVec3::Y));

        // Capsules lying along each other are held at both ends of where they overlap, so they
        // cannot rock; crossed, at the one point where they cross.
        let rod = Shape::Capsule {
            half_height: 1.0,
            radius: 0.1,
        };
        let lying = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
        let found = touches(
            (&rod, DVec3::new(0.5, 0.15, 0.0), lying),
            (&rod, DVec3::ZERO, lying),
            0.0,
        );
        let mut ends: Vec<f64> = found.iter().map(|t| t.pa.x).collect();
        ends.sort_by(f64::total_cmp);
        assert_eq!(ends.len(), 2);
        assert!(
            (ends[0] + 0.5).abs() < 1e-9 && (ends[1] - 1.0).abs() < 1e-9,
            "{ends:?}"
        );
        assert!(
            found
                .iter()
                .all(|t| (separation(t) + 0.05).abs() < 1e-9 && t.n.distance(DVec3::Y) < 1e-9)
        );
        let across = DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
        let found = touches(
            (&rod, DVec3::new(0.3, 0.15, 0.0), across),
            (&rod, DVec3::ZERO, lying),
            0.0,
        );
        let [t] = found.as_slice() else {
            panic!("{} touches", found.len());
        };
        assert!(
            t.pa.distance(DVec3::new(0.3, 0.15, 0.0)) < 1e-9
                && t.pb.distance(DVec3::X * 0.3) < 1e-9
        );

        // A capsule lying on a box rests on both its ends; standing across the box's edge, with
        // its ends clear, on the edge.
        let Ok(slab) = cube(DVec3::new(2.0, 0.5, 2.0)) else {
            panic!("a box is a hull");
        };
        let found = touches(
            (&rod, DVec3::new(0.0, 0.58, 0.0), lying),
            (&slab, DVec3::ZERO, DQuat::IDENTITY),
            0.0,
        );
        assert_eq!(found.len(), 2);
        assert!(
            found
                .iter()
                .all(|t| (separation(t) + 0.02).abs() < 1e-9 && t.n.distance(DVec3::Y) < 1e-9)
        );
        let Ok(ridge) = Shape::hull(&[
            DVec3::new(-1.0, 0.0, -1.0),
            DVec3::new(1.0, 0.0, -1.0),
            DVec3::new(-1.0, 0.0, 1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(0.0, 1.0, -1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ]) else {
            panic!("a roof is a hull");
        };
        let found = touches(
            (&rod, DVec3::new(0.0, 1.08, 0.0), lying),
            (&ridge, DVec3::ZERO, DQuat::IDENTITY),
            0.0,
        );
        let [t] = found.as_slice() else {
            panic!("{} touches on the ridge", found.len());
        };
        assert!(t.n.distance(DVec3::Y) < 1e-9 && (separation(t) + 0.02).abs() < 1e-9);
        assert!(t.pa.x.abs() < 1e-9, "between its ends: {}", t.pa);
    }

    #[test]
    fn boxes_rest_on_faces_at_up_to_four_points_and_meet_edge_on_edge_at_one() -> Result<(), Error>
    {
        let (small, big) = (cube(DVec3::splat(0.5))?, cube(DVec3::new(3.0, 0.5, 3.0))?);
        let level = DQuat::IDENTITY;
        for turn in [0.0, 0.3, FRAC_PI_4] {
            for (lower, corners) in [(&big, 4), (&small, if turn == 0.0 { 4 } else { 8 })] {
                // 1 cm into each other; then 1 cm apart, found only within a margin.
                for (height, margin, expected) in
                    [(0.99, 0.0, -0.01), (1.01, 0.02, 0.01), (1.01, 0.0, 9.0)]
                {
                    let top = (&small, DVec3::Y * height, DQuat::from_rotation_y(turn));
                    let found = touches(top, (lower, DVec3::ZERO, level), margin);
                    if expected > 1.0 {
                        assert!(found.is_empty());
                        continue;
                    }
                    // Two squares turned against each other overlap in eight corners: cut to four.
                    assert_eq!(found.len(), corners.min(4), "turned {turn}");
                    for t in &found {
                        assert!(
                            t.n.distance(DVec3::Y) < 1e-9,
                            "from the lower to the upper: {}",
                            t.n
                        );
                        assert!(
                            (separation(t) - expected).abs() < 1e-9 && t.ra == 0.0 && t.rb == 0.0
                        );
                        assert!(t.pa.x.abs().max(t.pa.z.abs()) <= 0.5 * 2f64.sqrt() + 1e-9);
                    }
                    // The four hold the box against tipping any way: they surround its centre.
                    for way in [DVec3::X, DVec3::Z, -DVec3::X, -DVec3::Z] {
                        assert!(found.iter().any(|t| t.pa.dot(way) > 0.2), "turned {turn}");
                    }
                }
            }
        }
        // An edge lying across an edge: one touch, between the two edges, along what parts them.
        let edge_down = DQuat::from_rotation_z(FRAC_PI_4);
        let edge_up = DQuat::from_rotation_x(FRAC_PI_4);
        let reach = 2f64.sqrt() * 0.5;
        let upper = (&small, DVec3::Y * (2.0 * reach - 0.01), edge_down);
        let found = touches(upper, (&small, DVec3::ZERO, edge_up), 0.0);
        let [t] = found.as_slice() else {
            panic!("{} touches edge on edge", found.len());
        };
        assert!(t.n.distance(DVec3::Y) < 1e-9 && (separation(t) + 0.01).abs() < 1e-9);
        assert!(
            t.pa.distance(DVec3::Y * (reach - 0.01)) < 1e-9
                && t.pb.distance(DVec3::Y * reach) < 1e-9
        );
        Ok(())
    }

    #[test]
    fn the_ground_is_tested_under_a_shapes_core_points() -> Result<(), Error> {
        let count = |shape: &Shape| {
            let mut points = Vec::new();
            ground_points(shape, DVec3::ONE, DQuat::from_rotation_z(1.0), &mut points);
            points
        };
        assert_eq!(count(&Shape::Sphere { radius: 0.3 }), [(DVec3::ONE, 0.3)]);
        // A long capsule also in its middle, where a bump could come up between its ends.
        assert_eq!(
            count(&Shape::Capsule {
                half_height: 0.1,
                radius: 0.3
            })
            .len(),
            2
        );
        let long = count(&Shape::Capsule {
            half_height: 1.0,
            radius: 0.3,
        });
        assert_eq!(long.len(), 3);
        assert!(
            long.iter()
                .all(|(p, r)| *r == 0.3 && p.distance(DVec3::ONE) <= 1.0 + 1e-12)
        );
        let corners = count(&cube(DVec3::splat(0.5))?);
        assert_eq!(corners.len(), 8);
        assert!(
            corners
                .iter()
                .all(|(p, r)| *r == 0.0 && (p.distance(DVec3::ONE) - 0.75f64.sqrt()).abs() < 1e-12)
        );
        Ok(())
    }

    /// The edge pairs looked at for hulls against hulls are the ones that matter: over 300 hulls
    /// turned and placed any way, near or touching, the pair that sets them farthest apart is the
    /// one found by looking at every pair of edges and keeping those that each lie farthest
    /// along the axis across them, and as far apart.
    #[test]
    fn only_edges_that_meet_across_an_axis_are_looked_at_and_none_is_missed() -> Result<(), Error> {
        let mut seq = Seq(37);
        let (mut ba, mut bb) = (PlacedBuf::default(), PlacedBuf::default());
        for case in 0..300 {
            let (ha, hb) = (hull(&mut seq)?, hull(&mut seq)?);
            let a = ba.fill(&ha, seq.point(0.3), seq.turn());
            let b = bb.fill(&hb, seq.dir() * seq.range(0.5, 2.5), seq.turn());
            let mut every: Option<f64> = None;
            for &(i, j) in &ha.edges {
                let (a0, a1) = (a.vert(i), a.vert(j));
                for &(k, l) in &hb.edges {
                    let (b0, b1) = (b.vert(k), b.vert(l));
                    let Some(mut axis) = (a1 - a0).cross(b1 - b0).try_normalize() else {
                        continue;
                    };
                    let out = ha
                        .edge_faces
                        .iter()
                        .zip(&ha.edges)
                        .find(|(_, e)| **e == (i, j));
                    let (u1, v1) = out
                        .and_then(|((f1, f2), _)| {
                            Some((*a.normals.get(*f1 as usize)?, *a.normals.get(*f2 as usize)?))
                        })
                        .unwrap_or((DVec3::ZERO, DVec3::ZERO));
                    if axis.dot(u1 + v1) < 0.0 {
                        axis = -axis;
                    }
                    let top = a
                        .verts
                        .iter()
                        .map(|v| axis.dot(*v))
                        .fold(f64::NEG_INFINITY, f64::max);
                    let bottom = b.min_along(axis);
                    let meet = top - axis.dot(a0) <= 1e-9 && axis.dot(b0) - bottom <= 1e-9;
                    if meet {
                        every = Some(every.map_or(bottom - top, |e: f64| e.max(bottom - top)));
                    }
                }
            }
            let found = best_edge(&a, &b).map(|e| e.sep);
            match (every, found) {
                (Some(e), Some(f)) => assert!((e - f).abs() < 1e-9, "case {case}: {e} against {f}"),
                (None, None) => {}
                (e, f) => panic!("case {case}: {e:?} against {f:?}"),
            }
        }
        Ok(())
    }
}
