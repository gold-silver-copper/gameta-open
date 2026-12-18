//! The one indexed mesh, whatever its vertex holds.

use crate::{Corner, Quad, Tri};
use glam::{Mat3, Mat4, Vec3};

/// What a mesh needs of its vertex: where it is and the way the surface
/// faces there. Whatever else it carries (colour, material, texture
/// place) is the generator's.
pub trait Vertex: Copy {
    /// Its place and facing.
    fn corner(&self) -> Corner;

    /// The same vertex at `c`'s place, facing `c`'s way.
    fn at(self, c: Corner) -> Self;
}

impl Vertex for Corner {
    fn corner(&self) -> Corner {
        *self
    }

    fn at(self, c: Corner) -> Corner {
        c
    }
}

/// Triangles as index triples into a list of vertices, each wound
/// counter-clockwise seen from its front.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
}

impl<V> Default for Mesh<V> {
    fn default() -> Self {
        Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }
}

impl<V: Vertex> Mesh<V> {
    pub fn new() -> Self {
        Mesh::default()
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The index the next vertex pushed gets.
    pub fn next(&self) -> u32 {
        self.vertices.len() as u32
    }

    /// A triangle as given.
    pub fn tri(&mut self, corners: [V; 3]) {
        let i = self.next();
        self.vertices.extend(corners);
        self.indices.extend([i, i + 1, i + 2]);
    }

    /// A quad from four corners in order round it, counter-clockwise seen
    /// from its front, as given: four vertices and two triangles.
    pub fn quad(&mut self, corners: [V; 4]) {
        let i = self.next();
        self.vertices.extend(corners);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A triangle or a quad given round either way, wound so its front is
    /// the side its corners' normals face. A corner at the place of the one
    /// before it is left out (a quad with a side drawn to a point, a cone's
    /// tip, is the triangle of its other three corners), and what has
    /// fewer than three corners left draws nothing.
    pub fn facing<const N: usize>(&mut self, corners: [V; N]) {
        let facing: Vec3 = corners.iter().map(|v| v.corner().n).sum();
        let wound = crate::normal(&corners.map(|v| v.corner().p));
        let mut corners = corners;
        if wound.dot(facing) < 0.0 {
            // The other way round from the same first corner.
            corners.reverse();
            corners.rotate_right(1);
        }
        let place = |v: &V| v.corner().p;
        let mut kept = corners;
        let mut len = 0;
        for v in corners {
            if len == 0 || kept.get(len - 1).is_none_or(|last| place(last) != place(&v)) {
                if let Some(slot) = kept.get_mut(len) {
                    *slot = v;
                }
                len += 1;
            }
        }
        if len > 1
            && let (Some(first), Some(last)) = (kept.first(), kept.get(len - 1))
            && place(first) == place(last)
        {
            len -= 1;
        }
        match kept.get(..len) {
            Some(&[a, b, c]) => self.tri([a, b, c]),
            Some(&[a, b, c, d]) => self.quad([a, b, c, d]),
            _ => {}
        }
    }

    /// Another mesh's triangles added to this one's.
    /// Does nothing if the combined vertex count would reach `2^32` (where
    /// `u32` indices cannot name every vertex and keep `u32::MAX` out of range).
    pub fn join(&mut self, other: &Mesh<V>) {
        let Some(base) = join_base(self.vertices.len(), other.vertices.len()) else {
            return;
        };
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(
            other
                .indices
                .iter()
                .map(|&i| rebase_index(base, other.vertices.len(), i).unwrap_or(u32::MAX)),
        );
    }

    /// Another mesh's triangles added to this one's, moved by `by` (a turn,
    /// a shift and an even scale: facings are turned and kept unit).
    /// Does nothing if the combined vertex count would reach `2^32`.
    pub fn join_moved(&mut self, other: &Mesh<V>, by: Mat4) {
        let Some(base) = join_base(self.vertices.len(), other.vertices.len()) else {
            return;
        };
        self.vertices.extend(other.vertices.iter().map(|v| {
            let c = v.corner();
            v.at(Corner {
                p: by.transform_point3(c.p),
                n: by.transform_vector3(c.n).normalize_or_zero(),
            })
        }));
        self.indices.extend(
            other
                .indices
                .iter()
                .map(|&i| rebase_index(base, other.vertices.len(), i).unwrap_or(u32::MAX)),
        );
    }

    /// Faces of [`Corner`]s (a [`crate::cuboid`], a [`crate::cylinder`]),
    /// each corner made a vertex by `make` from its place and facing.
    pub fn quads(&mut self, faces: impl IntoIterator<Item = Quad>, make: impl Fn(Vec3, Vec3) -> V) {
        for q in faces {
            self.quad(q.map(|c| make(c.p, c.n)));
        }
    }

    /// A box round `centre` with three half-edges (a right-handed set),
    /// each face outward; `make` makes a corner's vertex from its place and
    /// its face's facing.
    pub fn cuboid(&mut self, centre: Vec3, [x, y, z]: [Vec3; 3], make: impl Fn(Vec3, Vec3) -> V) {
        self.quads(
            crate::cuboid(centre, Vec3::ONE, Mat3::from_cols(x, y, z)),
            make,
        );
    }

    /// A bar of square section `thick` from `a` to `b` (see [`Mesh::cuboid`]).
    pub fn bar(&mut self, a: Vec3, b: Vec3, thick: f32, make: impl Fn(Vec3, Vec3) -> V) {
        let along = (b - a) * 0.5;
        let dir = along.normalize_or(Vec3::Y);
        let side = dir
            .cross(if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
            .normalize_or(Vec3::X);
        let other = side.cross(dir);
        let half = thick * 0.5;
        self.cuboid((a + b) * 0.5, [side * half, along, other * half], make);
    }

    /// Each triangle's three vertices (an index past the last vertex
    /// leaves its triangle out).
    pub fn faces(&self) -> impl Iterator<Item = [V; 3]> + '_ {
        let at = |i: u32| self.vertices.get(i as usize).copied();
        let tris = self.indices.as_chunks::<3>().0.iter();
        tris.filter_map(move |&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]))
    }

    /// Each triangle's corners' places.
    pub fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.faces().map(|t| t.map(|v| v.corner().p))
    }

    /// Each triangle's corners: what the [`crate::check`]s take.
    pub fn corners(&self) -> Vec<Tri> {
        self.faces().map(|t| t.map(|v| v.corner())).collect()
    }
}

/// Checked destination base for joining `other_verts` onto `base` vertices:
/// accepts only combined counts `<= u32::MAX` so every real vertex index is
/// strictly below `u32::MAX` and `u32::MAX` can never alias a real vertex.
fn join_base(base: usize, other_verts: usize) -> Option<usize> {
    let total = base.checked_add(other_verts)?;
    (total <= u32::MAX as usize).then_some(base)
}

/// Rebase `i` from a source mesh of `other_verts` vertices appended at `base`.
/// Returns `None` if the combined vertex count exceeds `u32::MAX` or `i` is
/// out of range for `other_verts`.
fn rebase_index(base: usize, other_verts: usize, i: u32) -> Option<u32> {
    join_base(base, other_verts)?;
    if (i as usize) >= other_verts {
        return None;
    }
    u32::try_from(base.checked_add(i as usize)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_boundary_arithmetic_preserves_index_validity() {
        let cap = u32::MAX as usize;
        // Max valid combined vertex count: u32::MAX (indices 0..u32::MAX).
        assert_eq!(join_base(cap - 2, 2), Some(cap - 2));
        assert_eq!(rebase_index(cap - 2, 2, 0), Some(u32::MAX - 2));
        assert_eq!(rebase_index(cap - 2, 2, 1), Some(u32::MAX - 1));
        // Out-of-range source index stays None (maps to sentinel u32::MAX, which
        // is strictly past total == u32::MAX).
        assert_eq!(rebase_index(cap - 2, 2, 2), None);
        assert_eq!(rebase_index(cap - 2, 2, u32::MAX), None);
        // Combined count reaching 2^32 (where u32::MAX would name a real vertex)
        // is refused before appending.
        assert_eq!(join_base(cap - 2, 3), None);
        assert_eq!(rebase_index(cap - 2, 3, 0), None);
        assert_eq!(join_base(cap, 1), None);
        assert_eq!(join_base(usize::MAX, 1), None);
    }
}
