//! Volute: a banked orbit around a suspended citadel.

use super::def::prelude::*;

gpu_block! {
    struct VoluteBlock as "volute" {
        towers: GpuFrame,
        radius: f32,
        crown: f32,
        rise: f32,
    }
}

fn coils(visit: &Visit, origin: DVec3) -> GpuParams {
    let span = DVec3::new(2048.0, 1536.0, 1280.0);
    VoluteBlock {
        towers: GpuFrame::new(origin + span * 0.5, span),
        radius: visit.vary(0xC011_0001, 336.0, 264.0, 408.0),
        crown: visit.vary(0xC011_0002, 380.0, 250.0, 480.0),
        rise: visit.vary(0xC011_0003, 66.0, 49.0, 83.0),
    }
    .pack()
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Volute,
        name: "Volute",
        description: "A banked orbit around a suspended citadel of jade.",
        lighting: BiomeLighting {
            sun_direction: [0.5, -0.47, -0.73],
            sun_color: [0.84, 1.0, 0.97],
            sun_illuminance: 21_000.0,
            fill_color: [0.49, 0.72, 1.0],
            fill_illuminance: 9_000.0,
            ambient_color: [0.34, 0.62, 0.77],
            ambient_brightness: 1_250.0,
            fog_color: [0.09, 0.42, 0.47, 0.6],
            fog_end: 4_200.0,
            sky_zenith: [0.025, 0.11, 0.24],
            sky_horizon: [0.41, 0.93, 0.87],
            exposure_ev100: 10.1,
        },
    },
    archetype: Archetype::Volute,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        &[
            (0.0, [0.08, 0.23, 0.32]),
            (0.42, [0.08, 0.52, 0.59]),
            (0.72, [0.35, 0.88, 0.79]),
            (1.0, [1.0, 0.93, 0.76]),
        ],
        &[
            (0.0, [0.12, 0.22, 0.37]),
            (0.42, [0.19, 0.48, 0.69]),
            (0.72, [0.41, 0.84, 1.0]),
            (1.0, [0.99, 0.77, 0.93]),
        ],
        &[
            (0.0, [0.07, 0.23, 0.26]),
            (0.42, [0.08, 0.56, 0.48]),
            (0.72, [0.68, 0.96, 0.74]),
            (1.0, [1.0, 0.99, 0.89]),
        ],
    ],
    grade: |_| WorldGrade {
        bloom: 0.21,
        contrast: 0.99,
        ..WorldGrade::DEFAULT
    },
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: coils,
            block: VoluteBlock::wgsl,
            wgsl: include_str!("volute.wgsl"),
            entry: "volute_field",
        },
        family: [MaterialFamily::Crystal; 3],
        grow: 1.0,
    },
};
