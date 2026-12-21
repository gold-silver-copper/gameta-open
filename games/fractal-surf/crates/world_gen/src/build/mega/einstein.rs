//! Einstein Terraces: the hat, the aperiodic monotile -- one shape that
//! tiles the plane only without ever repeating -- raised in terraces, each
//! hat a step, each cluster of hats a level of its own (Smith, Myers,
//! Kaplan & Goodman-Strauss, "An aperiodic monotile", 2023).

use super::def::prelude::*;

gpu_block! {
    /// What Einstein Terraces' field reads of a visit (`einstein.wgsl`):
    /// decks stacked through space, on each square courtyards of the hat
    /// tiling, a patch of a fifth-level supertile -- no two neighbourhoods
    /// alike within it -- each courtyard turned or mirrored its own way,
    /// trenches between them. Every hat stands as a terrace: the hats of a
    /// second-level supertile share a level, each a step above or below
    /// it, the reflected hats (one in seven) picked out. The ride climbs
    /// and drops the steps and follows the hats' zigzag edges.
    ///
    /// - **Sandstone**: terraces flush, warm stone.
    /// - **Jade**: each hat a column, gaps between.
    /// - **Neon**: dark tiles, their edges alight.
    struct EinsteinBlock as "einstein" {
        /// Metres a unit of the tiling (a hat is about three across), at
        /// the visit's scale alone: the hats, steps and decks are the
        /// world's elements, and a courtyard is as many hats as the tables
        /// hold, so only the trenches between courtyards and the air
        /// between decks grow with its layout (`Visit::layout`).
        unit: f32,
        /// The courtyard's half width, in units, and how far a
        /// courtyard's tiles stand from the next one's, metres.
        half: f32,
        trench: f32,
        /// A terrace's step, the deck's thickness, and the gap round each
        /// hat, metres.
        step: f32,
        floor: f32,
        gap: f32,
        salt: u32,
        glows: bool,
        /// The courtyards, a deck high.
        cells: GpuFrame,
    }
}

/// The courtyard's half width in the root supertile's units: every point
/// of the square found its hat in the checks (96 held; 88 kept).
const HALF: f32 = 88.0;

fn einstein(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = 3.4 * visit.scale * visit.vary(0xE157_0001, 1.0, 0.85, 1.2);
    let step = unit * visit.vary(0xE157_0002, 1.2, 0.8, 1.6);
    let floor = unit * 2.0;
    let gap = visit.sub.pick([0.0, 0.12, 0.05]) * unit;
    // A trench of twelve units round each courtyard, as many more as the
    // layout grows.
    let width = 2.0 * (HALF + 6.0 * visit.grow) * unit;
    let top = floor + step * 12.0;
    let storey = top * visit.vary(0xE157_0003, 2.2, 1.8, 2.8) * visit.grow;
    EinsteinBlock {
        unit,
        half: HALF,
        trench: width * 0.5 - HALF * unit,
        step,
        floor,
        gap,
        salt: crate::num::low32(visit.seed) ^ 0xE157,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(
            origin,
            DVec3::new(f64::from(width), f64::from(storey), f64::from(width)),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Einstein,
        name: "Einstein Terraces",
        description: "Terraces of the hat, the one tile that covers the plane and never repeats.",
        lighting: BiomeLighting {
            // A low sun raking across the steps.
            sun_direction: [0.6, -0.5, 0.62],
            sun_color: [1.0, 0.92, 0.8],
            sun_illuminance: 22000.0,
            fill_color: [0.6, 0.68, 0.92],
            fill_illuminance: 9000.0,
            ambient_color: [0.13, 0.12, 0.13],
            ambient_brightness: 55.0,
            fog_color: [0.78, 0.72, 0.66, 0.5],
            fog_end: 8000.0,
            sky_zenith: [0.3, 0.38, 0.62],
            sky_horizon: [0.92, 0.84, 0.74],
            exposure_ev100: 10.7,
        },
    },
    archetype: Archetype::Einstein,
    far_plane: 14000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        // Sandstone: ochre terraces, the reflected hats in turquoise.
        &[
            (0.0, [0.45, 0.28, 0.16]),
            (0.75, [0.92, 0.75, 0.5]),
            (1.0, [0.2, 0.6, 0.65]),
        ],
        // Jade: green columns, the reflected ones pale gold.
        &[
            (0.0, [0.08, 0.25, 0.18]),
            (0.75, [0.45, 0.75, 0.55]),
            (1.0, [0.95, 0.85, 0.5]),
        ],
        // Neon: dark tiles, edges lit, the reflected hats hot pink.
        &[
            (0.0, [0.03, 0.03, 0.05]),
            (0.75, [0.18, 0.2, 0.3]),
            (1.0, [1.0, 0.3, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: einstein,
            block: EinsteinBlock::wgsl,
            wgsl: include_str!("einstein.wgsl"),
            entry: "einstein_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.1, 0.36]),
        saturation: sub.pick([1.05, 1.0, 1.2]),
        contrast: sub.pick([1.08, 1.05, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
