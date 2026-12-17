//! What rides on the physics and is told of what it does (`Hooks`): the
//! matter's systems (heat, air, liquids, fire, load: the `voxphys-systems`
//! crate) keep their state beside a physics and are called at fixed points
//! of its step and of its edits. The physics alone is its own host, every
//! hook nothing.

use std::collections::BTreeSet;

use glam::IVec3;
use voxphys_matter::Object;

use crate::{BodyId, Key, Kind, Owner, Physics};

/// A host of a physics: what holds it (`physics`, `physics_mut`) and is
/// told, at fixed points, what its flows do. The flows that call them take
/// the host (`Physics::step_in`, `add_as_in`, `remove_in`, `edit_in`,
/// `release_in`, ...): each hook is called where it is named, in the
/// flow's own order, and may call back into the physics (a hook that
/// edits matter goes through the `_in` flows with itself as the host).
/// Every hook does nothing by default.
pub trait Hooks<K: Key> {
    fn physics(&self) -> &Physics<K>;
    fn physics_mut(&mut self) -> &mut Physics<K>;

    /// `object` is about to come in as a new body (`add_as_in`), not yet
    /// in the scene.
    fn arriving(&mut self, _object: &Object) {}

    /// `owner` came in as a body of `kind` (`add_as_in`; `BodyId(u32::MAX)`
    /// where none was made).
    fn arrived(&mut self, _owner: Owner, _kind: Kind) {}

    /// Body `id` was removed (`remove_in`): `object` was its object, out of
    /// the scene now.
    fn removed(&mut self, _id: BodyId, _object: &Object) {}

    /// `owner`'s voxels were found changed in place as a step began (or an
    /// object was put in under a body's key: `insert_in`); the still
    /// matter is told every time.
    fn synced(&mut self, _owner: Owner) {}

    /// An edit (`edit_in`) made the voxels `voxels` another voxel, matter
    /// staying matter; told before it is told `changed`.
    fn rerowed(&mut self, _voxels: Vec<IVec3>) {}

    /// `owner`'s voxels `changed` changed in place (an edit, a crush, a
    /// piece split off), before what was made of them is forgotten.
    fn changed(&mut self, _owner: Owner, _changed: &[IVec3]) {}

    /// The whole bricks `bricks` went from `owner` with a piece split off
    /// it (`release_in`).
    fn bricks_gone(&mut self, _owner: Owner, _bricks: &[IVec3]) {}

    /// A piece released (`release_in`) came in as body `id`.
    fn piece(&mut self, _id: BodyId) {}

    /// Body `piece` was split off body `parent` (`release_in`), and given
    /// its velocity.
    fn split(&mut self, _parent: BodyId, _piece: BodyId) {}

    /// The voxels of `owner` held up beside the bottom of the world
    /// (`Physics::held_in`).
    fn holds(&self, _owner: Owner) -> Option<BTreeSet<[i32; 3]>> {
        None
    }

    /// The least mass (kg) of a body whose stops are told (`stopped`); 0:
    /// none is.
    fn stops_from_kg(&self) -> f32 {
        0.0
    }

    /// Body `id`, of at least `stops_from_kg`, lost `dv` (m/s) of its speed
    /// down in the step of `dt` (s) just solved, from `was` to `now`; told
    /// once its contacts are reported, before it sleeps or is placed.
    fn stopped(&mut self, _id: BodyId, _dv: f32, (_was, _now): (f32, f32), _dt: f32) {}

    /// The step of `dt` (s) has moved and placed the bodies: what the
    /// matter does beyond moving.
    fn stepped(&mut self, _dt: f32) {}
}

impl<K: Key> Hooks<K> for Physics<K> {
    fn physics(&self) -> &Physics<K> {
        self
    }

    fn physics_mut(&mut self) -> &mut Physics<K> {
        self
    }
}
