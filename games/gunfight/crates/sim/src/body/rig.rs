//! A person's rig: fifteen parts, each a capsule (its hit zone) with its
//! transform in the world (`Rig::parts`, what `draw` draws a person at).
//! Standing, the rig is posed every step by animation from the walk, the
//! stance, the lean and the hands (`pose`); fallen, it is read from the
//! ragdoll's bodies (`crate::ragdoll`).
//!
//! Each part's frame (`docs/rewrite-contract.md`): its origin the middle of
//! its capsule; +z along the capsule toward its near joint (up the spine
//! for the pelvis, torso and head; up a hanging limb toward the shoulder
//! or hip; a hand's toward its wrist), but a foot's capsule along its +x,
//! heel to toe; +x forward (the way the body faces, for a part at rest
//! standing) and +y to its left. A person standing still has every part
//! turned only by its facing.

use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Mat3, Quat, Vec3};
use seed::num::{angle_delta, smoothstep};

use crate::content::people::{Capsule, RigDef, Zone};

/// How many parts a rig has.
pub const PARTS: usize = 15;

/// A part of the rig, in the order of `Rig::parts`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Part {
    Head,
    Torso,
    Pelvis,
    UpperArmL,
    ForearmL,
    HandL,
    UpperArmR,
    ForearmR,
    HandR,
    ThighL,
    ShinL,
    FootL,
    ThighR,
    ShinR,
    FootR,
}

impl Part {
    pub const ALL: [Part; PARTS] = [
        Part::Head,
        Part::Torso,
        Part::Pelvis,
        Part::UpperArmL,
        Part::ForearmL,
        Part::HandL,
        Part::UpperArmR,
        Part::ForearmR,
        Part::HandR,
        Part::ThighL,
        Part::ShinL,
        Part::FootL,
        Part::ThighR,
        Part::ShinR,
        Part::FootR,
    ];

    /// Its place in `Rig::parts`.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its zone for the rules.
    pub fn zone(self) -> Zone {
        match self {
            Part::Head => Zone::Head,
            Part::Torso => Zone::Torso,
            Part::Pelvis => Zone::Pelvis,
            Part::UpperArmL | Part::ForearmL | Part::UpperArmR | Part::ForearmR => Zone::Arm,
            Part::HandL | Part::HandR => Zone::Hand,
            Part::ThighL | Part::ShinL | Part::ThighR | Part::ShinR => Zone::Leg,
            Part::FootL | Part::FootR => Zone::Foot,
        }
    }

    /// Whether it is a limb a tourniquet goes round (an arm or a leg, or
    /// its hand or foot), and which: the limb's upper part.
    pub fn limb(self) -> Option<Part> {
        match self {
            Part::UpperArmL | Part::ForearmL | Part::HandL => Some(Part::UpperArmL),
            Part::UpperArmR | Part::ForearmR | Part::HandR => Some(Part::UpperArmR),
            Part::ThighL | Part::ShinL | Part::FootL => Some(Part::ThighL),
            Part::ThighR | Part::ShinR | Part::FootR => Some(Part::ThighR),
            Part::Head | Part::Torso | Part::Pelvis => None,
        }
    }

    /// Its name on the screen.
    pub fn name(self) -> &'static str {
        match self {
            Part::Head => "HEAD",
            Part::Torso => "TORSO",
            Part::Pelvis => "PELVIS",
            Part::UpperArmL => "L ARM",
            Part::ForearmL => "L FOREARM",
            Part::HandL => "L HAND",
            Part::UpperArmR => "R ARM",
            Part::ForearmR => "R FOREARM",
            Part::HandR => "R HAND",
            Part::ThighL => "L THIGH",
            Part::ShinL => "L SHIN",
            Part::FootL => "L FOOT",
            Part::ThighR => "R THIGH",
            Part::ShinR => "R SHIN",
            Part::FootR => "R FOOT",
        }
    }

    /// Its capsule in the rig's sizes.
    pub fn capsule(self, r: &RigDef) -> Capsule {
        match self {
            Part::Head => r.head,
            Part::Torso => r.torso,
            Part::Pelvis => r.pelvis,
            Part::UpperArmL | Part::UpperArmR => r.upper_arm,
            Part::ForearmL | Part::ForearmR => r.forearm,
            Part::HandL | Part::HandR => r.hand,
            Part::ThighL | Part::ThighR => r.thigh,
            Part::ShinL | Part::ShinR => r.shin,
            Part::FootL | Part::FootR => r.foot,
        }
    }

    /// The axis its capsule runs along in its own frame.
    pub fn axis(self) -> Vec3 {
        if matches!(self, Part::FootL | Part::FootR) {
            Vec3::X
        } else {
            Vec3::Z
        }
    }
}

/// Where each part is: its frame in the world, by `Part::index`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rig {
    pub parts: [Affine3A; PARTS],
}

impl Default for Rig {
    fn default() -> Self {
        Self {
            parts: [Affine3A::IDENTITY; PARTS],
        }
    }
}

impl Rig {
    /// Part `part`'s frame.
    pub fn part(&self, part: Part) -> Affine3A {
        self.parts
            .get(part.index())
            .copied()
            .unwrap_or(Affine3A::IDENTITY)
    }

    /// Part `part`'s middle in the world.
    pub fn at(&self, part: Part) -> Vec3 {
        self.part(part).translation.into()
    }

    /// `part` placed at `frame`.
    pub(crate) fn put(&mut self, part: Part, frame: Affine3A) {
        if let Some(slot) = self.parts.get_mut(part.index()) {
            *slot = frame;
        }
    }

    fn volume(&self, r: &RigDef, part: Part) -> (Vec3, Vec3, f32) {
        let frame = self.part(part);
        let c = part.capsule(r);
        let half = part.axis() * (c.length_m * 0.5);
        (
            frame.transform_point3(-half),
            frame.transform_point3(half),
            c.radius_m,
        )
    }

    /// The interior of the frontmost capsule under a screen pixel. Start
    /// locally rather than at the distant camera to keep the small radii
    /// well conditioned. Both ends of the chord belong to the same part.
    pub fn pick(&self, r: &RigDef, floor: glam::Vec2, rise: glam::Vec2) -> Option<Vec3> {
        let centre = self.at(Part::Torso);
        let line = rise.extend(1.0).normalize();
        let delta = centre - floor.extend(0.0);
        let nearest = floor.extend(0.0) + line * delta.dot(line);
        if nearest.distance_squared(centre) > 4.0 {
            return None;
        }
        let top = nearest + line * 2.0;
        let bottom = nearest - line * 2.0;
        let (part, enter) = self.ray(r, (top, -line, 4.0))?;
        let exit = capsule_ray(self.volume(r, part), (bottom, line))?;
        Some(nearest + line * (0.5 * (exit - enter)))
    }

    /// The first part a ray from `from` along unit `way` meets within
    /// `length` (m), with how far along it is; parts in `skip` passed.
    pub fn ray(&self, r: &RigDef, (from, way, length): (Vec3, Vec3, f32)) -> Option<(Part, f32)> {
        Part::ALL
            .iter()
            .filter_map(|&part| capsule_ray(self.volume(r, part), (from, way)).map(|t| (part, t)))
            .filter(|(_, t)| *t >= 0.0 && *t <= length)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Where a ray from `o` along unit `d` first meets the capsule from `a` to
/// `b` of radius `r` (how far along), if it does.
fn capsule_ray((a, b, r): (Vec3, Vec3, f32), (o, d): (Vec3, Vec3)) -> Option<f32> {
    let ab = b - a;
    let len2 = ab.length_squared();
    // Inside means contact at zero. A ray up the cylinder can hit the
    // far cap from inside; that later intersection must not win.
    let along = ((o - a).dot(ab) / len2.max(1e-8)).clamp(0.0, 1.0);
    if (a + ab * along).distance_squared(o) <= r * r {
        return Some(0.0);
    }
    // The infinite cylinder first, then its caps (spheres).
    let mut best: Option<f32> = None;
    let mut keep = |t: f32| {
        if t >= 0.0 && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    if len2 > 1e-8 {
        let ao = o - a;
        let dd = ab.dot(d);
        let oo = ab.dot(ao);
        let qa = len2 - dd * dd;
        let qb = len2 * ao.dot(d) - oo * dd;
        let qc = len2 * ao.length_squared() - oo * oo - r * r * len2;
        let disc = qb * qb - qa * qc;
        if qa.abs() > 1e-8 && disc >= 0.0 {
            let t = (-qb - disc.sqrt()) / qa;
            let y = oo + t * dd;
            if y > 0.0 && y < len2 {
                keep(t);
            }
        }
    }
    for c in [a, b] {
        let oc = o - c;
        let qb = oc.dot(d);
        let qc = oc.length_squared() - r * r;
        let disc = qb * qb - qc;
        if disc >= 0.0 {
            keep(-qb - disc.sqrt());
        }
    }
    best
}

/// What the rig is posed from, standing: where it stands and which way its
/// hips face (rad), the way the chest turns (rad), how fast it goes (m/s)
/// and which way (a unit vector, zero standing still), its stride (rad),
/// how far the hips drop (crouching: m), the lean (m, to its right), each
/// foot's own way (rad: left, right) and how far it is lifted off the
/// ground besides the walk's (m: a foot stepping round on the spot), and
/// where each hand is put (none: hanging, swinging with the walk).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub at: Vec3,
    pub facing: f32,
    pub chest: f32,
    pub speed: f32,
    pub way: Vec3,
    pub stride: f32,
    pub drop: f32,
    /// Fraction of the transition from crouched to crawling.
    pub crawl: f32,
    pub lean: f32,
    pub feet: [f32; 2],
    pub lift: [f32; 2],
    pub left: Option<Vec3>,
    pub right: Option<Vec3>,
}

/// A step's length (m) at a walk, and how much longer for each m/s: the
/// stride goes half a turn for each step (`step_m`).
const STEP_M: f32 = 0.55;
const STEP_PER_MPS: f32 = 0.08;

/// How far a step takes a body going at `speed` (m/s).
pub fn step_m(speed: f32) -> f32 {
    STEP_M + STEP_PER_MPS * speed
}

/// The share of a foot's cycle it is on the ground at `speed` (m/s): more
/// than half at a creep (both feet down between steps), a third at a run
/// (both off the ground between steps).
fn stance_share(speed: f32) -> f32 {
    (0.58 - 0.06 * (speed - 1.3)).clamp(0.34, 0.58)
}

/// How far ahead of the hips a foot comes down and how far behind it
/// leaves (m), at speed `speed`: what it goes back under the body while it
/// is down is as far as the body goes on meanwhile, so it stays put.
fn reach(speed: f32) -> f32 {
    stance_share(speed) * step_m(speed) * smoothstep(0.0, 0.8, speed)
}

/// A foot at phase `phase` (rad) of its cycle at speed `speed`: how far
/// ahead of the hips it is along the way of the walk (m), and how high it
/// is lifted (m). Down for the stance's share of the cycle, going back at
/// the body's own speed (planted); then swung forward to come down ahead
/// again, lifted, leaving and landing as fast as it went back (no slide
/// at either end).
pub fn foot(r: &RigDef, speed: f32, phase: f32) -> (f32, f32) {
    let reach = reach(speed);
    if reach <= 0.0 {
        return (0.0, 0.0);
    }
    let share = stance_share(speed);
    let c = (phase / TAU).rem_euclid(1.0);
    if c < share {
        return (reach * (1.0 - 2.0 * c / share), 0.0);
    }
    // The swing: a cubic from behind to ahead whose slope at both ends is
    // the stance's.
    let u = (c - share) / (1.0 - share);
    let slope = -2.0 * reach / share * (1.0 - share);
    let (u2, u3) = (u * u, u * u * u);
    let x = (2.0 * u3 - 3.0 * u2 + 1.0) * -reach
        + (u3 - 2.0 * u2 + u) * slope
        + (-2.0 * u3 + 3.0 * u2) * reach
        + (u3 - u2) * slope;
    let lifted = r.lift_m * (speed / 1.5).min(1.0) * (PI * u).sin();
    (x, lifted)
}

/// How fast a foot turns round on the spot (rad/s), how far the hips may
/// turn from the chest before a foot steps round, and how fast the feet
/// turn with the body as it walks (rad/s).
const FOOT_TURN_RAD_S: f32 = 7.0;
const FREE_RAD: f32 = 0.6;
const WALK_TURN_RAD_S: f32 = 14.0;

/// The angle `a` turned toward `b` by at most `most` (rad).
pub(crate) fn toward(a: f32, b: f32, most: f32) -> f32 {
    a + angle_delta(a, b).clamp(-most, most)
}

/// The feet's ways (rad: left, right) after `dt` (s) of a body facing
/// `facing` (rad), and how high each is lifted (m). Walking, both turn with
/// the body. Standing, they stay put while the hips are turned off the
/// chest by less than `FREE_RAD`; past that, the foot further off steps
/// round toward the facing, lifted, then the other, until both are on it.
pub fn turn_feet(
    r: &RigDef,
    feet: [f32; 2],
    facing: f32,
    walking: bool,
    dt: f32,
) -> ([f32; 2], [f32; 2]) {
    let [l, rt] = feet;
    if walking {
        let most = WALK_TURN_RAD_S * dt;
        return (
            [toward(l, facing, most), toward(rt, facing, most)],
            [0.0; 2],
        );
    }
    let off = |a: f32| angle_delta(a, facing).abs();
    let apart = angle_delta(rt, l).abs();
    if off(l).max(off(rt)) <= FREE_RAD && apart < 0.05 {
        return (feet, [0.0; 2]);
    }
    // A step round under way goes on until both feet are on the facing.
    let k = usize::from(off(rt) > off(l));
    let mut out = feet;
    let mut lift = [0.0; 2];
    if let (Some(f), Some(h)) = (out.get_mut(k), lift.get_mut(k)) {
        let left = off(*f);
        *f = toward(*f, facing, FOOT_TURN_RAD_S * dt);
        *h = r.lift_m * 0.7 * (left / 0.25).min(1.0);
    }
    (out, lift)
}

/// The joint between two bones `(a, b)` long reaching from `root` toward
/// `target`, bent toward `hint`. Solved in scaled `f64` so extreme bone
/// sizes neither overflow nor underflow into NaN.
fn bend(root: Vec3, target: Vec3, (a, b): (f32, f32), hint: Vec3) -> Vec3 {
    let (a64, b64) = (f64::from(a), f64::from(b));
    if !(a64.is_finite() && b64.is_finite() && a64 > 0.0 && b64 > 0.0) {
        return root;
    }
    let to = target - root;
    let max_d = (a64 + b64) * 0.999;
    let d64 = f64::from(to.length()).max(0.02_f64.min(max_d)).min(max_d);
    let u = to.normalize_or(Vec3::NEG_Z);
    let scale = a64.max(b64).max(d64);
    let (sa, sb, sd) = (a64 / scale, b64 / scale, d64 / scale);
    let cos = if sa > 0.0 && sd > 0.0 {
        ((sa * sa + sd * sd - sb * sb) / (2.0 * sa * sd)).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let cos = if cos.is_finite() { cos as f32 } else { 1.0 };
    let n = (hint - u * hint.dot(u)).normalize_or(u.any_orthonormal_vector());
    root + u * (cos * a) + n * ((1.0 - cos * cos).max(0.0).sqrt() * a)
}

/// A frame at `at` whose +z is `z` (a unit vector), its +x as near
/// `forward` as it can be.
fn framed(at: Vec3, z: Vec3, forward: Vec3) -> Affine3A {
    let x = (forward - z * forward.dot(z)).normalize_or(z.any_orthonormal_vector());
    let y = z.cross(x);
    Affine3A::from_mat3_translation(Mat3::from_cols(x, y, z), at)
}

/// A limb's part from its near joint `near` to its far one `far`.
fn limb(near: Vec3, far: Vec3, forward: Vec3) -> Affine3A {
    framed(
        (near + far) * 0.5,
        (near - far).normalize_or(Vec3::Z),
        forward,
    )
}

/// A capsule's whole length (m), joint to joint.
fn long(c: Capsule) -> f32 {
    c.length_m + 2.0 * c.radius_m
}

/// The lean as a turn of the upper body about the hips, the way the chest
/// faces.
fn leaned(r: &RigDef, s: &Stand) -> Quat {
    let torso_m = (r.shoulder_m - r.hip_m).max(0.1);
    let angle = (s.lean / torso_m).clamp(-0.9, 0.9).asin();
    Quat::from_axis_angle(Quat::from_rotation_z(s.chest) * Vec3::X, angle)
}

/// The ankle's height over the ground standing (m).
fn ankle_m(r: &RigDef) -> f32 {
    r.foot.radius_m + 0.02
}

// Keep the shoulders over the aim and collision origin as the torso tips.
fn trail(r: &RigDef, s: &Stand) -> Vec3 {
    Quat::from_rotation_z(s.chest) * Vec3::X * (r.shoulder_m - r.hip_m) * (1.25 * s.crawl).sin()
}

/// Each foot's ground point and its ankle as `s` says (left, right), and
/// each leg's way (rad).
fn feet(r: &RigDef, s: &Stand) -> [(Vec3, Vec3, f32); 2] {
    let side = |k: usize, sign: f32, offset: f32| {
        let yaw = s.feet.get(k).copied().unwrap_or(s.facing);
        let lift = s.lift.get(k).copied().unwrap_or(0.0);
        let (ahead, lifted) = foot(r, s.speed, s.stride + offset);
        let ground = s.at - trail(r, s)
            - Quat::from_rotation_z(s.chest) * Vec3::X * (0.65 * s.crawl)
            + s.way * ahead
            + Quat::from_rotation_z(yaw) * Vec3::new(0.0, sign * r.hip_lateral_m, 0.0);
        (ground, ground + Vec3::Z * (ankle_m(r) + lifted + lift), yaw)
    };
    [side(0, 1.0, 0.0), side(1, -1.0, PI)]
}

/// The hips' middle standing as `s` says: dropped for the stance, and no
/// higher than both legs reach to their ankles (lowest as the feet are
/// furthest apart).
pub fn hips(r: &RigDef, s: &Stand) -> Vec3 {
    let leg = long(r.thigh) + long(r.shin);
    let origin = s.at - trail(r, s);
    let mut z = s.at.z + r.hip_m - s.drop;
    for (_, ankle, _) in feet(r, s) {
        let flat = (ankle - origin).truncate().length_squared() - r.hip_lateral_m * r.hip_lateral_m;
        z = z.min(ankle.z + (leg * leg - flat.max(0.0)).max(0.0).sqrt());
    }
    origin.truncate().extend(z)
}

/// The shoulders' middle and the shoulder joints (left, right) standing as
/// `s` says, and the chest's turn.
pub fn shoulders(r: &RigDef, s: &Stand) -> (Vec3, [Vec3; 2], Quat) {
    let chest = leaned(r, s) * Quat::from_rotation_z(s.chest) * Quat::from_rotation_y(1.25 * s.crawl);
    let middle = hips(r, s) + chest * Vec3::Z * (r.shoulder_m - r.hip_m);
    let side = |k: f32| middle + chest * Vec3::new(0.0, k * r.shoulder_lateral_m, 0.0);
    (middle, [side(1.0), side(-1.0)], chest)
}

/// The eyes standing as `s` says.
pub fn eyes(r: &RigDef, s: &Stand) -> Vec3 {
    let (middle, _, chest) = shoulders(r, s);
    middle + chest * Vec3::Z * (r.head_m + r.eyes_m)
}

/// A leg from its hip joint `root` to `ankle`, the knee bent the way its
/// foot points (`toes`) or as `knee` says: its thigh, shin and foot.
fn leg(r: &RigDef, root: Vec3, ankle: Vec3, (toes, knee): (Vec3, Vec3)) -> [Affine3A; 3] {
    let (thigh, shin) = (long(r.thigh), long(r.shin));
    let knee = bend(root, ankle, (thigh, shin), knee);
    let ankle = knee + (ankle - knee).normalize_or(Vec3::NEG_Z) * shin;
    let toe = long(r.foot) * 0.5 - r.foot.radius_m;
    let foot_at = ankle + toes * toe + Vec3::Z * (r.foot.radius_m - ankle_m(r));
    [
        limb(root, knee, toes),
        limb(knee, ankle, toes),
        framed(foot_at, Vec3::Z, toes),
    ]
}

/// `rig`, posed as `s` says, its right leg kicking: its ankle at `ankle`,
/// the knee up and forward, the toes the way the chest faces.
pub fn kick_leg(r: &RigDef, s: &Stand, rig: &mut Rig, ankle: Vec3) {
    let face = Quat::from_rotation_z(s.facing);
    let toes = Quat::from_rotation_z(s.chest) * Vec3::X;
    let root = hips(r, s) + face * Vec3::new(0.0, -r.hip_lateral_m, 0.0);
    let parts = [Part::ThighR, Part::ShinR, Part::FootR];
    let frames = leg(r, root, ankle, (toes, toes + Vec3::Z * 0.5));
    for (part, frame) in parts.into_iter().zip(frames) {
        rig.put(part, frame);
    }
}

/// Every part's frame standing as `s` says.
pub fn pose(r: &RigDef, s: &Stand) -> Rig {
    let face = Quat::from_rotation_z(s.facing);
    let forward = face * Vec3::X;
    let lean = leaned(r, s);
    let hip = hips(r, s);
    let (top, [shoulder_l, shoulder_r], chest) = shoulders(r, s);
    let waist = hip + chest * Vec3::Z * r.waist_m;
    let mut rig = Rig::default();
    let mut put = |part: Part, frame: Affine3A| rig.put(part, frame);
    let chest_x = chest * Vec3::X;
    put(
        Part::Pelvis,
        framed((hip + waist) * 0.5, lean * Vec3::Z, forward),
    );
    put(
        Part::Torso,
        framed((waist + top) * 0.5, chest * Vec3::Z, chest_x),
    );
    put(
        Part::Head,
        framed(top + chest * Vec3::Z * r.head_m, lean * Vec3::Z, chest_x),
    );
    let (upper, fore) = (long(r.upper_arm), long(r.forearm) + r.hand.radius_m);
    let [left_foot, right_foot] = feet(r, s);
    let sides = [
        (
            1.0,
            shoulder_l,
            s.left,
            left_foot,
            right_foot,
            [Part::ThighL, Part::ShinL, Part::FootL],
        ),
        (
            -1.0,
            shoulder_r,
            s.right,
            right_foot,
            left_foot,
            [Part::ThighR, Part::ShinR, Part::FootR],
        ),
    ];
    for (k, shoulder, hand, (_, ankle, yaw), (other, ..), [p_thigh, p_shin, p_foot]) in sides {
        let toes = Quat::from_rotation_z(yaw) * Vec3::X;
        let root = hip + face * Vec3::new(0.0, k * r.hip_lateral_m, 0.0);
        let knee = toes.lerp(face * Vec3::Y * k, s.crawl);
        let [t, sh, f] = leg(r, root, ankle, (toes, knee));
        put(p_thigh, t);
        put(p_shin, sh);
        put(p_foot, f);
        // An arm: its hand where it is put, or hanging and swinging with
        // the other leg (forward as that foot is ahead).
        let swing = (other - s.at).dot(s.way) * 0.5;
        let hand = hand.unwrap_or_else(|| {
            let hang = forward * swing + Vec3::NEG_Z * (upper + fore) * 0.95;
            let reach = forward * (0.32 + 0.1 * k * s.stride.sin()) - Vec3::Z * 0.25;
            shoulder + hang.lerp(reach, s.crawl)
        });
        let out_down = chest * Vec3::new(-0.2, 0.4 * k, -1.0);
        let elbow = bend(shoulder, hand, (upper, fore), out_down);
        let wrist = elbow + (hand - elbow).normalize_or(Vec3::NEG_Z) * long(r.forearm);
        let (p_upper, p_fore, p_hand) = if k > 0.0 {
            (Part::UpperArmL, Part::ForearmL, Part::HandL)
        } else {
            (Part::UpperArmR, Part::ForearmR, Part::HandR)
        };
        put(p_upper, limb(shoulder, elbow, forward));
        put(p_fore, limb(elbow, wrist, forward));
        let hand_at = wrist + (wrist - elbow).normalize_or(Vec3::NEG_Z) * r.hand.radius_m;
        put(p_hand, limb(wrist, hand_at * 2.0 - wrist, forward));
    }
    rig
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bend_stays_finite_for_tiny_huge_and_sub_2cm_limbs() {
        for (a, b) in [
            (0.005, 0.005),
            (1e-30, 1e-30),
            (1e20, 1e20),
            (0.45, 0.45),
            (0.0, 0.45),
        ] {
            let joint = bend(Vec3::ZERO, Vec3::new(0.1, 0.0, -0.5), (a, b), Vec3::X);
            assert!(
                joint.is_finite(),
                "non-finite joint for ({a}, {b}): {joint:?}"
            );
        }
    }
}
