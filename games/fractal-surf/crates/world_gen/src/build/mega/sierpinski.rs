//! Sierpinski: a tetrahedron of tetrahedra of tetrahedra, faces at every
//! scale.

use super::def::prelude::*;

/// One cell of the world's grid of tetrahedra, metres, before the visit's
/// layout scale (`Visit::layout`): a tetrahedron's corners at alternate
/// corners of its cell.
const TETRA_PERIOD: f64 = 800.0;

gpu_block! {
    /// What Sierpinski's field reads of a visit (`sierpinski.wgsl`): space
    /// filled with Sierpinski tetrahedra, one to each cell of a grid --
    /// corners at alternate corners of the cell, every other cell mirrored,
    /// so neighbours share their edges and the whole is one framework of
    /// faces at every scale -- the ride falling through its holes and over
    /// its faces.
    ///
    /// - **Tetrahedron**: the framework, standing.
    /// - **Hanging**: the framework hung point-down.
    /// - **Scattered**: tetrahedra apart, each tumbled its own way, in
    ///   obsidian.
    ///
    /// A rolled visit takes any of the three, and its tetrahedra may stand
    /// apart from their siblings at every fold, the framework opening into
    /// lattices of separate pieces.
    struct TetrahedraBlock as "sierpinski" {
        /// The uninterrupted landscape, centred on its own lattice.
        landscape: GpuFrame,
        joint: f32,
        fold: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// Standing (0), hanging (1) or scattered (2).
        habit: u32,
        /// How much thicker its tetrahedra stand, metres: 8, so the joints
        /// where their corners meet hold as necks to ride over, never under
        /// the coarsest chunk's cell (`thickened`).
        thick: f32,
        salt: u32,
        /// The lattice's two grids (the framework's cells are the first's).
        grid: [GpuFrame; 2],
    }
}

fn tetrahedra(visit: &Visit, origin: DVec3) -> GpuParams {
    TetrahedraBlock {
        landscape: GpuFrame::cubes(origin + DVec3::splat(768.0), 1536.0),
        joint: visit.vary(0xF01D_0002, 5.0, 4.75, 6.0),
        fold: visit.vary(0x7E7A_0002, 2.0, 2.0, 2.45),
        grow: visit.grow,
        habit: crate::num::index32(visit.choose(0x7E7A_0001, visit.sub.index(), 3)),
        thick: 8.0,
        salt: crate::num::low32(visit.seed) ^ 0x7E7A,
        grid: GpuFrame::bcc(origin, TETRA_PERIOD * f64::from(visit.layout())),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Sierpinski,
        name: "Sierpinski",
        description: "A tetrahedron of tetrahedra of tetrahedra: faces at every scale.",
        lighting: BiomeLighting {
            // Dawn over a desert of stone: pale gold faces, a coral sky.
            sun_direction: [0.7, -0.22, 0.68],
            sun_color: [1.0, 0.82, 0.62],
            sun_illuminance: 34_000.0,
            fill_color: [0.55, 0.6, 0.85],
            fill_illuminance: 8_000.0,
            ambient_color: [0.12, 0.1, 0.09],
            ambient_brightness: 55.0,
            fog_color: [0.95, 0.78, 0.66, 0.6],
            fog_end: 6_000.0,
            sky_zenith: [0.3, 0.42, 0.68],
            sky_horizon: [1.0, 0.78, 0.6],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Sierpinski,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra, crate::build::Body::Mirror],
    palettes: [
        &[
            (0.0, [0.25, 0.15, 0.1]),
            (0.5, [0.75, 0.55, 0.38]),
            (1.0, [1.0, 0.92, 0.8]),
        ],
        &[
            (0.0, [0.3, 0.3, 0.32]),
            (0.5, [0.75, 0.74, 0.72]),
            (1.0, [1.0, 0.98, 0.95]),
        ],
        &[
            (0.0, [0.04, 0.04, 0.06]),
            (0.5, [0.2, 0.18, 0.25]),
            (1.0, [0.8, 0.6, 0.9]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: tetrahedra,
            block: TetrahedraBlock::wgsl,
            wgsl: include_str!("sierpinski.wgsl"),
            entry: "sierpinski_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Rock,
            MaterialFamily::Crystal,
        ],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.1,
        temperature: 0.12,
        ..WorldGrade::DEFAULT
    }
}
