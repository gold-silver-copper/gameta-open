//! One fitted figure for play, the fitting room and the route ghost.
//! The eye is an input, never moved or delayed by a pose.

mod grip;
mod motion;
mod wardrobe;

use super::draw::{Item, Look, Pen, Vis, lin, two_bone};
use super::gear;
use super::tailor::{Cloth, Ring};
use crate::api::{Avatar, Body, Gear, Mat};
use crate::space::Space;
use glam::{Mat3, Mat4, Quat, Vec3};
pub use motion::Gait;
use std::f32::consts::{FRAC_PI_2, PI};
use wardrobe::{Foot, Suit};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    First,
    Third,
    Ghost,
}

pub struct Pose<'a> {
    pub terrain: Option<&'a Space>,
    pub gait: Gait,
    /// The eye, its yaw and pitch, when the figure is seen from inside.
    pub cam: Option<(Vec3, f32, f32)>,
    /// 0 on the ground, 1 in the air.
    pub air: f32,
    pub time: f32,
    pub mode: Mode,
}

/// The avatar's height (m), for one that was never set too.
pub fn stature(av: &Avatar) -> f32 {
    if av.height > 1.0 {
        av.height.clamp(1.4, 2.2)
    } else {
        1.78
    }
}

/// A material clothes can be made of.
fn cloth(m: Mat) -> Mat {
    match m {
        Mat::Leather | Mat::Rubber | Mat::Plastic | Mat::Carpet | Mat::Metal => m,
        _ => Mat::Fabric,
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What is worn on the head: hat, mask, glasses, headset.
fn dress(p: &mut Pen, av: &Avatar, r: f32) {
    let id = Quat::IDENTITY;
    let u = |x: f32, y: f32, z: f32| v(x, y, z) * r;
    let trim = Look::new(cloth(av.textile), av.trim);
    let dark = Look::new(Mat::Plastic, 0x1b1c20);
    match av.hat % 5 {
        1 => {
            p.ball(u(0.0, 0.42, 0.12), u(1.02, 0.86, 1.09), id, trim);
            p.ring(u(0.0, 0.26, 0.12), Vec3::Y, r, 0.24 * r, trim);
        }
        2 => {
            p.ball(u(0.0, 0.45, 0.1), u(1.0, 0.7, 1.07), id, trim);
            p.cube(
                u(0.0, 0.32, -1.15),
                u(0.6, 0.04, 0.42),
                Quat::from_rotation_x(0.12),
                trim,
            );
        }
        3 => {
            let shell = Look::new(Mat::Plastic, av.trim);
            p.ball(u(0.0, 0.36, 0.1), u(1.12, 0.96, 1.19), id, shell);
            p.cube(u(0.0, 1.28, 0.1), u(0.1, 0.06, 0.8), id, shell);
        }
        4 => {
            p.rod(u(0.0, 0.56, 0.1), u(0.0, 0.62, 0.1), 1.7 * r, trim);
            p.rod(u(0.0, 0.6, 0.1), u(0.0, 1.25, 0.1), 0.86 * r, trim);
        }
        _ => {}
    }
    if av.mask {
        p.ball(
            u(0.0, -0.62, -0.22),
            u(0.86, 0.5, 0.86),
            id,
            trim.toward(Vec3::ZERO, 0.4),
        );
    }
    if av.glasses {
        let wire = Look::new(Mat::Metal, 0x2a2c30);
        for side in [-1.0f32, 1.0] {
            p.ring(
                u(side * 0.36, 0.0, -1.02),
                Vec3::Z,
                0.24 * r,
                0.04 * r,
                wire,
            );
            p.rod(
                u(side * 0.6, 0.02, -1.0),
                u(side * 0.95, 0.05, 0.05),
                0.02 * r,
                wire,
            );
        }
        p.cube(u(0.0, 0.03, -1.03), u(0.12, 0.02, 0.02), id, wire);
    }
    if av.headset {
        let arc = |i: i32| {
            let (s, c) = (i as f32 / 6.0 * PI).sin_cos();
            u(c * 1.02, 0.08 + s * 1.14, 0.1)
        };
        for i in 0..6 {
            p.rod(arc(i), arc(i + 1), 0.07 * r, dark);
        }
        for side in [-1.0f32, 1.0] {
            p.rod(
                u(side * 0.95, -0.08, 0.1),
                u(side * 1.16, -0.08, 0.1),
                0.3 * r,
                dark,
            );
        }
        p.rod(u(-1.0, -0.2, 0.0), u(-0.5, -0.62, -0.86), 0.03 * r, dark);
        p.ball(u(-0.5, -0.62, -0.86), Vec3::splat(0.07 * r), id, dark);
    }
}

// Render-only finishes, following the room materials in scene.wgsl.
fn finish(mat: u8, color: u32) -> Look {
    Look {
        mat,
        ..Look::new(Mat::Fabric, color)
    }
}

pub fn draw(
    mesh: &mut Cloth,
    out: &mut Vec<Item>,
    av: &Avatar,
    kit: &Gear,
    body: &Body,
    pose: &Pose<'_>,
) {
    let (vis, head_vis, flag) = match pose.mode {
        Mode::First => (Vis::Both, Vis::Shade, 1.0),
        Mode::Third => (Vis::Both, Vis::Both, 1.0),
        Mode::Ghost => (Vis::Main, Vis::Main, 2.0),
    };
    let mut p = Pen {
        out,
        base: Mat4::IDENTITY,
        vis,
        flag,
    };
    mesh.show(vis);
    let h = stature(av);
    let g = pose.gait;
    let ground = body.feet;
    let vel = body.vel * v(1.0, 0.0, 1.0);
    let yaw = Quat::from_rotation_y(-body.yaw);
    let ski_dir = vel.normalize_or(yaw * Vec3::NEG_Z);
    let ski_rot = Quat::from_rotation_y(-ski_dir.x.atan2(-ski_dir.z));
    let rot = yaw.slerp(ski_rot, g.ski * (vel.length() / 1.6).min(1.0));
    let (right, fwd) = (rot * Vec3::X, rot * Vec3::NEG_Z);
    let first = pose.mode == Mode::First;
    let eye = pose.cam.map_or_else(
        || {
            let height = if body.height > 0.0 { body.height } else { h };
            ground + Vec3::Y * (height - h * 0.069)
        },
        |(eye, ..)| eye,
    );
    let crouch = ((h - body.height) / (0.27 * h)).clamp(0.0, 1.0);
    let crouch = if body.height > 0.0 { crouch } else { 0.0 };
    let run = (vel.length() / 6.0).min(1.0) * g.walk;
    let absorb = g.absorb(0.075) * (1.0 - 0.52 * crouch);
    let lean = 0.18 * absorb + 0.46 * crouch + 0.15 * run + 0.32 * g.ski - 0.72 * g.slide;
    let bend = lean * (1.0 - g.prone) + 1.32 * g.prone + 0.25 * g.climb;
    let spine = rot * Quat::from_rotation_z(-g.ski * g.bank * 0.32) * Quat::from_rotation_x(-bend);
    let up = spine * Vec3::Y;
    let build = av.build.clamp(0.0, 1.0);
    let leg = h * (0.475 + 0.048 * av.legs.clamp(0.0, 1.0));
    let torso = h * 0.831 - leg;
    let hip = h * (0.046 + 0.008 * build);
    let air = pose.air * (1.0 - g.prone);
    let lift = h * 0.0025 * (pose.time * 1.85).sin();
    let back = if first { 0.113 + 0.022 * build } else { 0.012 };
    // Move the shoulder girdle with the torso, never the camera. Fold into
    // the edge as it passes the chest, keeping upper/lower arm lengths fixed.
    let pull = g
        .grip
        .map_or(Vec3::ZERO, |edge| edge.lean(ground, h, g.climb));
    let neck = eye - Vec3::Y * ((0.10 + 0.034 * absorb) * h - lift) - fwd * (back * h) + pull;
    let mut pelvis = neck - up * torso;
    // Let the hips carry the lean, not the planted feet. On a tuck fold at
    // the waist and bring the pelvis back over the bindings.
    let duck = 0.045 * absorb + back * 0.58 + 0.133 * crouch * (1.0 - g.slide) - g.slide * 0.12;
    let retreat = duck * (1.0 - g.prone) + (back + 0.31) * g.prone;
    let seat = ground - fwd * h * retreat + right * (g.phase.sin() * g.walk * h * 0.012);
    pelvis.x = seat.x;
    pelvis.z = seat.z;
    pelvis.y = pelvis
        .y
        .min(ground.y + leg - h * (0.04 * g.ski + 0.008 * run));
    pelvis.y -= absorb * h * 0.082;
    pelvis.y += (ground.y + 0.105 * h - pelvis.y) * g.prone;
    let bones = leg - h * 0.035;
    let feet = [-1.0, 1.0].map(|side| {
        let aligned = Body {
            yaw: fwd.x.atan2(-fwd.z),
            ..*body
        };
        let (sole, lift, planted_rot) = g.foot(&aligned, h, side, hip);
        let (floor, normal) = motion::contact(pose.terrain, sole);
        let slope = Quat::from_rotation_arc(Vec3::Y, normal);
        let turn = planted_rot * Quat::from_rotation_y(-side * 0.09 * (1.0 - g.ski));
        let pitch = -lift * 2.2 - air * 0.56 * (1.0 - g.ski) - g.prone * 1.18;
        let q = (slope.slerp(Quat::IDENTITY, air) * turn) * Quat::from_rotation_x(pitch);
        let toe = (-pitch).sin().max(0.0);
        let clearance =
            h * (0.05 * pitch.cos() + 0.115 * Suit::sole_scale(av) * toe + 0.023 * g.ski);
        let planted = floor + normal * clearance + Vec3::Y * lift;
        let tucked = ground
            + right * (side * hip * 1.4)
            + h * (Vec3::Y * (0.16 + side * 0.038) - fwd * (0.06 + side * 0.08));
        let high = ground
            + right * (side * hip * 1.45)
            + fwd * (h * 0.085)
            + Vec3::Y * h * (0.25 + side * 0.11);
        let goal = planted.lerp(tucked, air).lerp(high, g.climb);
        // The lower support limits hip height, so a straightened leg still
        // lands on the lower tread. Don't drag the upper body off a ledge.
        let root = pelvis + right * side * hip;
        let flat = (root - goal) * v(1.0, 0.0, 1.0);
        let rise = (bones.powi(2) * 0.994 - flat.length_squared())
            .max(0.0)
            .sqrt();
        let lower = (pelvis.y - goal.y - rise).clamp(0.0, h * 0.12);
        pelvis.y -= lower * (1.0 - air) * (1.0 - g.climb);
        Foot { goal, q, side }
    });
    pelvis.y = pelvis.y.max(ground.y + h * 0.095);
    let suit = Suit {
        av,
        h,
        build,
        rot,
        spine,
        pelvis,
        neck,
        hip,
        gait: g,
    };
    let knees = feet.map(|foot| {
        let root = pelvis + right * (hip * foot.side);
        let pole = fwd * (1.0 - g.prone)
            + right * (foot.side * (0.09 + 0.46 * crouch + 0.55 * g.prone))
            + Vec3::Y * (0.25 - 0.45 * g.prone);
        let (knee, ankle) = two_bone(root, foot.goal, bones * 0.51, bones * 0.49, pole);
        suit.leg(mesh, &mut p, foot, knee, ankle);
        knee
    });
    suit.trunk(mesh, &mut p, knees);
    arms(mesh, &mut p, &suit, kit, body, pose);

    p.vis = head_vis;
    mesh.show(head_vis);
    let (look, nod) = pose.cam.map_or((rot, 0.0), |(_, yaw, pitch)| {
        (rot.slerp(Quat::from_rotation_y(-yaw), 0.68), pitch * 0.56)
    });
    let q = look * Quat::from_rotation_x(nod);
    // The visible head (or its shadow) dips with the shoulders. The eye
    // used by the camera and for aiming remains the simulation's input.
    let head = eye - q * Vec3::NEG_Z * h * 0.044 + pull * 0.78 - Vec3::Y * h * 0.026 * absorb;
    let chin = head - q * Vec3::Y * h * 0.036;
    let skin = finish(18, av.skin);
    mesh.loft(
        &[
            Ring::new(neck - up * h * 0.025, spine, h * 0.035, h * 0.033),
            Ring::new(
                neck.lerp(chin, 0.42),
                spine.slerp(q, 0.5),
                h * 0.027,
                h * 0.029,
            ),
            Ring::new(chin, q, h * 0.028, h * 0.03),
        ],
        16,
        skin,
    );
    p.base = Mat4::from_rotation_translation(q, head);
    face(mesh, &mut p, av, h * 0.052, q);
    dress(&mut p, av, h * 0.052);
}

fn arms(mesh: &mut Cloth, p: &mut Pen, suit: &Suit<'_>, kit: &Gear, body: &Body, pose: &Pose<'_>) {
    let Suit {
        h,
        rot,
        neck,
        spine,
        gait: g,
        ..
    } = *suit;
    let right = rot * Vec3::X;
    let fwd = rot * Vec3::NEG_Z;
    // Scapulae roll forward a fixed fraction of shoulder depth in play.
    // They never follow a distant prop or change the length of either bone.
    let roll = if pose.cam.is_some() { h * 0.035 } else { 0.0 };
    let socket = |side: f32| neck + spine * v(side * suit.shoulder(), -0.043 * h, -roll);
    let arm = h * 0.341;
    let hang = |side: f32| {
        socket(side)
            + h * (right * (0.034 * side) - Vec3::Y * 0.322
                + fwd * (0.033 + 0.08 * g.phase.sin() * g.walk * side))
    };
    let grip = v(0.034, -0.014, 0.071);
    // With the palm diagonal across the underside, its centre (not the
    // wrist) meets the support. Fit the shared frame to BOTH reachable
    // spheres; at steep pitches or free look the supporting hand drops.
    let support = gear::SADDLE + v(-0.058, -0.018, 0.057);
    let dip = g.absorb(0.105);
    let (q, anchor, release) = match pose.cam {
        Some((eye, yaw, pitch)) => {
            let kick = body.kick.clamp(0.0, 1.0);
            let q = Quat::from_rotation_y(-yaw)
                * Quat::from_rotation_x(pitch + 0.1 * kick - 0.085 * dip);
            let down = super::smooth(0.52, 1.52, -pitch);
            let focus = body.focus.clamp(0.0, 1.0);
            // At steep pitch, a camera-local negative Y would put the device
            // *behind* the eye. Roll the elbows out and carry alongside instead.
            let rest = v(0.149, -0.216, -0.367).lerp(v(0.0, -0.15, -0.36), focus);
            let side = v(0.242 - focus * 0.11, 0.015, -0.485);
            let bob = v(g.phase.cos(), (g.phase * 2.0).sin(), 0.0) * g.walk * 0.006;
            let breath = Vec3::Y * ((pose.time * 1.4).sin() * 0.003 - 0.02 * pose.air);
            let settle = v(0.018, -0.065, 0.015) * dip;
            let goal = eye
                + q * (rest.lerp(side, down) + bob + breath + settle + v(0.0, 0.012, 0.06) * kick);
            let left = socket(-1.0) - q * support;
            let right = socket(1.0) - q * grip;
            let radius = arm * 0.988;
            let primary = right + (goal - right).clamp_length_max(radius);
            let release = down.max(super::smooth(0.14, 0.24, primary.distance(left) - radius));
            let shared = left + (primary - left).clamp_length_max(radius);
            let fit = shared.lerp(primary, release);
            (q, right + (fit - right).clamp_length_max(radius), release)
        }
        None => {
            let q = rot * Quat::from_rotation_x(-0.45 - 0.34 * dip);
            (q, hang(1.0) - q * grip, 1.0)
        }
    };
    // Park the device beside the right hip before transferring the second
    // hand to the ledge. The reverse motion picks it up after the push.
    let stow = super::smooth(0.0, 0.48, g.climb);
    let parked = suit.pelvis + rot * v(0.17, 0.135, 0.012) * h;
    let anchor = anchor.lerp(parked, stow);
    let q = q.slerp(rot * Quat::from_rotation_x(-1.46), stow);
    let release = release.max(stow);
    p.base = Mat4::from_rotation_translation(q, anchor);
    gear::draw(p, kit, pose.time, body.kick);
    p.base = Mat4::IDENTITY;
    for side in [-1.0, 1.0] {
        let shoulder = socket(side);
        let (mut goal, mut hand_q, mut curl) = if side > 0.0 {
            let palm = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::NEG_Z, Vec3::X));
            (anchor + q * grip, q * palm, 1.25)
        } else {
            let palm = q
                * Quat::from_rotation_y(0.77)
                * Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y));
            let under = anchor + q * support;
            let free = rot * Quat::from_rotation_z(PI) * Quat::from_rotation_y(FRAC_PI_2);
            let brace = shoulder + h * (fwd * 0.27 - right * 0.041 - Vec3::Y * 0.1);
            let action = g.prone;
            let rest = under.lerp(hang(side), release).lerp(brace, action);
            let dir = (g.target - shoulder).normalize_or(fwd);
            let reach = shoulder + (g.target - dir * 0.085 - shoulder).clamp_length_max(arm * 0.99);
            let goal = rest.lerp(reach, g.reach);
            let point = Quat::from_rotation_arc(Vec3::Y, (goal - shoulder).normalize_or(fwd));
            let hand_q = palm.slerp(free, release).slerp(point, action.max(g.reach));
            (goal, hand_q, 1.25 - 0.96 * release.max(action).max(g.reach))
        };
        if let Some((wrist, palm, weight)) =
            g.grip.and_then(|edge| edge.plant(body, h, g.climb, side))
        {
            // Clear the corner on approach and release. At full weight the
            // wrist target is fixed in the world, not parented to the eye.
            let arc = weight * (1.0 - weight) * h;
            goal = goal.lerp(wrist, weight) + (Vec3::Y * 0.21 + right * side * 0.09) * arc;
            hand_q = hand_q.slerp(palm, weight);
            curl += (0.09 - curl) * weight;
        }
        let pole = right * (side * 0.74) - Vec3::Y * 0.61 - fwd * 0.26;
        let (elbow, wrist) = two_bone(shoulder, goal, arm * 0.53, arm * 0.47, pole);
        suit.sleeve(mesh, shoulder, elbow, wrist);
        suit.hand(mesh, wrist, hand_q, curl);
    }
}

/// Cross sections from chin to crown. The nose, orbital recess and cheek
/// planes are offsets on the same surface, not separate face components.
fn face(mesh: &mut Cloth, p: &mut Pen, av: &Avatar, r: f32, q: Quat) {
    let (jaw, cheek, brow, nose) = match av.face % 6 {
        0 => (0.72, 0.90, 1.0, 1.0),
        1 => (0.84, 0.95, 1.3, 1.15),
        2 => (0.62, 0.86, 0.8, 0.85),
        3 => (0.78, 0.99, 1.1, 1.3),
        4 => (0.68, 0.92, 1.2, 0.95),
        _ => (0.88, 0.98, 0.9, 1.1),
    };
    let u = |x, y, z| v(x, y, z) * r;
    let base = p.base;
    let row =
        |y, z, w: f32, d: f32| Ring::new(base.transform_point3(u(0.0, y, z)), q, w * r, d * r);
    let skin = finish(18, av.skin);
    let hair = finish(19, av.hair);
    let front = q * Vec3::NEG_Z * r;
    mesh.cut(
        &[
            row(-1.23, -0.54, 0.02, 0.02),
            row(-1.18, -0.51, jaw * 0.47, 0.38),
            row(-1.04, -0.30, jaw * 0.81, 0.64),
            row(-0.84, -0.14, jaw, 0.81),
            row(-0.69, -0.10, jaw * 0.56 + 0.36, 0.90),
            row(-0.52, -0.06, cheek * 0.90, 0.93),
            row(-0.42, -0.03, cheek * 0.95, 0.94),
            row(-0.33, 0.00, cheek, 0.98),
            row(-0.20, 0.05, cheek, 1.03),
            row(-0.06, 0.08, 0.90, 1.00),
            row(0.05, 0.09, 0.90, 1.01),
            row(0.17, 0.09, 0.91, 1.08),
            row(0.37, 0.10, 0.91, 1.05),
            row(0.66, 0.11, 0.86, 0.98),
            row(0.95, 0.12, 0.70, 0.79),
            row(1.13, 0.12, 0.40, 0.45),
            row(1.20, 0.12, 0.01, 0.01),
        ],
        48,
        skin,
        |row, index, s, c| {
            let bridge = match index {
                6 => 0.18,
                7 => 0.30,
                8 => 0.22,
                9 => 0.16,
                10 => 0.11,
                _ => 0.0,
            };
            let ridge = (1.0 - s.abs() * 4.8).max(0.0) * bridge * nose;
            let plane = if (2..=12).contains(&index) {
                s * s * 0.24
            } else {
                0.0
            };
            row.at(s, c) + front * ((ridge + plane) * c.max(0.0))
        },
    );
    // Tailor each hairline to the forehead and tuck it under headwear.
    let cut = av.cut % 6;
    if cut > 0 {
        let thick = if av.hat > 0 { 0.0 } else { 1.0 };
        let fringe = if cut == 2 { 0.34 * thick } else { 0.0 };
        let bob = if cut == 3 { 0.58 } else { 0.0 };
        mesh.cut(
            &[
                row(0.10, 0.12, 0.945, 1.15),
                row(0.52, 0.12, 0.94, 1.10),
                row(0.82, 0.14, 0.84, 0.93),
                row(1.08, 0.14, 0.61, 0.72),
                row(1.23, 0.14, 0.32, 0.38),
                row(1.28, 0.14, 0.01, 0.01),
            ],
            32,
            hair,
            |row, j, s, c| {
                let edge = match j {
                    0 => 1.0,
                    1 => 0.41,
                    _ => 0.0,
                };
                let sweep = c * 0.45 - bob * (1.0 - c) - fringe * (s + 0.85) * c.max(0.0);
                let crest = if cut == 4 {
                    (1.0 - s.abs() * 3.4).max(0.0) * 0.34 * thick
                } else {
                    0.0
                };
                row.at(s, c) + q * Vec3::Y * r * (edge * sweep + crest * (1.0 - edge))
            },
        );
        if cut == 5 && av.hat == 0 {
            p.ball(
                u(0.0, 1.23, 0.46),
                u(0.35, 0.34, 0.37),
                Quat::IDENTITY,
                hair,
            );
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * 0.355;
        let turn = Quat::from_rotation_y(-side * 0.24);
        let eye = u(x, 0.0, -0.886);
        p.ball(
            eye,
            u(0.165, 0.066, 0.036),
            turn,
            Look::new(Mat::Plastic, 0xe5d8c7),
        );
        p.ball(
            eye + turn * u(0.0, 0.0, -0.028),
            u(0.066, 0.064, 0.023),
            turn,
            Look::new(Mat::Plastic, av.eyes),
        );
        p.ball(
            eye + turn * u(0.0, 0.0, -0.044),
            u(0.03, 0.037, 0.014),
            turn,
            Look::new(Mat::Plastic, 0x171318),
        );
        p.ball(
            eye + turn * u(0.0, 0.073, 0.0),
            u(0.18, 0.036, 0.044),
            turn,
            skin.toward(Vec3::ZERO, 0.25),
        );
        p.ball(
            u(x, 0.19, -0.94),
            u(0.209, 0.043 * brow, 0.038),
            turn * Quat::from_rotation_z(side * 0.12),
            hair,
        );
        p.ball(
            u(side * 0.894, -0.10, 0.04),
            u(0.126, 0.239, 0.16),
            turn,
            skin,
        );
    }
    if av.scar {
        p.rod(
            u(-0.59, -0.09, -0.77),
            u(-0.35, -0.43, -0.976),
            0.023 * r,
            skin.toward(lin(0xb86b62), 0.65),
        );
    }
    if !av.mask {
        let lips = skin.toward(lin(0x7b3433), 0.55);
        p.ball(
            u(0.0, -0.699, -0.974),
            u(0.249, 0.051, 0.046),
            Quat::IDENTITY,
            lips,
        );
        let beard = av.beard % 6;
        if matches!(beard, 1..=3 | 5) {
            let stubble = if beard == 1 {
                hair.toward(lin(av.skin), 0.56)
            } else {
                hair
            };
            let width = if beard == 2 { 0.27 } else { jaw * 1.04 };
            let extra = if beard == 3 { 0.22 } else { 0.0 };
            mesh.loft(
                &[
                    row(-1.26 - extra, -0.54, 0.02, 0.04),
                    row(-1.18 - extra, -0.51, width * 0.58, 0.44),
                    row(-1.04, -0.30, width * 0.86, 0.71),
                    row(-0.814, -0.14, width, 0.85),
                ],
                24,
                stubble,
            );
        }
        if beard >= 3 {
            p.ball(
                u(0.0, -0.574, -0.975),
                u(0.323, 0.073, 0.057),
                Quat::IDENTITY,
                hair,
            );
        }
    }
}

#[cfg(test)]
#[test]
fn layers_fit_at_both_ends_of_the_build_range() {
    let mut av = crate::tests::arena().w.avatar;
    av.outfit.shorts = true;
    av.outfit.shoes = true;
    av.outfit.belt = crate::api::Belt::Utility;
    let gear = Gear::default();
    for &base in crate::items::BASES {
        av.outfit.base = base;
        for (height, build, jacket) in [(1.5, 0.0, 0), (2.1, 1.0, 2)] {
            (av.height, av.build, av.jacket, av.legs) = (height, build, jacket, 1.0 - build);
            let body = Body {
                height,
                ground: true,
                ..Body::default()
            };
            for mode in [Mode::First, Mode::Third, Mode::Ghost] {
                let pose = Pose {
                    mode,
                    time: 0.0,
                    air: 0.0,
                    terrain: None,
                    gait: Gait::default(),
                    cam: (mode == Mode::First).then_some((Vec3::Y * (height - 0.115), 0.0, -1.5)),
                };
                let mut mesh = Cloth::default();
                draw(&mut mesh, &mut Vec::new(), &av, &gear, &body, &pose);
                for vertex in mesh.vertices {
                    assert!(Vec3::from_array(vertex.pos).is_finite());
                    assert!(Vec3::from_array(vertex.normal).is_normalized());
                }
            }
        }
    }
}
