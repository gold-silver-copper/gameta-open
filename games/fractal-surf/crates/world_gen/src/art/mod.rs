//! The world's art: its noise and palettes (`field`), and the mesh and
//! material family the world is drawn in.
//!
//! Nothing here knows about Bevy or about the world generator.

// Generation is the same bits on every platform (`crate::num::Portable`).
#![deny(clippy::disallowed_methods)]

use glam::Vec3;

pub mod field;

/// One drawn mesh of the world: positions (world space, or relative to
/// the solid it is), triangles wound counter-clockwise seen from the
/// outside -- the renderer culls back faces, so every surface has one
/// visible side -- a colour on every position and, when its maker knows
/// them (a field's gradient, so both sides of a chunk seam shade alike), a
/// normal on every position.
///
/// Built only by [`ColoredMesh::new`], so a mesh in hand has a triangle,
/// every point finite, every corner naming one of its points, and its
/// colours (and normals) one per point: nothing downstream checks again.
#[derive(Debug, Clone, PartialEq)]
pub struct ColoredMesh {
    positions: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    colors: Vec<[f32; 4]>,
    normals: Option<Vec<Vec3>>,
}

impl ColoredMesh {
    /// The mesh, or `None` for one with no triangle, a point that is not
    /// finite, a corner past the last point, or colours (or normals) that
    /// are not one per point.
    pub fn new(
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
        colors: Vec<[f32; 4]>,
        normals: Option<Vec<Vec3>>,
    ) -> Option<Self> {
        let points = positions.len();
        (whole(&positions, &triangles)
            && colors.len() == points
            && normals.as_ref().is_none_or(|n| n.len() == points))
        .then_some(Self {
            positions,
            triangles,
            colors,
            normals,
        })
    }

    pub fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Its triangles as one list of indices, three a triangle, as a
    /// renderer or a collider takes them.
    pub fn indices(&self) -> &[u32] {
        self.triangles.as_flattened()
    }

    pub fn colors(&self) -> &[[f32; 4]] {
        &self.colors
    }

    pub fn normals(&self) -> Option<&[Vec3]> {
        self.normals.as_deref()
    }

    /// Each triangle's corners, in order.
    pub fn corners(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        // Every corner names a point (`new`): none is skipped.
        self.triangles.iter().filter_map(|t| {
            let [a, b, c] = t.map(|i| self.positions.get(crate::num::usize32(i)).copied());
            Some([a?, b?, c?])
        })
    }
}

/// The material families of the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MaterialFamily {
    #[default]
    Rock,
    Organic,
    Built,
    Void,
    Paper,
    Crystal,
    /// Standing water and waterlogged ground: near-mirror, sky-lit.
    Wet,
    /// Open sea: a moving surface, deep and glinting, never stood on.
    Water,
    /// A cloud floor: soft, bright, sun-lit from above, never stood on.
    Cloud,
    /// Curtain-wall glass: a grid of floors and mullions computed from world
    /// position, some windows lit; roofs stay plain.
    Glass,
    /// Bark: deep vertical grooves and a fibrous grain along the trunk.
    Bark,
    /// Lit edges: dark faces whose creases glow, the fractal's own light.
    Edge,
    /// A gas giant's atmosphere: latitude bands, turbulent and slow.
    Gas,
    /// A planetary ring: banded dust, translucent -- visibly not solid.
    Ring,
    /// A light: neon, a warning beacon, a street's glow. Emits its own
    /// colour at a fixed on-screen brightness whatever the camera's
    /// exposure -- visibly not solid.
    Light,
}

/// Whether `triangles` are a mesh of `positions`: one at least, every
/// point finite, every corner naming one.
fn whole(positions: &[Vec3], triangles: &[[u32; 3]]) -> bool {
    !triangles.is_empty()
        && positions.iter().all(|p| p.is_finite())
        && triangles
            .as_flattened()
            .iter()
            .all(|&i| crate::num::usize32(i) < positions.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one gate every world mesh passes: a triangle, finite points,
    /// corners that name them, a colour (and a normal, if any) on each.
    #[test]
    fn a_colored_mesh_is_whole_triangles_coloured_point_by_point() {
        let points = vec![Vec3::ZERO, Vec3::X, Vec3::Z];
        let mesh = |points: Vec<Vec3>, triangles, colors, normals| {
            ColoredMesh::new(points, triangles, colors, normals).is_some()
        };
        let white = vec![[1.0; 4]; 3];
        assert!(mesh(points.clone(), vec![[0, 2, 1]], white.clone(), None));
        assert!(
            !mesh(points.clone(), vec![], white.clone(), None),
            "no triangle"
        );
        assert!(
            !mesh(points.clone(), vec![[0, 2, 3]], white.clone(), None),
            "a corner past the end"
        );
        assert!(
            !mesh(points.clone(), vec![[0, 2, 1]], vec![[1.0; 4]; 2], None),
            "a colour short"
        );
        assert!(
            !mesh(
                points.clone(),
                vec![[0, 2, 1]],
                white.clone(),
                Some(vec![Vec3::Y])
            ),
            "normals short"
        );
        let stray = vec![Vec3::ZERO, Vec3::X, Vec3::NAN];
        assert!(
            !mesh(stray, vec![[0, 2, 1]], white, None),
            "a point not finite"
        );
    }
}
