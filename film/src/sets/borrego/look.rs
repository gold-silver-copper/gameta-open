//! Meshes and poses for things drawn in the desert: static geometry for town buildings and street
//! furniture, and GPU-resident carried meshes placed each frame by pose.

use glam::{DQuat, DVec3, Quat, Vec3};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where a piece is and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: DVec3,
    pub rot: DQuat,
}

impl Pose {
    /// A point given in this pose's frame, in the world.
    pub fn apply(&self, local: DVec3) -> DVec3 {
        self.pos + self.rot * local
    }
}

/// A triangle mesh in its own frame, with sRGB colours.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colours: Vec<[u8; 4]>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    pub(crate) fn vertex(&mut self, p: Vec3, n: Vec3, colour: [u8; 4]) -> u32 {
        self.positions.push(p);
        self.normals.push(n);
        self.colours.push(colour);
        self.positions.len() as u32 - 1
    }

    /// A closed cylinder about the X axis, `half` either side of the origin: a wheel. The tread
    /// alternates `tread` and `dark` in knobs, so its turning shows.
    pub fn wheel(r: f32, half: f32, sides: usize, tread: [u8; 4], dark: [u8; 4]) -> Mesh {
        let mut m = Mesh::default();
        let side = ::mesh::cylinder(-Vec3::X * half, Vec3::X * 2.0 * half, (r, r), sides);
        for (i, q) in side.into_iter().enumerate() {
            let colour = if i % 2 == 0 { tread } else { dark };
            crate::sets::borrego::mesh::face(&mut m, q.map(|c| c.p), colour);
        }
        for s in [-1.0, 1.0] {
            for t in ::mesh::disc(Vec3::X * half * s, Vec3::X * s, r * 0.999, sides) {
                crate::sets::borrego::mesh::add(&mut m, t, dark);
            }
        }
        m
    }
}

/// A mesh carried rigidly by a body, in the body's frame. The renderer keeps it on the GPU,
/// known by `id`, and moves it there each frame, so it is never rebuilt on the CPU.
#[derive(Debug)]
pub struct Carried {
    pub id: u64,
    pub mesh: Mesh,
}

impl Carried {
    pub fn new(mesh: Mesh) -> Arc<Carried> {
        Arc::new(Carried {
            id: next_id(),
            mesh,
        })
    }
}

/// A number no other mesh the GPU keeps has.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A carried mesh as drawn this frame: turned by `turn`, then moved to `at`.
#[derive(Clone, Debug)]
pub struct Placed {
    pub mesh: Arc<Carried>,
    pub turn: Quat,
    pub at: Vec3,
}
