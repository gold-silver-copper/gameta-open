//! Our own physics over the matter (`docs/engine.md`): bodies that
//! are objects of voxels, placed by poses in one scene with the still
//! matter; contacts found where their voxels meet; Box2D v3's soft step
//! solving them; islands that sleep and wake. No shape is kept beside the
//! voxels: mass, middle and inertia are theirs, and contacts read them.
//!
//! - **Bodies** (`body`): a dense list, a removed body's place taken by
//!   the next made.
//! - **Contacts** (`field`, `contact`): one object's surface samples (the
//!   finer's, of two alike the smaller's, never the still matter's)
//!   against the other's smoothed inside-ness; fast pairs swept through
//!   the voxels; each touching patch reduced to a few points, a curved
//!   one to the point between the samples where it bears.
//! - **The solver** (`solver`): substeps, soft contacts, warm starting,
//!   relax, restitution, friction and rolling resistance.
//! - **Destruction** (`crush`, §7): each contact pushes no harder than the
//!   weaker matter where it meets gives at, its crush strength over the
//!   area that meets; pushed past it, it gives, and what it did is
//!   reported against the voxels that gave (`yields`), for whoever keeps
//!   their taken energy to knock them out (`knock`); pieces cut free become
//!   bodies.
//! - **Joints and muscles** (`joint`): fixed joints that give way past what
//!   they hold; balls, hinges and universals with limits; held grips;
//!   drives toward a moving target; force-limited muscles in hertz;
//!   joints' damping. Two bodies joined meet unless their joint says not.
//! - **Islands and sleep** (`island`).
//! - **Queries** (`query`): rays, overlaps and sweeps over the one scene.
//!
//! Plain Rust over `voxphys_matter`: no Bevy in its types. Deterministic: bodies,
//! pairs, patches and points go in creation or sorted order, never a hash
//! map's.

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

pub mod matter;

mod body;
#[cfg(test)]
mod checkpoint_tests;
mod contact;
mod crush;
mod edit;
mod field;
mod filter;
mod give;
mod hooks;
mod island;
mod joint;
mod pairs;
mod query;
mod sheet;
mod solver;
mod tree;

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::time::Duration;
use web_time::Instant;

use glam::{IVec3, Quat, Vec3};
use rayon::prelude::*;
use crate::matter::{MassProperties, MaterialId, Materials, Object, Pose, Scene};

pub use body::{Body, BodyId, Kind};
pub use crush::{Yield, fold_to};
pub use filter::Filter;
pub use hooks::Hooks;
pub use joint::{Frame, Holds, Joining, JointId, Muscle, universal_angles, universal_turn};
pub use query::Swept;

use contact::{Patch, Touch};
use crush::Giver;
use field::Shape;
use joint::{Held, Joint};
use solver::{Constraint, Point, State};

/// What a material is to a contact: its own friction coefficient, its
/// restitution and its rolling resistance coefficient (each its user's
/// content's, with its sources). Two meeting mix as Box2D mixes them: the
/// friction the geometric mean, the others the greater; or, a pair listed
/// (`Surfaces::pairs`), are the pair's.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Surface {
    pub friction: f32,
    pub restitution: f32,
    pub rolling: f32,
}

/// What the materials are to a contact: each row's surface (by
/// `MaterialId`; a row with none, its solid's), and the surfaces measured
/// of pairs of solids. A friction coefficient, a restitution and a rolling
/// resistance are properties of the pair that meets, not of either: where
/// the pair is listed they are the pair's (a ball lively off another ball
/// and dead on the cloth), elsewhere mixed from the two rows' own
/// (`Surface`).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Surfaces {
    pub rows: Vec<Surface>,
    /// By the two solids, the lesser first.
    pub pairs: BTreeMap<(MaterialId, MaterialId), Surface>,
}

/// Whose matter: the still matter (the ground: one object in the world's
/// frame), or a body's.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Owner {
    Still,
    Body(BodyId),
}

/// What the scene knows each object by: the user's own key (a game's
/// entity, say). Every body is an object of the scene under its key; the scene
/// may hold objects that are no body too (what is only placed). Shared
/// between threads: pairs are met at once.
pub trait Key: Copy + Eq + Hash + Ord + Debug + Send + Sync {}

impl<T: Copy + Eq + Hash + Ord + Debug + Send + Sync> Key for T {}

/// A contact the last step solved: between `a` and `b`, whether the two
/// began pressing this step (they press now, and pressed nowhere the last
/// step: a contact kept within the speculative margin without pressing
/// has not begun; a blow landing, a ball striking a bumper, told from a
/// lean or a rest without a threshold), its normal (from `b` toward `a`), the force
/// it pressed with (N, the step's mean: its impulse over the step is the
/// force times the step), the samples that met and the area they stand
/// for (m²), its points, the work it did giving (J), the area its samples
/// pressed on elastically at the step's end (m²), and the most a sample's
/// spring pressed there (Pa).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub a: Owner,
    pub b: Owner,
    pub began: bool,
    pub normal: Vec3,
    pub force: f32,
    pub samples: u32,
    pub area: f32,
    pub points: Vec<Vec3>,
    pub work: f32,
    pub pressed: f32,
    pub peak: f32,
}

impl From<BodyId> for Owner {
    fn from(id: BodyId) -> Self {
        Owner::Body(id)
    }
}

impl<K: Key + From<BodyId>> Physics<K> {
    /// Adds a body of `object` with its frame at `pose`, known by its own
    /// id (where the key is made from it: `Owner`).
    pub fn add(&mut self, object: Object, pose: Pose, kind: Kind) -> BodyId {
        let id = self.next_id();
        self.add_as(K::from(id), object, pose, kind)
    }
}

/// What the last step did: its time finding contacts and solving, and
/// what its work is counted by (a frame budget's): what its shapes
/// made since the step before (bricks' fields, each a pass of the average
/// over its box, and bricks' samples), the pairs its broad phase found,
/// and the contact points and joint rows it solved, its bodies awake.
///
/// Of the broad phase's pairs: those its pre-test found too far apart to
/// meet (`apart`), those met in the narrow phase, each once (`met`), and
/// of those the ones that touched; and how many meetings were run (a pair
/// met again once what it lacked is made counts again). Where its time
/// went: `times`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Work {
    pub collide: Duration,
    pub solve: Duration,
    pub fields: usize,
    pub samples: usize,
    pub pairs: usize,
    pub points: usize,
    pub rows: usize,
    pub awake: usize,
    pub apart: usize,
    pub met: usize,
    pub touched: usize,
    pub meetings: usize,
    pub times: Times,
}

/// Where a step's time went: each stage's wall time, and the narrow
/// phase's and the solver's as one core's (summed over their pairs and
/// islands, however many cores ran them).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Times {
    /// Bodies whose voxels changed weighed again, the dragged woken.
    pub sync: Duration,
    pub broad: Duration,
    pub narrow: Duration,
    /// The narrow phase's pre-test, on every pair it had (`Work::pairs`).
    pub pretest: Duration,
    /// The narrow phase's on pairs of one figure's own parts (bodies
    /// joined to each other through any joints), on pairs with the still
    /// matter (or a static body), and on the rest.
    pub own: Duration,
    pub still: Duration,
    pub other: Duration,
    /// The contacts made constraints, and the joints rows.
    pub build: Duration,
    /// The solver; its islands' summed, and its largest's.
    pub solve: Duration,
    pub islands: Duration,
    pub island: Duration,
    /// The rest: the bodies moved, the contacts kept and reported, the
    /// joints pulled apart let go, sleep.
    pub after: Duration,
}

impl Work {
    /// Its counts, and its times in microseconds, named, in a fixed order
    /// (for a log or a measurement).
    pub fn counts(&self) -> Vec<(&'static str, f64)> {
        let t = &self.times;
        let us = |d: Duration| d.as_secs_f64() * 1e6;
        vec![
            ("pairs", self.pairs as f64),
            ("apart", self.apart as f64),
            ("met", self.met as f64),
            ("touched", self.touched as f64),
            ("meetings", self.meetings as f64),
            ("points", self.points as f64),
            ("rows", self.rows as f64),
            ("fields", self.fields as f64),
            ("samples", self.samples as f64),
            ("collide µs", us(self.collide)),
            ("solve µs", us(self.solve)),
            ("total µs", us(self.collide + self.solve)),
            ("sync µs", us(t.sync)),
            ("broad µs", us(t.broad)),
            ("narrow µs", us(t.narrow)),
            ("pretest µs", us(t.pretest)),
            ("narrow own µs", us(t.own)),
            ("narrow still µs", us(t.still)),
            ("narrow other µs", us(t.other)),
            ("build µs", us(t.build)),
            ("solver µs", us(t.solve)),
            ("islands µs", us(t.islands)),
            ("largest island µs", us(t.island)),
            ("after µs", us(t.after)),
        ]
    }
}

/// What bounds the bodies' work in a step: the solver's substeps a step
/// (`substeps`) and the relax passes a substep of an island with joints
/// (`relax`, at least one); and the bodies' sleep: the speed under which a
/// body counts as still (`sleep_mm_s`, mm/s) and how long an island must
/// stay so to sleep (`sleep_after_ms`). A game whose debris may settle
/// coarser (a pile asleep sooner, still creeping) raises them.
/// `bodies_crush`: whether a body's matter gives in a contact (yes by
/// default). A game that leaves bodies' voxels in them (`knock_yields`'
/// filter) says no here: a contact reckons a voxel that gives gone, and
/// holds nothing past it, so matter that gives and stays lets what it
/// meets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rates {
    /// The bodies' solver's substeps a step (12 by default).
    pub substeps: u32,
    /// The relax passes a substep of an island with joints (4 by default).
    pub relax: u32,
    pub sleep_mm_s: u32,
    pub sleep_after_ms: u32,
    pub bodies_crush: bool,
}

impl Default for Rates {
    fn default() -> Self {
        Self {
            substeps: solver::SUBSTEPS,
            relax: solver::RELAX,
            sleep_mm_s: island::SLEEP_MM_S,
            sleep_after_ms: island::SLEEP_AFTER_MS,
            bodies_crush: true,
        }
    }
}

/// A contact point kept from one step to the next for warm starting: its
/// normal (the world), its arm in the first body's frame, and its
/// impulses (the tangent one in the first body's frame).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Kept {
    normal: Vec3,
    arm: Vec3,
    normal_impulse: f32,
    tangent_impulse: Vec3,
}

/// Whose a constraint is: its pair, its patch's samples and area, each of
/// its samples (as its `samples`) and the voxel that gives in each of
/// their columns' stretches (as its `stretches`; none through what is
/// hollow).
struct Whose {
    a: BodyId,
    b: Owner,
    samples: u32,
    area: f32,
    bearing: Vec<Touch>,
    gives: Vec<Giver>,
}

/// The pairs of bodies joined not to meet (`Physics::joined_pairs`), and
/// each body's figure (`Physics::figures`).
#[derive(Debug, Default)]
struct Joined {
    pairs: Vec<(BodyId, BodyId)>,
    figures: Vec<usize>,
}

/// A pair's patches found this step.
struct Found {
    a: BodyId,
    b: Owner,
    patches: Vec<Patch>,
}

/// The physics: the scene of matter it moves (every object by its key),
/// its bodies, and the contacts kept from the last step.
///
/// Checkpoint only at a completed tick. Call [`Self::after_load`] on the
/// deserialized physics before querying it or resuming the simulation.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "K: serde::Deserialize<'de>"))]
pub struct Physics<K: Key> {
    scene: Scene<K>,
    /// The still matter's key, each body's (by its id), and each key's body.
    still_key: K,
    keys: Vec<K>,
    #[serde(skip)]
    ids: BTreeMap<K, BodyId>,
    materials: Materials,
    surfaces: Surfaces,
    gravity: Vec3,
    bodies: Vec<Body>,
    /// The places of bodies removed before this step, the next made taking
    /// the last; and those removed since (free from the next step: what
    /// was read of the last step names none of them anew).
    free: Vec<u32>,
    freed: Vec<u32>,
    #[serde(skip)]
    shapes: Vec<Shape>,
    /// The bodies to be made whole as the next step begins (`make_whole`).
    #[serde(skip)]
    unmade: Vec<BodyId>,
    #[serde(skip, default = "still_shape")]
    still: Shape,
    /// The still matter's stamp its log was last begun from (`sync`).
    #[serde(skip)]
    still_seen: Option<u64>,
    kept: BTreeMap<(BodyId, Owner), Vec<Kept>>,
    reports: Vec<Report>,
    /// The last reports of the contacts now asleep, which make none: what
    /// they conduct.
    resting: Vec<Report>,
    /// Each report's place by each of its two owners, sorted.
    #[serde(skip)]
    reported: Vec<(Owner, u32)>,
    yields: Vec<Yield>,
    joints: Vec<Joint>,
    /// The pairs of bodies joined not to meet, and each body's figure
    /// (`Joined`): none once a joint is made, gone or changed, made again
    /// at the next step.
    #[serde(skip)]
    joined: Option<Joined>,
    /// Each joint's impulses kept for warm starting, and its last forces.
    held: Vec<Held>,
    broken: Vec<JointId>,
    #[serde(skip)]
    work: Work,
    /// The next sleeping group's number.
    groups: u32,
    /// What the queries (`overlaps`, `sweep`) made of the objects asked
    /// about, by their voxels' stamp (a body's object cloned is the same
    /// matter, and asked about at many poses), and whether it was asked
    /// about since the last step: kept while it is.
    #[serde(skip)]
    queried: BTreeMap<u64, (Shape, bool)>,
    /// What the crushed sheets' voxels read (`sheet::Reads`), and the edits
    /// made since they were last kept, to carry them over (`sheet::carry`).
    #[serde(skip)]
    sheets: sheet::Reads,
    #[serde(skip)]
    edited: Vec<sheet::Edited>,
    /// The work (J) each voxel has taken that has not knocked it out yet
    /// (`knock_yields`), by its owner and voxel.
    taken: BTreeMap<(Owner, [i32; 3]), f32>,
    rates: Rates,
    /// The temperature (°C) the matter's heat is read from (`ambient_c`).
    ambient_c: f32,
}

/// The fewest bodies looked over on one thread (`Physics::sync`: a stamp
/// read), and patches made constraints on one (some microseconds each).
const SMALL_BODIES: usize = 256;
const SMALL_PATCHES: usize = 8;

/// The scene's grid cell (m).
const CELL_M: f32 = 2.0;
/// Standard gravity (m/s², z up).
const GRAVITY: Vec3 = Vec3::new(0.0, 0.0, -9.80665);
/// The temperature the matter's heat is read from by default (°C).
const AMBIENT_C: f32 = 20.0;

fn still_shape() -> Shape {
    Shape::new(field::STILL).bottomless().held()
}

/// What is made of a body of `kind`'s object: a static body's averaged as
/// the still matter's is, for its staircases, put back to size and held to
/// its voxels (`Shape::held`); a moving one's narrower, put back to size.
fn shape_of(kind: Kind) -> Shape {
    match kind {
        Kind::Static => Shape::new(field::STILL).held(),
        Kind::Dynamic | Kind::Kinematic => Shape::new(field::BODY),
    }
}

impl<K: Key> Physics<K> {
    /// A physics over `still` (the world's frame, known by its key), its
    /// materials' densities `materials` and surfaces `surfaces` (by
    /// `MaterialId`).
    pub fn new(materials: Materials, surfaces: Surfaces, (key, still): (K, Object)) -> Self {
        let mut scene = Scene::new(CELL_M);
        scene.insert(key, still, Pose::IDENTITY);
        Self {
            scene,
            still_key: key,
            keys: Vec::new(),
            ids: BTreeMap::new(),
            materials,
            surfaces,
            gravity: GRAVITY,
            bodies: Vec::new(),
            free: Vec::new(),
            freed: Vec::new(),
            shapes: Vec::new(),
            unmade: Vec::new(),
            still: still_shape(),
            still_seen: None,
            kept: BTreeMap::new(),
            reports: Vec::new(),
            resting: Vec::new(),
            reported: Vec::new(),
            yields: Vec::new(),
            joints: Vec::new(),
            joined: None,
            held: Vec::new(),
            broken: Vec::new(),
            work: Work::default(),
            groups: 0,
            queried: BTreeMap::new(),
            sheets: sheet::Reads::default(),
            edited: Vec::new(),
            taken: BTreeMap::new(),
            rates: Rates::default(),
            ambient_c: AMBIENT_C,
        }
    }

    /// Restore a completed tick between worlds, never on a running scene.
    /// Rebuild only indices and cold shapes: no stepping, waking, weighing
    /// or consuming pending edits. Discard the checkpoint on error.
    pub fn after_load(&mut self) -> Result<(), String> {
        self.check_checkpoint()?;
        field::forget_forms();
        Ok(())
    }

    /// Validate a disposable decoded scene, without disturbing the live
    /// world's shared form cache. Only `after_load` permits adoption.
    pub fn check_checkpoint(&mut self) -> Result<(), String> {
        if !self.gravity.is_finite() || !self.ambient_c.is_finite() {
            return Err("invalid physics environment".into());
        }
        if self.materials.len() > Materials::MOST || self.scene.object(self.still_key).is_none() {
            return Err("invalid material table or missing still matter".into());
        }
        if self.keys.len() != self.bodies.len() || self.joints.len() != self.held.len() {
            return Err("inconsistent physics table lengths".into());
        }
        let mut vacant = vec![false; self.bodies.len()];
        for &slot in self.free.iter().chain(&self.freed) {
            let entry = vacant
                .get_mut(slot as usize)
                .ok_or("invalid free body slot")?;
            if std::mem::replace(entry, true) {
                return Err("duplicate free body slot".into());
            }
        }
        let mut ids = BTreeMap::new();
        for (i, ((body, &key), free)) in self.bodies.iter().zip(&self.keys).zip(vacant).enumerate()
        {
            if free == body.alive {
                return Err("inconsistent body allocation".into());
            }
            if !body.alive {
                continue;
            }
            let id = BodyId(u32::try_from(i).map_err(|_| "too many bodies")?);
            if key == self.still_key
                || self.scene.object(key).is_none()
                || ids.insert(key, id).is_some()
            {
                return Err(format!("invalid scene key for body {i}"));
            }
            if !body.middle.is_finite()
                || !body.rot.is_normalized()
                || !body.linear.is_finite()
                || !body.angular.is_finite()
                || !body.force.is_finite()
                || !body.torque.is_finite()
                || !body.mass.kg.is_finite()
                || !body.mass.centre.is_finite()
                || !body.mass.inertia.is_finite()
                || !body.inv_inertia.is_finite()
                || !body.inv_mass.is_finite()
                || !body.reach.is_finite()
            {
                return Err(format!("invalid state for body {i}"));
            }
        }
        let linked = |a: BodyId, b: Owner| self.body(a).is_some() && self.key(b).is_some();
        if self.joints.iter().any(|j| j.alive && !linked(j.a, j.b))
            || self.kept.keys().any(|&(a, b)| !linked(a, b))
            || self
                .taken
                .keys()
                .any(|&(owner, _)| self.key(owner).is_none())
        {
            return Err("missing body in physics checkpoint".into());
        }
        self.scene.after_load(&self.materials)?;
        self.ids = ids;
        self.shapes = self.bodies.iter().map(|b| shape_of(b.kind)).collect();
        self.index_reports();
        Ok(())
    }

    /// Sets what bounds the bodies' work in a step (`Rates`).
    pub fn set_rates(&mut self, rates: Rates) {
        self.rates = rates;
    }

    /// What bounds the bodies' work in a step.
    pub fn rates(&self) -> Rates {
        self.rates
    }

    /// Sets the temperature (°C) the matter's heat is read from: a voxel's
    /// heat (`Heat::theta`) is over it, and a voxel of a row that weakens
    /// (`Weakens`) gives in a contact at its strength at the two summed.
    pub fn set_ambient_c(&mut self, ambient_c: f32) {
        self.ambient_c = ambient_c;
    }

    /// The temperature (°C) the matter's heat is read from (20 by
    /// default).
    pub fn ambient_c(&self) -> f32 {
        self.ambient_c
    }

    /// Its gravity (m/s², the world's axes).
    pub fn gravity(&self) -> Vec3 {
        self.gravity
    }

    /// The scene of matter: what rays walk (`Scene::walk`).
    pub fn scene(&self) -> &Scene<K> {
        &self.scene
    }

    /// Its table of materials.
    pub fn materials(&self) -> &Materials {
        &self.materials
    }

    /// Its table of materials, to add rows to (a row's values once
    /// given are the matter's: change none a voxel holds).
    pub fn materials_mut(&mut self) -> &mut Materials {
        &mut self.materials
    }

    /// The key `owner`'s object is known by.
    pub fn key(&self, owner: Owner) -> Option<K> {
        match owner {
            Owner::Still => Some(self.still_key),
            Owner::Body(id) => self
                .body(id)
                .and_then(|_| self.keys.get(id.0 as usize).copied()),
        }
    }

    /// Whose matter `key`'s object is: the still matter's, a body's, or
    /// neither's (an object only placed).
    pub fn owner(&self, key: K) -> Option<Owner> {
        if key == self.still_key {
            return Some(Owner::Still);
        }
        self.ids
            .get(&key)
            .copied()
            .filter(|id| self.body(*id).is_some())
            .map(Owner::Body)
    }

    /// Puts `object` in the scene under `key` at `pose` (in place of what
    /// it held): a body's matter replaced (its mass taken again, its pose
    /// that of its object's frame), or an object only placed.
    pub fn insert(&mut self, key: K, object: Object, pose: Pose) {
        Self::insert_in(self, key, object, pose);
    }

    /// `insert`, its host `h` told (`Hooks`).
    pub fn insert_in(h: &mut impl Hooks<K>, key: K, object: Object, pose: Pose) {
        let p = h.physics_mut();
        p.scene.insert(key, object, pose);
        if let Some(Owner::Body(id)) = p.owner(key) {
            Self::sync_in(h);
            h.physics_mut().set_pose(id, pose);
        }
    }

    /// Places `key`'s object at `pose`: one that is no body, or a static
    /// body's; a body that moves is where the physics has it (its pose is
    /// set by `set_pose`).
    pub fn place(&mut self, key: K, pose: Pose) {
        match self.owner(key) {
            Some(owner @ Owner::Body(id)) if self.is_still(owner) => self.set_pose(id, pose),
            Some(_) => {}
            None => self.scene.set_pose(key, pose),
        }
    }

    /// Takes `key`'s object out of the scene, its body with it; gives the
    /// object back.
    pub fn take(&mut self, key: K) -> Option<Object> {
        Self::take_in(self, key)
    }

    /// `take`, its host `h` told (`Hooks`).
    pub fn take_in(h: &mut impl Hooks<K>, key: K) -> Option<Object> {
        if let Some(Owner::Body(id)) = h.physics().owner(key) {
            return Self::remove_in(h, id);
        }
        h.physics_mut().scene.remove(key)
    }

    /// `key`'s object, to change voxels of in place: what was made of its
    /// matter near them is made again, and its body weighed again where
    /// they changed, at the next step (by its stamp and its log,
    /// `Object::since`). Changes that should wake what rests on them go by
    /// `edit`.
    pub fn object_mut(&mut self, key: K) -> Option<&mut Object> {
        self.scene.object_mut(key)
    }

    /// `key`'s object to change voxels or layers of in place, as
    /// `object_mut` gives it, with the table of materials to read them by.
    pub fn object_mut_with_materials(&mut self, key: K) -> Option<(&mut Object, &Materials)> {
        Some((self.scene.object_mut(key)?, &self.materials))
    }

    /// `key`'s object was changed in place (`object_mut`): its place in
    /// the scene's grid is taken again.
    pub fn edited(&mut self, key: K) {
        self.scene.edited(key);
    }

    /// The object of `owner` and its pose.
    pub fn placed(&self, owner: Owner) -> Option<(&Object, Pose)> {
        let key = self.key(owner)?;
        Some((self.scene.object(key)?, self.scene.pose(key)?))
    }

    pub fn set_gravity(&mut self, gravity: Vec3) {
        self.gravity = gravity;
    }

    /// Adds a body of `object` known by `key`, with its frame at `pose`
    /// (a body `key` was already is taken out first).
    pub fn add_as(&mut self, key: K, object: Object, pose: Pose, kind: Kind) -> BodyId {
        Self::add_as_in(self, key, object, pose, kind)
    }

    /// `add_as`, its host `h` told (`Hooks`).
    pub fn add_as_in(
        h: &mut impl Hooks<K>,
        key: K,
        object: Object,
        pose: Pose,
        kind: Kind,
    ) -> BodyId {
        Self::take_in(h, key);
        h.arriving(&object);
        let p = h.physics_mut();
        p.scene.insert(key, object, pose);
        let id = p.make(key, kind).unwrap_or(BodyId(u32::MAX));
        h.arrived(Owner::Body(id), kind);
        id
    }

    /// Makes the object the scene holds under `key` a body, where it is:
    /// none if there is no such object, or it is the still matter's.
    pub fn make(&mut self, key: K, kind: Kind) -> Option<BodyId> {
        if let Some(owner) = self.owner(key) {
            return match owner {
                Owner::Body(id) => Some(id),
                Owner::Still => None,
            };
        }
        let (object, pose) = (self.scene.object(key)?, self.scene.pose(key)?);
        let id = self.next_id();
        let body = Body::new(kind, object, pose, &self.materials);
        self.scene.object_mut(key)?.log_from_now();
        self.ids.insert(key, id);
        match self.free.pop() {
            Some(i) => {
                let i = i as usize;
                let at = (
                    self.bodies.get_mut(i),
                    self.keys.get_mut(i),
                    self.shapes.get_mut(i),
                );
                if let (Some(b), Some(k), Some(s)) = at {
                    (*b, *k, *s) = (body, key, shape_of(kind));
                }
            }
            None => {
                self.bodies.push(body);
                self.keys.push(key);
                self.shapes.push(shape_of(kind));
            }
        }
        Some(id)
    }

    /// Makes `key`'s body no body, its object left in the scene where it
    /// is (only placed from now on).
    pub fn unmake(&mut self, key: K) {
        Self::unmake_in(self, key);
    }

    /// `unmake`, its host `h` told (`Hooks`).
    pub fn unmake_in(h: &mut impl Hooks<K>, key: K) {
        if let Some(Owner::Body(id)) = h.physics().owner(key)
            && let Some(object) = Self::remove_in(h, id)
        {
            let p = h.physics_mut();
            let pose = p
                .bodies
                .get(id.0 as usize)
                .map_or(Pose::IDENTITY, Body::pose);
            p.scene.insert(key, object, pose);
        }
    }

    /// Changes how body `id` moves; wakes it.
    pub fn set_kind(&mut self, id: BodyId, kind: Kind) {
        let Some(b) = self.bodies.get_mut(id.0 as usize).filter(|b| b.alive) else {
            return;
        };
        if b.kind == kind {
            return;
        }
        let was = b.kind;
        b.kind = kind;
        if kind != Kind::Dynamic {
            b.asleep = None;
        }
        self.reweigh(id);
        // Its fields made again only where they are smoothed otherwise (a
        // static body's as the still matter's): a kinematic body let go
        // keeps what its matter's fields are.
        if (was == Kind::Static) != (kind == Kind::Static)
            && let Some(s) = self.shapes.get_mut(id.0 as usize)
        {
            *s = shape_of(kind);
        }
        self.kept
            .retain(|(a, b), _| *a != id && *b != Owner::Body(id));
        self.wake(id);
    }

    /// Body `id`'s voxels of each tone pass through the still matter or
    /// static body named with it: their samples meet none of it, and
    /// everything else as any matter does. A wheel's tyre and rim through
    /// what its probe stands on, whose contact with it is the user's tyre
    /// model (`docs/engine.md` §10); a wall it is driven into, or
    /// ground it lies on fallen, it meets. Wakes it if they change.
    pub fn pass_still(&mut self, id: BodyId, passes: &[(u8, Owner)]) {
        let Some(b) = self.bodies.get_mut(id.0 as usize) else {
            return;
        };
        if b.passes != passes {
            b.passes = passes.to_vec();
            self.wake(id);
        }
    }

    /// Which bodies body `id` meets (`Filter`; the still matter's is
    /// `Filter::DEFAULT`): a pair its filter and the other's part is never
    /// met, and passes through each other. Wakes it if it changes.
    pub fn set_filter(&mut self, id: BodyId, filter: Filter) {
        let Some(b) = self.bodies.get_mut(id.0 as usize) else {
            return;
        };
        if b.filter != filter {
            b.filter = filter;
            self.wake(id);
        }
    }

    /// Body `id`'s filter (`set_filter`), or the still matter's for none.
    pub fn filter(&self, id: BodyId) -> Filter {
        self.body(id).map_or(Filter::DEFAULT, |b| b.filter)
    }

    /// The id the next body made is given.
    pub fn next_id(&self) -> BodyId {
        BodyId(
            self.free
                .last()
                .copied()
                .unwrap_or(self.bodies.len() as u32),
        )
    }

    /// Body `id` laid where it rests (on what bears it, at rest):
    /// counted still as long as a body must be to sleep, so it sleeps at
    /// its first still step rather than half a second on; a step it moves
    /// in counts it moving, as any. For what is laid out at rest (a prop
    /// on the ground, a shut door on its hinge), not for what is let go.
    pub fn rested(&mut self, id: BodyId) {
        let after = self.rates.sleep_after_ms as f32 / 1e3;
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            b.still_s = after;
        }
    }

    /// Body `id`'s fields and samples all made (`Shape::make_all`) before
    /// the next step: with every other body asked for since the last, at
    /// once, on every core, as it begins (or at `make_wholes`). A map's
    /// people, each 15 parts, made one by one took 60 to 75 ms each.
    pub fn make_whole(&mut self, id: BodyId) {
        self.unmade.push(id);
    }

    /// The bodies asked for whole since the last step (`make_whole`) made
    /// whole now, all at once. Identical objects sharing the same kernel are
    /// built once and cloned (ragdoll parts across many people).
    pub fn make_wholes(&mut self) {
        if self.unmade.is_empty() {
            return;
        }
        let mut ids = std::mem::take(&mut self.unmade);
        ids.sort_unstable();
        ids.dedup();
        let Physics {
            scene,
            shapes,
            keys,
            bodies,
            ..
        } = self;
        // Identify alive bodies and group identical (kernel, object) shapes so
        // identical bodies (e.g. ragdoll capsules across every person) only
        // build their 3D fields once.
        let active: Vec<usize> = ids
            .into_iter()
            .map(|id| id.0 as usize)
            .filter(|&i| bodies.get(i).is_some_and(|b| b.alive))
            .filter(|&i| keys.get(i).and_then(|k| scene.object(*k)).is_some())
            .collect();
        type KernelKey = (u32, bool, bool, bool, Option<i32>);
        type ShapeKey = (KernelKey, u64);
        let fingerprint = |i: usize| -> Option<ShapeKey> {
            let shape = shapes.get(i)?;
            let obj = scene.object(*keys.get(i)?)?;
            let mut h: u64 = u64::from(obj.voxel_m().to_bits()).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ (obj.len() as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            if let Some((lo, hi)) = obj.brick_bounds() {
                for v in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z] {
                    h = h.rotate_left(7) ^ (v as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
                }
            }
            for (p, v) in obj.voxels() {
                let mut x = (p.x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    ^ (p.y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
                    ^ (p.z as u64).wrapping_mul(0x94d0_49bb_1331_11eb)
                    ^ ((u64::from(v.material.0) << 8) | u64::from(v.tone));
                x ^= x >> 30;
                x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
                h = h.wrapping_add(x);
            }
            Some((shape.kernel_key(), h))
        };
        let same_object = |a: &Object, b: &Object| -> bool {
            a.voxel_m().to_bits() == b.voxel_m().to_bits()
                && a.len() == b.len()
                && a.brick_bounds() == b.brick_bounds()
                && a.voxels().all(|(p, v)| b.get(p) == Some(v))
        };
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut by_key: field::Map<ShapeKey, Vec<usize>> = field::Map::default();
        for i in active {
            let Some(fp) = fingerprint(i) else { continue };
            let Some(obj_i) = keys.get(i).and_then(|k| scene.object(*k)) else {
                continue;
            };
            let bucket = by_key.entry(fp).or_default();
            let matched = bucket.iter().copied().find(|&gi| {
                groups
                    .get(gi)
                    .and_then(|(rep, _)| keys.get(*rep))
                    .and_then(|k| scene.object(*k))
                    .is_some_and(|rep_obj| same_object(rep_obj, obj_i))
            });
            match matched {
                Some(gi) => {
                    if let Some((_, dups)) = groups.get_mut(gi) {
                        dups.push(i);
                    }
                }
                None => {
                    let gi = groups.len();
                    groups.push((i, Vec::new()));
                    bucket.push(gi);
                }
            }
        }
        let built: Vec<(usize, Shape)> = groups
            .par_iter()
            .filter_map(|&(rep, _)| {
                let obj = scene.object(*keys.get(rep)?)?;
                let mut shape = shapes.get(rep)?.clone_for(obj);
                shape.sync(obj);
                shape.make_all(obj);
                Some((rep, shape))
            })
            .collect();
        for ((rep, dups), (_, built_shape)) in groups.into_iter().zip(built) {
            for dup in dups {
                if let (Some(obj), Some(dst)) = (
                    keys.get(dup).and_then(|k| scene.object(*k)),
                    shapes.get_mut(dup),
                ) {
                    *dst = built_shape.clone_for(obj);
                }
            }
            if let Some(dst) = shapes.get_mut(rep) {
                *dst = built_shape;
            }
        }
    }

    /// Has at most `most` of the still matter's fields not yet made between
    /// `lo` and `hi` (m, the world), the nearest to `near` first, made off
    /// the step and kept as a later one begins (`Shape::make_ahead`). A game
    /// asks this under its people, so the body that first falls there (a
    /// hundred or more bricks' fields at a blow, made in the step it lands)
    /// does not stall that step.
    pub fn make_still_ahead(&mut self, (lo, hi): (Vec3, Vec3), near: Vec3, most: usize) {
        let Physics {
            scene,
            still,
            still_key,
            ..
        } = self;
        let Some(object) = scene.object(*still_key) else {
            return;
        };
        let b = IVec3::splat(crate::matter::BRICK);
        let (from, to) = (
            object.voxel_at(lo).div_euclid(b),
            object.voxel_at(hi).div_euclid(b),
        );
        let mut keys: Vec<IVec3> = (from.z..=to.z)
            .flat_map(|z| {
                (from.y..=to.y).flat_map(move |y| (from.x..=to.x).map(move |x| IVec3::new(x, y, z)))
            })
            .filter(|k| !still.has_field(*k))
            .collect();
        keys.sort_by_cached_key(|k| (object.centre_of(*k * b).distance_squared(near) * 1e3) as i64);
        still.make_ahead(object, &keys, most);
    }

    /// Takes a body out (its place to be taken by the next made); gives
    /// back its object.
    pub fn remove(&mut self, id: BodyId) -> Option<Object> {
        Self::remove_in(self, id)
    }

    /// `remove`, its host `h` told (`Hooks::removed`).
    pub fn remove_in(h: &mut impl Hooks<K>, id: BodyId) -> Option<Object> {
        let object = h.physics_mut().take_out(id)?;
        h.removed(id, &object);
        let p = h.physics_mut();
        p.taken.retain(|(o, _), _| *o != Owner::Body(id));
        Some(object)
    }

    /// Body `id` taken out, its object with it; what the voxels it took
    /// (`taken`) still kept.
    fn take_out(&mut self, id: BodyId) -> Option<Object> {
        let key = self.key(Owner::Body(id))?;
        let body = self.bodies.get_mut(id.0 as usize)?;
        body.alive = false;
        self.freed.push(id.0);
        self.ids.remove(&key);
        self.kept
            .retain(|(a, b), _| *a != id && *b != Owner::Body(id));
        for j in self
            .joints
            .iter_mut()
            .filter(|j| j.a == id || j.b == Owner::Body(id))
        {
            j.alive = false;
        }
        self.joined = None;
        if let Some(s) = self.shapes.get_mut(id.0 as usize) {
            *s = Shape::new(field::BODY);
        }
        let mut object = self.scene.remove(key)?;
        object.log_off();
        Some(object)
    }

    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.bodies.get(id.0 as usize).filter(|b| b.alive)
    }

    /// Every body there is, in the order of their places.
    pub fn bodies(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        let alive = self.bodies.iter().enumerate().filter(|(_, b)| b.alive);
        alive.map(|(i, b)| (BodyId(i as u32), b))
    }

    pub fn object(&self, owner: Owner) -> Option<&Object> {
        self.scene.object(self.key(owner)?)
    }

    /// Sets a body's velocities (along and about its free axes); wakes it.
    pub fn set_velocity(&mut self, id: BodyId, linear: Vec3, angular: Vec3) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            let (free, turns) = b.free();
            (b.linear, b.angular) = (linear * free, turns * angular);
        }
        self.wake(id);
    }

    /// Locks a body's axes (the world's; Box2D's fixed rotation, and a
    /// plane lock): along each `linear` axis that is true it never moves,
    /// about each `angular` one it never turns, whatever pushes it. The
    /// solver sees no mass to move there (its inverse mass and inertia are
    /// nought along them), so contacts and joints never take it out of its
    /// plane, and it sleeps as any body does. A side-view game locks the
    /// lane's axis and the two turns out of its plane; a character that
    /// stays upright locks its turns. Wakes it.
    pub fn lock(&mut self, id: BodyId, linear: [bool; 3], angular: [bool; 3]) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            b.locked = (linear, angular);
            let (free, turns) = b.free();
            (b.linear, b.angular) = (b.linear * free, turns * b.angular);
        }
        self.wake(id);
    }

    /// Puts a body's frame at `pose`; wakes it.
    pub fn set_pose(&mut self, id: BodyId, pose: Pose) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            b.rot = pose.rot.normalize();
            b.middle = pose.to_world(b.mass.centre);
            let pose = b.pose();
            if let Some(key) = self.keys.get(id.0 as usize) {
                self.scene.set_pose(*key, pose);
            }
        }
        self.wake(id);
    }

    /// An impulse (N·s) at a point (the world) on a body; wakes it.
    pub fn impulse(&mut self, id: BodyId, impulse: Vec3, at: Vec3) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            let (free, turns) = b.free();
            b.linear += impulse * b.inv_mass * free;
            let inv_i = b.inv_inertia_at(b.rot);
            b.angular += turns * (inv_i * (at - b.middle).cross(impulse));
        }
        self.wake(id);
    }

    /// An angular impulse (N·m·s, the world's axes) on a body; wakes it.
    pub fn turn(&mut self, id: BodyId, impulse: Vec3) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            b.angular += b.free().1 * (b.inv_inertia_at(b.rot) * impulse);
        }
        self.wake(id);
    }

    /// A force (N, through its middle) and a torque (N·m), the world's
    /// axes, on a body through the next step, at each substep (gravity's
    /// way), added to what else pushes it this step (the step clears
    /// them); wakes it if either is not nought.
    pub fn push(&mut self, id: BodyId, force: Vec3, torque: Vec3) {
        if let Some(b) = self.bodies.get_mut(id.0 as usize) {
            (b.force, b.torque) = (b.force + force, b.torque + torque);
        }
        if force != Vec3::ZERO || torque != Vec3::ZERO {
            self.wake(id);
        }
    }

    /// A force (N, the world's axes) at a point `at` (the world) on a
    /// body through the next step, added as `push` adds: the force through
    /// its middle, and the torque its arm from the middle makes.
    pub fn push_at(&mut self, id: BodyId, force: Vec3, at: Vec3) {
        let Some(middle) = self.body(id).map(|b| b.middle) else {
            return;
        };
        self.push(id, force, (at - middle).cross(force));
    }

    /// What is fixed to body `id` that is no matter of its own (none:
    /// nothing), in its object's frame: weighed with its voxels from now.
    pub fn load(&mut self, id: BodyId, load: Option<MassProperties>) {
        let Some(b) = self.bodies.get_mut(id.0 as usize) else {
            return;
        };
        if b.load != load {
            b.load = load;
            self.reweigh(id);
            self.wake(id);
        }
    }

    /// The contacts the last step solved, by pair.
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }

    /// Each report's place by each of its owners (`reports_of`).
    fn index_reports(&mut self) {
        let by = |(i, r): (usize, &Report)| [(r.a, i as u32), (r.b, i as u32)];
        self.reported.clear();
        self.reported
            .extend(self.reports.iter().enumerate().flat_map(by));
        self.reported.sort_unstable();
    }

    /// The contacts the last step solved that `owner` was one of, in
    /// their order.
    pub fn reports_of(&self, owner: Owner) -> impl Iterator<Item = &Report> {
        let from = self.reported.partition_point(|(o, _)| *o < owner);
        let mine = self.reported.get(from..).unwrap_or(&[]);
        let mine = mine.iter().take_while(move |(o, _)| *o == owner);
        mine.filter_map(|(_, i)| self.reports.get(*i as usize))
    }

    /// What the last step did.
    pub fn work(&self) -> Work {
        self.work
    }

    /// What the contacts that gave last step did to the weaker matter, by
    /// voxel (sorted by owner, then voxel).
    pub fn yields(&self) -> &[Yield] {
        &self.yields
    }

    /// The surface of material `id`.
    fn surface(&self, id: MaterialId) -> Surface {
        let solid = self.materials.solid_of(id);
        let of = |id: MaterialId| self.surfaces.rows.get(id.0 as usize).copied();
        of(id).or_else(|| of(solid)).unwrap_or_default()
    }

    /// The surface where `a` meets `b`: their solids' pair's if it is
    /// listed; elsewhere the geometric mean of their own frictions, and the
    /// greater of their restitutions and of their rolling resistances.
    pub fn surface_between(&self, a: MaterialId, b: MaterialId) -> Surface {
        let (sa, sb) = (self.materials.solid_of(a), self.materials.solid_of(b));
        let pair = self.surfaces.pairs.get(&(sa.min(sb), sa.max(sb))).copied();
        pair.unwrap_or_else(|| {
            let (a, b) = (self.surface(a), self.surface(b));
            Surface {
                friction: (a.friction * b.friction).sqrt(),
                restitution: a.restitution.max(b.restitution),
                rolling: a.rolling.max(b.rolling),
            }
        })
    }

    /// The spring (N/m) of a sample where voxels of `materials` meet, of
    /// sizes `sizes` (m), over a face `finer` (m) a side, and the depth of
    /// the layer that gives (m): the two voxels pressed end to end
    /// (`crate::matter::Material::give`), in series. A sample stands for the face
    /// of the voxel that meets (`docs/engine.md` §7), and what is behind
    /// the voxels that meet bears what they pass on (the bodies are rigid
    /// behind their surfaces, as their crushing has it): so the soft layer
    /// is those two voxels, its depth h each one's size times its fill, and
    /// the spring E*·s²/h (Winkler's foundation: each sample its own spring;
    /// Johnson, *Contact Mechanics*, 1985, §4.4), E* of the two moduli
    /// 1/E* = Σ (1 − ν²)/E. The two close until the one that gives most
    /// for its depth is pressed flat (its strain one); past that, what is
    /// behind it meets. Rigid, unbounded, flat from the first.
    ///
    /// And the share of the work pressing it in that it loses: each voxel's
    /// hysteresis, weighed by its give (springs in series store the work
    /// in proportion to how much each gives).
    fn spring(
        &self,
        (ma, mb): (MaterialId, MaterialId),
        (sa, sb): (f32, f32),
        finer: f32,
    ) -> (f32, f32, f32) {
        let side = |id: MaterialId, size: f32| {
            let m = self.materials.get(id);
            let give = m.map_or(0.0, |m| m.give(size));
            // (The stress, Pa, that presses it flat.)
            let flat = m.map_or(f32::INFINITY, |m| size * m.fill / give);
            (give, flat, m.map_or(0.0, |m| m.hysteresis))
        };
        let ((ga, fa, la), (gb, fb, lb)) = (side(ma, sa), side(mb, sb));
        let give = ga + gb;
        if give > 0.0 {
            (
                finer * finer / give,
                give * fa.min(fb),
                (la * ga + lb * gb) / give,
            )
        } else {
            (f32::INFINITY, 0.0, 0.0)
        }
    }

    /// One step of `dt` (s).
    pub fn step(&mut self, dt: f32) {
        Self::step_in(self, dt);
    }

    /// `step`, its host `h` told (`Hooks`): what changed as it began
    /// (`synced`), each big body's stop (`stopped`), and that the bodies
    /// are placed (`stepped`).
    pub fn step_in(h: &mut impl Hooks<K>, dt: f32) {
        let started = Instant::now();
        let p = h.physics_mut();
        p.make_wholes();
        p.free.append(&mut p.freed);
        p.still.step_begins();
        for shape in &mut p.shapes {
            shape.step_begins();
        }
        Self::sync_in(h);
        let p = h.physics_mut();
        p.wake_dragged();
        if p.joined.is_none() {
            p.joined = Some(Joined {
                pairs: p.joined_pairs(),
                figures: p.figures(),
            });
        }
        let synced = Instant::now();
        let pairs = p.pairs(dt);
        let paired = Instant::now();
        let (found, tally) = p.narrow(&pairs, dt);
        let collided = Instant::now();
        sheet::carry(&mut p.sheets, &std::mem::take(&mut p.edited));
        let (mut states, mut constraints, owners, reads) = p.constraints(&found);
        let mut sheets = std::mem::take(&mut p.sheets);
        sheet::keep(&mut sheets, reads, |owner| {
            p.object(owner).map(Object::stamp)
        });
        p.sheets = sheets;
        let mut rows = p.rows();
        let built = Instant::now();
        let (islands, island) = solver::step(
            &mut states,
            (&mut rows, &mut constraints),
            p.gravity,
            (dt, p.rates.substeps, p.rates.relax),
        );
        let solved = Instant::now();
        let stops_from_kg = h.stops_from_kg();
        let p = h.physics_mut();
        let stopped = p.finish(&states, &constraints, &owners, (dt, stops_from_kg));
        for (id, dv, speeds) in stopped {
            h.stopped(id, dv, speeds, dt);
        }
        let p = h.physics_mut();
        p.yields = p.yielded(&constraints, &owners);
        p.unjoin(&rows, dt);
        p.sleep(&found, dt);
        p.place_all();
        let placed = Instant::now();
        h.stepped(dt);
        let p = h.physics_mut();
        p.queried.retain(|_, (_, asked)| std::mem::take(asked));
        p.still_ahead(dt);
        let made = p.made();
        p.work = Work {
            collide: collided - started,
            solve: solved - collided,
            fields: made.fields,
            samples: made.samples,
            pairs: pairs.len(),
            points: constraints.iter().map(|c| c.points.len()).sum(),
            rows: rows.len(),
            awake: p
                .bodies
                .iter()
                .filter(|b| b.alive && b.kind == Kind::Dynamic && !b.asleep())
                .count(),
            apart: tally.apart,
            met: tally.met,
            touched: tally.touched,
            meetings: tally.meetings,
            times: Times {
                sync: synced - started,
                broad: paired - synced,
                narrow: collided - paired,
                pretest: tally.pretest,
                own: tally.own,
                still: tally.still,
                other: tally.other,
                build: built - collided,
                solve: solved - built,
                islands,
                island,
                after: placed - solved,
            },
        };
    }

    /// What every shape made since this was last asked.
    fn made(&mut self) -> field::Made {
        let queried = self.queried.values_mut().map(|(s, _)| s);
        let all = std::iter::once(&mut self.still)
            .chain(&mut self.shapes)
            .chain(queried);
        all.map(Shape::take_made)
            .fold(field::Made::default(), |a, b| a + b)
    }

    /// Each body whose voxels changed in place since its mass was taken
    /// weighed again (where they changed) and woken, and what was made of
    /// its matter, and of the still matter's, forgotten where they changed
    /// (`Shape::follow`).
    fn sync_in(h: &mut impl Hooks<K>) {
        let changed = h.physics_mut().sync_bodies();
        for id in changed {
            let p = h.physics_mut();
            p.logged(id);
            p.wake(id);
            h.synced(Owner::Body(id));
        }
        h.synced(Owner::Still);
    }

    /// The still matter's shape followed where its voxels changed, and
    /// each body whose voxels changed weighed again (`sync_in`). Gives
    /// those bodies.
    fn sync_bodies(&mut self) -> Vec<BodyId> {
        if let Some(still) = self.scene.object_mut(self.still_key)
            && Some(still.stamp()) != self.still_seen
        {
            self.still.follow(still);
            still.log_from_now();
            self.still_seen = Some(still.stamp());
        }
        // (Weighed at once; its shape followed before its log is begun again.)
        let (keys, scene, materials) = (&self.keys, &self.scene, &self.materials);
        self.bodies
            .par_iter_mut()
            .zip(self.shapes.par_iter_mut())
            .with_min_len(SMALL_BODIES)
            .enumerate()
            .filter_map(|(i, (b, shape))| {
                let o = keys.get(i).and_then(|k| scene.object(*k))?;
                (b.alive && o.stamp() != b.stamp).then(|| {
                    shape.follow_later(o);
                    b.reweigh(o, materials);
                    BodyId(i as u32)
                })
            })
            .collect()
    }

    /// Body `id` weighed again where its voxels changed (`Body::reweigh`),
    /// and their log begun again from there.
    pub(crate) fn reweigh(&mut self, id: BodyId) {
        let Some(key) = self.key(Owner::Body(id)) else {
            return;
        };
        let (Some(b), Some(object)) = (self.bodies.get_mut(id.0 as usize), self.scene.object(key))
        else {
            return;
        };
        b.reweigh(object, &self.materials);
        self.logged(id);
    }

    /// Body `id`'s object's voxels kept from as they are now, it weighed
    /// by them.
    fn logged(&mut self, id: BodyId) {
        if let Some(key) = self.keys.get(id.0 as usize).copied()
            && let Some(object) = self.scene.object_mut(key)
        {
            object.log_from_now();
        }
    }

    /// The solver's states (0: still matter; body `i` at `i + 1`), the
    /// contacts as constraints warm started from the last step's (the
    /// patches made so at once), each constraint's pair, and what the
    /// crushed sheets' voxels read that was not kept.
    fn constraints(
        &self,
        found: &[Found],
    ) -> (Vec<State>, Vec<Constraint>, Vec<Whose>, sheet::Reads) {
        let mut states = Vec::with_capacity(self.bodies.len() + 1);
        states.push(State::STILL);
        for b in &self.bodies {
            let moves = b.alive
                && ((b.kind == Kind::Kinematic
                    && (b.linear != Vec3::ZERO || b.angular != Vec3::ZERO))
                    || (b.kind == Kind::Dynamic && !b.asleep()));
            let (free, turns) = b.free();
            states.push(State {
                v: if moves { b.linear } else { Vec3::ZERO },
                w: if moves { b.angular } else { Vec3::ZERO },
                dp: Vec3::ZERO,
                dq: Quat::IDENTITY,
                rot0: b.rot,
                inv_mass: if moves { b.inv_mass * free } else { Vec3::ZERO },
                inv_i: if moves {
                    turns * b.inv_inertia_at(b.rot) * turns
                } else {
                    glam::Mat3::ZERO
                },
                inv_i_local: if moves {
                    b.inv_inertia
                } else {
                    glam::Mat3::ZERO
                },
                turns,
                moves,
                falls: moves && b.kind == Kind::Dynamic && b.inv_mass > 0.0,
                force: if moves { b.force } else { Vec3::ZERO },
                torque: if moves { b.torque } else { Vec3::ZERO },
                pv: Vec3::ZERO,
                pw: Vec3::ZERO,
            });
        }
        let patches: Vec<(&Found, &Patch)> = found
            .iter()
            .flat_map(|f| f.patches.iter().map(move |p| (f, p)))
            .collect();
        let made: Vec<_> = patches
            .par_iter()
            .with_min_len(SMALL_PATCHES)
            .map(|(f, patch)| {
                let mut sheets = sheet::Sheets::over(&self.sheets);
                let made = self.constraint((f.a, f.b), patch, &mut sheets);
                (made, sheets.new)
            })
            .collect();
        let (mut constraints, mut owners, mut reads) =
            (Vec::new(), Vec::new(), sheet::Reads::default());
        for ((f, patch), (made, new)) in patches.into_iter().zip(made) {
            reads.extend(new);
            if let Some((c, bearing, gives)) = made {
                constraints.push(c);
                let (samples, area) = (patch.samples, patch.area);
                owners.push(Whose {
                    a: f.a,
                    b: f.b,
                    samples,
                    area,
                    bearing,
                    gives,
                });
            }
        }
        (states, constraints, owners, reads)
    }

    /// A patch between `a` and `b` as a constraint, its points warm started
    /// from the nearest kept last step, each holding what the samples
    /// nearest it hold; and its bearing samples with what each holds.
    fn constraint(
        &self,
        (a, b): (BodyId, Owner),
        patch: &Patch,
        sheets: &mut sheet::Sheets<'_>,
    ) -> Option<(Constraint, Vec<Touch>, Vec<Giver>)> {
        let ba = self.body(a)?;
        let (ib, middle_b) = match b {
            Owner::Still => (0, Vec3::ZERO),
            Owner::Body(id) => (id.0 as usize + 1, self.body(id)?.middle),
        };
        let n = -patch.normal;
        let tangents = n.any_orthonormal_pair();
        let kept = self.kept.get(&(a, b));
        let voxel = self.object(Owner::Body(a))?.voxel_m();
        let back = ba.rot.inverse();
        let sizes = (voxel, self.object(b)?.voxel_m());
        let finer = sizes.0.min(sizes.1);
        let mut points = Vec::new();
        let (mut friction, mut restitution, mut rolling) = (0.0f32, 0.0f32, 0.0f32);
        for (i, t) in patch.points.iter().enumerate() {
            let met = self.surface_between(t.materials.0, t.materials.1);
            friction += met.friction;
            restitution = restitution.max(met.restitution);
            rolling = rolling.max(met.rolling);
            let (ra, rb) = (t.point - ba.middle, t.point - middle_b);
            let adjusted = t.sep - (rb - ra).dot(n);
            let (spring, layer, loss) = self.spring(t.materials, sizes, finer);
            let vertex = patch.cupped && i == 0;
            let mut p = Point {
                ra,
                rb,
                adjusted,
                sep: t.sep,
                spring,
                layer,
                loss,
                vertex,
                ..Point::default()
            };
            let arm = back * ra;
            let near = kept
                .into_iter()
                .flatten()
                .filter(|k| k.normal.dot(t.normal) > 0.9);
            let near = near.min_by(|x, y| x.arm.distance(arm).total_cmp(&y.arm.distance(arm)));
            if let Some(k) = near.filter(|k| k.arm.distance(arm) < 2.0 * voxel) {
                p.normal_impulse = k.normal_impulse;
                let t_world = ba.rot * k.tangent_impulse;
                p.tangent_impulse =
                    glam::Vec2::new(t_world.dot(tangents.0), t_world.dot(tangents.1));
            }
            points.push(p);
        }
        friction /= patch.points.len().max(1) as f32;
        let (samples, stretches, bearing, gives) =
            self.bears((Owner::Body(a), b), patch, (finer, sheets), &mut points);
        // The arm it rolls on: to where it bears most, its nearest point.
        let nearest = patch.points.iter().min_by(|x, y| x.sep.total_cmp(&y.sep));
        let centre = nearest.map_or(ba.middle, |t| t.point);
        let mut arm = (centre - ba.middle).dot(n).abs();
        if let Owner::Body(id) = b
            && self.body(id).is_some_and(|x| x.kind == Kind::Dynamic)
        {
            arm = arm.max((centre - middle_b).dot(n).abs());
        }
        let c = Constraint {
            a: a.0 as usize + 1,
            b: ib,
            normal: n,
            tangents,
            friction,
            restitution,
            rolling: rolling * arm,
            rolling_impulse: Vec3::ZERO,
            points,
            samples,
            stretches,
            face: finer * finer,
        };
        Some((c, bearing, gives))
    }

    /// The solved states written back to the bodies; the contacts' points
    /// kept for the next step and reported. Gives each body of at least
    /// `stops_from_kg` that moved (`Hooks::stopped`): what it lost of its
    /// speed down, and its speed down before and after.
    fn finish(
        &mut self,
        states: &[State],
        constraints: &[Constraint],
        owners: &[Whose],
        (dt, stops_from_kg): (f32, f32),
    ) -> Vec<(BodyId, f32, (f32, f32))> {
        let mut stopped = Vec::new();
        for (i, (b, s)) in self
            .bodies
            .iter_mut()
            .zip(states.iter().skip(1))
            .enumerate()
        {
            (b.force, b.torque) = (Vec3::ZERO, Vec3::ZERO);
            if !s.moves {
                continue;
            }
            if stops_from_kg > 0.0 && b.mass().kg >= stops_from_kg {
                let down = self.gravity.normalize_or_zero();
                let (was, now) = (b.linear.dot(down), s.v.dot(down));
                stopped.push((
                    BodyId(i as u32),
                    was + self.gravity.length() * dt - now,
                    (was, now),
                ));
            }
            b.middle += s.dp;
            b.rot = (s.dq * s.rot0).normalize();
            b.moved = s.dp.length() + s.dq.angle_between(Quat::IDENTITY) * b.reach;
            (b.linear, b.angular) = (s.v, s.w);
        }
        let mut kept: BTreeMap<(BodyId, Owner), Vec<Kept>> = BTreeMap::new();
        let mut reports = Vec::new();
        for (c, w) in constraints.iter().zip(owners) {
            let (a, b) = (&w.a, &w.b);
            let back = self.body(*a).map_or(Quat::IDENTITY, |x| x.rot.inverse());
            let list = kept.entry((*a, *b)).or_default();
            let (t1, t2) = c.tangents;
            let mut points = Vec::new();
            let mut force = 0.0;
            let work = c.points.iter().map(|p| p.work).sum();
            let pressed = c.points.iter().map(|p| p.pressed as f32).sum::<f32>() * c.face;
            let soft = c.points.iter().filter(|p| p.spring.is_finite());
            let peak = soft
                .map(|p| p.spring * p.deepest / c.face)
                .fold(0.0, f32::max);
            for p in &c.points {
                let a_body = self.body(*a);
                let start = a_body.map_or(Vec3::ZERO, |x| x.middle) + p.ra;
                points.push(start);
                force += p.total / dt;
                list.push(Kept {
                    normal: -c.normal,
                    arm: back * p.ra,
                    normal_impulse: p.normal_impulse,
                    tangent_impulse: back * (t1 * p.tangent_impulse.x + t2 * p.tangent_impulse.y),
                });
            }
            reports.push(Report {
                a: Owner::Body(*a),
                b: *b,
                // (Pressing now, and not last step: a contact kept within
                // the margin but not pressing has not begun.)
                began: force > 0.0
                    && !self
                        .kept
                        .get(&(*a, *b))
                        .is_some_and(|l| l.iter().any(|k| k.normal_impulse > 0.0)),
                normal: -c.normal,
                force,
                samples: w.samples,
                area: w.area,
                points,
                work,
                pressed,
                peak,
            });
        }
        // Sleeping pairs keep what they had.
        for (key, list) in std::mem::take(&mut self.kept) {
            let asleep = !self.awake(Owner::Body(key.0)) && !self.awake(key.1);
            if asleep {
                kept.entry(key).or_insert(list);
            }
        }
        self.kept = kept;
        let last = std::mem::replace(&mut self.reports, reports);
        self.resting.extend(last);
        let mut resting = std::mem::take(&mut self.resting);
        resting.retain(|r| self.asleep_pair(r));
        self.resting = resting;
        self.index_reports();
        stopped
    }

    /// The last reports of the contacts asleep now, which make none.
    pub fn resting(&self) -> &[Report] {
        &self.resting
    }

    /// The contacts asleep of `owner`: the last reports of those that
    /// sleep now, which make none.
    pub fn resting_of(&self, owner: Owner) -> impl Iterator<Item = &Report> {
        self.resting
            .iter()
            .filter(move |r| r.a == owner || r.b == owner)
    }

    /// Whether the contact `r` tells of is asleep, its bodies still there.
    fn asleep_pair(&self, r: &Report) -> bool {
        let there = |o: Owner| match o {
            Owner::Still => true,
            Owner::Body(id) => self.body(id).is_some_and(|b| b.alive),
        };
        there(r.a) && there(r.b) && !self.awake(r.a) && !self.awake(r.b)
    }

    /// Each body's object placed where the body is.
    fn place_all(&mut self) {
        for (b, key) in self.bodies.iter().zip(&self.keys) {
            if b.alive && b.kind != Kind::Static && !b.asleep() {
                self.scene.set_pose(*key, b.pose());
            }
        }
    }
}
