//! Kaleidoscope: crystal architecture folded in mirrors, turned between
//! folds.

use super::def::prelude::*;
use glam::{Mat3, Vec3};

/// How many metres one unit of the folds' frame spans, before the visit's
/// layout scale (`Visit::layout`).
const UNIT: f64 = 400.0;

/// The golden ratio, for the icosahedron's mirrors.
const PHI: f32 = std::f32::consts::GOLDEN_RATIO;

/// The mirrors a kit folds space in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mirrors {
    /// The cube's: every point into `x >= y >= z >= 0`.
    Octahedral,
    /// The icosahedron's: the three planes of the coordinate octant and
    /// two at the golden ratio, applied till they settle.
    Icosahedral,
    /// The tetrahedron's: three planes through opposite edges.
    Tetrahedral,
}

/// How a kit's folds go: its mirrors, how much each fold shrinks, the
/// corner it scales toward, and the half-extents of the block standing at
/// every fold.
#[derive(Clone, Copy, Debug)]
struct Folds {
    mirrors: Mirrors,
    scale: f32,
    offset: Vec3,
    block: Vec3,
}

/// A visit's folds: as authored, its kit's; rolled, any kit's mirrors
/// with any kit's block, the scale moved and the block thickened or
/// thinned.
fn folds(visit: &Visit) -> Folds {
    let mirrors = kit(SubStyle::at(visit.choose(
        0x7A15_0005,
        visit.sub.index(),
        3,
    )));
    let block = kit(SubStyle::at(visit.choose(
        0x7A15_0006,
        visit.sub.index(),
        3,
    )))
    .block;
    // The block's thin axes thicker or thinner, its broad ones as they are.
    let thin = visit.vary(0x7A15_0007, 1.0, 0.6, 1.6);
    Folds {
        scale: mirrors.scale + visit.vary(0x7A15_0008, 0.0, -0.2, 0.2),
        block: block.map(|b| if b < 0.5 { b * thin } else { b }),
        ..mirrors
    }
}

/// Each kit's folds.
fn kit(sub: SubStyle) -> Folds {
    match sub {
        // Walls: the cube's three planes, folded smaller into each corner.
        SubStyle::First => Folds {
            mirrors: Mirrors::Octahedral,
            scale: 2.0,
            offset: Vec3::new(1.0, 1.0, 1.0),
            block: Vec3::new(1.0, 1.0, 0.05),
        },
        // Fins: the icosahedron's planes.
        SubStyle::Second => Folds {
            mirrors: Mirrors::Icosahedral,
            scale: 2.2,
            offset: Vec3::new(PHI, 1.0, 0.0),
            block: Vec3::new(1.0, 0.08, 1.0),
        },
        // Columns down the tetrahedron's edges.
        SubStyle::Third => Folds {
            mirrors: Mirrors::Tetrahedral,
            scale: 1.8,
            offset: Vec3::ONE,
            block: Vec3::new(0.12, 1.1, 0.12),
        },
    }
}

/// The visit's turn between folds: a small one about a rolled axis, so no
/// two visits fold the same crystal.
fn twist(visit: &Visit) -> Mat3 {
    let axis = Vec3::new(
        visit.roll(0x7A15_0001) - 0.5,
        visit.roll(0x7A15_0002) - 0.5,
        visit.roll(0x7A15_0003) - 0.5,
    )
    .normalize_or(Vec3::Y);
    Mat3::from_axis_angle(axis, 0.08 + 0.3 * visit.roll(0x7A15_0004))
}

gpu_block! {
    /// What Kaleidoscope's field reads of a visit (`kaleidoscope.wgsl`): a
    /// kaleidoscopic IFS -- space folded in a polyhedron's mirrors, turned a
    /// little, scaled toward a corner, again and again -- mirrored cell to
    /// cell so its crystal fills space: halls of faceted, mirror-symmetric
    /// architecture, every facet folded again. The turn between folds is
    /// the visit's, so each region grows its own crystal.
    ///
    /// - **Quartz**: the cube's mirrors, walls folding into meanders, rose
    ///   quartz.
    /// - **Ice**: the icosahedron's, fins in fivefold rosettes.
    /// - **Prism**: the tetrahedron's, columns branching into columns under
    ///   an aurora, the greatest faintly lit.
    struct CrystalBlock as "kaleidoscope" {
        /// The uninterrupted landscape, centred on its own lattice.
        landscape: GpuFrame,
        /// One unit of the folds' frame, metres.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How far a cell reaches, in units: most of the way to the
        /// crystal's corner, so each crystal grows into its mirror images
        /// across the faces and they close round the ride.
        half: f32,
        /// How much each fold shrinks, the corner it scales toward, and the
        /// half-extents of the block standing at every fold.
        scale: f32,
        offset: Vec3,
        block: Vec3,
        /// The turn between folds, as three columns.
        twist: [Vec3; 3],
        /// The mirrors: 0 the cube's, 1 the icosahedron's, 2 the
        /// tetrahedron's.
        mirrors: u32,
        /// How much thicker its plates, fins and columns stand, metres: 8.
        /// They have breadth of their own; this keeps the last fold's
        /// thinnest to the coarsest chunk's cell, so every chunk draws them
        /// whole (`thickened`).
        thick: f32,
        glows: bool,
        /// The mirrored cells.
        cells: GpuFrame,
    }
}

fn crystal(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = UNIT * f64::from(visit.layout());
    let folds = folds(visit);
    let twist = twist(visit);
    let half = folds.offset.length() * 0.6;
    CrystalBlock {
        landscape: super::landscape(visit, origin, 480.0, 445.0, 505.0),
        unit: crate::num::narrow(unit),
        grow: visit.grow,
        half,
        scale: folds.scale,
        offset: folds.offset,
        block: folds.block,
        twist: [twist.x_axis, twist.y_axis, twist.z_axis],
        mirrors: match folds.mirrors {
            Mirrors::Octahedral => 0,
            Mirrors::Icosahedral => 1,
            Mirrors::Tetrahedral => 2,
        },
        thick: 8.0,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, unit * f64::from(half) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Kaleidoscope,
        name: "Kaleidoscope",
        description: "Crystal architecture folded in mirrors, each fold turned a little.",
        lighting: BiomeLighting {
            // A high white sun broken by facets, a rose fill off the
            // crystal.
            sun_direction: [0.3, -0.8, -0.52],
            sun_color: [1.0, 0.97, 0.94],
            sun_illuminance: 32_000.0,
            fill_color: [0.85, 0.6, 0.85],
            fill_illuminance: 10_000.0,
            ambient_color: [0.13, 0.12, 0.16],
            ambient_brightness: 60.0,
            fog_color: [0.85, 0.8, 0.92, 0.45],
            fog_end: 9_500.0,
            sky_zenith: [0.36, 0.4, 0.7],
            sky_horizon: [0.95, 0.85, 0.92],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Kaleidoscope,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Mirror, crate::build::Body::Tetra],
    palettes: [
        &[
            (0.0, [0.3, 0.16, 0.22]),
            (0.5, [0.85, 0.6, 0.68]),
            (1.0, [1.0, 0.95, 0.95]),
        ],
        &[
            (0.0, [0.08, 0.2, 0.3]),
            (0.5, [0.45, 0.78, 0.88]),
            (1.0, [0.92, 1.0, 1.0]),
        ],
        &[
            (0.0, [0.05, 0.03, 0.1]),
            (0.4, [0.3, 0.15, 0.55]),
            (0.75, [0.2, 0.7, 0.8]),
            (1.0, [1.0, 0.85, 0.5]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: crystal,
            block: CrystalBlock::wgsl,
            wgsl: include_str!("kaleidoscope.wgsl"),
            entry: "kaleidoscope_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.12, 0.26]),
        saturation: sub.pick([1.05, 1.0, 1.15]),
        temperature: sub.pick([0.04, -0.1, -0.02]),
        tint: sub.pick([0.06, 0.0, 0.08]),
        ..WorldGrade::DEFAULT
    }
}
