//! Whether something can be in a view.

use glam::{Mat4, Vec3, Vec4};

/// The planes that bound a view, from its projection times its view
/// matrix in wgpu's clip space: the four sides, and the near plane of
/// reversed depth (`gpu::depth`: depth 1 at the near plane) unless left
/// out. There is no far plane: such a view reaches to infinity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    planes: [Vec4; 5],
}

impl Frustum {
    /// The four sides and the near plane of `view_proj`.
    pub fn new(view_proj: Mat4) -> Frustum {
        let r = |i| view_proj.row(i);
        let (x, y, z, w) = (r(0), r(1), r(2), r(3));
        Frustum {
            // Reversed depth: nearer than the near plane is z > w.
            planes: [w + x, w - x, w + y, w - y, w - z]
                .map(|p| p / p.truncate().length().max(1e-12)),
        }
    }

    /// The four sides of `view_proj` only, any projection: what is behind
    /// the eye counts too (a shadow map's casters between it and the sun).
    pub fn sides(view_proj: Mat4) -> Frustum {
        let mut f = Frustum::new(view_proj);
        if let Some(near) = f.planes.last_mut() {
            *near = Vec4::W;
        }
        f
    }

    /// Whether any of the box from `lo` to `hi` can be in view.
    pub fn sees_box(&self, lo: Vec3, hi: Vec3) -> bool {
        self.planes.iter().all(|p| {
            // The box's corner furthest along the plane's normal.
            let far = Vec3::select(p.truncate().cmpge(Vec3::ZERO), hi, lo);
            p.truncate().dot(far) + p.w >= 0.0
        })
    }

    /// Whether any of the sphere round `c` of radius `r` can be in view.
    pub fn sees_sphere(&self, c: Vec3, r: f32) -> bool {
        self.planes.iter().all(|p| p.truncate().dot(c) + p.w >= -r)
    }
}
