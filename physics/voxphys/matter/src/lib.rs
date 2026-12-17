//! The voxel matter everything is made of: everything is
//! made of something, and nothing happens that the matter doesn't cause.
//!
//! - **Materials** (`material`): one table of what the engine reads of
//!   each material (its user's content fills it).
//! - **Objects** (`object`): a voxel model in its own frame, stored as
//!   sparse 8³ bricks (only where there is matter), placed by a pose (a
//!   place and a full 3D rotation). Its mass is its materials'.
//! - **The walk** (`walk`, `scene`): a ray through an object's voxels in
//!   its own frame, each voxel it passes met once and in order; through a
//!   scene of objects by a coarse grid of their boxes first. It answers
//!   the face met, the material and the run crossed, and the owner.
//! - **Damage is editing** (`Object::set`, `Object::carve`): what is
//!   knocked out is gone from the object, and the object says what changed
//!   (`Object::take_edits`).
//! - **What holds** (`hold`): the pieces of an object no longer joined,
//!   face to face, to what holds it up.
//! - **Coats** (`coat`): matter thinner than a voxel on a voxel (a stain,
//!   a dust) and where it was pressed in.
//!
//! Plain data and arithmetic: no Bevy in its types (`glam` for the
//! vectors, the same Bevy uses).

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

pub mod coat;
pub mod hold;
pub mod layer;
pub mod material;
pub mod object;
pub mod occupant;
pub mod scene;
pub mod thermal;
pub mod walk;

/// A hash map keyed by voxels, cells or owners: foldhash's fixed hasher,
/// not std's SipHash (nothing here is keyed by an adversary), the same in
/// every run.
type Map<K, V> = std::collections::HashMap<K, V, foldhash::fast::FixedState>;
type Set<K> = std::collections::HashSet<K, foldhash::fast::FixedState>;

/// The six ways out of a voxel, across its faces: +x, −x, +y, −y, +z, −z,
/// the order a face's direction is numbered in wherever it is a number.
pub const FACES: [glam::IVec3; 6] = [
    glam::IVec3::X,
    glam::IVec3::NEG_X,
    glam::IVec3::Y,
    glam::IVec3::NEG_Y,
    glam::IVec3::Z,
    glam::IVec3::NEG_Z,
];

pub use coat::Coat;
pub use hold::{Piece, WALK_VOXELS};
pub use layer::{Burn, Dropped, Film, Heat, Held, Layer, Layers, Plane, Wet, face};
pub use material::{LIQUID_CRUSH_MPA, Material, MaterialId, Materials, Sheet, Voxel};
pub use object::{BRICK, BrickRead, MassProperties, Object, Weighing};
pub use occupant::Occupant;
pub use scene::{Hit, Pose, Scene};
pub use thermal::{Burns, Flows, Gives, PoolFire, Table16, Thermal, Weakens};
pub use walk::Cross;
