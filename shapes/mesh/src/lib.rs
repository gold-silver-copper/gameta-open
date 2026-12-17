//! Geometry every generator shares, whatever its vertex looks like.
//!
//! - [`Mesh`]: the one indexed mesh, of any [`Vertex`] that can say where
//!   it is and which way it faces; [`Mesh::corners`] is what the checks
//!   take.
//! - [`build::Build`]: a mesh made from numbers (grids, lofts, lathes, tubes, blocks, panels,
//!   discs), each solid closed and turned the right way out.
//! - Shapes as faces: [`cuboid`], [`cylinder`] (a cone or a frustum too),
//!   [`disc`] and [`ring`], each face a [`Quad`] or [`Tri`] of [`Corner`]s
//!   wound counter-clockwise seen from its front, the side its normals face.
//!   A generator turns each corner into its own vertex.
//! - [`cut`]: a face cut where another covers it, so surfaces that meet
//!   never fight for depth.
//! - [`icosphere`]: a ball as points and faces, for a generator that shapes
//!   it further.
//! - [`lift`]: where a decal, a rug, a sign or a road marking goes so it
//!   sits on its surface without fighting it for depth.
//! - [`Frustum`]: whether a box or a sphere can be in a view.
//! - [`check`]: what is wrong with a mesh, for tests: overlapping coplanar
//!   faces (they z-fight), faces wound against their normals, holes in a
//!   solid, degenerate and non-finite triangles.

pub mod build;
pub mod check;
pub mod cut;
mod indexed;
mod view;

pub use indexed::{Mesh, Vertex};
pub use view::Frustum;

use glam::{Mat3, Vec3};

/// The six ways along the axes.
pub const AXES: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

/// A corner of a face: where it is, and the way the surface faces there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub p: Vec3,
    pub n: Vec3,
}

/// A face of four corners, counter-clockwise seen from its front.
pub type Quad = [Corner; 4];

/// A face of three corners, counter-clockwise seen from its front.
pub type Tri = [Corner; 3];

/// A quad's two triangles.
pub fn tris(q: Quad) -> [Tri; 2] {
    let [a, b, c, d] = q;
    [[a, b, c], [a, c, d]]
}

/// A flat face through `p`, facing the way its corners wind.
pub fn flat<const N: usize>(p: [Vec3; N]) -> [Corner; N] {
    let n = normal(&p);
    p.map(|p| Corner { p, n })
}

/// The unit normal of a flat polygon wound counter-clockwise (zero for one
/// with no area): Newell's sum, so any corner may be the odd one out,
/// taken from the first corner so it keeps its precision far from the
/// origin.
pub fn normal(p: &[Vec3]) -> Vec3 {
    let o = p.first().copied().unwrap_or_default();
    let next = p.iter().cycle().skip(1);
    p.iter()
        .zip(next)
        .map(|(a, b)| (*a - o).cross(*b - o))
        .sum::<Vec3>()
        .normalize_or_zero()
}

/// A triangle narrower than this (metres, its least height) has no area.
pub const THIN: f32 = 1e-5;

/// Whether a triangle has no area to draw: its corners in a line or at
/// one point (its least height under [`THIN`]).
pub fn degenerate([a, b, c]: [Vec3; 3]) -> bool {
    let longest = [b - a, c - b, a - c]
        .iter()
        .map(|e| e.length())
        .fold(0.0f32, f32::max);
    // Twice the area over the longest side: the least height.
    !(longest > 0.0 && (b - a).cross(c - a).length() / longest >= THIN)
}

/// How far a surface's decal stands off it: a few millimetres, more where
/// `f32` positions are coarser (far from the origin). Depth is reversed
/// 32-bit float, so a gap this size holds to tens of kilometres.
pub const LIFT: f32 = 0.005;

/// The point `p` on a surface facing `n`, lifted off it to where a decal on
/// that surface goes (see [`LIFT`]).
pub fn lift(p: Vec3, n: Vec3) -> Vec3 {
    p + n.normalize_or_zero() * LIFT.max(steps(p, 32.0))
}

/// `k` steps of `f32` at `p`'s distance from the origin.
pub(crate) fn steps(p: Vec3, k: f32) -> f32 {
    p.abs().max_element() * k * f32::EPSILON
}

/// A box round `centre`, `half` its half sizes along the columns of
/// `axes`, its six faces outward, in the order +x, -x, +y, -y, +z, -z.
/// Outward needs right-handed `axes` (a mirrored frame turns it inside
/// out); the sizes count as their magnitudes.
pub fn cuboid(centre: Vec3, half: Vec3, axes: Mat3) -> [Quad; 6] {
    let half = half.abs();
    let a = [
        axes.x_axis * half.x,
        axes.y_axis * half.y,
        axes.z_axis * half.z,
    ];
    let side = |k: usize, s: f32| {
        let at = |i: usize| a.get((k + i) % 3).copied().unwrap_or_default();
        let (n, u, v) = (at(0) * s, at(1), at(2) * s);
        let face = n.normalize_or_zero();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| Corner {
            p: centre + n + u * i + v * j,
            n: face,
        })
    };
    [
        side(0, 1.0),
        side(0, -1.0),
        side(1, 1.0),
        side(1, -1.0),
        side(2, 1.0),
        side(2, -1.0),
    ]
}

/// The box from corner `a` to corner `b`, square to the axes.
pub fn aabb(a: Vec3, b: Vec3) -> [Quad; 6] {
    cuboid((a + b) * 0.5, (b - a).abs() * 0.5, Mat3::IDENTITY)
}

/// Two directions square to `axis` and to each other, so that turning from
/// the first to the second is counter-clockwise seen from where `axis`
/// points. Upright, the first is +x. The first is the same for `-axis`
/// and the second is turned round, so a ring about either is the same.
pub fn across(axis: Vec3) -> (Vec3, Vec3) {
    let w = axis.normalize_or(Vec3::Y);
    let r = if w.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
    let u = (r - w * w.dot(r)).normalize_or_zero();
    (u, w.cross(u))
}

/// `sides` points round `centre` at radius `r`, square to `axis`,
/// counter-clockwise seen from where `axis` points, the first along the
/// first direction [`across`] gives; with their outward directions. The
/// ring about `-axis` has the same points, exactly, in the other order.
pub fn ring(centre: Vec3, axis: Vec3, r: f32, sides: usize) -> impl Iterator<Item = Corner> {
    let round = Round::new(axis, sides);
    (0..round.sides).map(move |k| {
        let n = round.out(k);
        Corner {
            p: centre + n * r,
            n,
        }
    })
}

/// The outward directions of a [`ring`].
#[derive(Clone, Copy)]
struct Round {
    u: Vec3,
    v: Vec3,
    sides: usize,
}

impl Round {
    fn new(axis: Vec3, sides: usize) -> Round {
        let (u, v) = across(axis);
        Round {
            u,
            v,
            sides: sides.max(3),
        }
    }

    /// The `k`th, counted round and round.
    fn out(&self, k: usize) -> Vec3 {
        let (sides, k) = (self.sides, k % self.sides);
        // The lower half mirrored and the half turn exact (the sine of an
        // `f32` half turn is not quite 0), so the circle is exactly
        // symmetric.
        let (cos, sin) = if 2 * k == sides {
            (-1.0, 0.0)
        } else if 2 * k < sides {
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            (a.cos(), a.sin())
        } else {
            let a = (sides - k) as f32 / sides as f32 * std::f32::consts::TAU;
            (a.cos(), -a.sin())
        };
        self.u * cos + self.v * sin
    }
}

/// The side of a cylinder from `base` along `axis` (its length the
/// height), radius `r0` at the base and `r1` at the top (a cone when one
/// is 0), in `sides` faces, smooth and outward. Its ends are open: close
/// them with [`disc`]. At a cone's tip each face's two corners there are
/// one point: draw the triangle of its other three.
pub fn cylinder(
    base: Vec3,
    axis: Vec3,
    (r0, r1): (f32, f32),
    sides: usize,
) -> impl Iterator<Item = Quad> {
    let up = axis.normalize_or(Vec3::Y);
    let slope = (r0 - r1) / axis.length().max(1e-6);
    let round = Round::new(up, sides);
    (0..round.sides).map(move |k| {
        let at = |n: Vec3, r: f32, y: f32| Corner {
            p: (base + axis * y) + n * r,
            n: (n + up * slope).normalize_or_zero(),
        };
        let (a, b) = (round.out(k), round.out(k + 1));
        [
            at(a, r0, 0.0),
            at(b, r0, 0.0),
            at(b, r1, 1.0),
            at(a, r1, 1.0),
        ]
    })
}

/// A flat round of `sides` about `centre`, radius `r`, facing `n`: a
/// cylinder's cap. Its rim meets the [`cylinder`] of the same axis (`n` or
/// `-n`) and sides corner for corner, exactly, when `centre` is
/// `base` or `base + axis`.
pub fn disc(centre: Vec3, n: Vec3, r: f32, sides: usize) -> impl Iterator<Item = Tri> {
    let n = n.normalize_or(Vec3::Y);
    let round = Round::new(n, sides);
    let middle = Corner { p: centre, n };
    (0..round.sides).map(move |k| {
        let rim = |k: usize| Corner {
            p: centre + round.out(k) * r,
            n,
        };
        [middle, rim(k), rim(k + 1)]
    })
}

/// A sphere of unit radius as points and the faces between them, each wound
/// counter-clockwise seen from outside: an icosahedron, each face split in
/// four `detail` times (20 faces, then 80, 320: four times as many each
/// time, so `detail` is a small number), a point where two faces meet
/// made once.
pub fn icosphere(detail: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..detail {
        let mut middles: std::collections::HashMap<(u32, u32), u32> = Default::default();
        let mut middle = |a: u32, b: u32, points: &mut Vec<Vec3>| {
            let key = (a.min(b), a.max(b));
            *middles.entry(key).or_insert_with(|| {
                let pa = points.get(a as usize).copied().unwrap_or(Vec3::Y);
                let pb = points.get(b as usize).copied().unwrap_or(Vec3::Y);
                points.push((pa + pb).normalize_or(Vec3::Y));
                points.len() as u32 - 1
            })
        };
        faces = faces
            .iter()
            .flat_map(|&[a, b, c]| {
                let ab = middle(a, b, &mut points);
                let bc = middle(b, c, &mut points);
                let ca = middle(c, a, &mut points);
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    (points, faces)
}
