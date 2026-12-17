//! The robot opponents: three machines (a two-legged strider, a hovering
//! sentinel, a four-legged brute), each posed from the simulation's bot:
//! legs that stride with its phase, an emitter that brightens as it
//! charges, a flash when it is hit, more chipped paint as it is worn down,
//! and a collapse when it is out.

use super::draw::{Item, Look, Pen, Vis};
use crate::api::{Bot, Mat};
use crate::arcade::rig::{Chain, Rig};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What a bot is painted and lit with this frame.
struct Paint {
    hull: Look,
    dark: Look,
    steel: Look,
    /// Its sensor and emitter, by how alive and how charged it is.
    eye: Look,
    emitter: Look,
}

pub fn draw(out: &mut Vec<Item>, bot: &Bot, index: usize, time: f32) {
    let time = time + index as f32 * 1.7 - bot.down;
    let animated;
    let frame = match &bot.rig {
        Some(rig) => rig,
        None => {
            animated = Rig::animated(bot, index, time);
            &animated
        }
    };
    let fade = if bot.hp <= 0.0 {
        (bot.down * 4.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hp = bot.hp.clamp(0.0, 1.0);
    let flash = bot.flash.clamp(0.0, 1.0);
    let charge = bot.charge.clamp(0.0, 1.0);
    let wear = 0.2 + 0.6 * (1.0 - hp);
    let white = Vec3::ONE;
    // A machine nearly out stutters.
    let stutter = if hp < 0.35 && (time * 23.0 + index as f32).sin() > 0.3 {
        0.3
    } else {
        1.0
    };
    let alive = (1.0 - fade) * stutter;
    let hot = Look::new(Mat::Plastic, 0xff5a2a);
    let paint = Paint {
        hull: Look::new(Mat::Metal, bot.color)
            .wear(wear)
            .toward(white, flash)
            .glow(flash * 2.5),
        dark: Look::new(Mat::Plastic, 0x25272c)
            .wear(wear * 0.6)
            .toward(white, flash * 0.6),
        steel: Look::new(Mat::Metal, 0x8d9197).wear(wear),
        eye: hot.toward(white, flash).glow((1.2 + 2.0 * flash) * alive),
        emitter: hot
            .toward(white, charge * 0.7)
            .glow((0.4 + 7.0 * charge * charge) * alive),
    };
    let mut p = Pen {
        out,
        base: Mat4::from_rotation_translation(frame.rot, frame.pivot()),
        vis: Vis::Both,
        flag: 1.0,
    };
    let pose = Pose {
        rig: frame,
        limp: fade,
        charge: charge * (1.0 - fade),
        time,
    };
    match index % 3 {
        0 => strider(&mut p, &paint, &pose),
        1 => sentinel(&mut p, &paint, &pose),
        _ => brute(&mut p, &paint, &pose),
    }
}

struct Pose<'a> {
    rig: &'a Rig,
    limp: f32,
    charge: f32,
    time: f32,
}

/// Lifts `p`'s frame to a part's own, draws it, and puts the frame back.
fn within(p: &mut Pen, at: Vec3, rot: Quat, part: impl FnOnce(&mut Pen)) {
    let outer = p.base;
    p.base = outer * Mat4::from_rotation_translation(rot, at);
    part(p);
    p.base = outer;
}

fn leg(p: &mut Pen, c: &Paint, s: &Pose<'_>, chain: Chain, size: f32) {
    let hip = chain.socket;
    let (knee, ankle) = s.rig.local(chain);
    let shin = Quat::from_rotation_arc(Vec3::NEG_Y, (ankle - knee).normalize_or(Vec3::NEG_Y));
    let sole = Quat::IDENTITY.slerp(shin, s.limp);
    p.limb(hip, knee, 0.062 * size, c.hull);
    p.ball(knee, Vec3::splat(0.056 * size), Quat::IDENTITY, c.steel);
    p.rod(knee, ankle, 0.032 * size, c.steel);
    p.cube(
        knee.lerp(ankle, 0.45) + shin * Vec3::Z * 0.02,
        v(0.045, 0.14, 0.03) * size,
        Quat::from_rotation_arc(Vec3::Y, (ankle - knee).normalize_or(Vec3::Y)),
        c.hull,
    );
    p.cube(
        ankle - sole * v(0.0, 0.025, 0.03) * size,
        v(0.07, 0.025, 0.12) * size,
        sole,
        c.dark,
    );
}

fn strider(p: &mut Pen, c: &Paint, s: &Pose<'_>) {
    let id = Quat::IDENTITY;
    let [left, right, arm_l, arm_r] = s.rig.chains;
    for chain in [left, right] {
        leg(p, c, s, chain, 1.0);
    }
    p.cube(v(0.0, 0.0, 0.0), v(0.17, 0.07, 0.11), id, c.dark);
    p.rod(v(0.0, 0.06, 0.0), v(0.0, 0.22, 0.0), 0.06, c.steel);
    p.cube(v(0.0, 0.42, 0.0), v(0.24, 0.2, 0.15), id, c.hull);
    p.cube(v(0.0, 0.3, -0.155), v(0.16, 0.05, 0.006), id, c.dark);
    p.ball(v(0.0, 0.47, -0.14), Vec3::splat(0.06), id, c.emitter);
    p.ring(v(0.0, 0.47, -0.15), Vec3::Z, 0.075, 0.012, c.steel);
    p.cube(v(0.0, 0.45, 0.18), v(0.16, 0.15, 0.05), id, c.dark);
    for i in 0..3 {
        p.cube(
            v(0.0, 0.36 + i as f32 * 0.07, 0.235),
            v(0.12, 0.012, 0.006),
            id,
            c.steel,
        );
    }
    for chain in [arm_l, arm_r] {
        let shoulder = chain.socket;
        let side = shoulder.x;
        p.ball(shoulder, Vec3::splat(0.092), id, c.hull);
        let (elbow, wrist) = s.rig.local(chain);
        p.limb(shoulder, elbow, 0.05, c.dark);
        p.ball(elbow, Vec3::splat(0.045), id, c.steel);
        p.rod(elbow, wrist, 0.036, c.hull);
        let along = (wrist - elbow).normalize_or(Vec3::NEG_Y);
        if side > 0.0 {
            p.ring(
                wrist + along * 0.03,
                along,
                0.05 + 0.02 * s.charge,
                0.012,
                c.steel,
            );
            p.cone(wrist + along * 0.08, wrist, 0.03, c.emitter);
        } else {
            for k in [-1.0f32, 1.0] {
                p.cube(
                    wrist + along * 0.05 + v(0.0, 0.0, k * 0.03),
                    v(0.012, 0.05, 0.01),
                    Quat::from_rotation_arc(Vec3::Y, along),
                    c.steel,
                );
            }
        }
    }
    let scan = Quat::from_rotation_y((s.time * 0.7).sin() * 0.5);
    p.rod(v(0.0, 0.62, 0.0), v(0.0, 0.7, 0.0), 0.04, c.steel);
    within(p, v(0.0, 0.79, 0.0), scan, |p| {
        p.cube(v(0.0, 0.0, -0.02), v(0.11, 0.085, 0.125), id, c.hull);
        p.cube(v(0.0, 0.01, -0.148), v(0.09, 0.024, 0.006), id, c.eye);
        p.cube(v(0.0, -0.06, -0.1), v(0.07, 0.03, 0.05), id, c.dark);
        p.rod(v(0.08, 0.08, 0.06), v(0.1, 0.26, 0.08), 0.006, c.steel);
        p.ball(v(0.1, 0.26, 0.08), Vec3::splat(0.014), id, c.eye);
    });
}

fn sentinel(p: &mut Pen, c: &Paint, s: &Pose<'_>) {
    let id = Quat::IDENTITY;
    p.ball(Vec3::ZERO, v(0.27, 0.24, 0.27), id, c.hull);
    p.ball(v(0.0, 0.0, -0.2), Vec3::splat(0.115), id, c.eye);
    p.ring(v(0.0, 0.0, -0.24), Vec3::Z, 0.13, 0.02, c.dark);
    p.rod(v(0.0, 0.2, 0.0), v(0.0, 0.3, 0.0), 0.09, c.dark);

    // A hoop that wheels round it, and stills as it falls.
    let wheel = s.time * 2.2;
    let axis = Quat::from_rotation_y(wheel) * Quat::from_rotation_x(0.45) * Vec3::Y;
    p.ring(Vec3::ZERO, axis, 0.44, 0.03, c.steel);
    for i in 0..3 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 3.0 + FRAC_PI_2);
        p.cube(q * v(0.0, -0.06, 0.33), v(0.012, 0.11, 0.09), q, c.hull);
    }
    let [left, right, aerial, nozzle] = s.rig.chains;
    for chain in [left, right, aerial] {
        let (mid, tip) = s.rig.local(chain);
        let wire = chain.socket.y > 0.0;
        let radius = if wire { 0.006 } else { 0.016 };
        p.rod(chain.socket, mid, radius, c.steel);
        p.rod(mid, tip, radius, c.steel);
        if !wire {
            p.ball(tip, Vec3::splat(0.024 + 0.02 * s.charge), id, c.emitter);
        }
    }
    let (mid, end) = s.rig.local(nozzle);
    p.cone(nozzle.socket, mid, 0.1, c.eye);
    p.cone(mid, end, 0.053, c.eye);
    p.ring(v(0.0, -0.22, 0.0), Vec3::Y, 0.13, 0.02, c.dark);
}

fn brute(p: &mut Pen, c: &Paint, s: &Pose<'_>) {
    let id = Quat::IDENTITY;
    for chain in s.rig.chains {
        leg(p, c, s, chain, 0.9);
    }
    p.cube(Vec3::ZERO, v(0.36, 0.19, 0.46), id, c.hull);
    p.cube(v(0.0, -0.16, 0.0), v(0.28, 0.06, 0.38), id, c.dark);
    p.cube(v(0.0, 0.03, -0.465), v(0.26, 0.04, 0.006), id, c.eye);
    for side in [-1.0f32, 1.0] {
        p.cube(v(side * 0.365, 0.05, 0.0), v(0.012, 0.1, 0.3), id, c.dark);
        p.rod(
            v(side * 0.25, 0.19, 0.3),
            v(side * 0.25, 0.34, 0.3),
            0.05,
            c.steel,
        );
    }
    // The turret: a dome that swings its dish about, and tips up to fire.
    let scan = Quat::from_rotation_y((s.time * 0.5).sin() * 0.7);
    within(p, v(0.0, 0.2, -0.08), scan, |p| {
        p.ball(Vec3::ZERO, v(0.24, 0.18, 0.24), id, c.hull);
        p.ring(Vec3::ZERO, Vec3::Y, 0.25, 0.03, c.steel);
        let tilt = Quat::from_rotation_x(0.25 * s.charge);
        within(p, v(0.0, 0.12, -0.12), tilt, |p| {
            p.rod(Vec3::ZERO, v(0.0, 0.0, -0.22), 0.035, c.dark);
            p.cone(v(0.0, 0.0, -0.36), v(0.0, 0.0, -0.2), 0.13, c.hull);
            p.ring(
                v(0.0, 0.0, -0.36),
                Vec3::Z,
                0.125 + 0.03 * s.charge,
                0.014,
                c.steel,
            );
            p.ball(
                v(0.0, 0.0, -0.3),
                Vec3::splat(0.045 + 0.03 * s.charge),
                id,
                c.emitter,
            );
        });
    });
}
