//! The simulation: bodies, joints, beams and contacts, stepped by substeps.
//!
//! One step: find contacts once (broad phase, then narrow phase with a margin covering how far
//! things can move in the step, struck by what they touch included), then for each substep integrate, solve every constraint once on
//! positions, derive velocities, and solve friction, bounce and dampers on velocities. Contacts
//! keep their points in body frames, so their depth is measured afresh every substep.

use std::sync::Arc;

use glam::{DQuat, DVec3};

use crate::beam::{Beam, BeamSpec, Cold, Link, Node, RESOLVE};
use crate::body::{Body, Collider, Give, Material};
use crate::broad::{self, Aabb};
use crate::collide::{self, Touch};
use crate::grid::{self, Grid};
use crate::island::{self, Island};
use crate::joint::{Joint, JointKind, Plastic};
use crate::math::segment_point;
use crate::shape::{Face, Hull, Shape};
use crate::slots::{BeamId, BodyId, JointId, Slots};
use crate::terrain::{self, Terrain};
use crate::{Error, finite, positive};

/// Solver settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub gravity: DVec3,
    /// Substeps per step; each solves every constraint once. More is stiffer and costs linearly.
    pub substeps: u32,
    /// No body moves faster than this (m/s): a bound on what a solver blow-up can do.
    pub max_speed: f64,
    /// No body turns faster than this (rad/s).
    pub max_angular_speed: f64,
    /// Whether islands at rest fall asleep: once every body of one has stayed slower than
    /// `SLEEP_SPEED` for `SLEEP_AFTER`, it is not solved, and its bodies at rest, until it is
    /// woken (by an awake or moving body meeting it, a joint to one, any write to it or what it
    /// rests on through the `Sim`, or the ground under it changing). After voxphys, after
    /// Catto's "Simulation Islands".
    pub sleep: bool,
}

impl Settings {
    fn validate(&self) -> Result<(), Error> {
        if !(1..=1000).contains(&self.substeps) {
            return Err(Error::OutOfRange("substeps", self.substeps as f64));
        }
        finite(self.gravity, "gravity")?;
        if self.max_speed.is_nan() || self.max_speed <= 0.0 {
            return Err(Error::OutOfRange("max speed", self.max_speed));
        }
        if self.max_angular_speed.is_nan() || self.max_angular_speed <= 0.0 {
            return Err(Error::OutOfRange(
                "max angular speed",
                self.max_angular_speed,
            ));
        }
        Ok(())
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            gravity: DVec3::new(0.0, -9.81, 0.0),
            substeps: 16,
            max_speed: 300.0,
            max_angular_speed: 500.0,
            sleep: true,
        }
    }
}

/// A contact from the last step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactReport {
    pub a: BodyId,
    /// `BodyId::WORLD` for the ground.
    pub b: BodyId,
    pub point: DVec3,
    /// From b to a.
    pub normal: DVec3,
    /// Total normal impulse over the step, N·s.
    pub impulse: f64,
    /// Total friction impulse on a over the step, N·s (along the surface).
    pub friction: DVec3,
    /// The combined friction and bounce of the two surfaces.
    pub material: Material,
    /// Fastest closing speed along the normal seen in the step, m/s: how hard it hit.
    pub approach_speed: f64,
}

/// A beam that snapped in the last step; its id no longer names anything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrokenBeam {
    pub id: BeamId,
    pub a: BodyId,
    pub b: BodyId,
    /// The work it did bending before it snapped, its last step's included (J).
    pub absorbed: f64,
}

/// A joint that broke in the last step, and the work it did bending for good first (J).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrokenJoint {
    pub id: JointId,
    pub a: BodyId,
    pub b: BodyId,
    pub absorbed: f64,
}

/// What happened in the last step besides motion.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Events {
    pub broken_beams: Vec<BrokenBeam>,
    pub broken_joints: Vec<BrokenJoint>,
    /// Bodies whose state went non-finite or out of bounds; they were put back where the step
    /// began, at rest.
    pub recovered: Vec<BodyId>,
    /// Beams whose rest length went non-finite; they keep the rest length they began the step with.
    pub recovered_beams: Vec<BeamId>,
}

/// What a contact's round side (a ball's centre, a point of a capsule's core) touches: enough of
/// the other side to find the point nearest it again as the two move within a step.
#[derive(Debug, Clone)]
enum Across {
    /// Nothing to find again: a hull's corner or edge against another hull's face or edge, as
    /// found at the start of the step.
    Fixed,
    /// The terrain under a's point (b is the world body).
    Ground,
    /// The other body's hull, placed in that body's frame.
    Hull {
        hull: Arc<Hull>,
        offset: DVec3,
        rotation: DQuat,
        round_is_a: bool,
    },
    /// Two round shapes: a's core (a ball's centre twice, a capsule's segment's ends) in a's
    /// frame, and b's in b's.
    Core((DVec3, DVec3), (DVec3, DVec3)),
}

#[derive(Debug, Clone)]
pub(crate) struct Contact {
    pub(crate) a: u32,
    pub(crate) b: u32,
    la: DVec3,
    lb: DVec3,
    ra: f64,
    rb: f64,
    n: DVec3,
    /// The touching material points of a and b in their own frames, from the start of the step
    /// or the last slip: static friction holds them together.
    ma: DVec3,
    mb: DVec3,
    material: Material,
    /// What its round side touches, and where that side's point was in the other body's frame
    /// when the nearest point across was last found.
    across: Across,
    /// The give of its surfaces, if they give: a spring and damper instead of a hard stop.
    give: Option<Give>,
    seen: DVec3,
    lambda: f64,
    pre_speed: f64,
    impulse: f64,
    friction: DVec3,
    approach: f64,
}

impl Contact {
    #[allow(clippy::too_many_arguments)]
    fn new(
        ia: u32,
        ib: u32,
        a: &Body,
        b: &Body,
        la: DVec3,
        lb: DVec3,
        (ra, rb): (f64, f64),
        n: DVec3,
        material: Material,
    ) -> Contact {
        let mut c = Contact {
            a: ia,
            b: ib,
            la,
            lb,
            ra,
            rb,
            n,
            ma: DVec3::ZERO,
            mb: DVec3::ZERO,
            material,
            across: Across::Fixed,
            give: None,
            seen: DVec3::ZERO,
            lambda: 0.0,
            pre_speed: 0.0,
            impulse: 0.0,
            friction: DVec3::ZERO,
            approach: 0.0,
        };
        c.anchor(a, b);
        c
    }

    /// Pins static friction to the material points touching now: a's surface point, and the
    /// point of b straight across from it along the normal.
    fn anchor(&mut self, a: &Body, b: &Body) {
        let (pa, _, gap) = contact_points(self, a, b);
        self.ma = a.local_point(pa);
        self.mb = b.local_point(pa - self.n * gap);
    }
}

/// Room left between things before they count as touching, beyond how far they can move.
const CONTACT_SLOP: f64 = 0.005;
/// How far an anchored point may leave the surface along the normal before it is let go (m).
const ANCHOR_LIFT: f64 = 1e-3;
/// A round contact finds the nearest point across afresh once its point has moved this far past
/// the other body (m), so a fast node meets a crest or ledge where it is, not the plane from the
/// start of the step, and a ball passing a box's corner is not held off the corner's plane.
const RESAMPLE: f64 = 0.0005;
/// Terrain sampling skips points higher above the ground than this many times their reach: a
/// slope of up to 70° (cos = 0.34) puts the surface no nearer along its normal than that.
const STEEPEST_COS: f64 = 0.34;
/// Terrain under a point's path through a step is checked at least this often (m), so a ramp it
/// will run into is found before it gets there.
const PATH_STEP: f64 = 0.05;
/// A hull's face is looked under for ground between its corners when it looks down at least
/// this much (the cosine of its normal with straight down).
const FACING_DOWN: f64 = 0.3;
/// How far apart the points along a hull's edges and across its faces the ground is looked for at
/// are (m), before the deepest is closed in on `FACE_CLOSINGS` times, halving the step each time.
const FACE_STEP: f64 = 0.25;
const FACE_CLOSINGS: usize = 5;
/// How much further the ground must come up into a face at a point than at the one before it for
/// that point to be where it comes up most (m): rounding, on level ground under a level face.
const TINY: f64 = 1e-9;
/// A body slower than this (m/s), at its middle and at the farthest point of its collider, is
/// still; an island all of whose bodies have been still this long (s) falls asleep: Box2D v3's
/// (`b2_defaultSleepThreshold`, `b2_timeToSleep`), as voxphys's.
const SLEEP_SPEED: f64 = 0.05;
const SLEEP_AFTER: f64 = 0.5;
/// How far the ground under a sleeper may move before it wakes (m): rounding only.
const REST_SLACK: f64 = 1e-6;
/// How near a body written to a sleeper wakes (m).
const STIR_REACH: f64 = 0.05;
/// How many times the contacts are found again for the speeds bodies may be struck to within the
/// step, and how far along a row of things touching a strike is passed in each.
const STRUCK_ROUNDS: usize = 3;
/// A body may be struck to this much faster (m/s) before its contacts are found again for it.
const STRUCK_SLACK: f64 = 0.05;
/// Farther than this from the origin is lost (m).
const WORLD_LIMIT: f64 = 1.0e6;

/// Reusable buffers for `Sim::islands`, avoiding per-step heap allocations.
#[derive(Default)]
struct IslandScratch {
    parent: Vec<u32>,
    island_of: Vec<u32>,
    local: Vec<u32>,
    of_root: Vec<u32>,
    islands: Vec<Island>,
}

pub struct Sim {
    pub settings: Settings,
    bodies: Slots<Body>,
    joints: Slots<Joint>,
    beams: Slots<Beam>,
    contacts: Vec<Contact>,
    /// Last step's contacts, sorted by pair, to carry static friction anchors over.
    last: Vec<Contact>,
    reports: Vec<ContactReport>,
    events: Events,
    connected: Vec<(u32, u32)>,
    connected_dirty: bool,
    /// Beam slots in solving order: greedily coloured so that neighbours in the order share no
    /// body and the processor can overlap them. Rebuilt when beams change.
    beam_order: Vec<u32>,
    order_dirty: bool,
    /// Working copies for the beam passes, rebuilt each step from `beams` and `bodies`.
    nodes: Vec<Node>,
    links: Vec<Link>,
    colds: Vec<Cold>,
    node_of: Vec<u32>,
    start: Vec<(DVec3, DQuat)>,
    boxes: Vec<Aabb>,
    /// The still bodies' boxes.
    grid: Grid,
    /// How many pairs of boxes the last step's broad phase compared.
    pub(crate) compared: usize,
    pairs: Vec<(u32, u32)>,
    touches: Vec<Touch>,
    collide_scratch: collide::Scratch,
    points: Vec<(DVec3, f64)>,
    pushes: Vec<(u32, DVec3)>,
    /// By slot: how much faster than when the step began each body may be struck to within it
    /// (m/s), by what it touches.
    struck: Vec<f64>,
    /// Points across a hull's face, for `ground_in_face`.
    face: Vec<Option<DVec3>>,
    depths: Vec<f64>,
    found: Vec<(DVec3, f64)>,
    recovered: Vec<u32>,
    /// The most threads the islands run on.
    pub(crate) threads: usize,
    /// Last step's islands, emptied, so the next step's reuse their room.
    spare: Vec<Island>,
    island_scratch: IslandScratch,
    /// Sleeping groups handed out so far, and the contacts each was resting on when it fell
    /// asleep, reported each step while it sleeps.
    groups: u32,
    kept: Vec<(u32, ContactReport)>,
    /// Each sleeping group's points on the ground, and the ground's height at each when it fell
    /// asleep: the ground is the game's, given anew each step, and a change under any of them
    /// wakes the group.
    rests: Vec<(u32, DVec3, f64)>,
    /// Since the last step, the boxes of bodies written to or taken away as they were, and the
    /// bodies written to or added: the sleepers they touch, there or where they now are, wake.
    stirred: Vec<(DVec3, DVec3)>,
    moved: Vec<u32>,
}

impl Sim {
    pub fn new(settings: Settings) -> Sim {
        let mut bodies = Slots::default();
        bodies.insert(Body::fixed(DVec3::ZERO, DQuat::IDENTITY));
        Sim {
            settings,
            bodies,
            joints: Slots::default(),
            beams: Slots::default(),
            contacts: Vec::new(),
            last: Vec::new(),
            reports: Vec::new(),
            events: Events::default(),
            connected: Vec::new(),
            connected_dirty: false,
            beam_order: Vec::new(),
            order_dirty: false,
            nodes: Vec::new(),
            links: Vec::new(),
            colds: Vec::new(),
            node_of: Vec::new(),
            start: Vec::new(),
            boxes: Vec::new(),
            grid: Grid::default(),
            compared: 0,
            pairs: Vec::new(),
            touches: Vec::new(),
            collide_scratch: collide::Scratch::default(),
            points: Vec::new(),
            pushes: Vec::new(),
            struck: Vec::new(),
            face: Vec::new(),
            depths: Vec::new(),
            found: Vec::new(),
            recovered: Vec::new(),
            threads: island::threads(),
            spare: Vec::new(),
            island_scratch: IslandScratch::default(),
            groups: 0,
            kept: Vec::new(),
            rests: Vec::new(),
            stirred: Vec::new(),
            moved: Vec::new(),
        }
    }

    // ----- bodies -----

    pub fn add_body(&mut self, body: Body) -> Result<BodyId, Error> {
        body.validate()?;
        let (index, generation) = self.bodies.insert(body);
        self.moved.push(index);
        Ok(BodyId { index, generation })
    }

    /// Removes a body with every joint and beam attached to it. The world body stays.
    pub fn remove_body(&mut self, id: BodyId) -> Option<Body> {
        if id == BodyId::WORLD {
            return None;
        }
        self.stir(id)?;
        let body = self.bodies.remove(id.index, id.generation)?;
        let joints: Vec<JointId> = self
            .joints()
            .filter(|(_, j)| j.a == id || j.b == id)
            .map(|(jid, _)| jid)
            .collect();
        for j in joints {
            self.remove_joint(j);
        }
        let beams: Vec<BeamId> = self
            .beams()
            .filter(|(_, b)| b.a == id || b.b == id)
            .map(|(bid, _)| bid)
            .collect();
        for b in beams {
            self.remove_beam(b);
        }
        Some(body)
    }

    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.bodies.get(id.index, id.generation)
    }

    /// The body to change directly: teleport it, set its velocity, swap its collider. Values that
    /// are not finite are caught at the next step and the body is put back.
    /// Writing to a body wakes it, and whatever it touches where it stands and where it is put.
    pub fn body_mut(&mut self, id: BodyId) -> Option<&mut Body> {
        if id == BodyId::WORLD {
            return None;
        }
        self.stir(id)?;
        self.moved.push(id.index);
        self.bodies.get_mut(id.index, id.generation)
    }

    pub fn bodies(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        self.bodies
            .ids()
            .map(|(index, generation, b)| (BodyId { index, generation }, b))
    }

    /// Applies `force` (N) at world point `at` for the next step. Forces add up until the step.
    pub fn apply_force(&mut self, id: BodyId, force: DVec3, at: DVec3) -> Result<(), Error> {
        finite(force, "force")?;
        finite(at, "force point")?;
        let b = self.body_mut(id).ok_or(Error::UnknownId)?;
        b.force += force;
        b.torque += (at - b.position).cross(force);
        Ok(())
    }

    /// Applies `impulse` (N·s) at world point `at` now: the velocities change at once.
    pub fn apply_impulse(&mut self, id: BodyId, impulse: DVec3, at: DVec3) -> Result<(), Error> {
        finite(impulse, "impulse")?;
        finite(at, "impulse point")?;
        let b = self.body_mut(id).ok_or(Error::UnknownId)?;
        let r = at - b.position;
        b.impulse(impulse, r);
        Ok(())
    }

    /// Applies `torque` (N·m, world) for the next step.
    pub fn apply_torque(&mut self, id: BodyId, torque: DVec3) -> Result<(), Error> {
        finite(torque, "torque")?;
        self.body_mut(id).ok_or(Error::UnknownId)?.torque += torque;
        Ok(())
    }

    // ----- joints -----

    /// Joins a and b at world point `anchor`, with the joint frame `frame` in the world, as the
    /// bodies stand now. That pose is the joint's rest: a ball drive's identity target holds it.
    pub fn add_joint(
        &mut self,
        a: BodyId,
        b: BodyId,
        anchor: DVec3,
        frame: DQuat,
        kind: JointKind,
    ) -> Result<JointId, Error> {
        self.wake(a.index);
        self.wake(b.index);
        finite(anchor, "joint anchor")?;
        if !frame.is_finite() || frame.length() < 1e-6 {
            return Err(Error::NotFinite("joint frame"));
        }
        if a == b {
            return Err(Error::SameBody);
        }
        self.check_kind(a, b, &kind)?;
        let frame = frame.normalize();
        let (ba, bb) = (
            self.body(a).ok_or(Error::UnknownId)?,
            self.body(b).ok_or(Error::UnknownId)?,
        );
        let joint = Joint::new(
            a,
            b,
            ba.local_point(anchor),
            bb.local_point(anchor),
            ba.rotation.inverse() * frame,
            bb.rotation.inverse() * frame,
            kind,
        );
        let (index, generation) = self.joints.insert(joint);
        self.connected_dirty = true;
        Ok(JointId { index, generation })
    }

    pub fn joint(&self, id: JointId) -> Option<&Joint> {
        self.joints.get(id.index, id.generation)
    }

    /// A valid kind for a joint between a and b: numbers in range, and nothing that turns a
    /// particle, which has no rotation to give (join it by beams, or by a ball joint without
    /// limits or drive, and let the node network carry torque).
    fn check_kind(&self, a: BodyId, b: BodyId, kind: &JointKind) -> Result<(), Error> {
        kind.validate()?;
        for id in [a, b] {
            let body = self.body(id).ok_or(Error::UnknownId)?;
            if body.is_dynamic() && body.inv_inertia == DVec3::ZERO && kind.turns() {
                return Err(Error::ParticleCannotTurn(id));
            }
        }
        Ok(())
    }

    /// Changes a joint's kind: its limits, drive and drive targets (a muscle's pose, a motor's
    /// speed). The anchors and frames stay.
    pub fn set_joint_kind(&mut self, id: JointId, kind: JointKind) -> Result<(), Error> {
        self.wake_joint(id);
        let joint = self.joint(id).ok_or(Error::UnknownId)?;
        if joint.plastic.is_some() && matches!(kind, JointKind::Ball { .. }) {
            return Err(Error::PlasticBall);
        }
        let (a, b) = joint.bodies();
        self.check_kind(a, b, &kind)?;
        if let Some(j) = self.joints.get_mut(id.index, id.generation) {
            j.kind = kind;
        }
        Ok(())
    }

    /// The mean force (N) and torque (N·m) over a step past which the joint breaks; infinite for
    /// never.
    pub fn set_joint_strength(
        &mut self,
        id: JointId,
        force: f64,
        torque: f64,
    ) -> Result<(), Error> {
        self.wake_joint(id);
        for (v, what) in [(force, "break force"), (torque, "break torque")] {
            if v.is_nan() || v < 0.0 {
                return Err(Error::OutOfRange(what, v));
            }
        }
        let j = self
            .joints
            .get_mut(id.index, id.generation)
            .ok_or(Error::UnknownId)?;
        j.break_force = force;
        j.break_torque = torque;
        Ok(())
    }

    /// How the joint's locked turning gives way: bending for good past a yield torque and
    /// snapping past a bend (`Plastic`), or never (`None`, the default).
    pub fn set_joint_plastic(
        &mut self,
        id: JointId,
        plastic: Option<Plastic>,
    ) -> Result<(), Error> {
        self.wake_joint(id);
        let j = self
            .joints
            .get_mut(id.index, id.generation)
            .ok_or(Error::UnknownId)?;
        if let Some(p) = &plastic {
            p.validate()?;
            if matches!(j.kind, JointKind::Ball { .. }) {
                return Err(Error::PlasticBall);
            }
        }
        j.plastic = plastic;
        Ok(())
    }

    /// Whether the two bodies' colliders touch each other (they do not by default).
    pub fn set_joint_collide(&mut self, id: JointId, collide: bool) -> Result<(), Error> {
        self.wake_joint(id);
        let j = self
            .joints
            .get_mut(id.index, id.generation)
            .ok_or(Error::UnknownId)?;
        j.collide_connected = collide;
        self.connected_dirty = true;
        Ok(())
    }

    pub fn remove_joint(&mut self, id: JointId) -> Option<Joint> {
        self.wake_joint(id);
        self.connected_dirty = true;
        self.joints.remove(id.index, id.generation)
    }

    pub fn joints(&self) -> impl Iterator<Item = (JointId, &Joint)> {
        self.joints
            .ids()
            .map(|(index, generation, j)| (JointId { index, generation }, j))
    }

    /// A hinge angle or slider position and its rate, now.
    pub fn joint_coordinate(&self, id: JointId) -> Option<(f64, f64)> {
        let j = self.joint(id)?;
        Some(j.coordinate(self.body(j.a)?, self.body(j.b)?))
    }

    // ----- beams -----

    /// A beam between world points `at_a` on a and `at_b` on b, as the bodies stand now; its rest
    /// length is their distance.
    pub fn add_beam(
        &mut self,
        a: BodyId,
        b: BodyId,
        at_a: DVec3,
        at_b: DVec3,
        spec: BeamSpec,
    ) -> Result<BeamId, Error> {
        self.wake(a.index);
        self.wake(b.index);
        finite(at_a, "beam anchor")?;
        finite(at_b, "beam anchor")?;
        if a == b {
            return Err(Error::SameBody);
        }
        spec.validate()?;
        let length = at_a.distance(at_b);
        if length < 1e-4 {
            return Err(Error::OutOfRange("beam length", length));
        }
        let (ba, bb) = (
            self.body(a).ok_or(Error::UnknownId)?,
            self.body(b).ok_or(Error::UnknownId)?,
        );
        let beam = Beam::new(
            a,
            b,
            ba.local_point(at_a),
            bb.local_point(at_b),
            length,
            spec,
        );
        let (index, generation) = self.beams.insert(beam);
        self.connected_dirty = true;
        self.order_dirty = true;
        Ok(BeamId { index, generation })
    }

    pub fn beam(&self, id: BeamId) -> Option<&Beam> {
        self.beams.get(id.index, id.generation)
    }

    pub fn set_beam_spec(&mut self, id: BeamId, spec: BeamSpec) -> Result<(), Error> {
        spec.validate()?;
        self.wake_beam(id);
        self.beams
            .get_mut(id.index, id.generation)
            .ok_or(Error::UnknownId)?
            .spec = spec;
        Ok(())
    }

    /// The stiffest beam between a and b (anchored at their centres of mass) that steps of `dt`
    /// resolve at the current substep count, N/m. A stiffer beam acts as this stiff. Anchors off
    /// a rigid body's centre resolve somewhat less.
    pub fn beam_stiffness_limit(&self, a: BodyId, b: BodyId, dt: f64) -> Result<f64, Error> {
        positive(dt, "time step")?;
        let w = self.body(a).ok_or(Error::UnknownId)?.inv_mass
            + self.body(b).ok_or(Error::UnknownId)?.inv_mass;
        let h = dt / self.settings.substeps.max(1) as f64;
        Ok(if w > 0.0 {
            1.0 / (RESOLVE * w * h * h)
        } else {
            f64::INFINITY
        })
    }

    pub fn remove_beam(&mut self, id: BeamId) -> Option<Beam> {
        self.wake_beam(id);
        self.connected_dirty = true;
        self.order_dirty = true;
        self.beams.remove(id.index, id.generation)
    }

    pub fn beams(&self) -> impl Iterator<Item = (BeamId, &Beam)> {
        self.beams
            .ids()
            .map(|(index, generation, b)| (BeamId { index, generation }, b))
    }

    // ----- sleep -----

    /// Wakes the group body `i` sleeps in.
    fn wake(&mut self, i: u32) {
        if let Some(group) = self.bodies.at(i).and_then(|b| b.asleep) {
            self.wake_group(group);
        }
    }

    fn wake_group(&mut self, group: u32) {
        for (_, b) in self.bodies.iter_mut() {
            if b.asleep == Some(group) {
                b.asleep = None;
                b.still = 0.0;
            }
        }
        self.rests.retain(|r| r.0 != group);
    }

    fn anyone_asleep(&self) -> bool {
        self.bodies.iter().any(|(_, b)| b.is_asleep())
    }

    fn wake_joint(&mut self, id: JointId) {
        if let Some((a, b)) = self.joint(id).map(Joint::bodies) {
            self.wake(a.index);
            self.wake(b.index);
        }
    }

    fn wake_beam(&mut self, id: BeamId) {
        if let Some((a, b)) = self.beam(id).map(|b| (b.a, b.b)) {
            self.wake(a.index);
            self.wake(b.index);
        }
    }

    /// Wakes body `id`, and at the next step the sleepers within `STIR_REACH` of its collider as
    /// it is now: what rests on a block or is pressed by it wakes when the block is moved,
    /// changed or taken away. None if there is no such body.
    fn stir(&mut self, id: BodyId) -> Option<()> {
        let b = self.body(id)?;
        let reach = reach_box(b);
        self.stirred.push(reach);
        self.wake(id.index);
        Some(())
    }

    /// Wakes the sleepers an awake or moving body met this step, or is joined to: whether any.
    fn wake_touched(&mut self) -> bool {
        let bodies = &self.bodies;
        let stirs = |i: u32| bodies.at(i).is_some_and(Body::stirs);
        let asleep = |i: u32| bodies.at(i).is_some_and(Body::is_asleep);
        let node_body = |k: u32| self.nodes.get(k as usize).map_or(u32::MAX, |n| n.body);
        let pairs = self
            .contacts
            .iter()
            .map(|c| (c.a, c.b))
            .chain(self.joints.iter().map(|(_, j)| (j.a.index, j.b.index)))
            .chain(
                self.links
                    .iter()
                    .map(|l| (node_body(l.ka), node_body(l.kb))),
            );
        let woken: Vec<u32> = pairs
            .flat_map(|(a, b)| [(a, b), (b, a)])
            .filter(|&(a, b)| asleep(a) && stirs(b))
            .map(|(a, _)| a)
            .collect();
        for &i in &woken {
            self.wake(i);
        }
        !woken.is_empty()
    }

    /// Wakes the sleepers what was written to since the last step touches, where it was and
    /// where it now is; every sleeper if sleep is off; and each sleeper whose ground has moved
    /// under it.
    fn wake_stirred(&mut self, ground: Option<&dyn Terrain>) {
        if !self.anyone_asleep() {
            self.stirred.clear();
            self.moved.clear();
            return;
        }
        if !self.settings.sleep {
            self.stirred.clear();
            self.moved.clear();
            for (_, b) in self.bodies.iter_mut() {
                if b.asleep.is_some() {
                    b.asleep = None;
                    b.still = 0.0;
                }
            }
            self.rests.clear();
            return;
        }
        for i in self.moved.drain(..) {
            if let Some(b) = self.bodies.at(i) {
                self.stirred.push(reach_box(b));
            }
        }
        if !self.stirred.is_empty() {
            let boxes = &self.stirred;
            let woken: Vec<u32> = self
                .bodies
                .iter()
                .filter(|(_, b)| b.is_asleep())
                .filter(|(_, b)| {
                    let (l, h) = reach_box(b);
                    boxes
                        .iter()
                        .any(|(lo, hi)| l.cmple(*hi).all() && lo.cmple(h).all())
                })
                .map(|(i, _)| i)
                .collect();
            self.stirred.clear();
            for i in woken {
                self.wake(i);
            }
        }
        // A group whose ground has moved under any point it rests on.
        let moved: Vec<u32> = self
            .rests
            .iter()
            .filter(|(_, p, h)| ground.is_none_or(|g| (g.height(*p) - h).abs() > REST_SLACK))
            .map(|r| r.0)
            .collect();
        for group in moved {
            self.wake_group(group);
        }
    }

    /// Each island's bodies' still time advanced, and each island all of whose bodies have been
    /// still `SLEEP_AFTER` put to sleep: still is slower than `SLEEP_SPEED` at the middle and at
    /// the farthest point of the collider, in the velocity and in how far it moved over the step
    /// (a push out is no rest), and touching or joined to nothing that is given a speed.
    fn fall_asleep(&mut self, islands: &[Island], dt: f64, ground: Option<&dyn Terrain>) {
        let Some((_, moving)) = islands.split_last() else {
            return;
        };
        for island in moving {
            let owned = island.slots.get(..island.owned).unwrap_or(&[]);
            let stirred = island
                .bodies
                .get(island.owned..)
                .unwrap_or(&[])
                .iter()
                .any(Body::stirs);
            let mut least = f64::INFINITY;
            for &slot in owned {
                let start = self.start.get(slot as usize).copied();
                let Some(b) = self.bodies.at_mut(slot) else {
                    continue;
                };
                // (Its middle's speed first: most bodies that move are told by that alone.)
                let still =
                    self.settings.sleep && !stirred && b.velocity.length() < SLEEP_SPEED && {
                        let r = turning_reach(b);
                        let speed = b.velocity.length() + b.angular_velocity.length() * r;
                        let moved = start.map_or(0.0, |(p, q)| {
                            b.position.distance(p) + q.angle_between(b.rotation) * r
                        }) / dt;
                        speed.max(moved) < SLEEP_SPEED
                    };
                b.still = if still { b.still + dt } else { 0.0 };
                least = least.min(b.still);
            }
            if least < SLEEP_AFTER {
                continue;
            }
            self.groups = self.groups.wrapping_add(1);
            let group = self.groups;
            let held = self
                .reports
                .iter()
                .filter(|r| owned.contains(&r.a.index) || owned.contains(&r.b.index))
                // (Resting, not struck.)
                .map(|r| {
                    (
                        group,
                        ContactReport {
                            approach_speed: 0.0,
                            ..*r
                        },
                    )
                });
            self.kept.extend(held);
            // Every point it rests on the ground at, and the ground's height there.
            if let Some(g) = ground {
                let on = self
                    .kept
                    .iter()
                    .filter(|(k, r)| *k == group && r.b == BodyId::WORLD)
                    .map(|(_, r)| (group, r.point, g.height(r.point)));
                self.rests.extend(on);
            }
            for &slot in owned {
                if let Some(b) = self.bodies.at_mut(slot) {
                    b.asleep = Some(self.groups);
                    b.velocity = DVec3::ZERO;
                    b.angular_velocity = DVec3::ZERO;
                }
            }
        }
    }

    // ----- results -----

    /// Contacts that pushed during the last step.
    pub fn contacts(&self) -> &[ContactReport] {
        &self.reports
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    fn id(&self, index: u32) -> BodyId {
        BodyId {
            index,
            generation: self.bodies.generation(index),
        }
    }

    // ----- stepping -----

    /// Advances the simulation by `dt` seconds against `ground` (if any).
    pub fn step(&mut self, dt: f64, ground: Option<&dyn Terrain>) -> Result<(), Error> {
        positive(dt, "time step")?;
        self.settings.validate()?;
        self.events = Events::default();
        // A body made non-finite from outside is stopped before it can spread to others.
        for (i, b) in self.bodies.iter_mut() {
            if !sane(b) {
                reset(b, b.position, b.rotation);
                self.recovered.push(i);
            }
        }
        self.wake_stirred(ground);
        let n = self.settings.substeps;
        let h = dt / n as f64;
        self.start.clear();
        self.start
            .resize(self.bodies.len_slots(), (DVec3::ZERO, DQuat::IDENTITY));
        for (i, b) in self.bodies.iter() {
            if let Some(s) = self.start.get_mut(i as usize) {
                *s = (b.position, b.rotation);
            }
        }
        if self.connected_dirty {
            self.rebuild_connected();
        }
        if self.order_dirty {
            colour_order(&self.beams, self.bodies.len_slots(), &mut self.beam_order);
            self.order_dirty = false;
        }
        self.build_links(h);
        self.find_contacts(dt, ground);
        let mut spare = std::mem::take(&mut self.spare);
        let mut scratch = std::mem::take(&mut self.island_scratch);
        self.islands(&mut spare, &mut scratch);
        island::run_all(&mut scratch.islands, self.settings, h, n, ground, self.threads);
        self.write_back(&mut scratch.islands);
        self.finish(n);
        self.fall_asleep(&scratch.islands, dt, ground);
        spare.append(&mut scratch.islands);
        self.spare = spare;
        self.island_scratch = scratch;
        Ok(())
    }

    /// Copies the beams, in solving order, and the bodies they join into the working arrays.
    fn build_links(&mut self, h: f64) {
        self.nodes.clear();
        self.links.clear();
        self.colds.clear();
        if self.beam_order.is_empty() {
            return;
        }
        self.node_of.clear();
        self.node_of.resize(self.bodies.len_slots(), u32::MAX);
        let (bodies, nodes, node_of) = (&self.bodies, &mut self.nodes, &mut self.node_of);
        let mut node = |i: u32| {
            if let Some(k) = node_of.get_mut(i as usize)
                && *k == u32::MAX
                && let Some(b) = bodies.at(i)
            {
                *k = nodes.len() as u32;
                nodes.push(Node {
                    pos: b.position,
                    rot: b.rotation,
                    prev: b.position,
                    prev_rot: b.rotation,
                    inv_mass: b.inv_mass,
                    inv_inertia: b.inv_inertia,
                    body: i,
                });
            }
        };
        for &slot in &self.beam_order {
            if let Some(beam) = self.beams.at(slot) {
                node(beam.a.index);
                node(beam.b.index);
            }
        }
        for &slot in &self.beam_order {
            let Some(beam) = self.beams.at(slot) else {
                continue;
            };
            let (Some(&ka), Some(&kb)) = (
                self.node_of.get(beam.a.index as usize),
                self.node_of.get(beam.b.index as usize),
            ) else {
                continue;
            };
            if let (Some(a), Some(b)) = (self.nodes.get(ka as usize), self.nodes.get(kb as usize)) {
                let (link, cold) = Link::new(beam, ka, kb, slot, a, b, h);
                self.links.push(link);
                self.colds.push(cold);
            }
        }
    }

    fn rebuild_connected(&mut self) {
        self.connected.clear();
        let key = |a: BodyId, b: BodyId| (a.index.min(b.index), a.index.max(b.index));
        self.connected.extend(
            self.joints
                .iter()
                .filter(|(_, j)| !j.collide_connected)
                .map(|(_, j)| key(j.a, j.b)),
        );
        self.connected
            .extend(self.beams.iter().map(|(_, b)| key(b.a, b.b)));
        self.connected.sort_unstable();
        self.connected.dedup();
        self.connected_dirty = false;
    }

    /// The contacts the step will solve: every pair of bodies, and every body and the ground, that
    /// can touch within it. A body at rest struck within the step can be moving fast before it
    /// ends, so what it can touch is found for the speed it may be struck to as well as its own:
    /// the contacts found once give each body how much faster what it touches may make it, and
    /// while that grows the search is made again with it (`STRUCK_ROUNDS` at most).
    fn find_contacts(&mut self, dt: f64, ground: Option<&dyn Terrain>) {
        std::mem::swap(&mut self.contacts, &mut self.last);
        self.struck.clear();
        self.struck.resize(self.bodies.len_slots(), 0.0);
        self.compared = 0;
        // What moves is swept; what is still waits in the grid.
        self.grid.update(&self.bodies);
        for _ in 0..STRUCK_ROUNDS {
            // A sleeper met by something awake wakes, and is found against everything again.
            self.body_contacts(dt);
            while self.anyone_asleep() && self.wake_touched() {
                self.body_contacts(dt);
            }
            if !self.pass_on_strikes() {
                break;
            }
        }
        if let Some(ground) = ground {
            self.ground_contacts(dt, ground);
        }
        // After the ground's contacts, so a collider pressed by the ground and a body the same
        // way shares its one spring between them.
        self.share_give();
        self.keep_anchors();
    }

    /// How much faster each body may be struck to within the step than it moved when the step
    /// began, from the contacts found so far: by as much as each body it touches closes on it,
    /// and as much again with a bounce, plus what that body may be struck to (passed along a row
    /// of things touching, at most `STRUCK_ROUNDS` deep). Whether any body's grew.
    fn pass_on_strikes(&mut self) -> bool {
        let mut grew = false;
        for _ in 0..STRUCK_ROUNDS {
            let mut more = false;
            for c in &self.contacts {
                let (Some(a), Some(b)) = (self.bodies.at(c.a), self.bodies.at(c.b)) else {
                    continue;
                };
                let (pa, pb, _) = contact_points(c, a, b);
                let closing = (b.point_velocity(pb) - a.point_velocity(pa))
                    .dot(c.n)
                    .max(0.0);
                let bounce = 1.0 + c.material.restitution;
                let (sa, sb) = (
                    self.struck.get(c.a as usize).copied().unwrap_or(0.0),
                    self.struck.get(c.b as usize).copied().unwrap_or(0.0),
                );
                for (i, body, given) in [
                    (c.a, a, bounce * (closing + sb)),
                    (c.b, b, bounce * (closing + sa)),
                ] {
                    if let Some(s) = self.struck.get_mut(i as usize)
                        && body.is_dynamic()
                        && given > *s * 1.01 + STRUCK_SLACK
                    {
                        *s = given;
                        more = true;
                    }
                }
            }
            grew |= more;
            if !more {
                break;
            }
        }
        grew
    }

    /// Every pair of bodies whose colliders can touch within the step, at their own speeds and
    /// what they may be struck to.
    fn body_contacts(&mut self, dt: f64) {
        self.contacts.clear();
        self.boxes.clear();
        let struck = &self.struck;
        let reach = |i: u32, b: &Body, r: f64| {
            reach(b, r, dt, struck.get(i as usize).copied().unwrap_or(0.0))
        };
        for (i, b) in self.bodies.iter() {
            if grid::still(b) {
                continue;
            }
            let Some((c, pos, rot)) = b.collider_pose() else {
                continue;
            };
            let (min, max) = c.shape.bounds(pos, rot);
            let grow = DVec3::splat(reach(i, b, c.shape.bounding_radius()));
            self.boxes.push(Aabb {
                min: min - grow,
                max: max + grow,
                index: i,
            });
        }
        let (bodies, connected) = (&self.bodies, &self.connected);
        let wanted = |i: u32, j: u32| {
            let (Some(a), Some(b)) = (bodies.at(i), bodies.at(j)) else {
                return false;
            };
            let filter = match (&a.collider, &b.collider) {
                (Some(ca), Some(cb)) => ca.filter.allows(&cb.filter),
                _ => false,
            };
            filter
                && (a.is_dynamic() || b.is_dynamic())
                && (a.stirs() || b.stirs())
                && connected.binary_search(&(i.min(j), i.max(j))).is_err()
        };
        let mut compared = broad::pairs(&mut self.boxes, wanted, &mut self.pairs);
        for m in &self.boxes {
            if !bodies.at(m.index).is_some_and(Body::moves) {
                continue;
            }
            let pairs = &mut self.pairs;
            compared += self.grid.near(m.min, m.max, |s| {
                if wanted(m.index, s) {
                    pairs.push((m.index.min(s), m.index.max(s)));
                }
            });
        }
        // In body order alone, as the sweep's are.
        self.pairs.sort_unstable();
        self.pairs.dedup();
        self.compared += compared;
        for &(i, j) in &self.pairs {
            let (Some(a), Some(b)) = (self.bodies.at(i), self.bodies.at(j)) else {
                continue;
            };
            let (Some((ca, pa, qa)), Some((cb, pb, qb))) = (a.collider_pose(), b.collider_pose())
            else {
                continue;
            };
            let margin =
                reach(i, a, ca.shape.bounding_radius()) + reach(j, b, cb.shape.bounding_radius());
            self.touches.clear();
            collide::shapes(
                (&ca.shape, pa, qa),
                (&cb.shape, pb, qb),
                margin,
                &mut self.touches,
                &mut self.collide_scratch,
            );
            if self.touches.is_empty() {
                continue;
            }
            let material = ca.material.combine(cb.material);
            let placed = |c: &Collider, hull: &Arc<Hull>, round_is_a| Across::Hull {
                hull: hull.clone(),
                offset: c.offset,
                rotation: c.rotation,
                round_is_a,
            };
            let across = match (&ca.shape, &cb.shape) {
                (Shape::Hull(_), Shape::Hull(_)) => Across::Fixed,
                (_, Shape::Hull(h)) => placed(cb, h, true),
                (Shape::Hull(h), _) => placed(ca, h, false),
                (sa, sb) => Across::Core(
                    collide::core_segment(sa, ca.offset, ca.rotation),
                    collide::core_segment(sb, cb.offset, cb.rotation),
                ),
            };
            let give = Give::between(ca.give, cb.give);
            for t in &self.touches {
                let mut contact = Contact::new(
                    i,
                    j,
                    a,
                    b,
                    a.local_point(t.pa),
                    b.local_point(t.pb),
                    (t.ra, t.rb),
                    t.n,
                    material,
                );
                contact.seen = match &across {
                    Across::Hull {
                        round_is_a: false, ..
                    } => a.local_point(t.pb),
                    _ => b.local_point(t.pa),
                };
                contact.across = across.clone();
                contact.give = give;
                self.contacts.push(contact);
            }
        }
    }

    /// A collider's give is one spring, whatever it presses on: its contacts this step that push
    /// it the same way (within 60 degrees: one patch of a tyre, say on two rail pieces at their
    /// seam) share it, each taking its stiffness and damping over their number. Each a whole
    /// spring, a tyre straddling a seam was twice as stiff as on either piece.
    fn share_give(&mut self) {
        if !self.contacts.iter().any(|c| c.give.is_some()) {
            return;
        }
        let bodies = &self.bodies;
        let give = |i: u32| {
            bodies
                .at(i)
                .and_then(|b| b.collider.as_ref())
                .and_then(|c| c.give)
        };
        // Each contact's push on each of its bodies that gives: along the normal on a, against
        // it on b.
        self.pushes.clear();
        self.pushes.extend(
            self.contacts
                .iter()
                .filter(|c| c.give.is_some())
                .flat_map(|c| [(c.a, c.n), (c.b, -c.n)])
                .filter(|&(i, _)| give(i).is_some()),
        );
        let pushes = &self.pushes;
        let share = |i: u32, n: DVec3| {
            let count = pushes
                .iter()
                .filter(|&&(j, m)| j == i && m.dot(n) > 0.5)
                .count()
                .max(1) as f64;
            give(i).map(|g| Give {
                stiffness: g.stiffness / count,
                damping: g.damping / count,
            })
        };
        for c in &mut self.contacts {
            if c.give.is_some() {
                c.give = Give::between(share(c.a, c.n), share(c.b, -c.n));
            }
        }
    }

    /// A contact that touches at the same place as last step keeps its static friction anchor,
    /// so a resting body is held where it first settled instead of creeping a little each step.
    fn keep_anchors(&mut self) {
        let key = |c: &Contact| (c.a, c.b);
        self.contacts.sort_by_key(key);
        for c in &mut self.contacts {
            let start = self.last.partition_point(|p| key(p) < key(c));
            let same = self
                .last
                .get(start..)
                .unwrap_or(&[])
                .iter()
                .take_while(|p| key(p) == key(c));
            if let Some(p) = same
                .into_iter()
                .find(|p| p.la.distance(c.la) < 1e-3 && p.n.dot(c.n) > 0.99)
            {
                c.ma = p.ma;
                c.mb = p.mb;
            }
        }
    }

    fn ground_contacts(&mut self, dt: f64, ground: &dyn Terrain) {
        let world = Body::fixed(DVec3::ZERO, DQuat::IDENTITY);
        for (i, b) in self.bodies.iter() {
            if !b.moves() {
                continue;
            }
            let Some((c, pos, rot)) = b.collider_pose() else {
                continue;
            };
            let struck = self.struck.get(i as usize).copied().unwrap_or(0.0);
            let margin = reach(b, c.shape.bounding_radius(), dt, struck);
            self.points.clear();
            collide::ground_points(&c.shape, pos, rot, &mut self.points);
            for &(p, r) in &self.points {
                if !near_path(ground, p, r, b.point_velocity(p) * dt, margin) {
                    continue;
                }
                let Some((g, n)) = terrain::foot(ground, p) else {
                    continue;
                };
                let material = c.material.combine(ground.material(g));
                let mut contact =
                    Contact::new(i, 0, b, &world, b.local_point(p), g, (r, 0.0), n, material);
                contact.across = Across::Ground;
                contact.seen = p;
                contact.give = Give::between(c.give, None);
                self.contacts.push(contact);
            }
            // Between a hull's corners the ground may come up into its faces (a crest under a
            // long box, a kerb under a car's floor): there each face that looks down at it is
            // pressed out along its own normal, as a round thing at that point of the ground
            // would press it.
            let Shape::Hull(h) = &c.shape else {
                continue;
            };
            let from = self.contacts.len();
            for f in &h.faces {
                let out = rot * f.normal;
                if out.y > -FACING_DOWN {
                    continue;
                }
                let depth = |local: DVec3| {
                    let x = pos + rot * local;
                    (ground.height(x) - x.y) * -out.y
                };
                ground_in_face(
                    h,
                    f,
                    depth,
                    &mut self.face,
                    &mut self.depths,
                    &mut self.found,
                );
                for &(local, d) in &self.found {
                    let x = pos + rot * local;
                    let on = b.local_point(x);
                    // (An edge two faces share is found from both.)
                    let again = self
                        .contacts
                        .get(from..)
                        .unwrap_or(&[])
                        .iter()
                        .any(|k| k.la.distance_squared(on) < 1e-6);
                    if -d > margin || again {
                        continue;
                    }
                    let q = x.with_y(ground.height(x));
                    let material = c.material.combine(ground.material(q));
                    // Kept as found, as a hull's corner against another's face is: found again
                    // as the nearest point of the hull, a point of the ground under an edge
                    // would push on the side face.
                    let mut contact =
                        Contact::new(i, 0, b, &world, on, q, (0.0, 0.0), -out, material);
                    contact.give = Give::between(c.give, None);
                    self.contacts.push(contact);
                }
            }
        }
    }

    /// Splits the step's bodies and constraints into islands (island.rs): each moving body in the
    /// island of everything it is joined to or touches, every body nothing moves in the last.
    fn islands(&self, spare: &mut Vec<Island>, scratch: &mut IslandScratch) {
        let slots = self.bodies.len_slots();
        let (parent, island_of, local, of_root, islands) = (
            &mut scratch.parent,
            &mut scratch.island_of,
            &mut scratch.local,
            &mut scratch.of_root,
            &mut scratch.islands,
        );
        islands.clear();
        parent.clear();
        parent.extend(0..slots as u32);
        for buf in [&mut *island_of, &mut *local, &mut *of_root] {
            buf.clear();
            buf.resize(slots, u32::MAX);
        }
        let dynamic = |i: u32| self.bodies.at(i).is_some_and(Body::moves);
        let asleep = |i: u32| self.bodies.at(i).is_some_and(Body::is_asleep);
        let root = |parent: &mut [u32], mut i: u32| {
            while let Some(&p) = parent.get(i as usize) {
                if p == i {
                    break;
                }
                // Halve the path as it is walked.
                let up = parent.get(p as usize).copied().unwrap_or(p);
                if let Some(slot) = parent.get_mut(i as usize) {
                    *slot = up;
                }
                i = up;
            }
            i
        };
        let node_body = |k: u32| self.nodes.get(k as usize).map_or(u32::MAX, |n| n.body);
        let pairs = self
            .joints
            .iter()
            .map(|(_, j)| (j.a.index, j.b.index))
            .chain(self.contacts.iter().map(|c| (c.a, c.b)))
            .chain(
                self.links
                    .iter()
                    .map(|l| (node_body(l.ka), node_body(l.kb))),
            );
        for (a, b) in pairs {
            if dynamic(a) && dynamic(b) {
                let (ra, rb) = (root(parent, a), root(parent, b));
                if let Some(p) = parent.get_mut(ra.max(rb) as usize) {
                    *p = ra.min(rb);
                }
            }
        }
        // Each body's island and place in it; the last island holds every body nothing moves.
        for (i, _) in self.bodies.iter().filter(|(_, b)| b.moves()) {
            let r = root(parent, i);
            if let Some(k) = of_root.get_mut(r as usize) {
                if *k == u32::MAX {
                    *k = islands.len() as u32;
                    islands.push(Island::reuse(spare.pop()));
                }
                if let Some(slot) = island_of.get_mut(i as usize) {
                    *slot = *k;
                }
            }
        }
        let rest = islands.len() as u32;
        islands.push(Island::reuse(spare.pop()));
        // (A sleeper is in none: nothing solves it.)
        for (i, b) in self.bodies.iter().filter(|(_, b)| !b.is_asleep()) {
            let k = if b.moves() {
                island_of.get(i as usize).copied().unwrap_or(rest)
            } else {
                rest
            };
            if let (Some(island), Some(l)) =
                (islands.get_mut(k as usize), local.get_mut(i as usize))
            {
                *l = island.own(i, b);
            }
        }
        for island in islands.iter_mut() {
            island.owned = island.bodies.len();
        }
        // A constraint goes to the island of its moving body (the last if neither moves), with
        // its bodies' places there, a copy of a body nothing moves made where it is new.
        let bodies = &self.bodies;
        let take = |islands: &mut Vec<Island>, a: u32, b: u32| -> Option<(usize, u32, u32)> {
            // (Whatever joins or touches a sleeper is asleep with it, or still.)
            if asleep(a) || asleep(b) {
                return None;
            }
            let k = [a, b]
                .into_iter()
                .find(|&i| dynamic(i))
                .and_then(|i| island_of.get(i as usize).copied())
                .unwrap_or(rest);
            let island = islands.get_mut(k as usize)?;
            let mut at = |i: u32| -> Option<u32> {
                if dynamic(i) || k == rest {
                    local.get(i as usize).copied()
                } else {
                    Some(island.copy(i, bodies.at(i)?))
                }
            };
            let (la, lb) = (at(a)?, at(b)?);
            Some((k as usize, la, lb))
        };
        for (slot, j) in self.joints.iter() {
            if let Some((k, la, lb)) = take(islands, j.a.index, j.b.index)
                && let Some(island) = islands.get_mut(k)
            {
                island.joints.push((slot, la, lb, j.clone()));
            }
        }
        for (i, c) in self.contacts.iter().enumerate() {
            if let Some((k, la, lb)) = take(islands, c.a, c.b)
                && let Some(island) = islands.get_mut(k)
            {
                let mut c = c.clone();
                (c.a, c.b) = (la, lb);
                island.contacts.push((i, c));
            }
        }
        for (i, (link, cold)) in self.links.iter().zip(&self.colds).enumerate() {
            let ends = (
                self.nodes.get(link.ka as usize),
                self.nodes.get(link.kb as usize),
            );
            let (Some(na), Some(nb)) = ends else {
                continue;
            };
            if let Some((k, la, lb)) = take(islands, na.body, nb.body)
                && let Some(island) = islands.get_mut(k)
            {
                let mut link = *link;
                (link.ka, link.kb) = (island.node(na, la), island.node(nb, lb));
                island.links.push((i, link, *cold));
            }
        }
    }

    /// Takes back what the islands' substeps did.
    fn write_back(&mut self, islands: &mut [Island]) {
        for island in islands {
            for (slot, copy) in island.slots.iter().zip(&island.bodies).take(island.owned) {
                if let Some(b) = self.bodies.at_mut(*slot) {
                    b.position = copy.position;
                    b.rotation = copy.rotation;
                    b.velocity = copy.velocity;
                    b.angular_velocity = copy.angular_velocity;
                    b.prev_position = copy.prev_position;
                    b.prev_rotation = copy.prev_rotation;
                }
            }
            for (slot, _, _, joint) in island.joints.drain(..) {
                if let Some(j) = self.joints.at_mut(slot) {
                    *j = joint;
                }
            }
            let slot_of = |k: u32| island.slots.get(k as usize).copied().unwrap_or(u32::MAX);
            for (i, mut c) in island.contacts.drain(..) {
                (c.a, c.b) = (slot_of(c.a), slot_of(c.b));
                if let Some(at) = self.contacts.get_mut(i) {
                    *at = c;
                }
            }
            for (i, link, cold) in island.links.drain(..) {
                if let (Some(l), Some(c)) = (self.links.get_mut(i), self.colds.get_mut(i)) {
                    *l = Link {
                        ka: l.ka,
                        kb: l.kb,
                        ..link
                    };
                    *c = cold;
                }
            }
        }
    }

    fn finish(&mut self, substeps: u32) {
        let s = self.settings;
        let mut recovered = std::mem::take(&mut self.recovered);
        for (i, b) in self.bodies.iter_mut() {
            b.force = DVec3::ZERO;
            b.torque = DVec3::ZERO;
            if !sane(b) {
                let (p, q) = self
                    .start
                    .get(i as usize)
                    .copied()
                    .unwrap_or((DVec3::ZERO, DQuat::IDENTITY));
                reset(b, p, q);
                if !recovered.contains(&i) {
                    recovered.push(i);
                }
            } else {
                b.velocity = b.velocity.clamp_length_max(s.max_speed);
                b.angular_velocity = b.angular_velocity.clamp_length_max(s.max_angular_speed);
            }
        }
        self.events.recovered = recovered.into_iter().map(|i| self.id(i)).collect();

        let mut broken_joints = Vec::new();
        let bodies = &self.bodies;
        let asleep = |id: BodyId| bodies.at(id.index).is_some_and(Body::is_asleep);
        for (i, j) in self.joints.iter_mut() {
            // A joint asleep holds what it held when it fell asleep.
            if asleep(j.a) || asleep(j.b) {
                continue;
            }
            if j.finish(substeps) {
                broken_joints.push((i, j.a, j.b, j.absorbed));
            }
        }
        for (i, a, b, absorbed) in broken_joints {
            let id = JointId {
                index: i,
                generation: self.joints.generation(i),
            };
            self.remove_joint(id);
            self.events
                .broken_joints
                .push(BrokenJoint { id, a, b, absorbed });
        }
        let mut broken_beams = Vec::new();
        for (link, cold) in self.links.iter().zip(&self.colds) {
            let Some(beam) = self.beams.at_mut(cold.slot) else {
                continue;
            };
            // A beam asleep holds what it held when it fell asleep.
            let asleep = |id: BodyId| self.bodies.at(id.index).is_some_and(Body::is_asleep);
            if asleep(beam.a) || asleep(beam.b) {
                continue;
            }
            let force = link.sum_force / substeps as f64;
            beam.force = if force.is_finite() { force } else { 0.0 };
            if !(link.rest.is_finite() && cold.absorbed.is_finite()) {
                self.events.recovered_beams.push(BeamId {
                    index: cold.slot,
                    generation: self.beams.generation(cold.slot),
                });
                continue;
            }
            beam.rest = link.rest;
            beam.absorbed += cold.absorbed;
            if link.broken {
                broken_beams.push((cold.slot, beam.a, beam.b, beam.absorbed));
            }
        }
        for (i, a, b, absorbed) in broken_beams {
            let id = BeamId {
                index: i,
                generation: self.beams.generation(i),
            };
            self.remove_beam(id);
            self.events
                .broken_beams
                .push(BrokenBeam { id, a, b, absorbed });
        }

        self.reports.clear();
        // A body put back where the step began touched nothing in it.
        let recovered = |i: u32| self.events.recovered.iter().any(|id| id.index == i);
        for c in &self.contacts {
            if c.impulse <= 0.0 || !c.impulse.is_finite() || recovered(c.a) || recovered(c.b) {
                continue;
            }
            let Some(a) = self.bodies.at(c.a) else {
                continue;
            };
            self.reports.push(ContactReport {
                a: self.id(c.a),
                b: self.id(c.b),
                point: a.world_point(c.la) - c.n * c.ra,
                normal: c.n,
                impulse: c.impulse,
                friction: c.friction,
                material: c.material,
                approach_speed: c.approach,
            });
        }
        // What sleepers rest on, as it was when they fell asleep, while they sleep.
        let bodies = &self.bodies;
        let sleeps = |id: BodyId, group: u32| {
            bodies.get(id.index, id.generation).and_then(|b| b.asleep) == Some(group)
        };
        self.kept
            .retain(|(group, r)| sleeps(r.a, *group) || sleeps(r.b, *group));
        self.reports.extend(self.kept.iter().map(|(_, r)| *r));
    }
}

/// Where the ground comes up into face `f` of `h` between its corners, by `depth` (how far the
/// ground is into the face at a point of it, in the hull's frame): along each of its edges and
/// across it, the deepest of the points `FACE_STEP` apart where the ground comes up further than at
/// the points beside it, closed in on. A plane meets a face deepest at a corner, which the corners'
/// own contacts meet; a crest or a bump comes up between them.
fn ground_in_face(
    h: &Hull,
    f: &Face,
    depth: impl Fn(DVec3) -> f64,
    grid: &mut Vec<Option<DVec3>>,
    depths: &mut Vec<f64>,
    found: &mut Vec<(DVec3, f64)>,
) {
    found.clear();
    let deeper = |a: (DVec3, f64), b: (DVec3, f64)| if b.1 > a.1 { b } else { a };
    let n = f.verts.len();
    for (k, &i) in f.verts.iter().enumerate() {
        let j = f.verts.get((k + 1) % n.max(1)).copied().unwrap_or(i);
        let (a, b) = (h.vert(i), h.vert(j));
        let count = (a.distance(b) / FACE_STEP)
            .ceil()
            .clamp(1.0, collide::MOST_ACROSS) as u32;
        let at = |t: f64| {
            let p = a + (b - a) * t.clamp(0.0, 1.0);
            (p, depth(p))
        };
        let mut prev2 = at(0.0);
        let mut prev1 = at(1.0 / f64::from(count));
        let mut peak: Option<(DVec3, f64)> = None;
        for s in 2..=count {
            let curr = at(f64::from(s) / f64::from(count));
            if prev1.1 > prev2.1 + TINY && prev1.1 >= curr.1 {
                peak = Some(peak.map_or(prev1, |b| deeper(b, prev1)));
            }
            (prev2, prev1) = (prev1, curr);
        }
        let Some(mut best) = peak else {
            continue;
        };
        let mut t = (best.0 - a).dot(b - a) / a.distance_squared(b).max(1e-12);
        let mut step = 0.5 / f64::from(count);
        for _ in 0..FACE_CLOSINGS {
            for s in [t - step, t + step] {
                let next = at(s);
                if next.1 > best.1 {
                    (best, t) = (next, s.clamp(0.0, 1.0));
                }
            }
            step *= 0.5;
        }
        found.push(best);
    }
    let (nu, nv) = collide::face_grid(h, f, FACE_STEP, grid);
    // Each point's depth once (NaN off the face).
    depths.clear();
    depths.extend(grid.iter().map(|p| p.map_or(f64::NAN, &depth)));
    let value = |i: usize, j: usize| {
        let p = grid.get(j * nu + i).copied().flatten()?;
        Some((p, depths.get(j * nu + i).copied()?))
    };
    let mut best: Option<(DVec3, f64)> = None;
    for j in 1..nv.saturating_sub(1) {
        for i in 1..nu.saturating_sub(1) {
            let Some(m) = value(i, j).filter(|m| m.1.is_finite()) else {
                continue;
            };
            let beside = [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)];
            // Further than the points before it, and no less than those after.
            let peak = beside.iter().enumerate().all(|(k, &(bi, bj))| {
                value(bi, bj).is_none_or(|o| {
                    if k % 2 == 0 {
                        m.1 > o.1 + TINY
                    } else {
                        m.1 >= o.1
                    }
                })
            });
            if peak {
                best = Some(best.map_or(m, |b| deeper(b, m)));
            }
        }
    }
    let Some(mut best) = best else {
        return;
    };
    let (e1, e2) = f.normal.any_orthonormal_pair();
    let mut step = FACE_STEP / 2.0;
    for _ in 0..FACE_CLOSINGS {
        for d in [e1, -e1, e2, -e2] {
            let p = best.0 + d * step;
            if collide::inside_face(h, f, p) {
                best = deeper(best, (p, depth(p)));
            }
        }
        step *= 0.5;
    }
    found.push(best);
}

/// How far from its middle a body's farthest point is, for how fast it turns there: its
/// collider's bounding radius, or the radius its mass turns at (its radius of gyration about the
/// axis it turns hardest about), the farther.
fn turning_reach(b: &Body) -> f64 {
    let most = b
        .inertia()
        .to_array()
        .into_iter()
        .filter(|i| i.is_finite())
        .fold(0.0, f64::max);
    let gyration = if b.mass().is_finite() && b.mass() > 0.0 {
        (most / b.mass()).sqrt()
    } else {
        0.0
    };
    b.collider
        .as_ref()
        .map_or(0.0, |c| c.shape.bounding_radius())
        .max(gyration)
}

/// A body's collider's box (its point, with none), `STIR_REACH` wider each way.
fn reach_box(b: &Body) -> (DVec3, DVec3) {
    let (lo, hi) = b
        .collider_pose()
        .map_or((b.position, b.position), |(c, p, q)| c.shape.bounds(p, q));
    (lo - DVec3::splat(STIR_REACH), hi + DVec3::splat(STIR_REACH))
}

/// Whether a core point of radius `r` at `p`, moving by `path` this step, may touch the terrain:
/// within `margin` of it where it starts, or near it anywhere along its path (sampled every
/// `PATH_STEP`, with the spacing as slack so a bump between samples is not missed). Heights alone
/// are compared, scaled for slopes up to 70°, so far-off points cost one sample each.
fn near_path(ground: &dyn Terrain, p: DVec3, r: f64, path: DVec3, margin: f64) -> bool {
    let clear = |q: DVec3| {
        let h = ground.height(q);
        if h.is_finite() {
            (q.y - h) * STEEPEST_COS - r
        } else {
            f64::INFINITY
        }
    };
    if clear(p) <= margin {
        return true;
    }
    let length = path.length();
    let samples = ((length / PATH_STEP).ceil() as usize).clamp(1, 16);
    let spacing = length / samples as f64;
    (1..=samples).any(|k| clear(p + path * (k as f64 / samples as f64)) <= spacing + CONTACT_SLOP)
}

/// How far a body's collider (bounding radius `r`) can travel in a step of `dt`, struck to as much
/// as `struck` faster within it, with room to spare: contacts within this are found at the start
/// of the step and solved in every substep.
fn reach(b: &Body, r: f64, dt: f64, struck: f64) -> f64 {
    (b.velocity.length() + struck + b.angular_velocity.length() * r) * dt * 1.5 + CONTACT_SLOP
}

/// Runs `f` over the items forward, or backward.
pub(crate) fn each<T>(items: &mut [T], reverse: bool, mut f: impl FnMut(&mut T)) {
    if reverse {
        items.iter_mut().rev().for_each(&mut f);
    } else {
        items.iter_mut().for_each(&mut f);
    }
}

pub(crate) fn solve_link(
    link: &mut Link,
    cold: &mut Cold,
    nodes: &mut [Node],
    h: f64,
    inv_h2: f64,
    damp: bool,
) {
    if !link.broken
        && let Ok([a, b]) = nodes.get_disjoint_mut([link.ka as usize, link.kb as usize])
    {
        link.solve(cold, a, b, h, inv_h2, damp);
    }
}

/// Greedy colouring: each beam takes the lowest colour neither of its bodies has yet (up to 64),
/// and the order is by colour, then slot.
fn colour_order(beams: &Slots<Beam>, bodies: usize, order: &mut Vec<u32>) {
    let mut used = vec![0u64; bodies];
    let mut coloured: Vec<(u32, u32)> = Vec::new();
    for (i, beam) in beams.iter() {
        let (a, b) = (beam.a.index as usize, beam.b.index as usize);
        let taken = used.get(a).copied().unwrap_or(0) | used.get(b).copied().unwrap_or(0);
        let colour = (!taken).trailing_zeros().min(63);
        for k in [a, b] {
            if let Some(u) = used.get_mut(k) {
                *u |= 1 << colour;
            }
        }
        coloured.push((colour, i));
    }
    coloured.sort_unstable();
    order.clear();
    order.extend(coloured.into_iter().map(|(_, i)| i));
}

fn sane(b: &Body) -> bool {
    b.position.is_finite()
        && b.rotation.is_finite()
        && b.velocity.is_finite()
        && b.angular_velocity.is_finite()
        && b.force.is_finite()
        && b.torque.is_finite()
        && b.position.abs().max_element() < WORLD_LIMIT
}

/// Puts a body at rest at the given pose, or at the origin if that pose is itself not finite.
fn reset(b: &mut Body, p: DVec3, q: DQuat) {
    let ok = p.is_finite() && q.is_finite() && p.abs().max_element() < WORLD_LIMIT;
    b.position = if ok { p } else { DVec3::ZERO };
    b.rotation = if ok { q.normalize() } else { DQuat::IDENTITY };
    b.velocity = DVec3::ZERO;
    b.angular_velocity = DVec3::ZERO;
    b.force = DVec3::ZERO;
    b.torque = DVec3::ZERO;
}

/// Finds the point nearest a contact's round side on what it touches, and the normal there,
/// afresh, once the round side's point has moved `RESAMPLE` past the other body since they were
/// last found. A contact holds its bodies apart along its normal wherever they are, so a normal
/// kept from the start of a step is a plane through the feature then nearest: a ball flying 2 cm
/// over a box's top was stopped by the plane of the corner it came in over (at 30 m/s its
/// velocity changed by 21), and one rolling over floor tiles was thrown up by each tile's
/// leading edge.
fn find_again(c: &mut Contact, a: &Body, b: &Body, ground: Option<&dyn Terrain>) {
    let round_is_a = match &c.across {
        Across::Fixed => return,
        Across::Hull { round_is_a, .. } => *round_is_a,
        Across::Ground | Across::Core(..) => true,
    };
    let (round, other, local) = if round_is_a {
        (a, b, c.la)
    } else {
        (b, a, c.lb)
    };
    let mut p = round.world_point(local);
    let mut on_round = local;
    let at = other.local_point(p);
    if at.distance_squared(c.seen) <= RESAMPLE * RESAMPLE {
        return;
    }
    // The nearest point across, in the world, and the normal from it to the round side; and
    // whether the round side's point has gone through the other body since they were last
    // found. The nearest point of a thin wall to a point that has gone through it within a
    // substep is on its far side, and a normal turned right round there is not the same touch
    // moved on: the one it had still says which side its body came from. Over a ridge the
    // normal may turn as far, with nothing gone through.
    let (found, through) = match &c.across {
        Across::Fixed => (None, false),
        // The ground has gone through a point that is under the surface it would now be
        // pushed out of (the far slope of a ridge narrower than a substep's travel).
        Across::Ground => {
            let found = ground.and_then(|g| terrain::foot(g, p));
            (found, found.is_some_and(|(g, n)| (p - g).dot(n) < 0.0))
        }
        Across::Hull {
            hull,
            offset,
            rotation,
            ..
        } => {
            let inv = rotation.inverse();
            let (was, now) = (inv * (c.seen - *offset), inv * (at - *offset));
            let found = collide::closest_on_hull(hull, now).map(|(q, _, n)| {
                (
                    other.world_point(*offset + *rotation * q),
                    other.rotation * (*rotation * n),
                )
            });
            let through = collide::clip_segment(hull, was, now - was, 0.0, 1.0).is_some();
            (found, through)
        }
        Across::Core((a0, a1), (b0, b1)) => {
            // Each core's point nearest the other's: b's to a's as it was, a's to that, and
            // b's again. Two capsules lying along each other keep their two touches apart;
            // a ball running along a capsule takes the capsule's point with it.
            let nearest = |body: &Body, (p0, p1): (DVec3, DVec3), to: DVec3| {
                p0 + (p1 - p0) * segment_point(p0, p1, body.local_point(to))
            };
            let q = other.world_point(nearest(other, (*b0, *b1), p));
            on_round = nearest(round, (*a0, *a1), q);
            p = round.world_point(on_round);
            let q = other.world_point(nearest(other, (*b0, *b1), p));
            ((p - q).try_normalize().map(|n| (q, n)), true)
        }
    };
    let Some((q, n)) = found else {
        return;
    };
    let n = if round_is_a { n } else { -n };
    if through && n.dot(c.n) <= 0.0 {
        return;
    }
    if round_is_a {
        (c.la, c.lb) = (on_round, other.local_point(q));
    } else {
        (c.la, c.lb) = (other.local_point(q), on_round);
    }
    c.n = n;
    c.seen = other.local_point(p);
}

/// How fast a contact parts bodies that overlapped before the substep began (m/s).
const PUSH: f64 = 2.0;

/// The contact's separation along its normal where its bodies stood when the substep began.
fn gap_before(c: &Contact, a: &Body, b: &Body) -> f64 {
    let pa = a.prev_position + a.prev_rotation * c.la - c.n * c.ra;
    let pb = b.prev_position + b.prev_rotation * c.lb + c.n * c.rb;
    (pa - pb).dot(c.n)
}

/// World contact points on a and b, and their separation along the normal.
fn contact_points(c: &Contact, a: &Body, b: &Body) -> (DVec3, DVec3, f64) {
    let pa = a.world_point(c.la) - c.n * c.ra;
    let pb = b.world_point(c.lb) + c.n * c.rb;
    (pa, pb, (pa - pb).dot(c.n))
}

pub(crate) fn solve_contact(
    c: &mut Contact,
    a: &mut Body,
    b: &mut Body,
    h: f64,
    ground: Option<&dyn Terrain>,
) {
    c.lambda = 0.0;
    find_again(c, a, b, ground);
    let (pa, pb, depth) = contact_points(c, a, b);
    let (ra, rb) = (pa - a.position, pb - b.position);
    // Closing speed before this substep's push, for bounce.
    c.pre_speed = (a.point_velocity(pa) - b.point_velocity(pb)).dot(c.n);
    if depth >= 0.0 {
        return;
    }
    let ((wa, ta), (wb, tb)) = (a.lever(ra, c.n), b.lever(rb, c.n));
    let w = wa + wb;
    if w <= 0.0 {
        return;
    }
    // Overlap that was there when the substep began is pushed out too, but as speed only up to
    // `PUSH`: what the bodies closed within the substep is theirs to be stopped from, and the
    // little a single pass over a body's contacts leaves each substep is how a resting load is
    // carried from one substep to the next. More than that was never the bodies' motion (set down
    // inside each other, a panel pressed into a wall by its car, a spinning part's far edge
    // swept in), and pushed out as motion its depth over the substep would be speed (a
    // centimetre is 38 m/s at 3840 substeps a second), of which the velocity pass takes back
    // only what lies along each normal at its own point. A surface that gives is pushed out by
    // its spring alone: the overlap it began the substep with is what the spring holds.
    let past = match c.give {
        None => ((-gap_before(c, a, b)).min(-depth) - PUSH * h).max(0.0) / w,
        Some(_) => 0.0,
    };
    if past > 0.0 {
        a.pushed_off(c.n * past, ta * past);
        b.pushed_off(-c.n * past, -tb * past);
    }
    let lambda = match c.give {
        // A hard surface: pushed out all the way.
        None => -depth / w,
        // A surface that gives is a spring and damper (XPBD's compliance and damping, Macklin
        // et al. 2016): pressed in by the overlap, held back by how fast the bodies close, and
        // never pulling. It pushes `stiffness` x depth, so a light hit sinks in and is spread
        // over the time the give takes rather than stopped within a substep.
        Some(g) => {
            let alpha = 1.0 / (g.stiffness * h * h);
            let gamma = g.damping / (g.stiffness * h);
            ((-depth + gamma * -c.pre_speed * h) / ((1.0 + gamma) * w + alpha)).max(0.0)
        }
    };
    a.shove(c.n * lambda, ta * lambda);
    b.shove(-c.n * lambda, -tb * lambda);
    // What was not motion is no force either: not reported as an impulse, and nothing for
    // friction to lean on.
    let lambda = lambda - past;
    c.lambda = lambda;
    c.approach = c.approach.max(-c.pre_speed);
    c.impulse += lambda / h;

    // Static friction: bring the anchored material points back together, if the normal push can
    // hold them. If it cannot, the surfaces slip: re-anchor where they are and let dynamic
    // friction act on the velocities. An anchor whose point has lifted off the surface (a wheel
    // rolling on) is no longer the touching point, so it moves to the one that is.
    if (a.world_point(c.ma) - b.world_point(c.mb)).dot(c.n).abs() > ANCHOR_LIFT {
        c.anchor(a, b);
    }
    let (qa, qb) = (a.world_point(c.ma), b.world_point(c.mb));
    let d = qa - qb;
    let tangent = d - c.n * d.dot(c.n);
    let dist = tangent.length();
    if dist < 1e-12 {
        return;
    }
    let t = tangent / dist;
    let (ra, rb) = (qa - a.position, qb - b.position);
    let ((wa, ta), (wb, tb)) = (a.lever(ra, t), b.lever(rb, t));
    let wt = wa + wb;
    if wt <= 0.0 {
        return;
    }
    let lt = dist / wt;
    if lt < c.material.static_friction * lambda {
        a.shove(-t * lt, -ta * lt);
        b.shove(t * lt, tb * lt);
        c.friction -= t * (lt / h);
    } else {
        c.anchor(a, b);
    }
}

pub(crate) fn contact_velocity(
    c: &mut Contact,
    a: &mut Body,
    b: &mut Body,
    h: f64,
    rest_speed: f64,
) {
    if c.lambda <= 0.0 {
        return;
    }
    let (pa, pb, _) = contact_points(c, a, b);
    let (ra, rb) = (pa - a.position, pb - b.position);
    let v = a.point_velocity(pa) - b.point_velocity(pb);
    let vn = v.dot(c.n);
    let vt = v - c.n * vn;
    // Dynamic friction: an impulse of mu times the normal impulse (lambda / h), at most enough to
    // stop the slide.
    let speed = vt.length();
    if speed > 1e-9 {
        let t = vt / speed;
        let ((wa, ta), (wb, tb)) = (a.lever(ra, t), b.lever(rb, t));
        let wt = wa + wb;
        if wt > 0.0 {
            let jt = (c.material.dynamic_friction * c.lambda / h).min(speed / wt);
            a.kick(-t * jt, -ta * jt);
            b.kick(t * jt, tb * jt);
            c.friction -= t * jt;
        }
    }
    // A surface that gives answers along the normal with its spring and damper alone, in the
    // position pass: stopping the bodies here would make it a hard stop again.
    if c.give.is_some() {
        return;
    }
    // Bounce, except at resting speeds (gravity's own pull over a couple of substeps). Otherwise
    // the normal speed is set to zero, which also drops the speed the position push gave.
    let e = if c.pre_speed.abs() <= rest_speed {
        0.0
    } else {
        c.material.restitution
    };
    let dvn = -vn + (-e * c.pre_speed).max(0.0);
    let ((wa, ta), (wb, tb)) = (a.lever(ra, c.n), b.lever(rb, c.n));
    let wn = wa + wb;
    if wn > 0.0 {
        let jn = dvn / wn;
        a.kick(c.n * jn, ta * jn);
        b.kick(-c.n * jn, -tb * jn);
        c.impulse += jn;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(at: DVec3) -> Result<Body, Error> {
        Ok(
            Body::fixed(at, DQuat::IDENTITY).with_collider(Collider::new(
                Shape::cuboid(DVec3::new(2.0, 0.25, 2.0))?,
                Material::new(0.5, 0.4, 0.0),
            )),
        )
    }

    fn ball(at: DVec3) -> Result<Body, Error> {
        Body::solid(
            at,
            DQuat::IDENTITY,
            Collider::new(Shape::Sphere { radius: 0.3 }, Material::new(0.5, 0.4, 0.0)),
            500.0,
        )
    }

    /// A thousand still slabs in a row and a ball on one of them: the broad phase compares the
    /// ball with the slabs near it, and no two still slabs with each other.
    #[test]
    fn still_bodies_are_never_compared_with_each_other() -> Result<(), Error> {
        let mut sim = Sim::new(Settings {
            sleep: false,
            ..Settings::default()
        });
        for k in 0..1000 {
            sim.add_body(slab(DVec3::new(f64::from(k) * 5.0, 0.0, 0.0))?)?;
        }
        let on = sim.add_body(ball(DVec3::new(2500.0, 0.55, 0.0))?)?;
        sim.step(1.0 / 60.0, None)?;
        // The ball's box reaches one slab's cell or two.
        assert!(sim.compared <= 3, "compared {} pairs", sim.compared);
        assert!(sim.contacts().iter().any(|c| c.a == on || c.b == on));
        Ok(())
    }

    /// A still body's collider changed in place is met as it is now, even when its bounding
    /// radius is the same: a capsule 1 m long either way and 1 m round becomes a ball 2 m round.
    #[test]
    fn the_grid_follows_a_still_bodys_new_shape() -> Result<(), Error> {
        let mut sim = Sim::new(Settings {
            gravity: DVec3::ZERO,
            sleep: false,
            ..Settings::default()
        });
        let rod = Shape::Capsule {
            half_height: 1.0,
            radius: 1.0,
        };
        let post = sim.add_body(
            Body::fixed(DVec3::ZERO, DQuat::IDENTITY)
                .with_collider(Collider::new(rod, Material::new(0.5, 0.4, 0.0))),
        )?;
        // Beside the capsule (its side at x = 1), inside the ball (its side at x = 2).
        let near = sim.add_body(ball(DVec3::new(2.1, 0.0, 0.0))?)?;
        sim.step(1.0 / 60.0, None)?;
        let touching = |sim: &Sim| sim.contacts().iter().any(|c| c.a == near || c.b == near);
        assert!(!touching(&sim));
        if let Some(c) = sim.body_mut(post).and_then(|b| b.collider.as_mut()) {
            c.shape = Shape::Sphere { radius: 2.0 };
        }
        if let Some(b) = sim.body_mut(near) {
            (b.position, b.velocity) = (DVec3::new(2.1, 0.0, 0.0), DVec3::ZERO);
        }
        sim.step(1.0 / 60.0, None)?;
        assert!(touching(&sim), "the new ball is not met");
        Ok(())
    }

    /// A still body moved, removed or set moving is met where it is now: the grid follows it.
    #[test]
    fn the_grid_follows_still_bodies_moved_removed_and_set_moving() -> Result<(), Error> {
        let mut sim = Sim::new(Settings {
            sleep: false,
            ..Settings::default()
        });
        let under = sim.add_body(slab(DVec3::ZERO)?)?;
        let on = sim.add_body(ball(DVec3::new(0.0, 0.55, 0.0))?)?;
        let touching = |sim: &Sim| sim.contacts().iter().any(|c| c.a == on || c.b == on);
        sim.step(1.0 / 60.0, None)?;
        assert!(touching(&sim));
        // Moved away: nothing under the ball.
        if let Some(b) = sim.body_mut(under) {
            b.position.x = 30.0;
        }
        sim.step(1.0 / 60.0, None)?;
        assert!(!touching(&sim), "met where it was");
        // Moved back: met again.
        if let Some(b) = sim.body_mut(under) {
            b.position.x = 0.0;
        }
        if let Some(b) = sim.body_mut(on) {
            (b.position, b.velocity) = (DVec3::new(0.0, 0.55, 0.0), DVec3::ZERO);
        }
        sim.step(1.0 / 60.0, None)?;
        assert!(touching(&sim), "not met where it is");
        // Set moving (kinematic): swept with what moves, and still met.
        if let Some(b) = sim.body_mut(under) {
            b.velocity = DVec3::new(0.01, 0.0, 0.0);
        }
        sim.step(1.0 / 60.0, None)?;
        assert!(touching(&sim), "a kinematic body is not met");
        // Removed: gone from the grid, and a new still body in its slot is met where it is.
        sim.remove_body(under);
        sim.add_body(slab(DVec3::new(0.0, 0.0, 40.0))?)?;
        if let Some(b) = sim.body_mut(on) {
            (b.position, b.velocity) = (DVec3::new(0.0, 0.55, 0.0), DVec3::ZERO);
        }
        sim.step(1.0 / 60.0, None)?;
        assert!(!touching(&sim), "a removed body is met");
        Ok(())
    }
}
