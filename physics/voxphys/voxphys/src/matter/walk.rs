//! The walk through one object, in its own frame: a ray's voxels met in
//! order, each once (Amanatides and Woo, "A Fast Voxel Traversal
//! Algorithm for Ray Tracing", 1987), stepping a whole brick at a time
//! where a brick holds nothing.

use glam::{IVec3, Vec3};

use crate::matter::{
    material::Voxel,
    object::{BRICK, Object},
};

/// One voxel of matter a ray crosses: which, what it is, where along the
/// ray it goes in and out (m), and the face it goes in by (the outward
/// normal of that face, in the object's frame; zero if the ray starts
/// inside it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cross {
    pub voxel: IVec3,
    pub matter: Voxel,
    pub t_in: f32,
    pub t_out: f32,
    pub normal: IVec3,
}

impl Cross {
    /// How much matter it crosses (m).
    pub fn length(&self) -> f32 {
        self.t_out - self.t_in
    }
}

/// Where a ray goes through a box: from and to (in its `t`), and the axis
/// it comes in by (with the sign of that face's outward normal), if any.
type Span = (f32, f32, Option<(usize, i32)>);

/// Where a ray `o + t·d` is inside the box `[lo, hi)`, if it meets it.
fn slab(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> Option<Span> {
    let (mut t0, mut t1, mut by) = (f32::NEG_INFINITY, f32::INFINITY, None);
    for a in 0..3 {
        if d[a] == 0.0 {
            if o[a] < lo[a] || o[a] >= hi[a] {
                return None;
            }
            continue;
        }
        let (near, far) = if d[a] > 0.0 {
            (lo[a], hi[a])
        } else {
            (hi[a], lo[a])
        };
        let (ta, tb) = ((near - o[a]) / d[a], (far - o[a]) / d[a]);
        if ta > t0 {
            t0 = ta;
            by = Some((a, if d[a] > 0.0 { -1 } else { 1 }));
        }
        t1 = t1.min(tb);
    }
    (t0 < t1).then_some((t0, t1, by))
}

/// How far from its frame's origin (in its voxels, or a scene's cells) a
/// ray is walked: so far a float still steps a voxel at a time (rounding
/// to an eighth of one there), and no map is so big.
const REACH: f32 = 1_048_576.0;

// (A brick's place is its voxels' shifted: `BRICK` a power of two.)
const _: () = assert!(BRICK > 0 && BRICK & (BRICK - 1) == 0);

/// How far (in its frame's units) the ray from `o` along `d` within `max`
/// can be walked: up to `max`, or to where it leaves the reach. None if it
/// is no ray: a number of it not a number, its length without end (each
/// would walk without end), or its start out of reach (each step there
/// rounds to none).
pub(crate) fn walkable(o: Vec3, d: Vec3, max: f32) -> Option<f32> {
    if !(o.is_finite() && d.is_finite() && max.is_finite()) || o.abs().max_element() >= REACH {
        return None;
    }
    // Where it leaves the reach along each axis (never, along one it does
    // not go along: a zero's sign kept, so its time is endless, not none).
    let out = (Vec3::splat(REACH).copysign(d) - o) / d;
    Some(out.min_element().min(max))
}

/// How many turns a walk of `length` (in its frame's units) along `d`
/// may take: twice the faces it can cross (along each axis, its length
/// along it), and some, so that a ray which is no ray ends.
pub(crate) fn turns(d: Vec3, length: f32) -> u32 {
    (2.0 * length.max(0.0) * d.abs().element_sum() + 16.0) as u32
}

/// A ray from `o` along `d` in voxel `v` (Amanatides and Woo): how far
/// along it it first crosses a voxel's face on each axis, and how far apart
/// those crossings are (never, on an axis it does not go along).
pub(crate) fn dda(o: Vec3, d: Vec3, v: IVec3) -> (Vec3, Vec3) {
    let mut t_max = Vec3::INFINITY;
    let mut t_delta = Vec3::INFINITY;
    for a in 0..3 {
        if d[a] != 0.0 {
            let next = if d[a] > 0.0 {
                v[a] as f32 + 1.0
            } else {
                v[a] as f32
            };
            t_max[a] = (next - o[a]) / d[a];
            t_delta[a] = 1.0 / d[a].abs();
        }
    }
    (t_max, t_delta)
}

fn axis(a: usize, sign: i32) -> IVec3 {
    let mut n = IVec3::ZERO;
    n[a] = sign;
    n
}

impl Object {
    /// The voxels of matter the ray from `origin` along `dir` (a unit
    /// vector, the object's frame, m) crosses within `max_t` (m), in
    /// order. Every voxel it passes through is crossed once.
    pub fn walk(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Vec<Cross> {
        let mut out = Vec::new();
        self.walk_with(origin, dir, max_t, |c| {
            out.push(c);
            true
        });
        out
    }

    /// As `walk`, each voxel crossed handed to `visit` as it is met, which
    /// says whether to go on.
    pub fn walk_with(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_t: f32,
        mut visit: impl FnMut(Cross) -> bool,
    ) {
        let Some((lo, hi)) = self.brick_bounds() else {
            return;
        };
        let s = self.voxel_m();
        let (o, d) = (origin / s, dir);
        let Some(max) = walkable(o, d, max_t / s) else {
            return;
        };
        let Some((t0, t1, by)) = slab(o, d, lo.as_vec3(), hi.as_vec3()) else {
            return;
        };
        let (start, end) = (t0.max(0.0), t1.min(max));
        if start >= end {
            return;
        }
        // Each turn crosses a face of a voxel (a brick's is one too) the
        // ray crosses: more turns than those, and it was no ray.
        let mut turns = turns(d, end - start);
        let entry = if t0 >= 0.0 {
            by.map_or(IVec3::ZERO, |(a, sg)| axis(a, sg))
        } else {
            IVec3::ZERO
        };
        // (An axis it does not go along is never stepped along.)
        let step = d.signum().as_ivec3();
        let mut t = start;
        let mut normal = entry;
        // The voxel the ray is in at its start (on a face, the one it goes
        // into).
        let p = o + d * t;
        let mut v = IVec3::ZERO;
        for a in 0..3 {
            let f = p[a].floor();
            v[a] = if p[a] == f && d[a] < 0.0 {
                f as i32 - 1
            } else {
                f as i32
            };
        }
        // The brick the walk is in, kept while it stays there (a lookup a
        // brick, not a voxel).
        let mut held: Option<(IVec3, &crate::matter::object::Brick)> = None;
        'bricks: loop {
            let (mut t_max, t_delta) = dda(o, d, v);
            loop {
                debug_assert!(
                    turns > 0,
                    "a walk past every voxel its ray crosses: from {origin} along {dir} within {max_t}"
                );
                let Some(left) = turns.checked_sub(1) else {
                    return;
                };
                turns = left;
                // (The brick by a shift, not a division: `BRICK` is a power
                // of two, and a shift floors as `div_euclid` does.)
                let brick = v >> BRICK.trailing_zeros() as i32;
                let here = match held {
                    Some((k, b)) if k == brick => Some(b),
                    _ => {
                        let b = self.brick_at(brick);
                        held = b.map(|b| (brick, b));
                        b
                    }
                };
                let Some(here) = here else {
                    // Nothing in this brick: on to the next brick, across
                    // the face the ray leaves this one by (the nearest of
                    // its exits along the ray).
                    let mut by = None;
                    for a in 0..3 {
                        if d[a] != 0.0 {
                            let face = if d[a] > 0.0 {
                                (brick[a] + 1) * BRICK
                            } else {
                                brick[a] * BRICK
                            };
                            let at = (face as f32 - o[a]) / d[a];
                            if by.is_none_or(|(_, best)| at < best) {
                                by = Some((a, at));
                            }
                        }
                    }
                    let Some((a, leave)) = by else { break 'bricks };
                    if leave >= end {
                        break 'bricks;
                    }
                    // Along the other axes it is still within this brick
                    // (it leaves by the nearest face): where it is there,
                    // kept to the brick, whatever the rounding.
                    let p = o + d * leave.max(t);
                    for k in 0..3 {
                        let lo = brick[k] * BRICK;
                        v[k] = (p[k].floor() as i32).clamp(lo, lo + BRICK - 1);
                    }
                    // Into the next brick, whatever the rounding.
                    v[a] = if step[a] > 0 {
                        (brick[a] + 1) * BRICK
                    } else {
                        brick[a] * BRICK - 1
                    };
                    normal = axis(a, -step[a]);
                    t = leave.max(t);
                    continue 'bricks;
                };
                let a = if t_max.x < t_max.y {
                    if t_max.x < t_max.z { 0 } else { 2 }
                } else if t_max.y < t_max.z {
                    1
                } else {
                    2
                };
                let out_t = t_max[a].min(end);
                let l = v - brick * BRICK;
                let cell = (l.x + l.y * BRICK + l.z * BRICK * BRICK) as usize;
                if let Some(matter) = Voxel::unpack(here.cell(cell))
                    && !visit(Cross {
                        voxel: v,
                        matter,
                        t_in: t * s,
                        t_out: out_t * s,
                        normal,
                    })
                {
                    return;
                }
                if t_max[a] >= end {
                    break 'bricks;
                }
                t = t_max[a];
                v[a] += step[a];
                t_max[a] += t_delta[a];
                normal = axis(a, -step[a]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::material::MaterialId;

    fn filled(lo: IVec3, hi: IVec3, s: f32) -> Object {
        let mut o = Object::new(s);
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
        o
    }

    /// Whether the ray from `o` along `d` passes through voxel `p` (of
    /// side `s`) within `[0, max]`, by more than `eps`: a ray along a face
    /// between two voxels is in the one its points floor to (each voxel
    /// half-open, as the walk has it).
    fn passes(o: Vec3, d: Vec3, max: f32, p: IVec3, s: f32) -> bool {
        let lo = p.as_vec3() * s;
        slab(o, d, lo, lo + Vec3::splat(s)).is_some_and(|(a, b, _)| {
            let (a, b) = (a.max(0.0), b.min(max));
            let middle = (o + d * (a + b) * 0.5 - lo) / s;
            b - a > 1e-4 * s && middle.cmpge(Vec3::ZERO).all() && middle.cmplt(Vec3::ONE).all()
        })
    }

    /// A unit direction from three numbers in [-1, 1] (along x if they
    /// are all near zero).
    fn way(v: (f32, f32, f32)) -> Vec3 {
        Vec3::new(v.0, v.1, v.2).normalize_or(Vec3::X)
    }

    proptest::proptest! {
        /// A physical fact: a ray crosses each voxel it passes once, in
        /// order, each going in where the last came out, and misses none.
        #[test]
        fn a_ray_crosses_each_voxel_it_passes_once_in_order(
            origin in (-0.6f32..0.6, -0.6f32..0.6, -0.6f32..0.6),
            dir in (-1.0f32..1.0, -1.0f32..1.0, -1.0f32..1.0),
        ) {
            let s = 0.03125;
            // A solid block across bricks, with its lower corner below zero.
            let (lo, hi) = (IVec3::new(-5, -3, -9), IVec3::new(13, 11, 6));
            let o = filled(lo, hi, s);
            let (origin, dir, max) = (Vec3::new(origin.0, origin.1, origin.2), way(dir), 1.5);
            let crossed = o.walk(origin, dir, max);
            for w in crossed.windows(2) {
                assert!(w[0].t_in < w[1].t_in, "in order");
                assert!((w[0].t_out - w[1].t_in).abs() < 1e-4, "each in where the last came out");
                assert_eq!((w[1].voxel - w[0].voxel).abs().element_sum(), 1, "a face apart");
            }
            let mut voxels: Vec<IVec3> = crossed.iter().map(|c| c.voxel).collect();
            let n = voxels.len();
            voxels.sort_by_key(|v| (v.x, v.y, v.z));
            voxels.dedup();
            assert_eq!(voxels.len(), n, "each once");
            for z in lo.z..hi.z {
                for y in lo.y..hi.y {
                    for x in lo.x..hi.x {
                        let p = IVec3::new(x, y, z);
                        if passes(origin, dir, max, p, s) {
                            assert!(voxels.contains(&p), "{p} passed, not crossed");
                        }
                    }
                }
            }
            // (What it crosses for less than a hair, past an edge, is
            // rounding's either way.)
            for c in crossed.iter().filter(|c| c.t_out - c.t_in > 1e-4 * s) {
                assert!(passes(origin, dir, max, c.voxel, s), "{} crossed, not passed", c.voxel);
            }
        }

        /// A physical fact: through matter scattered over many bricks,
        /// rays from corners of voxels along the axes and the diagonals
        /// (through bricks' corners and along their faces) cross every
        /// voxel of matter they pass, in order, and end.
        #[test]
        fn scattered_matter_is_met_by_rays_through_corners(
            placed in proptest::collection::vec((-24i32..24, -24i32..24, -24i32..24), 400),
            corner in (-32i32..32, -32i32..32, -32i32..32),
        ) {
            let s = 0.03125;
            let mut o = Object::new(s);
            let placed: Vec<IVec3> = placed.into_iter().map(|(x, y, z)| IVec3::new(x, y, z)).collect();
            for p in &placed {
                o.set(*p, Some(Voxel::new(MaterialId(0), 0)));
            }
            let corner = IVec3::new(corner.0, corner.1, corner.2);
            let origin = corner.as_vec3() * s;
            for way in [
                Vec3::X,
                Vec3::NEG_Y,
                Vec3::Z,
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(-1.0, 1.0, 1.0),
                Vec3::new(1.0, -1.0, -1.0),
            ] {
                let dir = way.normalize();
                let crossed = o.walk(origin, dir, 3.0);
                for w in crossed.windows(2) {
                    assert!(w[0].t_in <= w[1].t_in, "in order");
                }
                for p in &placed {
                    if passes(origin, dir, 3.0, *p, s) {
                        assert!(
                            crossed.iter().any(|c| c.voxel == *p),
                            "{p} missed from {corner} along {way}"
                        );
                    }
                }
            }
        }
    }

    /// A physical fact: the matter a ray crosses through a slab is the
    /// slab's thickness over the cosine of its angle to the slab's normal,
    /// and it goes in by the face it meets.
    #[test]
    fn a_runs_length_is_the_matter_crossed() {
        let s = 0.01;
        // A slab 12 voxels (12 cm) thick across x, wide in y and z.
        let o = filled(IVec3::new(0, -40, -40), IVec3::new(12, 40, 40), s);
        for angle in [0.0f32, 0.3, 0.7, 1.0] {
            let dir = Vec3::new(angle.cos(), angle.sin(), 0.0);
            let crossed = o.walk(Vec3::new(-0.05, 0.001, 0.0013), dir, 1.0);
            let length: f32 = crossed.iter().map(Cross::length).sum();
            let want = 0.12 / angle.cos();
            assert!(
                (length - want).abs() < 1e-4,
                "{angle}: {length} against {want}"
            );
            assert_eq!(crossed[0].normal, IVec3::NEG_X, "in by the near face");
        }
    }

    /// A physical fact: rays along the axes and exactly on the faces of
    /// empty bricks, either way, go through and meet what is beyond.
    #[test]
    fn rays_on_brick_faces_go_through() {
        let s = 0.01;
        let mut o = Object::new(s);
        let v = Some(Voxel::new(MaterialId(0), 0));
        for p in [
            IVec3::new(0, 0, 0),
            IVec3::new(40, 0, 0),
            IVec3::new(-40, 0, 0),
            IVec3::new(0, 40, 0),
        ] {
            o.set(p, v);
        }
        for (from, dir) in [
            (Vec3::new(0.0, 0.0, 0.0), Vec3::X),
            (Vec3::new(0.405, 0.0, 0.0), Vec3::NEG_X),
            (Vec3::new(0.0, 0.08, 0.0), Vec3::X),
            (Vec3::new(0.0, 0.08, 0.08), Vec3::NEG_X),
            (
                Vec3::new(-0.08, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0).normalize(),
            ),
            (Vec3::new(0.0, 0.405, 0.0), Vec3::NEG_Y),
        ] {
            let crossed = o.walk(from, dir, 2.0);
            assert!(crossed.len() <= 4, "{from} {dir}: {crossed:?}");
        }
        let crossed = o.walk(Vec3::new(-0.395, 0.005, 0.005), Vec3::X, 2.0);
        assert_eq!(
            crossed.iter().map(|c| c.voxel.x).collect::<Vec<_>>(),
            vec![-40, 0, 40]
        );
    }

    /// A physical fact: across empty bricks the walk meets the matter
    /// beyond them, and a ray that starts inside matter crosses it from
    /// where it starts.
    #[test]
    fn empty_bricks_are_passed_and_a_ray_inside_starts_there() {
        let s = 0.01;
        let mut o = filled(IVec3::new(0, 0, 0), IVec3::new(2, 2, 2), s);
        let far = IVec3::new(100, 0, 0);
        o.set(far, Some(Voxel::new(MaterialId(1), 3)));
        let crossed = o.walk(Vec3::new(0.005, 0.005, 0.005), Vec3::X, 2.0);
        assert_eq!(crossed.len(), 3);
        assert_eq!(crossed[0].normal, IVec3::ZERO, "started inside");
        assert!((crossed[0].t_in).abs() < 1e-6);
        assert_eq!(crossed[2].voxel, far);
        assert_eq!(crossed[2].normal, IVec3::NEG_X);
        assert!((crossed[2].t_in - 0.995).abs() < 1e-4);
    }
    /// A ray that is no ray (a point or a way not a number, or out of
    /// reach; a length not a number, or without end) meets nothing in an
    /// object, and its walk ends.
    #[test]
    fn a_ray_that_is_not_finite_meets_nothing() {
        let s = 0.01;
        let o = filled(IVec3::new(0, 0, 0), IVec3::new(20, 20, 20), s);
        let (from, dir) = (Vec3::new(-0.05, 0.1, 0.1), Vec3::X);
        assert_eq!(o.walk(from, dir, 1.0).len(), 20, "the ray as it should be");
        let nan = f32::NAN;
        for (from, dir, max) in [
            (Vec3::new(nan, 0.1, 0.1), dir, 1.0),
            (from, Vec3::new(nan, 0.0, 0.0), 1.0),
            (from, Vec3::new(1.0, nan, 0.0), 1.0),
            (from, dir, nan),
            (from, dir, f32::INFINITY),
            (Vec3::new(f32::NEG_INFINITY, 0.1, 0.1), dir, 1.0),
            (from, Vec3::new(f32::INFINITY, 0.0, 0.0), 1.0),
            (Vec3::new(-1e9, 0.1, 0.1), dir, 2e9),
            (Vec3::new(-1e30, 0.1, 0.1), dir, 1e31),
        ] {
            assert!(o.walk(from, dir, max).is_empty(), "{from} {dir} {max}");
        }
    }

    /// A ray without a way (none, or less than a float holds) stays in
    /// the voxel it starts in, and its walk ends.
    #[test]
    fn a_ray_without_a_way_stays_where_it_starts() {
        let s = 0.01;
        let o = filled(IVec3::new(0, 0, 0), IVec3::new(20, 20, 20), s);
        let inside = Vec3::new(0.105, 0.105, 0.105);
        for dir in [
            Vec3::ZERO,
            Vec3::new(1e-40, 0.0, 0.0),
            Vec3::new(-1e-45, 1e-40, 1e-39),
        ] {
            let crossed = o.walk(inside, dir, 1.0);
            assert!(crossed.len() <= 2, "{dir}: {crossed:?}");
            assert!(
                crossed
                    .iter()
                    .all(|c| (c.voxel - IVec3::splat(10)).abs().max_element() <= 1)
            );
            assert!(
                o.walk(Vec3::new(-0.05, 0.1, 0.1), dir, 1.0).is_empty(),
                "{dir} outside"
            );
        }
    }

    /// A ray from a brick's face, or along a plane of the voxels' faces,
    /// through matter and empty bricks either way, meets each voxel it
    /// passes once and ends.
    #[test]
    fn rays_from_and_along_faces_end() {
        let s = 0.01;
        let mut o = filled(IVec3::new(0, 0, 0), IVec3::new(16, 16, 16), s);
        o.set(IVec3::new(40, 8, 8), Some(Voxel::new(MaterialId(0), 0)));
        for (from, dir) in [
            (Vec3::new(0.08, 0.08, 0.08), Vec3::X),
            (Vec3::new(0.08, 0.08, 0.08), Vec3::NEG_X),
            (Vec3::new(0.16, 0.08, 0.08), Vec3::X),
            (
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0).normalize(),
            ),
            (
                Vec3::new(0.08, 0.0, 0.08),
                Vec3::new(1.0, 0.0, 1.0).normalize(),
            ),
            (Vec3::new(0.16, 0.16, 0.16), Vec3::NEG_ONE.normalize()),
            (Vec3::new(-0.08, 0.08, 0.08), Vec3::X),
        ] {
            let crossed = o.walk(from, dir, 1.0);
            let mut voxels: Vec<IVec3> = crossed.iter().map(|c| c.voxel).collect();
            let n = voxels.len();
            voxels.sort_by_key(|v| (v.x, v.y, v.z));
            voxels.dedup();
            assert_eq!(voxels.len(), n, "{from} {dir}: each once");
            assert!(n > 0 && n <= 64, "{from} {dir}: {n}");
        }
    }

    /// An object with no bricks is met by no ray.
    #[test]
    fn an_object_with_no_bricks_is_met_by_no_ray() {
        let mut o = filled(IVec3::ZERO, IVec3::ONE, 0.01);
        o.set(IVec3::ZERO, None);
        assert!(
            o.walk(Vec3::new(-0.05, 0.005, 0.005), Vec3::X, 1.0)
                .is_empty()
        );
        assert!(Object::new(0.01).walk(Vec3::ZERO, Vec3::X, 1.0).is_empty());
    }
}
