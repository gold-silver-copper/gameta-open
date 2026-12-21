//! Matter for the things a person is or holds that the engine moves: the
//! block a door's leaf or a thrown grenade is, and the capsule each part
//! of a fallen body is (`crate::ragdoll`).

use glam::{IVec3, Vec3};
use voxphys::matter::{MaterialId, Object, Voxel};

use crate::{content::people::Capsule, map::VOXEL_M};

/// A box of `size` (m: long along x, wide, tall) about its middle, of
/// `material` (a door's leaf, a thrown grenade).
pub fn block(size: Vec3, material: MaterialId) -> Object {
    let mut object = Object::new(VOXEL_M);
    let n = (size / VOXEL_M * 0.5).ceil().as_ivec3().max(IVec3::ONE);
    for z in -n.z..n.z {
        for y in -n.y..n.y {
            for x in -n.x..n.x {
                object.set(IVec3::new(x, y, z), Some(Voxel::new(material, 0)));
            }
        }
    }
    object.forget_edits();
    object
}

/// A capsule about its middle along `axis` (a unit vector) of voxels
/// `voxel_m` a side, of `material`: the voxels whose middles it holds.
pub fn capsule(c: Capsule, axis: Vec3, material: MaterialId, voxel_m: f32) -> Object {
    let mut object = Object::new(voxel_m);
    let half = c.length_m * 0.5;
    let reach = ((half + c.radius_m) / voxel_m).ceil() as i32 + 1;
    for z in -reach..reach {
        for y in -reach..reach {
            for x in -reach..reach {
                let p = IVec3::new(x, y, z);
                let q = object.centre_of(p);
                let along = q.dot(axis).clamp(-half, half);
                if (q - axis * along).length() <= c.radius_m {
                    object.set(p, Some(Voxel::new(material, 0)));
                }
            }
        }
    }
    object.forget_edits();
    object
}
