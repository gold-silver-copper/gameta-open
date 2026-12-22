#![allow(dead_code)]

use glam::IVec3;
use voxphys::Surface;
use voxphys::matter::{MaterialId, Object, Voxel};

pub const STEP: f32 = 1.0 / 120.0;

pub fn surface(friction: f32, restitution: f32) -> Surface {
    Surface {
        friction,
        restitution,
        rolling: 0.0,
    }
}

/// A solid box of `n` voxels of side `voxel_m` and material `m`, corner at origin.
pub fn box_object(n: IVec3, voxel_m: f32, m: MaterialId) -> Object {
    let mut o = Object::new(voxel_m);
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(m, 0)));
            }
        }
    }
    o
}
