//! The joints as the physics' owner makes, drives and severs them, and
//! the rows each step solves them by.

use glam::{Quat, Vec3};
use voxphys_matter::Pose;

use super::{Carry, Frame, Held, Holds, Impulses, Joining, Joint, JointId, Muscle, Row};
use crate::{BodyId, Key, Kind, Owner, Physics, solver};

impl<K: Key> Physics<K> {
    /// Joins `a` to `b` (the still matter, or a body) as they are now, at
    /// `at` (the world), its axis `axis` (the world: a nail's), holding
    /// what `holds` says: past it, it gives way and is gone (`broken`).
    pub fn fix(
        &mut self,
        a: BodyId,
        b: Owner,
        at: Vec3,
        axis: Vec3,
        holds: Holds,
    ) -> Option<JointId> {
        let pa = self.body(a)?.pose();
        let pb = self.pose_of(b)?;
        let turn = Quat::from_rotation_arc(Vec3::X, axis.normalize_or(Vec3::X));
        let frames = [
            Frame {
                at: pa.to_local(at),
                turn: pa.rot.inverse() * turn,
            },
            Frame {
                at: pb.to_local(at),
                turn: pb.rot.inverse() * turn,
            },
        ];
        self.join(a, b, frames, Joining::Fixed(holds))
    }

    /// Joins `a` (the first part) to `b` (the second: the still matter, or
    /// a body) at their `frames` (each in its own part's frame: `frames[0]`
    /// on `a`, `frames[1]` on `b`), as `joining` says. The two still meet
    /// (Box2D's `collideConnected`), unless `set_collide` says otherwise.
    pub fn join(
        &mut self,
        a: BodyId,
        b: Owner,
        frames: [Frame; 2],
        joining: Joining,
    ) -> Option<JointId> {
        self.body(a)?;
        self.pose_of(b)?;
        self.joined = None;
        self.joints.push(Joint {
            a,
            b,
            frames,
            joining,
            muscle: None,
            damping: 0.0,
            collide: true,
            going: Vec3::ZERO,
            alive: true,
        });
        self.held.push(Held::default());
        self.wake_joined(a, b);
        Some(JointId(self.joints.len() as u32 - 1))
    }

    /// Sets joint `id`'s muscle (none: limp); wakes what it joins. While
    /// what it joins sleeps, a muscle barely changed from the one it fell
    /// asleep with (`barely`) is not set and wakes nothing: a still body's
    /// muscles, remade each step from how it stands, differ by a float's
    /// error, and it would never sleep.
    pub fn drive(&mut self, id: JointId, muscle: Option<Muscle>) {
        let Some(j) = self.joints.get(id.0 as usize).filter(|j| j.alive) else {
            return;
        };
        let (a, b, was) = (j.a, j.b, j.muscle);
        let barely = was.zip(muscle).is_some_and(|(x, y)| barely(&x, &y));
        if was == muscle || (barely && self.sleeping(a, b)) {
            return;
        }
        if let Some(j) = self.joints.get_mut(id.0 as usize) {
            j.muscle = muscle;
        }
        self.wake_joined(a, b);
    }

    /// Sets what joint `id` is (a drive's or a grip's strengths, changed
    /// as what drives it changes); made another kind, it starts afresh,
    /// nothing of the last warm started. Wakes what it joins; while that
    /// sleeps, strengths barely changed (`drive`) are not set.
    pub fn set_joining(&mut self, id: JointId, joining: Joining) {
        let Some(j) = self.joints.get(id.0 as usize).filter(|j| j.alive) else {
            return;
        };
        let (a, b, was) = (j.a, j.b, j.joining);
        let barely = match (was, joining) {
            (Joining::Drive { push, bear }, Joining::Drive { push: p, bear: b }) => {
                near(push, p) && near(bear, b)
            }
            (Joining::Held { most }, Joining::Held { most: m }) => near(most, m),
            _ => false,
        };
        if was == joining || (barely && self.sleeping(a, b)) {
            return;
        }
        if let Some(j) = self.joints.get_mut(id.0 as usize) {
            j.joining = joining;
        }
        if std::mem::discriminant(&was) != std::mem::discriminant(&joining)
            && let Some(h) = self.held.get_mut(id.0 as usize)
        {
            h.impulses = Impulses::default();
        }
        self.wake_joined(a, b);
    }

    /// Sets joint `id`'s damping (N·m·s/rad). A damper acts on motion
    /// alone: what it joins, asleep (still), it leaves asleep.
    pub fn damp(&mut self, id: JointId, damping: f32) {
        if let Some(j) = self.joints.get_mut(id.0 as usize).filter(|j| j.alive) {
            j.damping = damping.max(0.0);
        }
    }

    /// Sets whether joint `id`'s two bodies meet (Box2D's
    /// `collideConnected`): they do unless this turns it off, and then
    /// they pass through each other wherever they touch (two parts of a
    /// limb at the joint between them). Wakes what it joins.
    pub fn set_collide(&mut self, id: JointId, collide: bool) {
        let Some(j) = self.joints.get_mut(id.0 as usize).filter(|j| j.alive) else {
            return;
        };
        if j.collide == collide {
            return;
        }
        j.collide = collide;
        let (a, b) = (j.a, j.b);
        self.joined = None;
        self.wake_joined(a, b);
    }

    /// Moves joint `id`'s second frame (a drive's target) to `frame` on
    /// `on` (the still matter, or a body: in its object's frame), moving
    /// against `on` at `going` (m/s, the world's: fed forward, so a target
    /// that moves is followed without lag). Moved onto another part, it
    /// starts afresh: nothing it pushed the last one with is warm started.
    /// Wakes what it joins, and what it joined; while they sleep, a frame
    /// barely moved (`barely`) is not set.
    pub fn reframe(&mut self, id: JointId, on: Owner, frame: Frame, going: Vec3) {
        let Some(j) = self.joints.get(id.0 as usize).filter(|j| j.alive) else {
            return;
        };
        let (a, was) = (j.a, j.b);
        if on == Owner::Body(a) || self.pose_of(on).is_none() {
            return;
        }
        let same = j.frames[1] == frame && j.going == going;
        let moved = (
            j.frames[1].at.distance(frame.at),
            turned(j.frames[1].turn, frame.turn),
        );
        let near = moved.0 <= BARELY_M && moved.1 <= BARELY_RAD;
        let barely = was == on && near && j.going.distance(going) <= BARELY_M_S;
        if (was == on && same) || (barely && self.sleeping(a, on)) {
            return;
        }
        if let Some(j) = self.joints.get_mut(id.0 as usize) {
            (j.b, j.going) = (on, going);
            if let Some(f) = j.frames.get_mut(1) {
                *f = frame;
            }
        }
        if was != on
            && let Some(h) = self.held.get_mut(id.0 as usize)
        {
            h.impulses = Impulses::default();
        }
        self.wake_joined(a, on);
        if let Owner::Body(id) = was {
            self.wake(id);
        }
    }

    /// Whether what a joint joins (`a` and `b`) sleeps: neither of them
    /// moves (`moves`), and a body of them is asleep (not a joint between
    /// a static body and the still matter).
    fn sleeping(&self, a: BodyId, b: Owner) -> bool {
        let asleep = |id: BodyId| self.body(id).is_some_and(|x| x.asleep());
        !self.moves(Owner::Body(a))
            && !self.moves(b)
            && (asleep(a) || matches!(b, Owner::Body(id) if asleep(id)))
    }

    /// Takes joint `id` away; wakes what it joined.
    pub fn sever(&mut self, id: JointId) {
        let Some(j) = self.joints.get_mut(id.0 as usize).filter(|j| j.alive) else {
            return;
        };
        j.alive = false;
        let (a, b) = (j.a, j.b);
        self.joined = None;
        self.wake_joined(a, b);
    }

    /// Whether joint `id` holds still.
    pub fn joined(&self, id: JointId) -> bool {
        self.joints.get(id.0 as usize).is_some_and(|j| j.alive)
    }

    /// The joints that gave way last step.
    pub fn broken(&self) -> &[JointId] {
        &self.broken
    }

    /// How long joint `id` has been held at its most (s): in every substep
    /// of every step since it last was not. At its most is a fixed joint's
    /// holds, a held joint's most, a drive's push or bear, or a muscle's
    /// most (a strength of nought is none to be at). Whose it is to let go
    /// of what has pulled at it too long (a rider thrown from a seat).
    pub fn at_most(&self, id: JointId) -> Option<f32> {
        self.joints.get(id.0 as usize).filter(|j| j.alive)?;
        self.held.get(id.0 as usize).map(|h| h.at_most)
    }

    /// How joint `id`'s second frame is turned against its first now: the
    /// joint's turn, in whose sense a hinge's angle, its range and a
    /// muscle's target are (`Frame`).
    pub fn turn_of(&self, id: JointId) -> Option<Quat> {
        let j = self.joints.get(id.0 as usize).filter(|j| j.alive)?;
        let pa = self.body(j.a)?.pose();
        let pb = self.pose_of(j.b)?;
        Some((pa.rot * j.frames[0].turn).inverse() * (pb.rot * j.frames[1].turn))
    }

    /// The muscle target that stands `part` (one of joint `id`'s two) at
    /// the turn `turn` in the world, the other part as it stands now: the
    /// joint's turn then (`turn_of`), its second frame against its first.
    /// A trunk's drive from the still matter aims the trunk (the first
    /// part) upright with `aim(id, Owner::Body(trunk), Quat::IDENTITY)`;
    /// a head on a neck is aimed where it looks by its own world turn.
    /// Composing the two frames' turns is the joint's business, not the
    /// user's. None if `part` is neither of the joint's, or either is gone.
    pub fn aim(&self, id: JointId, part: Owner, turn: Quat) -> Option<Quat> {
        let j = self.joints.get(id.0 as usize).filter(|j| j.alive)?;
        let (ra, rb) = (self.body(j.a)?.pose().rot, self.pose_of(j.b)?.rot);
        let (ra, rb) = match part {
            p if p == Owner::Body(j.a) => (turn, rb),
            p if p == j.b => (ra, turn),
            _ => return None,
        };
        Some((ra * j.frames[0].turn).inverse() * (rb * j.frames[1].turn))
    }

    /// The force and torque joint `id` pressed its second part with last
    /// step (N, N·m: the step's mean, the world's axes). The force acts at
    /// the joint's point on the second part (its first part takes the
    /// opposite); the torque is the joint's own turning (a muscle's, a
    /// limit's, a hinge's hold on its axis, a fixed joint's on its turn), a
    /// couple apart from the force's moment about that point.
    pub fn joint_force(&self, id: JointId) -> Option<(Vec3, Vec3)> {
        self.joints.get(id.0 as usize).filter(|j| j.alive)?;
        self.held.get(id.0 as usize).map(|h| (h.force, h.torque))
    }

    /// The pairs of bodies joined by a joint that turns their meeting off
    /// (`set_collide`), which never meet, sorted.
    pub(crate) fn joined_pairs(&self) -> Vec<(BodyId, BodyId)> {
        let mut pairs: Vec<(BodyId, BodyId)> = self
            .joints
            .iter()
            .filter(|j| j.alive && !j.collide)
            .filter_map(|j| match j.b {
                Owner::Body(b) => Some((j.a.min(b), j.a.max(b))),
                Owner::Still => None,
            })
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        pairs
    }

    /// Each body's figure: the least body joined to it through any
    /// joints (between bodies), itself if none.
    pub(crate) fn figures(&self) -> Vec<usize> {
        let mut parent: Vec<usize> = (0..self.bodies.len()).collect();
        for j in self.joints.iter().filter(|j| j.alive) {
            if let Owner::Body(b) = j.b {
                crate::island::join(&mut parent, j.a.0 as usize, b.0 as usize);
            }
        }
        (0..parent.len())
            .map(|i| crate::island::root(&mut parent, i))
            .collect()
    }

    fn pose_of(&self, owner: Owner) -> Option<Pose> {
        match owner {
            Owner::Still => Some(Pose::IDENTITY),
            Owner::Body(id) => Some(self.body(id)?.pose()),
        }
    }

    fn wake_joined(&mut self, a: BodyId, b: Owner) {
        self.wake(a);
        if let Owner::Body(id) = b {
            self.wake(id);
        }
    }

    /// Whether `owner` is moved by the solver this step: kinematic, or
    /// dynamic and awake.
    fn moves(&self, owner: Owner) -> bool {
        let Owner::Body(id) = owner else { return false };
        self.body(id).is_some_and(|b| match b.kind {
            Kind::Kinematic => true,
            Kind::Dynamic => !b.asleep(),
            Kind::Static => false,
        })
    }

    /// A state's place among the solver's (0: the still matter).
    fn state_of(&self, owner: Owner) -> Option<usize> {
        match owner {
            Owner::Still => Some(0),
            Owner::Body(id) => self.body(id).map(|_| id.0 as usize + 1),
        }
    }

    /// The live joints as the solver holds them, warm started.
    pub(crate) fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (i, j) in self.joints.iter().enumerate().filter(|(_, j)| j.alive) {
            // A drive pulls its body onto its target: the target's part
            // its first.
            let (a, b) = match j.joining {
                Joining::Drive { .. } => (j.b, Owner::Body(j.a)),
                _ => (Owner::Body(j.a), j.b),
            };
            let frames = match j.joining {
                Joining::Drive { .. } => [j.frames[1], j.frames[0]],
                _ => j.frames,
            };
            // (One whose parts both stand still, asleep or never moving, is
            // not solved: it keeps what it held, as a sleeping pair does.)
            if !self.moves(a) && !self.moves(b) {
                continue;
            }
            let (Some(ia), Some(ib), Some(pa), Some(pb)) = (
                self.state_of(a),
                self.state_of(b),
                self.pose_of(a),
                self.pose_of(b),
            ) else {
                continue;
            };
            let middle = |o: Owner| match o {
                Owner::Still => Vec3::ZERO,
                Owner::Body(id) => self.body(id).map_or(Vec3::ZERO, |x| x.middle),
            };
            let (wa, wb) = (pa.to_world(frames[0].at), pb.to_world(frames[1].at));
            let held = self.held.get(i).copied().unwrap_or_default();
            // A muscle switched off, or damping taken away, pushes no more:
            // nothing of it is warm started (the fork's PR #13).
            let mut impulses = held.impulses.turned(pa.rot);
            if j.muscle.is_none() {
                impulses.motor = Vec3::ZERO;
            }
            if j.damping == 0.0 {
                impulses.damper = Vec3::ZERO;
            }
            rows.push(Row {
                id: JointId(i as u32),
                a: ia,
                b: ib,
                ra: wa - middle(a),
                rb: wb - middle(b),
                apart: wb - wa,
                fa: frames[0].turn,
                fb: frames[1].turn,
                joining: j.joining,
                muscle: j.muscle,
                damping: j.damping,
                going: j.going,
                gone: Vec3::ZERO,
                soft: solver::Soft::default(),
                i: impulses,
                borne: [0.0; 6],
                sum: (Vec3::ZERO, Vec3::ZERO),
                over: false,
                at_most: 0,
                now: None,
                shared: None,
                carry: Carry::default(),
                tree: false,
                gave: false,
                held: true,
                slips: false,
                turn: true,
            });
        }
        rows
    }

    /// The joints' impulses kept, and their forces over the step `dt`;
    /// those that gave, gone, and what they held woken.
    pub(crate) fn unjoin(&mut self, rows: &[Row], dt: f32) {
        self.broken.clear();
        for r in rows {
            let i = r.id.0 as usize;
            let Some(j) = self.joints.get(i) else {
                continue;
            };
            let first = match j.joining {
                Joining::Drive { .. } => j.b,
                _ => Owner::Body(j.a),
            };
            let back = self
                .pose_of(first)
                .map_or(Quat::IDENTITY, |p| p.rot.inverse());
            let at_most = r.at_most >= self.rates.substeps.max(1);
            if let Some(h) = self.held.get_mut(i) {
                *h = Held {
                    impulses: r.own().turned(back),
                    force: r.sum.0 / dt,
                    torque: r.sum.1 / dt,
                    at_most: if at_most { h.at_most + dt } else { 0.0 },
                };
            }
            if at_most && matches!(j.joining, Joining::Fixed(_)) {
                let (a, b) = (j.a, j.b);
                if let Some(j) = self.joints.get_mut(i) {
                    j.alive = false;
                }
                self.joined = None;
                self.broken.push(r.id);
                self.wake_joined(a, b);
            }
        }
    }
}

/// How far a muscle's target turns, at most, and its speed changes
/// (rad, rad/s), and its strengths change (a share), and still is barely
/// changed: under what a sleeping body's joints drift by as its muscles
/// are remade from how it stands, and under what an order or a blow asks.
/// And how far a drive's target moves, at most, and its speed changes (m,
/// m/s).
const BARELY_RAD: f32 = 0.01;
const BARELY_RAD_S: f32 = 0.05;
const BARELY_SHARE: f32 = 0.05;
const BARELY_M: f32 = 0.002;
const BARELY_M_S: f32 = 0.05;

/// The angle between turns `x` and `y` (rad).
fn turned(x: Quat, y: Quat) -> f32 {
    2.0 * x.dot(y).abs().min(1.0).acos()
}

/// Whether muscle `y` is barely changed from `x` (`BARELY_RAD`).
fn barely(x: &Muscle, y: &Muscle) -> bool {
    let aimed = match (x.target, y.target) {
        (Some(a), Some(b)) => turned(a, b) <= BARELY_RAD,
        (None, None) => true,
        _ => false,
    };
    aimed
        && x.speed.distance(y.speed) <= BARELY_RAD_S
        && near(x.hertz, y.hertz)
        && near(x.ratio, y.ratio)
        && near(x.most, y.most)
        && near(x.most_second, y.most_second)
        && x.bias.distance(y.bias) <= BARELY_SHARE * x.bias.length().max(y.bias.length())
}

/// Whether `x` and `y` are within `BARELY_SHARE` of the larger.
fn near(x: f32, y: f32) -> bool {
    (x - y).abs() <= BARELY_SHARE * x.abs().max(y.abs())
}
