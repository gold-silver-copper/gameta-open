//! Pleat: a canyon folded from sheets of gold.

use super::def::prelude::*;

gpu_block! {
    struct PleatBlock as "pleat" {
        fans: GpuFrame,
        flare: f32,
        peak: f32,
        blade: f32,
    }
}

fn fans(visit: &Visit, origin: DVec3) -> GpuParams {
    let span = DVec3::new(896.0, 1536.0, 1536.0);
    PleatBlock {
        fans: GpuFrame::new(origin + span * 0.5, span),
        flare: visit.vary(0xFA17_0001, 36.0, 22.0, 50.0),
        peak: visit.vary(0xFA17_0002, 390.0, 290.0, 510.0),
        blade: visit.vary(0xFA17_0003, 82.0, 68.0, 96.0),
    }
    .pack()
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Pleat,
        name: "Pleat",
        description: "Race the folding ridges beneath the peaks of a city of gold.",
        lighting: BiomeLighting {
            sun_direction: [-0.81, -0.48, 0.34],
            sun_color: [1.0, 0.78, 0.47],
            sun_illuminance: 31_000.0,
            fill_color: [0.76, 0.72, 0.92],
            fill_illuminance: 11_000.0,
            ambient_color: [0.73, 0.54, 0.47],
            ambient_brightness: 1_600.0,
            fog_color: [0.63, 0.34, 0.21, 0.48],
            fog_end: 6_200.0,
            sky_zenith: [0.14, 0.065, 0.09],
            sky_horizon: [1.0, 0.59, 0.26],
            exposure_ev100: 10.0,
        },
    },
    archetype: Archetype::Pleat,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        &[
            (0.0, [0.22, 0.17, 0.22]),
            (0.47, [0.76, 0.34, 0.15]),
            (0.8, [0.99, 0.57, 0.13]),
            (1.0, [1.0, 0.93, 0.62]),
        ],
        &[
            (0.0, [0.18, 0.2, 0.26]),
            (0.47, [0.54, 0.42, 0.38]),
            (0.8, [0.87, 0.51, 0.18]),
            (1.0, [1.0, 0.9, 0.54]),
        ],
        &[
            (0.0, [0.25, 0.15, 0.2]),
            (0.47, [0.69, 0.28, 0.23]),
            (0.8, [0.89, 0.48, 0.31]),
            (1.0, [1.0, 0.92, 0.74]),
        ],
    ],
    grade: |_| WorldGrade {
        contrast: 0.98,
        bloom: 0.13,
        ..WorldGrade::DEFAULT
    },
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: fans,
            block: PleatBlock::wgsl,
            wgsl: include_str!("pleat.wgsl"),
            entry: "pleat_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};
