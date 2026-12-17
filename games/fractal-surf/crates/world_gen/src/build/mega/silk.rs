//! Silk: a rolling river of half-pipes under tilted bows.

use super::def::prelude::*;

gpu_block! {
    struct SilkBlock as "silk" {
        loom: GpuFrame,
        bend: f32,
        swell: f32,
        split: f32,
    }
}

fn sheets(visit: &Visit, origin: DVec3) -> GpuParams {
    let span = DVec3::new(896.0, 1536.0, 2048.0);
    SilkBlock {
        loom: GpuFrame::new(origin + span * 0.5, span),
        bend: visit.vary(0x511C_0001, 65.0, 40.0, 90.0),
        // A level carve should not run out of bank on every rise.
        // Keep the full trough-to-peak excursion within even the low spine.
        swell: visit.vary(0x511C_0002, 13.0, 8.0, 18.0),
        split: visit.vary(0x511C_0003, 44.0, 36.0, 52.0),
    }
    .pack()
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Silk,
        name: "Silk",
        description: "Sweep under the bows and climb the far bank of a river of silk.",
        lighting: BiomeLighting {
            sun_direction: [-0.6, -0.63, 0.49],
            sun_color: [1.0, 0.83, 0.74],
            sun_illuminance: 29_000.0,
            fill_color: [0.48, 0.75, 1.0],
            fill_illuminance: 10_000.0,
            ambient_color: [0.58, 0.52, 0.78],
            ambient_brightness: 1_100.0,
            fog_color: [0.65, 0.71, 0.98, 0.55],
            fog_end: 5_500.0,
            sky_zenith: [0.14, 0.07, 0.38],
            sky_horizon: [1.0, 0.52, 0.69],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::Silk,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        &[
            (0.0, [0.24, 0.19, 0.43]),
            (0.34, [0.53, 0.31, 0.76]),
            (0.65, [0.96, 0.33, 0.57]),
            (1.0, [1.0, 0.93, 0.69]),
        ],
        &[
            (0.0, [0.28, 0.17, 0.39]),
            (0.34, [0.36, 0.34, 0.76]),
            (0.65, [0.73, 0.46, 0.99]),
            (1.0, [1.0, 0.9, 0.89]),
        ],
        &[
            (0.0, [0.33, 0.15, 0.36]),
            (0.34, [0.76, 0.24, 0.48]),
            (0.65, [0.98, 0.49, 0.38]),
            (1.0, [1.0, 0.94, 0.79]),
        ],
    ],
    grade: |_| WorldGrade {
        bloom: 0.23,
        contrast: 0.99,
        ..WorldGrade::DEFAULT
    },
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: sheets,
            block: SilkBlock::wgsl,
            wgsl: include_str!("silk.wgsl"),
            entry: "silk_field",
        },
        family: [MaterialFamily::Paper; 3],
        grow: 1.0,
    },
};
