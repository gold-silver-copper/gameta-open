//! The pulse projector: a fictional arcade instrument, a glowing core
//! hung in an open frame of rings, tines or bars, with a hoop to hold it
//! by. It is put together from the parts a [`Gear`] names (frame, core,
//! fins, mark) in the colours and wear it names. Drawn in its own frame:
//! the grip at the origin, the emitter down -Z, +Y up.

use super::draw::{Look, Pen};
use crate::api::{Gear, Mat};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// The middle of the device, for a preview to turn it about.
pub const CENTRE: Vec3 = Vec3::new(0.0, 0.06, -0.15);
/// Where the off hand rests under it.
pub const SADDLE: Vec3 = Vec3::new(0.0, 0.012, -0.15);
/// Where the core hangs.
const CORE: Vec3 = Vec3::new(0.0, 0.075, -0.17);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A material the shell can be made of.
fn shell_of(m: Mat) -> Mat {
    match m {
        Mat::Metal | Mat::Wood | Mat::Leather | Mat::Rubber | Mat::Stone | Mat::Concrete => m,
        _ => Mat::Plastic,
    }
}

pub fn draw(p: &mut Pen, g: &Gear, time: f32, kick: f32) {
    let id = Quat::IDENTITY;
    let kick = kick.clamp(0.0, 1.0);
    let wear = g.wear.clamp(0.0, 1.0);
    let shell = Look::new(shell_of(g.mat), g.shell).wear(wear);
    let accent = Look::new(Mat::Plastic, g.accent).wear(wear * 0.5);
    let steel = Look::new(Mat::Metal, 0x8f9399).wear(wear);
    let grip = Look::new(Mat::Rubber, 0x1d1e22);
    let pulse = 0.5 + 0.5 * (time * 3.0).sin();
    let lit = Look::new(Mat::Plastic, g.glow).glow(1.6 + 0.9 * pulse + 9.0 * kick);
    let dim = Look::new(Mat::Plastic, g.glow).glow(0.5 + 2.0 * kick);

    // What every one has: the hoop it is held by, the housing, the saddle, the emitter.
    p.rod(v(0.0, -0.085, 0.028), v(0.0, 0.035, 0.0), 0.017, grip);
    p.ball(v(0.0, -0.09, 0.03), Vec3::splat(0.021), id, steel);
    p.ring(v(0.0, -0.035, -0.022), Vec3::X, 0.044, 0.008, steel);
    p.cube(v(0.0, 0.07, 0.05), v(0.026, 0.034, 0.05), id, shell);
    p.cube(v(0.0, 0.108, 0.05), v(0.018, 0.006, 0.04), id, accent);
    p.cube(v(0.0, 0.072, 0.103), v(0.016, 0.02, 0.004), id, dim);
    p.cube(SADDLE + v(0.0, 0.012, 0.0), v(0.02, 0.012, 0.045), id, grip);
    // A keel from the housing to the emitter carries the saddle, and a
    // stem off it carries the core, so nothing hangs in the air.
    p.rod(v(0.0, 0.04, 0.01), v(0.0, 0.05, -0.31), 0.008, shell);
    p.rod(
        v(0.0, 0.046, -0.17),
        CORE - v(0.0, 0.016, 0.0),
        0.004,
        steel,
    );
    p.rod(v(0.0, 0.075, -0.31), v(0.0, 0.075, -0.335), 0.03, steel);
    p.ring(
        v(0.0, 0.075, -0.34),
        Vec3::Z,
        0.034 + 0.012 * kick,
        0.01,
        accent,
    );
    p.cone(v(0.0, 0.075, -0.335), v(0.0, 0.075, -0.3), 0.022, lit);

    // The frame the core hangs in.
    let spin = time * 0.9 + kick * 2.0;
    match g.shape % 6 {
        0 => {
            // Halo: a spine through three rings that rock.
            p.rod(v(0.0, 0.118, 0.02), v(0.0, 0.118, -0.31), 0.008, shell);
            for i in 0..3 {
                let z = -0.09 - i as f32 * 0.08;
                let tilt = Quat::from_rotation_x((spin + i as f32 * 2.1).sin() * 0.25);
                p.ring(v(0.0, 0.075, z), tilt * Vec3::Z, 0.046, 0.012, shell);
            }
        }
        1 => {
            // Prong: two tines, like a tuning fork's.
            for side in [-1.0f32, 1.0] {
                p.cube(
                    v(side * 0.04, 0.075, -0.15),
                    v(0.008, 0.014, 0.16),
                    id,
                    shell,
                );
                p.cube(
                    v(side * 0.04, 0.075, -0.3),
                    v(0.01, 0.02, 0.012),
                    id,
                    accent,
                );
            }
            p.cube(v(0.0, 0.075, -0.005), v(0.05, 0.016, 0.01), id, shell);
        }
        2 => {
            // Lantern: four bars between two plates.
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                p.rod(
                    v(x * 0.038, 0.075 + y * 0.038, 0.0),
                    v(x * 0.038, 0.075 + y * 0.038, -0.3),
                    0.006,
                    steel,
                );
            }
            p.rod(v(0.0, 0.075, -0.004), v(0.0, 0.075, 0.004), 0.06, shell);
            p.rod(v(0.0, 0.075, -0.296), v(0.0, 0.075, -0.304), 0.06, shell);
        }
        3 => {
            // Dish: a wide horn on a stem.
            p.rod(v(0.0, 0.075, 0.0), v(0.0, 0.075, -0.1), 0.014, shell);
            p.cone(v(0.0, 0.075, -0.31), v(0.0, 0.075, -0.2), 0.085, shell);
            p.ring(v(0.0, 0.075, -0.31), Vec3::Z, 0.082, 0.01, accent);
        }
        4 => {
            // Slab: a plate on edge, the core in its window.
            p.cube(v(0.0, 0.135, -0.15), v(0.011, 0.012, 0.16), id, shell);
            p.cube(v(0.0, 0.018, -0.21), v(0.011, 0.012, 0.1), id, shell);
            p.cube(v(0.0, 0.075, -0.285), v(0.011, 0.06, 0.02), id, shell);
            p.cube(v(0.0, 0.075, -0.06), v(0.011, 0.06, 0.02), id, shell);
        }
        _ => {
            // Orbit: two hoops that turn through one another.
            let a = Quat::from_rotation_z(spin);
            p.ring(CORE, a * Vec3::X, 0.07, 0.008, shell);
            p.ring(CORE, a * Vec3::Y, 0.058, 0.008, accent);
            p.rod(v(0.0, 0.075, 0.0), v(0.0, 0.075, -0.09), 0.012, shell);
            p.rod(v(0.0, 0.075, -0.25), v(0.0, 0.075, -0.31), 0.012, shell);
        }
    }

    // The core.
    let swell = 1.0 + 0.25 * kick + 0.04 * pulse;
    match g.core % 6 {
        0 => p.ball(CORE, Vec3::splat(0.03 * swell), id, lit),
        1 => {
            let turn = Quat::from_rotation_z(spin) * Quat::from_rotation_x(FRAC_PI_4);
            p.cube(CORE, Vec3::splat(0.022 * swell), turn, lit);
        }
        2 => {
            for i in -1..=1 {
                let z = i as f32 * 0.022;
                p.rod(
                    CORE + v(0.0, 0.0, z - 0.005),
                    CORE + v(0.0, 0.0, z + 0.005),
                    0.028 * swell,
                    lit,
                );
            }
        }
        3 => {
            p.cone(CORE, CORE + v(0.0, 0.0, -0.05 * swell), 0.024, lit);
            p.cone(CORE, CORE + v(0.0, 0.0, 0.05 * swell), 0.024, lit);
        }
        4 => {
            for i in 0..3 {
                let a = Quat::from_rotation_y(spin + i as f32 * TAU / 3.0)
                    * Quat::from_rotation_x(FRAC_PI_2 * 0.6);
                p.ring(CORE, a * Vec3::Y, 0.026 * swell, 0.008, lit);
            }
            p.ball(CORE, Vec3::splat(0.011), id, lit);
        }
        _ => {
            p.limb(
                CORE + v(0.0, 0.0, 0.04),
                CORE + v(0.0, 0.0, -0.04),
                0.02 * swell,
                lit,
            );
            p.ring(CORE, Vec3::Z, 0.026, 0.008, steel);
        }
    }

    // Fins round the housing.
    let hub = v(0.0, 0.07, 0.05);
    match g.fins % 6 {
        1 => {
            for i in 0..4 {
                let q = Quat::from_rotation_z(i as f32 * FRAC_PI_2 + FRAC_PI_4);
                p.cube(
                    hub + q * v(0.0, 0.052, 0.0),
                    v(0.004, 0.022, 0.04),
                    q,
                    accent,
                );
            }
        }
        2 => {
            for i in 0..3 {
                let q = Quat::from_rotation_z(i as f32 * TAU / 3.0) * Quat::from_rotation_x(-0.5);
                p.cube(
                    hub + q * v(0.0, 0.05, 0.02),
                    v(0.004, 0.03, 0.03),
                    q,
                    accent,
                );
            }
        }
        3 => {
            for i in 0..5 {
                p.cube(
                    hub + v(0.0, 0.0, -0.036 + i as f32 * 0.018),
                    v(0.04, 0.046, 0.003),
                    id,
                    steel,
                );
            }
        }
        4 => {
            p.ring(hub + v(0.0, 0.0, -0.025), Vec3::Z, 0.046, 0.004, accent);
            p.ring(hub + v(0.0, 0.0, 0.02), Vec3::Z, 0.05, 0.004, accent);
        }
        5 => {
            for side in [-1.0f32, 0.0, 1.0] {
                let tip = hub + v(side * 0.04, 0.1 - side.abs() * 0.02, 0.07);
                p.rod(hub + v(side * 0.018, 0.03, 0.03), tip, 0.003, steel);
                p.ball(tip, Vec3::splat(0.007), id, dim);
            }
        }
        _ => {}
    }

    // The mark on the housing's sides.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.0268;
        match g.decal % 6 {
            1 => p.cube(v(x, 0.07, 0.05), v(0.001, 0.034, 0.008), id, accent),
            2 => {
                for z in [0.03f32, 0.06] {
                    let q = Quat::from_rotation_x(FRAC_PI_4);
                    p.cube(v(x, 0.078, z), v(0.001, 0.016, 0.004), q, accent);
                    p.cube(v(x, 0.062, z), v(0.001, 0.016, 0.004), q.inverse(), accent);
                }
            }
            3 => {
                for i in 0..4 {
                    p.rod(
                        v(x - side * 0.001, 0.07, 0.02 + i as f32 * 0.02),
                        v(x + side * 0.001, 0.07, 0.02 + i as f32 * 0.02),
                        0.005,
                        accent,
                    );
                }
            }
            4 => {
                for i in 0..3 {
                    let q = Quat::from_rotation_x(0.6);
                    p.cube(
                        v(x, 0.07, 0.022 + i as f32 * 0.028),
                        v(0.001, 0.036, 0.006),
                        q,
                        Look::new(Mat::Plastic, 0xe8b21c),
                    );
                }
            }
            5 => p.cube(v(x, 0.086, 0.05), v(0.001, 0.008, 0.046), id, lit),
            _ => {}
        }
    }
}
