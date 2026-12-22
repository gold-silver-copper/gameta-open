//! Kali: an alien wilderness of eroded sheets and filaments, Kali's
//! folds: the Kaliset.

use super::def::prelude::*;
use crate::build::volume::sdf;
use glam::{IVec3, Mat3, Quat, Vec3};

/// How many metres one unit of the folds' frame spans, before the visit's
/// scale alone (`Visit::scale`), never its layout's: the folds never escape
/// and take a fixed count (`Folds`), so a larger frame would only coarsen
/// every sheet, strand and crumb, not grow finer ones.
const UNIT: f64 = 240.0;

/// How far out from the folds' centre a cell reaches, in their units.
/// Cells mirror one another across their faces, so it fills all of space.
const REACH: f64 = 4.0;

/// What a kit's folds leave standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Remains {
    /// The plane through the folded frame: sheets.
    Sheets,
    /// The axis through it: filaments.
    Filaments,
    /// A ball about its centre: pitted, eroded masses.
    Masses,
}

/// A kit's folds: the scale, the shift after each fold, the least radius
/// the inversion is clamped to, how many folds, what is left standing and
/// how thick.
/// The folds never escape, so more of them is not a finer version of
/// fewer, only another: every cell size takes the same count, and every
/// cell sees the same surface.
#[derive(Clone, Copy, Debug)]
struct Folds {
    scale: f32,
    shift: Vec3,
    least: f32,
    iterations: u32,
    remains: Remains,
    /// How thick what is left stands, metres (`thickened`).
    thick: f32,
}

/// A visit's folds: as authored, its kit's; rolled, any kit's, its scale,
/// shift, least radius and count of folds each moved about it.
fn folds(visit: &Visit) -> Folds {
    let kit = kit(SubStyle::at(visit.choose(
        0x4A11_0005,
        visit.sub.index(),
        3,
    )));
    let nudge = |salt: u64| visit.vary(salt, 0.0, -0.12, 0.12);
    Folds {
        scale: kit.scale + visit.vary(0x4A11_0006, 0.0, -0.15, 0.15),
        shift: kit.shift + Vec3::new(nudge(0x4A11_0007), nudge(0x4A11_0008), nudge(0x4A11_0009)),
        least: kit.least + visit.vary(0x4A11_000A, 0.0, 0.0, 0.08),
        iterations: kit.iterations + crate::num::index32(visit.choose(0x4A11_000B, 1, 3)) - 1,
        ..kit
    }
}

/// Each kit's folds.
fn kit(sub: SubStyle) -> Folds {
    match sub {
        SubStyle::First => Folds {
            scale: 2.0,
            shift: Vec3::new(0.62, 0.38, 0.5),
            least: 0.25,
            iterations: 7,
            remains: Remains::Sheets,
            // Wind-cut walls, ridden on either face.
            thick: 16.0,
        },
        SubStyle::Second => Folds {
            scale: 1.3,
            shift: Vec3::new(0.5, 0.6, 0.3),
            least: 0.2,
            iterations: 9,
            remains: Remains::Filaments,
            // Strands to ride along and hook.
            thick: 10.0,
        },
        SubStyle::Third => Folds {
            scale: 1.9,
            shift: Vec3::new(0.7, 0.45, 0.55),
            least: 0.3,
            iterations: 6,
            remains: Remains::Masses,
            // Masses have bulk of their own: this only keeps their
            // smallest crumbs to the coarsest chunk's cell.
            thick: 8.0,
        },
    }
}

gpu_block! {
    /// What Kali's field reads of a visit (`kali.wgsl`): Kali's Amazing
    /// Surface -- space folded on every axis, shifted, inverted in a sphere
    /// and scaled, again and again -- mirrored cell to cell so it fills
    /// space, the ride through an alien wilderness eroded at every scale.
    ///
    /// - **Dunes**: sheets, ochre under a green sky, wind-cut into lace.
    /// - **Strands**: filaments strung through a violet dusk, glowing.
    /// - **Badlands**: pitted, rust-red masses under a white sun.
    struct WildsBlock as "kali" {
        /// One unit of the folds' frame, metres.
        unit: f32,
        /// The folds' scale, and the least radius the inversion is clamped
        /// to.
        scale: f32,
        least: f32,
        /// The shift after each fold.
        shift: Vec3,
        /// The folds' frame turned and moved off the cells' own, so their
        /// mirrors and the cells' never line up; and a turn between folds
        /// (three columns), both the visit's own.
        turn: Quat,
        offset: Vec3,
        twist: [Vec3; 3],
        /// How many folds, and what they leave standing: 0 sheets, 1
        /// filaments, 2 masses.
        iterations: u32,
        remains: u32,
        /// How thick what is left stands, metres.
        thick: f32,
        /// The mirrored cells.
        cells: GpuFrame,
    }
}

fn wilds(visit: &Visit, origin: DVec3) -> GpuParams {
    let salt = crate::num::low32(visit.seed) ^ 0x4A11;
    let unit = UNIT * f64::from(visit.scale);
    let folds = folds(visit);
    let twist = Mat3::from_quat(Quat::IDENTITY.slerp(
        sdf::turn_of(IVec3::ONE, salt),
        0.04 + 0.1 * visit.roll(0x4A11_0004),
    ));
    WildsBlock {
        unit: crate::num::narrow(unit),
        scale: folds.scale,
        least: folds.least,
        shift: folds.shift,
        turn: sdf::turn_of(IVec3::ZERO, salt),
        offset: Vec3::new(
            visit.roll(0x4A11_0001),
            visit.roll(0x4A11_0002),
            visit.roll(0x4A11_0003),
        ),
        twist: [twist.x_axis, twist.y_axis, twist.z_axis],
        iterations: folds.iterations,
        remains: match folds.remains {
            Remains::Sheets => 0,
            Remains::Filaments => 1,
            Remains::Masses => 2,
        },
        thick: folds.thick,
        cells: GpuFrame::cubes(origin, unit * REACH * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Kali,
        name: "Kaliset",
        description: "An alien wilderness of sheets and filaments, eroded at every scale.",
        lighting: BiomeLighting {
            // A low, strange sun raking across eroded sheets.
            sun_direction: [-0.7, -0.3, 0.65],
            sun_color: [1.0, 0.92, 0.7],
            sun_illuminance: 28_000.0,
            fill_color: [0.45, 0.75, 0.5],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.12, 0.08],
            ambient_brightness: 70.0,
            fog_color: [0.55, 0.62, 0.42, 0.5],
            fog_end: 8_500.0,
            sky_zenith: [0.15, 0.3, 0.2],
            sky_horizon: [0.75, 0.78, 0.5],
            exposure_ev100: 10.1,
        },
    },
    archetype: Archetype::Kali,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali, crate::build::Body::Bulb],
    palettes: [
        &[
            (0.0, [0.25, 0.14, 0.06]),
            (0.5, [0.78, 0.55, 0.28]),
            (1.0, [0.98, 0.9, 0.68]),
        ],
        &[
            (0.0, [0.1, 0.06, 0.16]),
            (0.5, [0.45, 0.3, 0.6]),
            (0.8, [0.4, 0.85, 0.8]),
            (1.0, [0.85, 1.0, 0.8]),
        ],
        &[
            (0.0, [0.16, 0.04, 0.03]),
            (0.5, [0.62, 0.22, 0.12]),
            (1.0, [0.95, 0.75, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: wilds,
            block: WildsBlock::wgsl,
            wgsl: include_str!("kali.wgsl"),
            entry: "kali_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Organic,
            MaterialFamily::Rock,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.28, 0.06]),
        saturation: sub.pick([1.1, 1.12, 1.05]),
        temperature: sub.pick([0.08, -0.06, 0.15]),
        tint: sub.pick([-0.08, 0.06, 0.0]),
        contrast: 1.06,
        ..WorldGrade::DEFAULT
    }
}
