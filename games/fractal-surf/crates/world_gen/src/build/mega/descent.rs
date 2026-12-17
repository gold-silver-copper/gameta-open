//! Recursive Descent: a hall holding a smaller copy of itself, and that one
//! another, each falling into the next.

use super::def::prelude::*;

/// One period of the cathedral, metres, before the visit's layout scale
/// (`Visit::layout`): its greatest halls about half of it across.
const NAVE_PERIOD: f32 = 2_400.0;

gpu_block! {
    /// What Recursive Descent's field reads of a visit (`descent.wgsl`): a
    /// cathedral filling all space -- halls vaulted on every axis, and in
    /// every pier between them smaller halls vaulted the same, and in theirs
    /// smaller again -- so the hall the ride is in always holds the next,
    /// smaller, and the ride falls from one into it. The keystones of the
    /// greatest vaults are lit.
    struct VaultsBlock as "descent" {
        /// How wide a hall's vault is to its cell, by kit as authored, any
        /// width from slit to cavern rolled.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The cathedral's periods.
        periods: GpuFrame,
    }
}

fn vaults(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = NAVE_PERIOD * visit.vary(0xDE5C_0002, 1.0, 0.8, 1.25) * visit.layout();
    VaultsBlock {
        radius: visit.vary(0xDE5C_0001, visit.sub.pick([0.55, 0.62, 0.48]), 0.42, 0.68),
        grow: visit.grow,
        periods: GpuFrame::cubes(origin, f64::from(period)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Descent,
        name: "Recursive Descent",
        description: "A structure holding a smaller copy of itself, and that one another: the ride falls into each.",
        lighting: BiomeLighting {
            // A cathedral's light: cool stone, a high window's sun, a violet hush below.
            sun_direction: [0.3, -0.82, 0.48],
            sun_color: [1.0, 0.95, 0.88],
            sun_illuminance: 30_000.0,
            fill_color: [0.55, 0.5, 0.75],
            fill_illuminance: 7_000.0,
            ambient_color: [0.09, 0.08, 0.12],
            ambient_brightness: 50.0,
            fog_color: [0.62, 0.58, 0.74, 0.5],
            fog_end: 5_000.0,
            sky_zenith: [0.18, 0.16, 0.3],
            sky_horizon: [0.78, 0.72, 0.86],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Descent,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.2, 0.18, 0.22]),
            (0.5, [0.62, 0.58, 0.6]),
            (1.0, [0.95, 0.9, 0.85]),
        ],
        &[
            (0.0, [0.12, 0.14, 0.18]),
            (0.5, [0.45, 0.5, 0.58]),
            (1.0, [0.9, 0.92, 1.0]),
        ],
        &[
            (0.0, [0.12, 0.1, 0.08]),
            (0.5, [0.5, 0.4, 0.3]),
            (1.0, [0.95, 0.75, 0.45]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: vaults,
            block: VaultsBlock::wgsl,
            wgsl: include_str!("descent.wgsl"),
            entry: "descent_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.15,
        saturation: 0.9,
        temperature: -0.05,
        ..WorldGrade::DEFAULT
    }
}
