//! Platycosms: space as the universal cover of a compact flat
//! 3-manifold -- a lattice whose cells are glued with a quarter turn, with
//! the three half-turn screws of Hantzsche and Wendt, or with a mirror --
//! and one sculpture in it, so every copy round the player is the same
//! sculpture, turned or mirrored as the manifold says (Conway & Rossetti,
//! "Describing the platycosms", 2003).

use super::def::prelude::*;
use glam::Vec3;

gpu_block! {
    /// What Platycosms' field reads of a visit (`platycosm.wgsl`): a
    /// lattice of boxes a few dozen metres across, glued as one of the
    /// compact flat 3-manifolds, and in the manifold one sculpture -- a hub
    /// and three arms of different lengths ending in a cube, a ball and a
    /// ring, a right-handed triad. Every copy the player sees is that one
    /// sculpture: up a column of the tetracosm each is turned a quarter
    /// more than the last; in the didicosm every neighbour is half-turned
    /// about another axis; in the amphicosm every other one is its mirror
    /// image, left-handed.
    ///
    /// - **Tetracosm** (`c4`, the quarter-turn space): bronze.
    /// - **Didicosm** (`c22`, Hantzsche-Wendt): marble.
    /// - **Amphicosm** (`+a1`, the first amphicosm): dark, its rings lit.
    struct PlatycosmBlock as "platycosm" {
        /// The manifold: 0 the tetracosm, 1 the didicosm, 2 the
        /// amphicosm.
        kind: u32,
        /// Where the sculpture stands in its box (a share of each side),
        /// and its arm's length, metres.
        centre: Vec3,
        size: f32,
        /// Its arm's length as authored, metres, at the visit's scale alone:
        /// the arms' and the ring's thickness are sized to it, so they keep
        /// their size when the boxes and the sculpture grow
        /// (`Interior::grow`).
        fine: f32,
        glows: bool,
        /// The boxes.
        cells: GpuFrame,
    }
}

/// Each manifold's box (sides to its width) and where the sculpture stands
/// in it, chosen so its copies in the other cosets stand at least 0.64 of
/// a box from it: the tetracosm's box is tall, its copies a quarter of it
/// apart up each column.
const MANIFOLDS: [([f64; 3], [f32; 3]); 3] = [
    ([1.0, 1.6, 1.0], [0.25, 0.1, 0.25]),
    ([1.0, 1.0, 1.0], [0.5, 0.5, 0.5]),
    ([1.0, 1.0, 1.0], [0.25, 0.25, 0.5]),
];

fn platycosm(visit: &Visit, origin: DVec3) -> GpuParams {
    // Under 100 m a box as authored, so the copies show; the boxes and the
    // sculpture are the layout (`Visit::layout`).
    let vary = visit.vary(0x91A7_0001, 1.0, 0.85, 1.05);
    let width = 62.0 * visit.layout() * vary;
    let (sides, centre) = visit.sub.pick(MANIFOLDS);
    PlatycosmBlock {
        kind: visit.sub.pick([0, 1, 2]),
        centre: Vec3::from(centre),
        // The sculpture reaches 1.35 arms from its centre: a third of a box.
        size: width * 0.24,
        fine: 62.0 * visit.scale * vary * 0.24,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(origin, DVec3::from(sides) * f64::from(width)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Platycosm,
        name: "Platycosms",
        description: "A closed flat universe: one sculpture, seen again and again, turned and mirrored.",
        lighting: BiomeLighting {
            // A single hard light, so each copy's turn reads in its shadow.
            sun_direction: [0.35, -0.8, 0.5],
            sun_color: [1.0, 0.95, 0.88],
            sun_illuminance: 26000.0,
            fill_color: [0.55, 0.62, 0.9],
            fill_illuminance: 8000.0,
            ambient_color: [0.11, 0.11, 0.13],
            ambient_brightness: 50.0,
            fog_color: [0.52, 0.55, 0.64, 0.55],
            fog_end: 4500.0,
            sky_zenith: [0.18, 0.22, 0.4],
            sky_horizon: [0.7, 0.72, 0.8],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Platycosm,
    far_plane: 12000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        // Tetracosm: bronze, the long arm dark, the tall arm bright.
        &[
            (0.0, [0.25, 0.14, 0.08]),
            (0.5, [0.7, 0.48, 0.25]),
            (1.0, [0.98, 0.85, 0.6]),
        ],
        // Didicosm: veined marble, slate to white.
        &[
            (0.0, [0.25, 0.28, 0.35]),
            (0.5, [0.7, 0.7, 0.72]),
            (1.0, [0.97, 0.95, 0.92]),
        ],
        // Amphicosm: dark iron, the rings lit magenta.
        &[
            (0.0, [0.04, 0.04, 0.05]),
            (0.6, [0.2, 0.18, 0.22]),
            (1.0, [1.0, 0.35, 0.8]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: platycosm,
            block: PlatycosmBlock::wgsl,
            wgsl: include_str!("platycosm.wgsl"),
            entry: "platycosm_field",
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
        bloom: sub.pick([0.1, 0.1, 0.36]),
        saturation: sub.pick([1.0, 0.85, 1.2]),
        contrast: sub.pick([1.05, 1.08, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
