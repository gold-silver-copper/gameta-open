//! What the systems found gives way (`Physics::give_way`): burn rows
//! stepped down and burnt through (the fire), and the load's failures, each
//! applied and what is no longer held released (`voxphys::Physics::release`).

use glam::{IVec3, Vec3};

use crate::{BodyId, Key, Owner, Physics};

/// How matter gave way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum How {
    /// An insulating coat was stripped off its voxel.
    Stripped,
    /// A link sheared through, a slab snapped bent, a hanger pulled apart:
    /// their faces cracked.
    Sheared,
    Bent,
    Torn,
    /// A stack's section crushed, or a segment of it buckled: its voxels
    /// knocked out (a gap), each told.
    Crushed,
    Buckled,
    /// A burning voxel stepped down a burn row as its fuel went (to its
    /// char at the last).
    Charred,
    /// A burning voxel with no char burnt through: knocked out.
    BurntOut,
    /// Matter past the temperature it falls out at (`Gives` into nothing:
    /// glass out of its frame): knocked out.
    FellOut,
}

/// Matter that gave way in the last step: whose voxel, where (its middle
/// in the world), how, how far over what it takes (its utilisation; 0
/// where none is read) and its temperature (°C).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gave {
    pub owner: Owner,
    pub voxel: IVec3,
    pub at: Vec3,
    pub how: How,
    pub utilisation: f32,
    pub temperature_c: f32,
}

impl<K: Key> Physics<K> {
    /// Applies what the last step found, to the owners `of` takes: burn
    /// rows stepped down and burn-throughs knocked out (the fire), then
    /// load failures (the faces of what failed cracked, the gaps of what
    /// crushed or buckled knocked out); each piece no longer held then
    /// released (`release`) round every change. Gives the new bodies, the
    /// fire's then the load's, each in owner order.
    pub fn give_way(
        &mut self,
        of: impl Fn(Owner) -> bool,
        mut fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let mut made = self.fire_give_way(&of, &mut fresh);
        made.extend(self.load_give_way(&of, &mut fresh));
        made
    }

    /// What gave way in the last step, in (owner, voxel) order.
    pub fn gave(&self) -> &[Gave] {
        &self.gave
    }
}
