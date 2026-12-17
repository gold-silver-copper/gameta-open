//! One person's body in the solver, for every game: eleven capsules (pelvis, torso, head, upper
//! arms, forearms, thighs, shins) joined at the spine, neck, shoulders, elbows, hips and knees,
//! each joint carrying a muscle, a spring inside the solver of limited strength. Sizes and
//! masses are an 80 kg adult's. The vehicles' rider, fjell's skier and borrego's dropped ragdoll
//! are all this body; each adds only what it holds (bars and pegs, skis and poles).
//!
//! Where a body is is a [`Skeleton`]: its joints. A bone's frame comes from its joints alone
//! (`Skeleton::frames`), so a muscle's aim is the same rule whatever made the skeleton: the pose
//! a body was built in, a stance asked for, a walker's stride.

use glam::{DMat3, DQuat, DVec3};
use xpbd::{BodyId, Collider, Drive, Error, JointId, JointKind, Shape, Sim};

/// A rigid move: `p -> at + turn * p`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub at: DVec3,
    pub turn: DQuat,
}

impl Frame {
    pub const IDENTITY: Frame = Frame {
        at: DVec3::ZERO,
        turn: DQuat::IDENTITY,
    };

    pub fn apply(&self, p: DVec3) -> DVec3 {
        self.at + self.turn * p
    }

    /// `self` after `first`.
    pub fn after(&self, first: &Frame) -> Frame {
        Frame {
            at: self.apply(first.at),
            turn: (self.turn * first.turn).normalize(),
        }
    }

    pub fn inverse(&self) -> Frame {
        let inv = self.turn.inverse();
        Frame {
            at: -(inv * self.at),
            turn: inv,
        }
    }
}

/// The bones, in the order a skeleton's frames, a person's bodies and a blended look's bones
/// come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Bone {
    Pelvis = 0,
    Torso,
    Head,
    UpperArmL,
    ForearmL,
    UpperArmR,
    ForearmR,
    ThighL,
    ShinL,
    ThighR,
    ShinR,
}

pub const BONES: usize = 11;

impl Bone {
    pub const ALL: [Bone; BONES] = [
        Bone::Pelvis,
        Bone::Torso,
        Bone::Head,
        Bone::UpperArmL,
        Bone::ForearmL,
        Bone::UpperArmR,
        Bone::ForearmR,
        Bone::ThighL,
        Bone::ShinL,
        Bone::ThighR,
        Bone::ShinR,
    ];

    /// Side 0 is the left.
    pub fn upper_arm(side: usize) -> Bone {
        if side == 0 {
            Bone::UpperArmL
        } else {
            Bone::UpperArmR
        }
    }
    pub fn forearm(side: usize) -> Bone {
        if side == 0 {
            Bone::ForearmL
        } else {
            Bone::ForearmR
        }
    }
    pub fn thigh(side: usize) -> Bone {
        if side == 0 {
            Bone::ThighL
        } else {
            Bone::ThighR
        }
    }
    pub fn shin(side: usize) -> Bone {
        if side == 0 { Bone::ShinL } else { Bone::ShinR }
    }

    /// The bone's segment of an 80 kg adult.
    pub fn segment(self) -> Segment {
        match self {
            Bone::Pelvis => PELVIS,
            Bone::Torso => TORSO,
            Bone::Head => HEAD,
            Bone::UpperArmL | Bone::UpperArmR => UPPER_ARM,
            Bone::ForearmL | Bone::ForearmR => FOREARM,
            Bone::ThighL | Bone::ThighR => THIGH,
            Bone::ShinL | Bone::ShinR => SHIN,
        }
    }
}

/// A body segment: mass kg, length m (joint to joint; 0 for the head, a ball), radius m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub mass: f64,
    pub length: f64,
    pub radius: f64,
}

const fn seg(mass: f64, length: f64, radius: f64) -> Segment {
    Segment {
        mass,
        length,
        radius,
    }
}

pub const PELVIS: Segment = seg(12.5, 0.20, 0.09);
pub const TORSO: Segment = seg(27.2, 0.42, 0.14);
pub const HEAD: Segment = seg(6.4, 0.0, 0.135);
pub const UPPER_ARM: Segment = seg(2.24, 0.33, 0.05);
pub const FOREARM: Segment = seg(1.76, 0.34, 0.042);
pub const THIGH: Segment = seg(8.0, 0.46, 0.075);
pub const SHIN: Segment = seg(4.96, 0.47, 0.05);
/// Pelvis centre to the shoulder line, and the shoulders' and hips' half spacing (m).
pub const TRUNK: f64 = 0.50;
pub const SHOULDER: f64 = 0.20;
pub const HIP: f64 = 0.10;
/// The head's centre above the shoulder line, and the shoulders below it (m).
pub const HEAD_UP: f64 = 0.20;
pub const SHOULDER_DOWN: f64 = 0.05;
/// The spine's foot above the pelvis centre, and the neck above the shoulder line, along the
/// trunk (m).
pub const SPINE_UP: f64 = 0.08;
pub const NECK_UP: f64 = 0.06;

/// A segment's turning inertia, the same about every axis: a thin capsule spinning about its
/// own length is not held steady by the solver.
pub fn inertia(s: Segment) -> DVec3 {
    let (m, l, r) = (s.mass, s.length, s.radius);
    DVec3::splat(m * (l * l + 3.0 * r * r) / 12.0 + 0.4 * m * r * r)
}

/// Knee or elbow by the law of cosines: from `a` to `c` with lengths `l1`, `l2`, bending
/// towards `pole`. Out of reach, the limb points straight at `c`.
pub fn two_bone(a: DVec3, c: DVec3, l1: f64, l2: f64, pole: DVec3) -> DVec3 {
    let d = (c - a).length().clamp(1e-3, (l1 + l2) * 0.999);
    let dir = (c - a).normalize_or(DVec3::NEG_Y);
    let cos = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let side = (pole - dir * pole.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    a + dir * (l1 * cos) + side * (l1 * (1.0 - cos * cos).sqrt())
}

/// Where a person's joints are: the pelvis's centre (between the hips), its right and forward,
/// the spine's foot and the shoulder line's middle (the torso's ends), the head's centre, and
/// each side's (left first) shoulder, elbow, palm, hip, knee and ball of the foot. A forearm
/// runs from elbow to palm, a shin from knee to the ball of the foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skeleton {
    pub pelvis: DVec3,
    pub right: DVec3,
    pub forward: DVec3,
    pub spine: DVec3,
    pub chest: DVec3,
    pub head: DVec3,
    pub shoulders: [DVec3; 2],
    pub elbows: [DVec3; 2],
    pub palms: [DVec3; 2],
    pub hips: [DVec3; 2],
    pub knees: [DVec3; 2],
    pub feet: [DVec3; 2],
}

/// The rest pose's feet, standing on the ground (y 0): the balls of the feet a little ahead of
/// the knees, the knees a little bent.
const REST_FOOT: (f64, f64, f64) = (0.105, 0.025, -0.07);
const REST_KNEE_AHEAD: f64 = 0.03;
const REST_THIGH_LEAN: f64 = 0.26;

impl Skeleton {
    /// Standing at ease on the ground at the origin, facing -z, arms hanging with the elbows a
    /// little bent.
    pub fn rest() -> Skeleton {
        let legs = [-1.0, 1.0].map(|s| {
            let (fx, fy, fz) = REST_FOOT;
            let foot = DVec3::new(s * fx, fy, fz);
            let ahead = REST_KNEE_AHEAD;
            let knee = DVec3::new(
                s * HIP,
                fy + (SHIN.length * SHIN.length - ahead * ahead - (fx - HIP).powi(2)).sqrt(),
                fz + ahead,
            );
            let (sl, cl) = REST_THIGH_LEAN.sin_cos();
            let hip = knee + DVec3::new(0.0, THIGH.length * cl, THIGH.length * sl);
            (foot, knee, hip)
        });
        let (feet, knees, hips) = (legs.map(|l| l.0), legs.map(|l| l.1), legs.map(|l| l.2));
        let pelvis = (hips.iter().sum::<DVec3>()) / 2.0;
        let chest = pelvis + DVec3::Y * TRUNK;
        let arms = [-1.0, 1.0].map(|s| {
            let shoulder = chest - DVec3::Y * SHOULDER_DOWN + DVec3::X * (s * SHOULDER);
            let elbow =
                shoulder + DVec3::new(s * 0.12, -0.985, 0.12).normalize() * UPPER_ARM.length;
            let palm = elbow + DVec3::new(s * 0.05, -0.9, -0.43).normalize() * FOREARM.length;
            (shoulder, elbow, palm)
        });
        let (shoulders, elbows, palms) = (arms.map(|a| a.0), arms.map(|a| a.1), arms.map(|a| a.2));
        Skeleton {
            pelvis,
            right: DVec3::X,
            forward: DVec3::NEG_Z,
            spine: pelvis + DVec3::Y * SPINE_UP,
            chest,
            head: chest + DVec3::Y * HEAD_UP,
            shoulders,
            elbows,
            palms,
            hips,
            knees,
            feet,
        }
    }

    /// Puts side `i`'s (0 left) shoulder, elbow, palm, hip, knee and ball of the foot.
    pub fn set_side(&mut self, i: usize, [shoulder, elbow, palm, hip, knee, foot]: [DVec3; 6]) {
        let joints = [
            (&mut self.shoulders, shoulder),
            (&mut self.elbows, elbow),
            (&mut self.palms, palm),
            (&mut self.hips, hip),
            (&mut self.knees, knee),
            (&mut self.feet, foot),
        ];
        for (slots, at) in joints {
            if let Some(slot) = slots.get_mut(i) {
                *slot = at;
            }
        }
    }

    /// Each bone's two ends (joint to joint; the head from the shoulder line to its centre), in
    /// `Bone` order.
    pub fn ends(&self) -> [(DVec3, DVec3); BONES] {
        let ([sh_l, sh_r], [el_l, el_r], [pa_l, pa_r]) = (self.shoulders, self.elbows, self.palms);
        let ([hip_l, hip_r], [kn_l, kn_r], [ft_l, ft_r]) = (self.hips, self.knees, self.feet);
        [
            (hip_l, hip_r),
            (self.spine, self.chest),
            (self.chest, self.head),
            (sh_l, el_l),
            (el_l, pa_l),
            (sh_r, el_r),
            (el_r, pa_r),
            (hip_l, kn_l),
            (kn_l, ft_l),
            (hip_r, kn_r),
            (kn_r, ft_r),
        ]
    }

    /// Each bone's frame, in `Bone` order: its origin at the bone's first joint, Y along it, X
    /// the body's right (trunk and head) or the limb's hinge axis.
    pub fn frames(&self) -> [Frame; BONES] {
        let right = self.right.normalize_or(DVec3::X);
        let up = right.cross(self.forward).normalize_or(DVec3::Y);
        let frame = |at: DVec3, along: DVec3, side: DVec3| {
            let y = along.normalize_or(up);
            let x = (side - y * side.dot(y)).normalize_or(y.any_orthonormal_vector());
            Frame {
                at,
                turn: DQuat::from_mat3(&DMat3::from_cols(x, y, x.cross(y))),
            }
        };
        // A limb's hinge axis; nudged towards the way it bends, so a straight limb keeps it.
        let hinge = |a: DVec3, b: DVec3, c: DVec3, bias: DVec3| {
            let (u, l) = ((b - a).normalize_or(up), (c - b).normalize_or(up));
            (u.cross(l) + bias * 0.05).normalize_or(bias)
        };
        let mut out = [Frame::IDENTITY; BONES];
        let mut set = |bone: Bone, f: Frame| {
            if let Some(slot) = out.get_mut(bone as usize) {
                *slot = f;
            }
        };
        set(Bone::Pelvis, frame(self.pelvis, up, right));
        set(
            Bone::Torso,
            frame(self.spine, self.chest - self.spine, right),
        );
        set(Bone::Head, frame(self.chest, self.head - self.chest, right));
        for i in 0..2 {
            let get = |a: &[DVec3; 2]| a.get(i).copied().unwrap_or(self.pelvis);
            let (s, e, p) = (get(&self.shoulders), get(&self.elbows), get(&self.palms));
            let elbow = hinge(s, e, p, right);
            set(Bone::upper_arm(i), frame(s, e - s, elbow));
            set(Bone::forearm(i), frame(e, p - e, elbow));
            let (h, k, f) = (get(&self.hips), get(&self.knees), get(&self.feet));
            let knee = hinge(h, k, f, -right);
            set(Bone::thigh(i), frame(h, k - h, knee));
            set(Bone::shin(i), frame(k, f - k, knee));
        }
        out
    }
}

/// One value for each of a person's joints, by name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joints<T> {
    pub spine: T,
    pub neck: T,
    pub shoulders: T,
    pub elbows: T,
    pub hips: T,
    pub knees: T,
}

impl<T: Copy> Joints<T> {
    /// The value for the joint `bone` hangs from (the pelvis hangs from none: the spine's).
    pub fn of(&self, bone: Bone) -> T {
        match bone {
            Bone::Pelvis | Bone::Torso => self.spine,
            Bone::Head => self.neck,
            Bone::UpperArmL | Bone::UpperArmR => self.shoulders,
            Bone::ForearmL | Bone::ForearmR => self.elbows,
            Bone::ThighL | Bone::ThighR => self.hips,
            Bone::ShinL | Bone::ShinR => self.knees,
        }
    }
}

/// A muscle's strength: stiffness N·m/rad, the most torque it gives N·m, damping N·m·s/rad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strength {
    pub stiffness: f64,
    pub most: f64,
    pub damping: f64,
}

impl Strength {
    /// The drive this strength gives at `share` of full: the damping scales with its square root,
    /// as a spring's critical damping does.
    pub fn drive(self, share: f64) -> Drive {
        Drive {
            stiffness: self.stiffness * share,
            damping: self.damping * share.sqrt(),
            max_force: self.most * share,
        }
    }
}

/// A joint and the muscle across it.
#[derive(Debug, Clone, Copy)]
pub struct Muscle {
    pub joint: JointId,
    /// The joint's kind as built (its limits); the drive and target are set by `aim`.
    pub kind: JointKind,
    pub strength: Strength,
    /// The two bones it joins (a person's in `Bone` order; a caller's own parts after them).
    pub bones: (usize, usize),
    /// The joint's frame as built, in the builder's own directions.
    pub frame: DQuat,
}

impl Muscle {
    /// Sets the muscle to pull towards the pose in which bone a has turned by `a` and bone b by
    /// `b` from the pose it was built in, with `drive` (None: limp). A joint already gone (torn
    /// or removed) is left alone.
    pub fn aim(
        &self,
        sim: &mut Sim,
        a: DQuat,
        b: DQuat,
        drive: Option<Drive>,
    ) -> Result<(), Error> {
        if sim.joint(self.joint).is_none() {
            return Ok(());
        }
        // Bone b's turn within bone a's, seen in the joint's frame.
        let mut within = (self.frame.inverse() * a.inverse() * b * self.frame).normalize();
        if within.w < 0.0 {
            within = -within;
        }
        let kind = match self.kind {
            JointKind::Ball { swing, twist, .. } => JointKind::Ball {
                swing,
                twist,
                drive,
                target: within,
            },
            JointKind::Hinge { limits, .. } => JointKind::Hinge {
                limits,
                drive,
                target: 2.0 * within.x.atan2(within.w),
                target_speed: 0.0,
            },
            other => other,
        };
        sim.set_joint_kind(self.joint, kind)
    }
}

/// A knee or elbow folds this far from straight (rad).
const FOLD: f64 = 2.6;

/// The joint a bone hangs from (its parent bone, and the swing cone and twist of a ball joint;
/// None for a hinge, a knee or elbow). The pelvis hangs from nothing.
fn hangs_from(bone: Bone) -> Option<(Bone, Option<(f64, f64)>)> {
    Some(match bone {
        Bone::Pelvis => return None,
        Bone::Torso => (Bone::Pelvis, Some((0.8, 0.6))),
        Bone::Head => (Bone::Torso, Some((0.8, 0.9))),
        Bone::UpperArmL | Bone::UpperArmR => (Bone::Torso, Some((2.0, 1.5))),
        Bone::ForearmL => (Bone::UpperArmL, None),
        Bone::ForearmR => (Bone::UpperArmR, None),
        Bone::ThighL | Bone::ThighR => (Bone::Pelvis, Some((1.5, 0.8))),
        Bone::ShinL => (Bone::ThighL, None),
        Bone::ShinR => (Bone::ThighR, None),
    })
}

/// A person in the solver: its bodies in `Bone` order, its muscles, and each bone's frame as
/// built (in the builder's own directions).
#[derive(Debug, Clone)]
pub struct Person {
    pub bones: [BodyId; BONES],
    pub muscles: Vec<Muscle>,
    pub built: [Frame; BONES],
}

impl Person {
    /// Builds a person with its joints at `sk`, placed in the world by `place`, each bone a
    /// capsule (the head a ball) given its collider by `collider`, each joint's muscle as strong
    /// as `strength` says for the bone hanging from it. The muscles are limp until aimed. The
    /// frames kept and the muscles' frames are in `sk`'s own terms.
    pub fn build(
        sim: &mut Sim,
        place: Frame,
        sk: &Skeleton,
        collider: impl Fn(Bone, Shape) -> Collider,
        strength: impl Fn(Bone) -> Strength,
    ) -> Result<Person, Error> {
        let frames = sk.frames();
        let ends = sk.ends();
        let mut ids = Vec::with_capacity(BONES);
        for ((bone, frame), (from, to)) in Bone::ALL.into_iter().zip(&frames).zip(ends) {
            let s = bone.segment();
            let (centre, turn, shape) = if s.length > 0.0 {
                let half = (from.distance(to) / 2.0 - s.radius).max(0.01);
                let shape = Shape::Capsule {
                    half_height: half,
                    radius: s.radius,
                };
                // A capsule lies along its Y: the bone's frame turned onto the bone (the
                // pelvis's frame stands up, its bone runs hip to hip).
                let onto = DQuat::from_rotation_arc(
                    frame.turn * DVec3::Y,
                    (to - from).normalize_or(frame.turn * DVec3::Y),
                );
                ((from + to) / 2.0, (onto * frame.turn).normalize(), shape)
            } else {
                (to, frame.turn, Shape::Sphere { radius: s.radius })
            };
            let mut body =
                xpbd::Body::dynamic(place.apply(centre), place.turn * turn, s.mass, inertia(s))?;
            body.collider = Some(collider(bone, shape));
            ids.push(sim.add_body(body)?);
        }
        let bones: [BodyId; BONES] = ids.try_into().map_err(|_| Error::UnknownId)?;
        let id = |b: Bone| bones.get(b as usize).copied().ok_or(Error::UnknownId);
        let trunk = (sk.chest - sk.spine).normalize_or(DVec3::Y);
        let mut muscles = Vec::with_capacity(BONES - 1);
        for bone in Bone::ALL {
            let Some((parent, ball)) = hangs_from(bone) else {
                continue;
            };
            let (from, to) = ends.get(bone as usize).copied().unwrap_or_default();
            let (at, axis, kind) = match (bone, ball) {
                (Bone::Torso, Some(cone)) => (sk.spine, trunk, ball_kind(cone)),
                (Bone::Head, Some(cone)) => (sk.chest + trunk * NECK_UP, trunk, ball_kind(cone)),
                (_, Some(cone)) => (from, to - from, ball_kind(cone)),
                (_, None) => {
                    // About the limb's hinge axis, from straight to folded, measured from the
                    // bend it was built with.
                    let (up_from, _) = ends.get(parent as usize).copied().unwrap_or_default();
                    let bent = (from - up_from).angle_between(to - from);
                    let axis = frames
                        .get(bone as usize)
                        .map_or(DVec3::X, |f| f.turn * DVec3::X);
                    let kind = JointKind::Hinge {
                        limits: Some((-bent - 0.02, FOLD - bent)),
                        drive: None,
                        target: 0.0,
                        target_speed: 0.0,
                    };
                    (from, axis, kind)
                }
            };
            let frame = DQuat::from_rotation_arc(DVec3::X, axis.normalize_or(DVec3::X));
            let world = (place.turn * frame).normalize();
            let joint = sim.add_joint(id(parent)?, id(bone)?, place.apply(at), world, kind)?;
            muscles.push(Muscle {
                joint,
                kind,
                strength: strength(bone),
                bones: (parent as usize, bone as usize),
                frame,
            });
        }
        Ok(Person {
            bones,
            muscles,
            built: frames,
        })
    }

    /// How each bone turns from the pose it was built in to `now`'s.
    pub fn turned(&self, now: &Skeleton) -> [DQuat; BONES] {
        let frames = now.frames();
        let mut out = [DQuat::IDENTITY; BONES];
        for ((slot, now), then) in out.iter_mut().zip(&frames).zip(&self.built) {
            *slot = (now.turn * then.turn.inverse()).normalize();
        }
        out
    }

    /// Aims every muscle at `now`'s pose, each with the drive `drive` gives it.
    pub fn aim(
        &self,
        sim: &mut Sim,
        now: &Skeleton,
        drive: impl Fn(&Muscle) -> Option<Drive>,
    ) -> Result<(), Error> {
        let turned = self.turned(now);
        let turn = |i: usize| turned.get(i).copied().unwrap_or(DQuat::IDENTITY);
        for m in &self.muscles {
            m.aim(sim, turn(m.bones.0), turn(m.bones.1), drive(m))?;
        }
        Ok(())
    }
}

fn ball_kind((swing, twist): (f64, f64)) -> JointKind {
    JointKind::Ball {
        swing: Some(swing),
        twist: Some((-twist, twist)),
        drive: None,
        target: DQuat::IDENTITY,
    }
}
