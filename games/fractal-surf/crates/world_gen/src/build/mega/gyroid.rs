//! Gyroid: a labyrinth of triply periodic walls with no straight line on them.

use super::def::prelude::*;
use crate::build::volume::sdf::Tpms;

/// How long one period of the labyrinth is, metres, before the visit's
/// layout scale (`Visit::layout`): a tunnel about a third of it across.
const PERIOD: f32 = 420.0;

gpu_block! {
    /// What Gyroid's field reads of a visit (`gyroid.wgsl`): the ride
    /// threads one of the two labyrinths a gyroid splits space into, its
    /// walls curving everywhere, and the walls pierced by a gyroid a quarter
    /// the size -- a labyrinth in the labyrinth's walls, where the cell
    /// resolves it.
    struct LabyrinthBlock as "gyroid" {
        islands: GpuFrame,
        period: f32,
        /// The wall's thickness, metres: a share of the period as
        /// authored, at the visit's scale alone, so the walls keep their
        /// thickness when the labyrinth grows (`Interior::grow`). And how
        /// much of the wall the finer labyrinth eats away.
        wall: f32,
        pierce: f32,
        /// The surface's level.
        level: f32,
        /// The finer labyrinth's period: a whole number of them to the
        /// greater's, so both fold alike, that number as many times more
        /// as the labyrinth grows, so its holes keep about their authored
        /// size.
        fine: f32,
        /// The surface it is walled by (`Tpms::code`).
        kind: u32,
        glass: bool,
        /// The cells it folds into, two periods a side.
        cells: GpuFrame,
    }
}

/// Each kit's labyrinth:
///
/// - **Bone**: thin white walls, pierced through.
/// - **Stone**: thick walls, heavy as masonry, barely pierced.
/// - **Glass**: thin walls of lit glass, glowing round their holes.
///
/// A rolled visit takes any wall and piercing between, and may be walled by
/// Schwarz's P or D surface instead, its labyrinths unequal, its period
/// longer or shorter and the finer labyrinth a third to a fifth of it.
fn labyrinth(visit: &Visit, origin: DVec3) -> GpuParams {
    const SURFACES: [Tpms; 3] = [Tpms::Gyroid, Tpms::Primitive, Tpms::Diamond];
    // Never denser than 0.7 of the authored period: the visit's scale and
    // its own roll at their least drew twice the labyrinth, 20 ms a frame.
    let stretch = visit.vary(0x6720_0005, 1.0, 0.75, 1.35);
    let period = (PERIOD * visit.layout() * stretch).max(PERIOD * 0.7);
    // The period as authored, which the walls are sized to.
    let authored = (PERIOD * visit.scale * stretch).max(PERIOD * 0.7);
    let (wall, pierce) = visit.sub.pick([(0.07, 0.6), (0.14, 0.55), (0.06, 0.7)]);
    let finer = crate::num::count(visit.choose(0x6720_0006, 1, 3) + 3);
    LabyrinthBlock {
        islands: super::atlas::islands(origin, visit),
        period,
        wall: authored * visit.vary(0x6720_0001, wall, 0.05, 0.16),
        pierce: visit.vary(0x6720_0002, pierce, 0.5, 0.75),
        level: visit.vary(0x6720_0004, 0.0, -0.35, 0.35),
        fine: period / crate::num::count(crate::num::round_usize(finer * visit.grow).max(1)),
        kind: SURFACES
            .get(visit.choose(0x6720_0003, 0, SURFACES.len()))
            .copied()
            .unwrap_or(Tpms::Gyroid)
            .code(),
        glass: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, f64::from(period) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Gyroid,
        name: "Gyroid",
        description: "Two labyrinths interlaced: walls of a surface with no straight line on it.",
        lighting: BiomeLighting {
            // A clean high noon in a white void: the walls cast long curved shade.
            sun_direction: [0.35, -0.8, 0.48],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 34_000.0,
            fill_color: [0.6, 0.7, 0.9],
            fill_illuminance: 8_000.0,
            ambient_color: [0.12, 0.12, 0.14],
            ambient_brightness: 60.0,
            fog_color: [0.8, 0.84, 0.9, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.32, 0.48, 0.75],
            sky_horizon: [0.86, 0.9, 0.95],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::Gyroid,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali, crate::build::Body::Spheres],
    palettes: [
        &[
            (0.0, [0.35, 0.33, 0.32]),
            (0.5, [0.8, 0.78, 0.74]),
            (1.0, [1.0, 0.98, 0.94]),
        ],
        &[
            (0.0, [0.2, 0.16, 0.14]),
            (0.5, [0.55, 0.45, 0.38]),
            (1.0, [0.86, 0.78, 0.66]),
        ],
        &[
            (0.0, [0.02, 0.08, 0.12]),
            (0.5, [0.1, 0.45, 0.55]),
            (1.0, [0.55, 1.0, 0.95]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: labyrinth,
            block: LabyrinthBlock::wgsl,
            wgsl: include_str!("gyroid.wgsl"),
            entry: "gyroid_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Rock,
            MaterialFamily::Built,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.05, 0.25]),
        ..WorldGrade::DEFAULT
    }
}
