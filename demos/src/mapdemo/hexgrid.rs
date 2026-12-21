//! A discrete global grid: the Goldberg polyhedron dual to a geodesic
//! icosphere (frequency [`FREQ`]): hexagons everywhere except twelve
//! pentagons at the icosahedron's corners. Each cell becomes a prism
//! (a cap and its side walls) that the shader lifts by data.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::collections::HashMap;

pub const FREQ: usize = 36;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HexVertex {
    /// Unit direction of this corner (aspect frame), 1 on the cap / 0 at the base.
    pub dir: [f32; 4],
    /// The cell's centre direction, and 1 on the cap face, 0 on a wall.
    pub center: [f32; 4],
}

pub struct HexGrid {
    pub vertices: Vec<HexVertex>,
    pub cells: usize,
}

fn icosahedron() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let p = (1.0 + 5f32.sqrt()) / 2.0;
    let v: Vec<Vec3> = [
        (-1.0, p, 0.0),
        (1.0, p, 0.0),
        (-1.0, -p, 0.0),
        (1.0, -p, 0.0),
        (0.0, -1.0, p),
        (0.0, 1.0, p),
        (0.0, -1.0, -p),
        (0.0, 1.0, -p),
        (p, 0.0, -1.0),
        (p, 0.0, 1.0),
        (-p, 0.0, -1.0),
        (-p, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let f = vec![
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
    (v, f)
}

impl HexGrid {
    pub fn new() -> HexGrid {
        let (iv, ifaces) = icosahedron();
        let mut points: Vec<Vec3> = Vec::new();
        let mut index: HashMap<(i64, i64, i64), usize> = HashMap::new();
        let mut key_of = |p: Vec3, points: &mut Vec<Vec3>| -> usize {
            let k = (
                (p.x * 1e5).round() as i64,
                (p.y * 1e5).round() as i64,
                (p.z * 1e5).round() as i64,
            );
            *index.entry(k).or_insert_with(|| {
                points.push(p);
                points.len() - 1
            })
        };
        // Geodesic triangles.
        let mut tris: Vec<[usize; 3]> = Vec::new();
        let n = FREQ;
        for f in &ifaces {
            let (Some(&a), Some(&b), Some(&c)) = (iv.get(f[0]), iv.get(f[1]), iv.get(f[2])) else {
                continue;
            };
            let at = |i: usize, j: usize| -> Vec3 {
                (a + (b - a) * (i as f32 / n as f32) + (c - b) * (j as f32 / n as f32)).normalize()
            };
            let mut id = vec![vec![0usize; n + 1]; n + 1];
            for i in 0..=n {
                for j in 0..=i {
                    let k = key_of(at(i, j), &mut points);
                    if let Some(slot) = id.get_mut(i).and_then(|r| r.get_mut(j)) {
                        *slot = k;
                    }
                }
            }
            let g = |i: usize, j: usize| id.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0);
            for i in 0..n {
                for j in 0..=i {
                    tris.push([g(i, j), g(i + 1, j), g(i + 1, j + 1)]);
                    if j < i {
                        tris.push([g(i, j), g(i + 1, j + 1), g(i, j + 1)]);
                    }
                }
            }
        }
        // The dual: each point's cell is the ring of its triangles' centres.
        let mut around: Vec<Vec<Vec3>> = vec![Vec::new(); points.len()];
        for t in &tris {
            let c = t
                .iter()
                .filter_map(|&i| points.get(i))
                .fold(Vec3::ZERO, |s, p| s + *p)
                .normalize();
            for &i in t {
                if let Some(list) = around.get_mut(i) {
                    list.push(c);
                }
            }
        }
        let mut vertices = Vec::new();
        for (center, ring) in points.iter().zip(around.iter_mut()) {
            let e1 = center.any_orthonormal_vector();
            let e2 = center.cross(e1);
            ring.sort_by(|a, b| {
                let aa = a.dot(e2).atan2(a.dot(e1));
                let bb = b.dot(e2).atan2(b.dot(e1));
                aa.total_cmp(&bb)
            });
            // Shrink each cell a little so the gaps read as a grid.
            let corners: Vec<Vec3> = ring.iter().map(|p| (*center + (*p - *center) * 0.88).normalize()).collect();
            let c4 = center.extend(1.0).to_array();
            let w4 = [center.x, center.y, center.z, 0.0];
            let k = corners.len();
            for i in 0..k {
                let (Some(&a), Some(&b)) = (corners.get(i), corners.get((i + 1) % k)) else {
                    continue;
                };
                let v = |p: Vec3, top: f32, c: [f32; 4]| HexVertex {
                    dir: [p.x, p.y, p.z, top],
                    center: c,
                };
                // Cap.
                vertices.extend_from_slice(&[v(*center, 1.0, c4), v(a, 1.0, c4), v(b, 1.0, c4)]);
                // Wall.
                vertices.extend_from_slice(&[
                    v(a, 0.0, w4),
                    v(b, 0.0, w4),
                    v(b, 1.0, w4),
                    v(a, 0.0, w4),
                    v(b, 1.0, w4),
                    v(a, 1.0, w4),
                ]);
            }
        }
        HexGrid {
            cells: points.len(),
            vertices,
        }
    }
}
