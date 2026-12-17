//! The seven primitive meshes, in one vertex and one index list. All but
//! the box and the card are lathes: a profile turned round the y axis.

use super::draw::Shape;
use std::f32::consts::{FRAC_PI_2, TAU};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
}

/// Every shape's vertices and indices, and where each shape's indices are.
pub struct Meshes {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    ranges: Vec<(Shape, u32, u32)>,
}

/// A profile point: radius, height, and the outward normal there.
type Point = (f32, f32, f32, f32);

impl Meshes {
    pub fn build() -> Meshes {
        let mut m = Meshes {
            vertices: Vec::new(),
            indices: Vec::new(),
            ranges: Vec::new(),
        };
        for shape in Shape::ALL {
            let first = m.indices.len() as u32;
            match shape {
                Shape::Cube => m.cube(),
                Shape::Card => m.card(),
                Shape::Ball => m.lathe(&ball(), 20),
                Shape::Rod => m.lathe(&rod(), 18),
                Shape::Limb => m.lathe(&limb(), 14),
                Shape::Ring => m.lathe(&ring(), 28),
                Shape::Cone => m.lathe(&cone(), 18),
            }
            m.ranges
                .push((shape, first, m.indices.len() as u32 - first));
        }
        m
    }

    /// The first index of `shape` and how many it has.
    pub fn range(&self, shape: Shape) -> (u32, u32) {
        self.ranges
            .iter()
            .find(|(s, ..)| *s == shape)
            .map_or((0, 0), |&(_, first, count)| (first, count))
    }

    fn lathe(&mut self, profile: &[Point], segs: u32) {
        let base = self.vertices.len() as u32;
        let rows = profile.len() as u32;
        for i in 0..=segs {
            let (s, c) = (i as f32 / segs as f32 * TAU).sin_cos();
            for &(r, y, nr, ny) in profile {
                self.vertices.push(Vertex {
                    pos: [r * c, y, r * s],
                    nrm: [nr * c, ny, nr * s],
                });
            }
        }
        for i in 0..segs {
            for j in 0..rows.saturating_sub(1) {
                let a = base + i * rows + j;
                let b = a + rows;
                self.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }

    fn cube(&mut self) {
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        for (n, u, v) in faces {
            let base = self.vertices.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let at = |k: usize| {
                    let pick = |a: [f32; 3]| a.get(k).copied().unwrap_or(0.0);
                    pick(n) + pick(u) * su + pick(v) * sv
                };
                self.vertices.push(Vertex {
                    pos: [at(0), at(1), at(2)],
                    nrm: n,
                });
            }
            self.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn card(&mut self) {
        let base = self.vertices.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.vertices.push(Vertex {
                pos: [x, y, 0.0],
                nrm: [0.0, 0.0, 1.0],
            });
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

fn ball() -> Vec<Point> {
    (0..=12)
        .map(|j| {
            let (s, c) = (j as f32 / 12.0 * 2.0 * FRAC_PI_2 - FRAC_PI_2).sin_cos();
            (c, s, c, s)
        })
        .collect()
}

fn rod() -> Vec<Point> {
    vec![
        (0.0, -1.0, 0.0, -1.0),
        (1.0, -1.0, 0.0, -1.0),
        (1.0, -1.0, 1.0, 0.0),
        (1.0, 1.0, 1.0, 0.0),
        (1.0, 1.0, 0.0, 1.0),
        (0.0, 1.0, 0.0, 1.0),
    ]
}

/// A capsule a fifth narrower at its far end.
fn limb() -> Vec<Point> {
    let mut p = Vec::new();
    for j in 0..=5 {
        let (s, c) = (j as f32 / 5.0 * FRAC_PI_2 - FRAC_PI_2).sin_cos();
        p.push((c, -0.8 + s * 0.2, c, s));
    }
    for j in 0..=5 {
        let (s, c) = (j as f32 / 5.0 * FRAC_PI_2).sin_cos();
        p.push((c * 0.8, 0.8 + s * 0.2, c, s));
    }
    p
}

fn ring() -> Vec<Point> {
    (0..=12)
        .map(|j| {
            let (s, c) = (j as f32 / 12.0 * TAU).sin_cos();
            (1.0 + 0.125 * c, 0.125 * s, c, s)
        })
        .collect()
}

fn cone() -> Vec<Point> {
    vec![
        (0.0, -1.0, 0.0, -1.0),
        (1.0, -1.0, 0.0, -1.0),
        (1.0, -1.0, 0.9, 0.45),
        (0.0, 1.0, 0.9, 0.45),
    ]
}
