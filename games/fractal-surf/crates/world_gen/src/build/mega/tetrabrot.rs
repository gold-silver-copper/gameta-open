//! Tetrabrot: the Mandelbrot set of the bicomplex numbers, sliced to three
//! dimensions -- in the bicomplex number's idempotent coordinates it is two
//! Mandelbrot sets at once, so its slices are blocky, orthogonal crystals
//! (Rochon 2000; Martineau and Rochon 2005).

use super::def::prelude::*;

gpu_block! {
    /// What Tetrabrot's field reads of a visit (`tetrabrot.wgsl`): crystals
    /// on every side, each a 3D slice of the bicomplex Mandelbrot set -- the
    /// `c = c1 + c2 j` whose orbit under `z^2 + c` stays bounded, which in
    /// idempotent coordinates is a pair of Mandelbrot sets at right angles,
    /// so the slice is the classic set's cardioids and bulbs crossed with
    /// themselves into stepped, orthogonal crystal.
    ///
    /// - **Quartz**: clear crystal.
    /// - **Bismuth**: iridescent stepped growth.
    /// - **Obsidian**: black, its edges red-hot.
    struct TetraBlock as "tetrabrot" {
        /// How far a crystal reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// Where the slice cuts the fourth axis, and the power.
        slice: f32,
        power: f32,
        /// How thick its thinnest lobes and filaments stand, metres: 10, to
        /// ride along and hook, and never under the coarsest chunk's cell
        /// (8 m), so every chunk draws them whole (`thickened`).
        thick: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn tetras(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 860.0 * f64::from(visit.layout());
    TetraBlock {
        radius: crate::num::narrow(period) * 0.47,
        grow: visit.grow,
        slice: visit.vary(0x7E7B_0001, 0.0, -0.6, 0.6),
        power: crate::num::count(visit.choose(0x7E7B_0002, 0, 2) + 2),
        thick: 10.0,
        salt: crate::num::low32(visit.seed) ^ 0x7E7B,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Tetrabrot,
        name: "Tetrabrot",
        description: "The bicomplex Mandelbrot set: orthogonal crystals of the classic set.",
        lighting: BiomeLighting {
            // A clean cold light, crisp shadows on the crystal steps.
            sun_direction: [-0.5, -0.7, 0.5],
            sun_color: [0.95, 0.97, 1.0],
            sun_illuminance: 26000.0,
            fill_color: [0.7, 0.8, 1.0],
            fill_illuminance: 10000.0,
            ambient_color: [0.12, 0.13, 0.16],
            ambient_brightness: 60.0,
            fog_color: [0.6, 0.66, 0.78, 0.5],
            fog_end: 8500.0,
            sky_zenith: [0.18, 0.26, 0.5],
            sky_horizon: [0.75, 0.8, 0.9],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Tetrabrot,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Quartz: clear crystal, violet in its depths.
        &[
            (0.0, [0.3, 0.2, 0.5]),
            (0.5, [0.8, 0.8, 0.92]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Bismuth: iridescent steps.
        &[
            (0.0, [0.6, 0.3, 0.7]),
            (0.33, [0.2, 0.5, 0.9]),
            (0.66, [0.3, 0.9, 0.6]),
            (1.0, [1.0, 0.8, 0.3]),
        ],
        // Obsidian: black crystal, its edges red-hot.
        &[
            (0.0, [0.02, 0.02, 0.03]),
            (0.75, [0.12, 0.1, 0.12]),
            (1.0, [1.0, 0.3, 0.15]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: tetras,
            block: TetraBlock::wgsl,
            wgsl: include_str!("tetrabrot.wgsl"),
            entry: "tetrabrot_field",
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
        bloom: sub.pick([0.12, 0.16, 0.3]),
        saturation: sub.pick([0.95, 1.2, 1.1]),
        ..WorldGrade::DEFAULT
    }
}
