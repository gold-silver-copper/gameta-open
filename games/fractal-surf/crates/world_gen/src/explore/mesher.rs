//! A chunk meshed from the field: dual contouring, as hyper-surf's GPU
//! mesher did it pass by pass, here on the CPU so the same triangles are
//! drawn, stood on and tested where there is no GPU.
//!
//! The field at every sample of the chunk's grid (its cells, one before
//! its corner and two past its far face, so neighbouring chunks overlap by
//! a cell); where the surface crosses each grid edge, by four steps of
//! false position, and the field's gradient there; a vertex in every cell
//! the surface crosses, the point nearest every tangent plane at the cell's
//! crossings (so a crease or a corner is where the vertex goes), with its
//! normal and its colour; and a quad across every crossed edge, joining the
//! four cells round it, wound to face out of the solid.

use std::collections::HashMap;

use glam::{Mat3, Vec3};
use crate::art::ColoredMesh;

use super::chunks::CHUNK_CELLS;
use super::gpu::NO_WORLD;
use super::service::Probe;

/// Samples along a chunk's side.
pub const CHUNK_SAMPLES: usize = CHUNK_CELLS as usize + 3;
const CELLS1: usize = CHUNK_SAMPLES - 1;

/// The field at a point, and whose it is: the region painting it, the
/// next nearest world's, and how much of that one's paint shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub probe: Probe,
    pub region: u32,
    pub other: u32,
    pub share: f32,
}

/// The field round one chunk: points are in the chunk's own frame, its
/// corner at zero, metres.
pub trait Local {
    /// The field's bound at `p`, resolved to `cell`.
    fn d(&self, p: Vec3, cell: f32) -> f32 {
        self.met(p, cell).probe.d
    }
    fn met(&self, p: Vec3, cell: f32) -> Met;
    /// A surface's colour, linear, and `1 - glow` in alpha, from the field
    /// just under it and its openness.
    fn colour(&self, paint: &Met, ao: f32) -> [f32; 4];
    /// How open a surface is (the library's `occlusion`).
    fn occlusion(&self, here: f32, taps: [f32; 2], cell: f32) -> f32 {
        let near = cell * 0.6;
        let shut = (near + here - taps[0]).max(0.0) / near
            + 0.6 * (2.0 * near + here - taps[1]).max(0.0) / (2.0 * near);
        (1.0 - shut * 0.55).clamp(0.25, 1.0)
    }
}

/// Quilez's tetrahedron's four taps.
pub(super) const TETRA: [Vec3; 4] = [
    Vec3::new(1.0, -1.0, -1.0),
    Vec3::new(-1.0, -1.0, 1.0),
    Vec3::new(-1.0, 1.0, -1.0),
    Vec3::new(1.0, 1.0, 1.0),
];

/// The edges of a cell: the corner each starts from, and its axis.
const CELL_EDGES: [([usize; 3], usize); 12] = [
    ([0, 0, 0], 0),
    ([0, 1, 0], 0),
    ([0, 0, 1], 0),
    ([0, 1, 1], 0),
    ([0, 0, 0], 1),
    ([1, 0, 0], 1),
    ([0, 0, 1], 1),
    ([1, 0, 1], 1),
    ([0, 0, 0], 2),
    ([1, 0, 0], 2),
    ([0, 1, 0], 2),
    ([1, 1, 0], 2),
];

fn flat(g: [usize; 3]) -> usize {
    let [i, j, k] = g;
    (k * CHUNK_SAMPLES + j) * CHUNK_SAMPLES + i
}

/// A sample's point in the chunk's frame: the grid starts a cell before
/// the corner.
fn point(g: [usize; 3], cell: f32) -> Vec3 {
    let [i, j, k] = g;
    (Vec3::new(
        crate::num::count(i),
        crate::num::count(j),
        crate::num::count(k),
    ) - 1.0)
        * cell
}

// One row of oriented grid edges. A bit says whether its edge crosses;
// the rank of the bit is the offset in the packed list of crossings.
// The overlap is included (19 samples on a 16-cell chunk today).
const _: () = assert!(CHUNK_SAMPLES <= u32::BITS as usize);
const CELL_MASK: u32 = (1 << CELLS1) - 1;

fn bits(mut word: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if word == 0 {
            return None;
        }
        let at = word.trailing_zeros();
        word &= word - 1;
        Some(at as usize)
    })
}

#[derive(Default, Clone, Copy)]
struct EdgeRow {
    mask: u32,
    first: u32,
}

impl EdgeRow {
    fn index(self, x: usize) -> Option<usize> {
        let bit = 1 << x;
        (self.mask & bit != 0)
            .then(|| crate::num::usize32(self.first + (self.mask & (bit - 1)).count_ones()))
    }
}

/// A chunk's mesh, in its own frame (its corner at zero), and the region
/// slot most of its vertices are painted by. `None` where no surface
/// crosses it (a chunk whose middle is farther from any surface than its
/// own side is known empty from that one sample).
pub fn mesh(field: &impl Local, cell: f32) -> (Option<ColoredMesh>, Option<u32>) {
    let s = CHUNK_SAMPLES;
    // One sample at the middle first: a chunk deep in air or in solid.
    let side = cell * crate::num::count(s - 1);
    let middle = Vec3::splat(side * 0.5 - cell);
    if field.d(middle, cell).abs() > side {
        return (None, None);
    }
    let mut values = vec![0.0f32; s * s * s];
    let mut signs = [[0_u32; CHUNK_SAMPLES]; CHUNK_SAMPLES];
    for (k, slab) in signs.iter_mut().enumerate() {
        for (j, row) in slab.iter_mut().enumerate() {
            for i in 0..s {
                let g = [i, j, k];
                let d = field.d(point(g, cell), cell);
                *row |= u32::from(d < 0.0) << i;
                if let Some(v) = values.get_mut(flat(g)) {
                    *v = d;
                }
            }
        }
    }
    let value = |g: [usize; 3]| values.get(flat(g)).copied();
    let mut edges = Vec::new();
    let mut rows = [[[EdgeRow::default(); 3]; CHUNK_SAMPLES]; CHUNK_SAMPLES];
    for (k, slab) in signs.iter().enumerate() {
        for (j, &here) in slab.iter().enumerate() {
            // XOR the two endpoint rows. At a positive boundary there
            // is no next row, so there are no crossings along that axis.
            let masks = [
                (here ^ (here >> 1)) & CELL_MASK,
                here ^ slab.get(j + 1).copied().unwrap_or(here),
                here ^ signs
                    .get(k + 1)
                    .and_then(|next| next.get(j))
                    .copied()
                    .unwrap_or(here),
            ];
            let Some(row) = rows.get_mut(k).and_then(|r| r.get_mut(j)) else {
                continue;
            };
            for (axis, (slot, mask)) in row.iter_mut().zip(masks).enumerate() {
                *slot = EdgeRow {
                    mask,
                    first: crate::num::index32(edges.len()),
                };
                for i in bits(mask) {
                    let g = [i, j, k];
                    let mut h = g;
                    if let Some(c) = h.get_mut(axis) {
                        *c += 1;
                    }
                    let (Some(a), Some(b)) = (value(g), value(h)) else {
                        continue;
                    };
                    edges.push(crossing(field, g, h, a, b, cell));
                }
            }
        }
    }
    if edges.is_empty() {
        return (None, None);
    }
    // A cell row touches twelve edge rows. Gather in the same order as
    // CELL_EDGES so the tangent-plane reduction keeps its rounding.
    let c = CELLS1;
    let cell_index = |g: [usize; 3]| (g[2] * c + g[1]) * c + g[0];
    let mut vertex_of = vec![u32::MAX; c * c * c];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colours = Vec::new();
    let mut painted: HashMap<u32, u32> = HashMap::new();
    let mut crossings = Vec::with_capacity(12);
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for k in 0..c {
        for j in 0..c {
            let row = |y: usize, z: usize| {
                rows.get(z)
                    .and_then(|r| r.get(y))
                    .copied()
                    .unwrap_or_default()
            };
            let mut active = 0;
            let gather = CELL_EDGES.map(|([x, y, z], axis)| {
                let part = row(j + y, k + z).get(axis).copied().unwrap_or_default();
                active |= part.mask >> x;
                (part, x)
            });
            let origin = row(j, k);
            for i in bits(active & CELL_MASK) {
                let g = [i, j, k];
                crossings.clear();
                for (part, x) in gather {
                    if let Some(e) = part.index(i + x).and_then(|n| edges.get(n)) {
                        crossings.push(*e);
                    }
                }
                let (vertex, normal, colour, region) = vertex(field, g, &crossings, cell);
                if let Some(slot) = vertex_of.get_mut(cell_index(g)) {
                    *slot = crate::num::index32(positions.len());
                }
                positions.push(vertex);
                normals.push(normal);
                colours.push(colour);
                if region != NO_WORLD {
                    *painted.entry(region).or_default() += 1;
                }
                // This is the last of the four vertices about each of
                // the three edges starting at g. Emit its quads now.
                if i == 0 || j == 0 || k == 0 {
                    continue;
                }
                let Some(here) = value(g) else { continue };
                for (axis, part) in origin.iter().enumerate() {
                    if part.mask & (1 << i) == 0 {
                        continue;
                    }
                    let around: [[usize; 3]; 4] = match axis {
                        0 => [[i, j - 1, k - 1], [i, j, k - 1], [i, j, k], [i, j - 1, k]],
                        1 => [[i - 1, j, k - 1], [i, j, k - 1], [i, j, k], [i - 1, j, k]],
                        _ => [[i - 1, j - 1, k], [i, j - 1, k], [i, j, k], [i - 1, j, k]],
                    };
                    let quad =
                        around.map(|g| vertex_of.get(cell_index(g)).copied().unwrap_or(u32::MAX));
                    let at = |v: u32| positions.get(crate::num::usize32(v)).copied();
                    let [Some(pa), Some(pb), Some(pc), Some(pd)] = quad.map(at) else {
                        continue;
                    };
                    let mut outward = Vec3::ZERO;
                    if let Some(o) = outward.as_mut().get_mut(axis) {
                        *o = if here < 0.0 { 1.0 } else { -1.0 };
                    }
                    let [a, b, cc, d] = quad;
                    let facing = (pb - pa).cross(pc - pa).dot(outward)
                        + (pc - pa).cross(pd - pa).dot(outward);
                    if facing >= 0.0 {
                        triangles.extend([[a, b, cc], [a, cc, d]]);
                    } else {
                        triangles.extend([[a, cc, b], [a, d, cc]]);
                    }
                }
            }
        }
    }
    // A surface through the grid's own points can leave triangles of no
    // area: they draw nothing and are no shape to collide with.
    triangles.retain(|t| {
        let [Some(a), Some(b), Some(c)] = t.map(|v| positions.get(crate::num::usize32(v))) else {
            return false;
        };
        (*b - *a).cross(*c - *a).length_squared() > 1e-8
    });
    let region = painted
        .into_iter()
        .max_by_key(|(slot, count)| (*count, std::cmp::Reverse(*slot)))
        .map(|(slot, _)| slot);
    (
        ColoredMesh::new(positions, triangles, colours, Some(normals)),
        region,
    )
}

/// Where the surface crosses the edge from sample `g` to `h` (the field
/// `va` and `vb` there), found by four steps of false position from the
/// straight line's guess, and the field's gradient there.
fn crossing(
    field: &impl Local,
    g: [usize; 3],
    h: [usize; 3],
    va: f32,
    vb: f32,
    cell: f32,
) -> (Vec3, Vec3) {
    let (mut a, mut b) = (point(g, cell), point(h, cell));
    let (mut da, mut db) = (va, vb);
    let mut x = a + (b - a) * (va / (va - vb));
    for _ in 0..4 {
        let d = field.d(x, cell);
        if (d < 0.0) == (da < 0.0) {
            a = x;
            da = d;
        } else {
            b = x;
            db = d;
        }
        x = a + (b - a) * (da / (da - db)).clamp(0.0, 1.0);
    }
    let tap = cell * 0.1;
    let grad = TETRA
        .iter()
        .fold(Vec3::ZERO, |n, t| n + *t * field.d(x + *t * tap, cell));
    (x, grad.normalize_or_zero())
}

/// Cell `g`'s vertex from its edges' `crossings`: its point, its normal,
/// its colour and the region painting it.
fn vertex(
    field: &impl Local,
    g: [usize; 3],
    crossings: &[(Vec3, Vec3)],
    cell: f32,
) -> (Vec3, Vec3, [f32; 4], u32) {
    let count = crate::num::count(crossings.len());
    let mass = crossings.iter().fold(Vec3::ZERO, |s, c| s + c.0) / count;
    let face = crossings.iter().fold(Vec3::ZERO, |s, c| s + c.1);
    // Least squares against every tangent plane, pulled a little toward
    // the crossings' mass point, kept in the cell.
    let lambda = 0.05;
    let mut m = Mat3::from_diagonal(Vec3::splat(lambda));
    let mut rhs = Vec3::ZERO;
    for (p, n) in crossings {
        if *n == Vec3::ZERO {
            continue;
        }
        m += Mat3::from_cols(*n * n.x, *n * n.y, *n * n.z);
        rhs += *n * n.dot(*p - mass);
    }
    let mut at = mass + m.inverse() * rhs;
    if !at.is_finite() {
        at = mass;
    }
    let lo = point(g, cell);
    at = at.clamp(lo, lo + Vec3::splat(cell));
    // From the vertex: the gradient's four taps, the paint a little
    // inside, the field at the vertex, and two taps out along the normal
    // for its occlusion.
    let tap = cell * 0.5;
    let grad = TETRA
        .iter()
        .fold(Vec3::ZERO, |n, t| n + *t * field.d(at + *t * tap, cell));
    let normal = grad
        .try_normalize()
        .unwrap_or_else(|| face.normalize_or(Vec3::Y));
    let mut paint = field.met(at - normal * cell * 0.2, cell);
    let here = field.met(at, cell);
    if paint.region == NO_WORLD {
        paint.region = here.region;
        paint.other = here.other;
        paint.share = here.share;
    }
    let taps = [
        field.d(at + normal * cell * 0.6, cell),
        field.d(at + normal * cell * 1.2, cell),
    ];
    let colour = if paint.region == NO_WORLD {
        [0.2, 0.2, 0.2, 1.0]
    } else {
        field.colour(&paint, field.occlusion(here.probe.d, taps, cell))
    };
    (at, normal, colour, paint.region)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field given as a distance function, painted one colour.
    struct Shape<F: Fn(Vec3) -> f32>(F);

    impl<F: Fn(Vec3) -> f32> Local for Shape<F> {
        fn met(&self, p: Vec3, _cell: f32) -> Met {
            Met {
                probe: Probe {
                    d: (self.0)(p),
                    tone: 0.5,
                    glow: 0.0,
                },
                region: 0,
                other: NO_WORLD,
                share: 0.0,
            }
        }

        fn colour(&self, _paint: &Met, ao: f32) -> [f32; 4] {
            [ao, ao, ao, 1.0]
        }
    }

    /// A ball's mesh lies on the ball, its normals point out of it, and
    /// its triangles face out.
    #[test]
    fn a_ball_is_meshed_on_its_surface_facing_out() {
        let centre = Vec3::new(15.0, 17.0, 14.0);
        let ball = Shape(move |p: Vec3| (p - centre).length() - 9.0);
        let (mesh, region) = mesh(&ball, 2.0);
        assert_eq!(region, Some(0));
        let Some(mesh) = mesh else {
            panic!("no mesh");
        };
        assert!(mesh.triangles().len() > 100);
        for p in mesh.positions() {
            let off = ((*p - centre).length() - 9.0).abs();
            assert!(off < 0.15, "{p} is {off} m off the ball");
        }
        let normals = mesh.normals().unwrap_or(&[]);
        for (p, n) in mesh.positions().iter().zip(normals) {
            assert!(n.dot((*p - centre).normalize()) > 0.95, "{n} at {p}");
        }
        for [a, b, c] in mesh.corners() {
            let face = (b - a).cross(c - a);
            assert!(face.dot((a + b + c) / 3.0 - centre) > 0.0);
        }
    }

    /// A box's edge is kept sharp: some vertices lie on the crease where
    /// two of its faces meet, not rounded off it.
    #[test]
    fn a_crease_keeps_its_edge() {
        let (lo, hi) = (Vec3::new(5.3, 6.1, 4.7), Vec3::new(25.2, 24.4, 26.9));
        let cuboid = Shape(move |p: Vec3| {
            let c = (lo + hi) * 0.5;
            let q = (p - c).abs() - (hi - lo) * 0.5;
            q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
        });
        let (mesh, _) = mesh(&cuboid, 2.0);
        let Some(mesh) = mesh else {
            panic!("no mesh");
        };
        let on_edge = mesh
            .positions()
            .iter()
            .filter(|p| (p.x - hi.x).abs() < 0.05 && (p.y - hi.y).abs() < 0.05)
            .count();
        assert!(on_edge >= 6, "{on_edge} vertices on the crease");
    }

    /// Alternate signs along every axis. Every cell needs all twelve
    /// crossings, and each interior edge must produce a whole quad.
    #[test]
    fn full_rows_keep_the_first_and_last_edges() {
        use crate::num::Portable;
        let field = Shape(|p: Vec3| {
            let wave = |x: f32| (x * std::f32::consts::PI).pcos();
            wave(p.x) * wave(p.y) * wave(p.z)
        });
        let (mesh, _) = mesh(&field, 1.0);
        let mesh = mesh.expect("all cells crossed");
        assert_eq!(mesh.positions().len(), CELLS1.pow(3));
        assert_eq!(mesh.triangles().len(), 6 * (CELLS1 - 1).pow(3));
    }

    /// Air and solid give no mesh.
    #[test]
    fn nothing_crossing_is_no_mesh() {
        assert!(mesh(&Shape(|_| 1000.0), 2.0).0.is_none());
        assert!(mesh(&Shape(|_| -1000.0), 2.0).0.is_none());
        assert!(mesh(&Shape(|p: Vec3| p.y + 100.0), 2.0).0.is_none());
    }
}
