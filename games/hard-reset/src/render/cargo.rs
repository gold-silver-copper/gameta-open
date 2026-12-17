//! What is carried, drawn to be looked at: the pulse device (its own
//! gear), a hard field case, and three consumables: a charge cell, a
//! float ring and a prism in its cage. Each is drawn standing on the
//! origin, its front down -Z, in two colours its id picks; its condition
//! is its wear and the strength of what glows; a stack shows as up to
//! three side by side.

use super::draw::{Look, Pen};
use super::gear;
use crate::api::Mat;
use crate::items::{Cargo, Item};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Shell and accent colours, by id.
const TINTS: [(u32, u32); 6] = [
    (0x303944, 0xf85e38),
    (0x235542, 0xf4ab41),
    (0x844c39, 0x56ffdc),
    (0x2855ad, 0xede6d1),
    (0x594778, 0x8ea43a),
    (0xceb698, 0x1d8d83),
];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// How many of a stack are shown.
fn shown(item: &Item) -> u8 {
    match item.cargo {
        Cargo::Pulse(_) | Cargo::Case => 1,
        _ => item.count.clamp(1, 3),
    }
}

/// One item's half-width and height (m).
fn size(cargo: &Cargo) -> (f32, f32) {
    match cargo {
        Cargo::Pulse(_) => (0.2, 0.12),
        Cargo::Case => (0.25, 0.39),
        Cargo::Charge => (0.05, 0.175),
        Cargo::Float => (0.12, 0.24),
        Cargo::Prism => (0.06, 0.2),
    }
}

/// How an item is framed: the point to turn it about, how far off the eye
/// stands at zoom 1, and the turn that shows it best.
pub fn frame(item: &Item) -> (Vec3, f32, f32) {
    let (half, tall) = size(&item.cargo);
    let wide = half * (1.0 + 1.2 * f32::from(shown(item) - 1));
    match item.cargo {
        Cargo::Pulse(_) => (gear::CENTRE, 0.95, FRAC_PI_2),
        _ => (Vec3::Y * tall * 0.5, wide.max(tall * 0.6) * 4.4, 0.45),
    }
}

pub fn draw(p: &mut Pen, item: &Item, time: f32) {
    let (shell, accent) = TINTS
        .get(item.id as usize % TINTS.len())
        .copied()
        .unwrap_or((0x303944, 0xf85e38));
    let good = item.condition.clamp(0.0, 1.0);
    let wear = 1.0 - good;
    let c = Kit {
        shell: Look::new(Mat::Plastic, shell).wear(wear),
        accent: Look::new(Mat::Plastic, accent).wear(wear * 0.5),
        steel: Look::new(Mat::Metal, 0x9a9da3).wear(wear),
        dark: Look::new(Mat::Rubber, 0x1c1d21),
        lit: Look::new(Mat::Plastic, accent)
            .glow((0.4 + 2.4 * good) * (0.85 + 0.15 * (time * 2.0).sin())),
        time,
    };
    let (half, _) = size(&item.cargo);
    let n = shown(item);
    let outer = p.base;
    for k in 0..n {
        let x = (f32::from(k) - f32::from(n - 1) * 0.5) * half * 2.4;
        p.base = outer * Mat4::from_translation(v(x, 0.0, f32::from(k % 2) * half * 0.6));
        match item.cargo {
            Cargo::Pulse(g) => gear::draw(p, &g, time, 0.0),
            Cargo::Case => case(p, &c),
            Cargo::Charge => charge(p, &c),
            Cargo::Float => float(p, &c),
            Cargo::Prism => prism(p, &c),
        }
    }
    p.base = outer;
}

struct Kit {
    shell: Look,
    accent: Look,
    steel: Look,
    dark: Look,
    lit: Look,
    time: f32,
}

/// A hard field case standing on its feet: ribbed shell halves on a gasket,
/// bumpered corners, two latches, a handle, a label, a lock and a status bar.
fn case(p: &mut Pen, c: &Kit) {
    let id = Quat::IDENTITY;
    let mid = v(0.0, 0.17, 0.0);
    p.cube(mid, v(0.23, 0.16, 0.07), id, c.shell);
    p.cube(mid, v(0.233, 0.163, 0.005), id, c.dark);
    for z in [-1.0f32, 1.0] {
        for x in [-0.15f32, -0.05, 0.05, 0.15] {
            p.cube(v(x, 0.17, z * 0.072), v(0.022, 0.13, 0.004), id, c.shell);
        }
        for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            p.ball(
                v(x * 0.222, 0.17 + y * 0.152, z * 0.06),
                Vec3::splat(0.025),
                id,
                c.dark,
            );
        }
        for x in [-0.17f32, 0.17] {
            p.rod(v(x, 0.0, z * 0.04), v(x, 0.012, z * 0.04), 0.014, c.dark);
        }
    }
    for x in [-1.0f32, 1.0] {
        p.cube(v(x * 0.13, 0.335, 0.0), v(0.03, 0.008, 0.045), id, c.steel);
        p.cube(
            v(x * 0.13, 0.342, -0.02),
            v(0.018, 0.006, 0.014),
            id,
            c.accent,
        );
        p.rod(
            v(x * 0.07, 0.33, 0.0),
            v(x * 0.07, 0.378, 0.0),
            0.008,
            c.steel,
        );
        p.rod(
            v(x * 0.15 - 0.03, 0.006, 0.0),
            v(x * 0.15 + 0.03, 0.006, 0.0),
            0.009,
            c.steel,
        );
    }
    p.rod(v(-0.076, 0.378, 0.0), v(0.076, 0.378, 0.0), 0.014, c.dark);
    p.cube(
        v(-0.09, 0.2, -0.0765),
        v(0.07, 0.04, 0.002),
        id,
        Look::new(Mat::Paper, 0xede6d1),
    );
    p.cube(v(-0.09, 0.168, -0.077), v(0.07, 0.008, 0.002), id, c.accent);
    p.cube(v(0.13, 0.235, -0.0765), v(0.035, 0.008, 0.003), id, c.lit);
    p.rod(v(0.13, 0.17, -0.074), v(0.13, 0.17, -0.086), 0.022, c.steel);
    p.cube(v(0.13, 0.17, -0.088), v(0.004, 0.016, 0.002), id, c.accent);
}

/// A charge cell: a metal can with a lit window behind bars, collars,
/// a rubber foot, a hazard band and three contacts.
fn charge(p: &mut Pen, c: &Kit) {
    let id = Quat::IDENTITY;
    let can = Look {
        mat: Mat::Metal as u8,
        ..c.shell
    };
    let brass = Look::new(Mat::Metal, 0xc9a24a);
    p.rod(Vec3::ZERO, v(0.0, 0.02, 0.0), 0.046, c.dark);
    p.rod(v(0.0, 0.02, 0.0), v(0.0, 0.15, 0.0), 0.042, can);
    p.rod(v(0.0, 0.06, 0.0), v(0.0, 0.11, 0.0), 0.0432, c.lit);
    p.rod(v(0.0, 0.15, 0.0), v(0.0, 0.162, 0.0), 0.036, c.steel);
    for y in [0.056f32, 0.114] {
        p.ring(v(0.0, y, 0.0), Vec3::Y, 0.044, 0.008, c.steel);
    }
    p.ring(v(0.0, 0.135, 0.0), Vec3::Y, 0.0425, 0.012, c.accent);
    for i in 0..6 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 6.0);
        p.cube(q * v(0.0, 0.085, 0.0445), v(0.004, 0.03, 0.003), q, c.steel);
    }
    for i in 0..3 {
        let at = Quat::from_rotation_y(i as f32 * TAU / 3.0) * v(0.0, 0.162, 0.02);
        p.rod(at, at + Vec3::Y * 0.012, 0.006, brass);
    }
    p.cube(
        v(0.0, 0.036, -0.0425),
        v(0.018, 0.01, 0.002),
        id,
        Look::new(Mat::Paper, 0xede6d1),
    );
}

/// A float: a fat rubber ring on edge round a metal hub with a lens,
/// three spokes, grab straps and a valve.
fn float(p: &mut Pen, c: &Kit) {
    let id = Quat::IDENTITY;
    let mid = v(0.0, 0.12, 0.0);
    let tube = Look {
        mat: Mat::Rubber as u8,
        ..c.accent
    };
    let hub = Look {
        mat: Mat::Metal as u8,
        ..c.shell
    };
    p.ring(mid, Vec3::Z, 0.095, 0.034, tube);
    p.rod(mid - Vec3::Z * 0.012, mid + Vec3::Z * 0.012, 0.04, hub);
    p.ball(mid - Vec3::Z * 0.014, v(0.026, 0.026, 0.01), id, c.lit);
    p.ring(mid - Vec3::Z * 0.013, Vec3::Z, 0.03, 0.006, c.steel);
    for i in 0..3 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 3.0 + 0.5);
        p.rod(
            mid + q * v(0.0, 0.038, 0.0),
            mid + q * v(0.0, 0.086, 0.0),
            0.005,
            c.steel,
        );
        let strap = Quat::from_rotation_z(i as f32 * TAU / 3.0 - 0.55);
        p.cube(
            mid + strap * v(0.0, 0.095, 0.0),
            v(0.012, 0.016, 0.02),
            strap,
            Look::new(Mat::Fabric, 0xede6d1),
        );
    }
    p.rod(
        mid + v(0.0, 0.1, 0.0),
        mid + v(0.0, 0.124, 0.0),
        0.006,
        c.steel,
    );
    p.ball(mid + v(0.0, 0.126, 0.0), Vec3::splat(0.009), id, c.dark);
}

/// A prism: a lit crystal on its point, turning in a cage of three claws
/// and a hoop, on a weighted foot.
fn prism(p: &mut Pen, c: &Kit) {
    let id = Quat::IDENTITY;
    let mid = v(0.0, 0.11, 0.0);
    p.rod(Vec3::ZERO, v(0.0, 0.014, 0.0), 0.05, c.dark);
    p.rod(v(0.0, 0.014, 0.0), v(0.0, 0.032, 0.0), 0.032, c.steel);
    p.cube(v(0.0, 0.02, -0.04), v(0.016, 0.005, 0.012), id, c.accent);
    let on_point = Quat::from_rotation_arc(Vec3::ONE.normalize_or(Vec3::Y), Vec3::Y);
    p.cube(
        mid,
        Vec3::splat(0.03),
        Quat::from_rotation_y(c.time * 0.5) * on_point,
        c.lit,
    );
    p.cone(mid + Vec3::Y * 0.03, mid + Vec3::Y * 0.085, 0.02, c.lit);
    p.cone(mid - Vec3::Y * 0.03, mid - Vec3::Y * 0.075, 0.02, c.lit);
    p.ring(mid, Vec3::Y, 0.054, 0.006, c.steel);
    for i in 0..3 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 3.0);
        p.rod(
            q * v(0.0, 0.03, 0.03),
            q * v(0.0, 0.11, 0.054),
            0.004,
            c.steel,
        );
        p.rod(
            q * v(0.0, 0.11, 0.054),
            q * v(0.0, 0.16, 0.03),
            0.004,
            c.steel,
        );
    }
}
