//! Queries: ray casts against colliders and the ground (the camera's line of sight, say).

use glam::{DQuat, DVec3};

use crate::body::Filter;
use crate::collide::{Scratch, Touch, clip_segment, shapes};
use crate::shape::Shape;
use crate::sim::Sim;
use crate::slots::BodyId;
use crate::terrain::Terrain;

/// Where a ray stopped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// The body hit, or None for the ground.
    pub body: Option<BodyId>,
    pub distance: f64,
    pub point: DVec3,
    pub normal: DVec3,
}

/// Ray marching step over the ground, m. Terrain features narrower than this can be stepped over
/// by a ray that only grazes them; the hit itself is then found to within a millimetre by bisection.
const GROUND_STEP: f64 = 0.1;

/// How far into another a body may reach and still only touch it (m): what resting leaves.
const TOUCHING: f64 = 0.005;

impl Sim {
    /// Whether any of `bodies` lies in a body that is not one of them, as far as their
    /// colliders' filters let the two touch: for a game to ask before it sets something down
    /// (the solver does not part gently what is set down inside something else). Resting on
    /// or against something is not lying in it. The ground is not asked about. It looks at
    /// every body in the solver for each of `bodies`: for when something is set down, not for
    /// every step.
    pub fn overlapping(&self, bodies: &[BodyId]) -> bool {
        let (mut touches, mut scratch) = (Vec::new(), Scratch::default());
        bodies.iter().any(|&a| {
            let others = self.bodies().map(|(id, _)| id);
            let mut others = others.filter(|id| !bodies.contains(id));
            others.any(|b| self.lies_in(a, b, &mut touches, &mut scratch))
        })
    }

    /// Whether any of `these` lies in any of `those` (as `overlapping`, between two lists).
    pub fn overlap(&self, these: &[BodyId], those: &[BodyId]) -> bool {
        let (mut touches, mut scratch) = (Vec::new(), Scratch::default());
        let mut pairs = these
            .iter()
            .flat_map(|a| those.iter().map(move |b| (*a, *b)));
        pairs.any(|(a, b)| a != b && self.lies_in(a, b, &mut touches, &mut scratch))
    }

    fn lies_in(
        &self,
        a: BodyId,
        b: BodyId,
        touches: &mut Vec<Touch>,
        scratch: &mut Scratch,
    ) -> bool {
        let pose = |id: BodyId| self.body(id).and_then(|b| b.collider_pose());
        let (Some((ca, pa, qa)), Some((cb, pb, qb))) = (pose(a), pose(b)) else {
            return false;
        };
        let near = pa.distance(pb) < ca.shape.bounding_radius() + cb.shape.bounding_radius();
        if !near || !ca.filter.allows(&cb.filter) {
            return false;
        }
        touches.clear();
        shapes((&ca.shape, pa, qa), (&cb.shape, pb, qb), 0.0, touches, scratch);
        let deep = |t: &Touch| (t.pa - t.pb).dot(t.n) - t.ra - t.rb < -TOUCHING;
        touches.iter().any(deep)
    }

    /// The nearest hit along the ray from `origin` towards `dir`, within `max` metres, among
    /// colliders whose filter `filter` allows, and the ground if given.
    pub fn ray_cast(
        &self,
        origin: DVec3,
        dir: DVec3,
        max: f64,
        filter: Filter,
        ground: Option<&dyn Terrain>,
    ) -> Option<RayHit> {
        let dir = dir.normalize_or_zero();
        if dir == DVec3::ZERO || !origin.is_finite() || max.is_nan() || max <= 0.0 {
            return None;
        }
        let max = max.min(1.0e5);
        let mut best = ground.and_then(|g| ray_ground(g, origin, dir, max));
        for (id, b) in self.bodies() {
            let Some((c, pos, rot)) = b.collider_pose() else {
                continue;
            };
            if !filter.allows(&c.filter) {
                continue;
            }
            let limit = best.map_or(max, |h| h.distance);
            if let Some((t, n)) = ray_shape(&c.shape, pos, rot, origin, dir, limit) {
                best = Some(RayHit {
                    body: Some(id),
                    distance: t,
                    point: origin + dir * t,
                    normal: n,
                });
            }
        }
        best
    }
}

fn ray_shape(
    shape: &Shape,
    pos: DVec3,
    rot: DQuat,
    origin: DVec3,
    dir: DVec3,
    max: f64,
) -> Option<(f64, DVec3)> {
    let inv = rot.inverse();
    let (o, d) = (inv * (origin - pos), inv * dir);
    let (t, n) = match shape {
        Shape::Sphere { radius } => ray_sphere(o, d, DVec3::ZERO, *radius)?,
        Shape::Capsule {
            half_height,
            radius,
        } => ray_capsule(o, d, *half_height, *radius)?,
        Shape::Hull(h) => {
            let (t0, _, n) = clip_segment(h, o, d, 0.0, max)?;
            // A ray starting inside reports no hit; the camera wants what is in front of it.
            if t0 <= 0.0 {
                return None;
            }
            (t0, n)
        }
    };
    (t <= max).then_some((t, rot * n))
}

fn ray_sphere(o: DVec3, d: DVec3, c: DVec3, r: f64) -> Option<(f64, DVec3)> {
    let m = o - c;
    let b = m.dot(d);
    let q = m.length_squared() - r * r;
    if q > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - q;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    (t > 0.0).then(|| (t, (m + d * t) / r))
}

fn ray_capsule(o: DVec3, d: DVec3, hh: f64, r: f64) -> Option<(f64, DVec3)> {
    // A ray starting inside reports no hit, as for a ball or a hull: the caps below are whole
    // balls, and from inside the capsule the far one's inner half would be met.
    if (o - DVec3::Y * o.y.clamp(-hh, hh)).length_squared() < r * r {
        return None;
    }
    // The side: an infinite cylinder about Y, kept where the hit lies between the caps.
    let (oxz, dxz) = (DVec3::new(o.x, 0.0, o.z), DVec3::new(d.x, 0.0, d.z));
    let a = dxz.length_squared();
    let mut best: Option<(f64, DVec3)> = None;
    if a > 1e-12 {
        let b = oxz.dot(dxz);
        let disc = b * b - a * (oxz.length_squared() - r * r);
        if disc >= 0.0 {
            let t = (-b - disc.sqrt()) / a;
            let y = o.y + d.y * t;
            if t > 0.0 && y.abs() <= hh {
                best = Some((t, (oxz + dxz * t) / r));
            }
        }
    }
    for c in [DVec3::Y * hh, -DVec3::Y * hh] {
        if let Some(hit) = ray_sphere(o, d, c, r)
            && best.is_none_or(|b| hit.0 < b.0)
        {
            best = Some(hit);
        }
    }
    best
}

fn ray_ground(g: &dyn Terrain, origin: DVec3, dir: DVec3, max: f64) -> Option<RayHit> {
    let above = |t: f64| {
        let p = origin + dir * t;
        p.y - g.height(p)
    };
    // A ray starting under the ground (or where the ground is not finite) sees nothing of it.
    if above(0.0).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let mut lo = 0.0;
    let mut t = 0.0;
    loop {
        let next = (t + GROUND_STEP).min(max);
        let h = above(next);
        if !h.is_finite() {
            return None;
        }
        if h <= 0.0 {
            let mut hi = next;
            lo = t.max(lo);
            for _ in 0..20 {
                let mid = 0.5 * (lo + hi);
                if above(mid) > 0.0 { lo = mid } else { hi = mid }
            }
            let p = origin + dir * hi;
            return Some(RayHit {
                body: None,
                distance: hi,
                point: p,
                normal: g.sample(p).1,
            });
        }
        if next >= max {
            return None;
        }
        t = next;
    }
}
