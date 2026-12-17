//! Putting the vehicles' and riders' looks together from `mesh::build`'s shapes, each written
//! where it sits in the vehicle's own frame (x right, y up, forward -z): one coloured mesh per
//! carrier and finish, pods along the vehicle, and struts whose pieces ride their ends.

use crate::look::{Finish, Mesh, Painted};
use ::mesh::build::{Build, pod};
use glam::Vec3;
use std::collections::BTreeMap;

/// The finished mesh in one finish.
pub fn coloured(b: Build, finish: Finish) -> Mesh {
    let colour = finish.colour();
    Mesh {
        vertices: (b.vertices.iter())
            .map(|c| Painted {
                p: c.p,
                n: c.n,
                colour,
            })
            .collect(),
        indices: b.indices,
    }
}

/// A pod running along the vehicle, from a list of (z, y, half width, half height, power), to
/// the right of the middle by `x`.
pub fn lengthwise(b: &mut Build, x: f32, stations: &[(f32, f32, f32, f32, f32)]) {
    let stations: Vec<(Vec3, Vec3)> = stations
        .iter()
        .map(|&(z, y, hx, hy, power)| (Vec3::new(x, y, z), Vec3::new(hx, hy, power)))
        .collect();
    pod(b, &stations, (Vec3::X, Vec3::Y), 16);
}

/// A piece of a part between two bodies: riding its first end, its second, or spanning them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Piece {
    First,
    Second,
    Span,
}

/// Joins a strut's pieces into one mesh, and says how much each vertex rides the first end: a
/// spanning piece shares out along the line from `from` (wholly on the first end) to `to`
/// (wholly on the second), which for a spring are its seats, so it stays on them.
pub fn strut_mesh(pieces: [Option<Mesh>; 3], from: Vec3, to: Vec3) -> (Mesh, Vec<f32>) {
    let [one, two, span] = pieces;
    let first = from;
    let line = to - from;
    let length2 = line.length_squared().max(1e-9);
    let mut mesh = Mesh::default();
    let mut shares = Vec::new();
    for (piece, share) in [(one, Some(1.0)), (two, Some(0.0)), (span, None)] {
        let Some(piece) = piece else { continue };
        shares.extend(piece.vertices.iter().map(|v| {
            share.unwrap_or_else(|| 1.0 - ((v.p - first).dot(line) / length2).clamp(0.0, 1.0))
        }));
        mesh.join(&piece);
    }
    (mesh, shares)
}

/// All the parts, as they are put together: one mesh for each carrier and finish.
#[derive(Debug, Clone)]
pub struct Kit<On: Ord + Copy>(BTreeMap<(On, Finish), Build>);

impl<On: Ord + Copy> Default for Kit<On> {
    fn default() -> Self {
        Kit(BTreeMap::new())
    }
}

impl<On: Ord + Copy> Kit<On> {
    pub fn on(&mut self, body: On, finish: Finish) -> &mut Build {
        self.0.entry((body, finish)).or_default()
    }

    /// One coloured mesh per carrier.
    pub fn meshes(self) -> BTreeMap<On, Mesh> {
        let mut out: BTreeMap<On, Mesh> = BTreeMap::new();
        for ((on, finish), b) in self.0 {
            out.entry(on).or_default().join(&coloured(b, finish));
        }
        out
    }
}
