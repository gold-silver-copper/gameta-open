//! A body: an object of matter that moves, its mass, middle and inertia
//! always its voxels' (`docs/engine.md` §8).

use glam::{IVec3, Mat3, Quat, Vec3};
use voxphys_matter::{MassProperties, Materials, Object, Pose, Weighing};

/// A body's place among the bodies: a removed body's is the next made's
/// (`Physics::next_id`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct BodyId(pub u32);

/// How a body moves: by what meets it (dynamic), only as it is told
/// (kinematic: its velocity kept, nothing pushes it), or never (static:
/// still matter that stands where it is put, met as the still matter is).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Dynamic,
    Kinematic,
    Static,
}

/// A body: where its middle is and how it is turned, how it moves, and
/// its mass properties as its voxels give them.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub(crate) kind: Kind,
    /// Its middle (the world, m) and its turn.
    pub(crate) middle: Vec3,
    pub(crate) rot: Quat,
    pub(crate) linear: Vec3,
    pub(crate) angular: Vec3,
    /// The force (N) and torque (N·m) on it through the next step.
    pub(crate) force: Vec3,
    pub(crate) torque: Vec3,
    pub(crate) mass: MassProperties,
    /// Its voxels' own weighing (`mass` but its load), and the box they
    /// fill (voxels): kept through edits (`Body::reweigh`).
    weighing: Weighing,
    bounds: Option<(IVec3, IVec3)>,
    /// What is fixed to it that is no matter of its own (a body's carried
    /// kit), in its object's frame: weighed with its voxels.
    pub(crate) load: Option<MassProperties>,
    /// How far its matter reaches from its middle (m).
    pub(crate) reach: f32,
    pub(crate) inv_mass: f32,
    /// The inverse of its inertia about its middle, in its own axes.
    pub(crate) inv_inertia: Mat3,
    /// Its voxels' stamp its mass was taken from.
    pub(crate) stamp: u64,
    /// How long it has gone slower than the sleep thresholds (s), and how
    /// far its fastest point moved in its last step (m: its middle's way
    /// and its turn's at its farthest matter).
    pub(crate) still_s: f32,
    pub(crate) moved: f32,
    /// Asleep, and the group it fell asleep with (woken together).
    pub(crate) asleep: Option<u32>,
    /// The tones of its voxels that pass through the still matter or a
    /// static body, each with it (`Physics::pass_still`).
    pub(crate) passes: Vec<(u8, crate::Owner)>,
    /// Which bodies it meets (`Physics::set_filter`).
    pub(crate) filter: crate::Filter,
    /// Its axes locked (the world's; `Physics::lock`): along which it
    /// never moves, and about which it never turns.
    pub(crate) locked: ([bool; 3], [bool; 3]),
    pub(crate) alive: bool,
}

impl Body {
    /// A body of `object` placed at `pose`, its mass from `materials`.
    pub(crate) fn new(kind: Kind, object: &Object, pose: Pose, materials: &Materials) -> Self {
        let mut body = Self {
            kind,
            middle: pose.at,
            rot: pose.rot.normalize(),
            linear: Vec3::ZERO,
            angular: Vec3::ZERO,
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
            mass: MassProperties {
                kg: 0.0,
                centre: Vec3::ZERO,
                inertia: Mat3::ZERO,
            },
            weighing: Weighing::NONE,
            bounds: None,
            load: None,
            reach: 0.0,
            inv_mass: 0.0,
            inv_inertia: Mat3::ZERO,
            stamp: object.stamp(),
            still_s: 0.0,
            moved: 0.0,
            asleep: None,
            passes: Vec::new(),
            filter: crate::Filter::DEFAULT,
            locked: ([false; 3], [false; 3]),
            alive: true,
        };
        body.weigh(object, materials);
        body
    }

    /// Its mass properties taken again from `object`'s voxels, its frame
    /// kept where it is.
    fn weigh(&mut self, object: &Object, materials: &Materials) {
        self.weighing = Weighing::of(object, materials);
        self.bounds = object.bounds();
        self.weighed(object);
    }

    /// Its mass properties taken again from `object`'s voxels where they
    /// changed since it was last weighed (`Object::since`): those taken
    /// out and put in, not all weighed again. (Weighed in full where that
    /// is not known.)
    pub(crate) fn reweigh(&mut self, object: &Object, materials: &Materials) {
        let Some(changes) = object.since(self.stamp) else {
            return self.weigh(object, materials);
        };
        let (mut bounds, mut edge) = (self.bounds, false);
        for (p, before) in changes {
            let now = object.get(p);
            if before == now {
                continue;
            }
            self.weighing.change((object, materials), p, (before, now));
            match (bounds, now) {
                // (Grown by what came; taken again, once, if one went from
                // its edge.)
                (Some((lo, hi)), Some(_)) => bounds = Some((lo.min(p), hi.max(p + IVec3::ONE))),
                (None, Some(_)) => bounds = Some((p, p + IVec3::ONE)),
                (Some((lo, hi)), None) => edge |= (p.cmpeq(lo) | p.cmpeq(hi - IVec3::ONE)).any(),
                (None, None) => {}
            }
        }
        self.bounds = if edge { object.bounds() } else { bounds };
        self.weighed(object);
    }

    /// Its mass, reach and inverses from its weighing, its frame kept
    /// where it is.
    fn weighed(&mut self, object: &Object) {
        let pose = self.pose();
        let own = self.weighing.mass();
        self.mass = self.load.map_or(own, |load| own.with(load));
        self.stamp = object.stamp();
        let s = object.voxel_m();
        self.reach = self.bounds.map_or(0.0, |(lo, hi)| {
            let (lo, hi) = (
                lo.as_vec3() * s - self.mass.centre,
                hi.as_vec3() * s - self.mass.centre,
            );
            lo.abs().max(hi.abs()).length()
        });
        self.middle = pose.to_world(self.mass.centre);
        let dynamic = self.kind == Kind::Dynamic && self.mass.kg > 0.0;
        self.inv_mass = if dynamic { 1.0 / self.mass.kg } else { 0.0 };
        let det = self.mass.inertia.determinant();
        self.inv_inertia = if dynamic && det.is_finite() && det > 0.0 {
            self.mass.inertia.inverse()
        } else {
            Mat3::ZERO
        };
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Where its object's frame is: what the scene places its voxels by.
    pub fn pose(&self) -> Pose {
        Pose::new(self.middle - self.rot * self.mass.centre, self.rot)
    }

    /// Where its middle (its centre of mass) is (m).
    pub fn middle(&self) -> Vec3 {
        self.middle
    }

    pub fn linear(&self) -> Vec3 {
        self.linear
    }

    pub fn angular(&self) -> Vec3 {
        self.angular
    }

    /// Its mass (kg), its middle in its object's frame (m), and its
    /// inertia about that middle (kg·m², its frame's axes).
    pub fn mass(&self) -> MassProperties {
        self.mass
    }

    /// How far its matter reaches from its middle (m): what its box gives.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// The box its voxels fill, exactly (voxel coordinates, the upper one
    /// past the last; its object's frame).
    pub fn voxel_box(&self) -> Option<(IVec3, IVec3)> {
        self.bounds
    }

    pub fn asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// The inverse of its inertia in the world's axes, turned `rot`.
    pub(crate) fn inv_inertia_at(&self, rot: Quat) -> Mat3 {
        let r = Mat3::from_quat(rot);
        r * self.inv_inertia * r.transpose()
    }

    /// Its axes locked (`Physics::lock`): along which it never moves,
    /// and about which it never turns (the world's axes).
    pub fn locked(&self) -> ([bool; 3], [bool; 3]) {
        self.locked
    }

    /// What of a motion its locks let through: a mask on a velocity (1
    /// along a free axis, 0 along a locked one), and one on a turn.
    pub(crate) fn free(&self) -> (Vec3, Mat3) {
        let mask =
            |axes: [bool; 3]| Vec3::from_array(axes.map(|locked| if locked { 0.0 } else { 1.0 }));
        (
            mask(self.locked.0),
            Mat3::from_diagonal(mask(self.locked.1)),
        )
    }

    /// The velocity of its matter at `point` (the world).
    pub fn velocity_at(&self, point: Vec3) -> Vec3 {
        self.linear + self.angular.cross(point - self.middle)
    }

    /// Its mass as met at `point` (the world) along `normal` (kg): what a
    /// blow there along it moves, less than its whole mass as far as the
    /// blow turns it (a spinning thing's edge hands on little of its going).
    pub fn mass_at(&self, point: Vec3, normal: Vec3) -> f32 {
        let rn = (point - self.middle).cross(normal.normalize_or_zero());
        let inv = self.inv_mass + rn.dot(self.inv_inertia_at(self.rot) * rn);
        if inv > 0.0 { 1.0 / inv } else { 0.0 }
    }

    /// Its kinetic energy (J).
    pub fn energy(&self) -> f32 {
        let w_body = self.rot.inverse() * self.angular;
        0.5 * self.mass.kg * self.linear.length_squared()
            + 0.5 * w_body.dot(self.mass.inertia * w_body)
    }
}
