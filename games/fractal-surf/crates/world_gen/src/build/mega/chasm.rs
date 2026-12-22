//! The Chasm. Descend from the Villarceau circles of a huge torus,
//! through a suspended nave, into a quasiperiodic cave system.

use super::def::prelude::*;

const ENAMEL: &[(f32, [f32; 3])] = &[
    (0.00, [0.19, 0.14, 0.37]),
    (0.10, [0.78, 0.14, 0.30]),
    (0.22, [1.00, 0.66, 0.31]),
    (0.30, [1.00, 0.96, 0.68]),
    (0.34, [0.14, 0.19, 0.34]),
    (0.49, [0.31, 0.50, 0.78]),
    (0.58, [0.86, 0.98, 1.00]),
    (0.65, [1.00, 0.52, 0.18]),
    (0.69, [0.11, 0.08, 0.28]),
    (0.77, [0.41, 0.13, 0.67]),
    (0.89, [0.08, 0.73, 0.76]),
    (1.00, [0.78, 1.00, 0.67]),
];

pub(crate) fn colours() -> crate::art::field::Palette {
    crate::art::field::Palette::new(ENAMEL.to_vec())
}

gpu_block! {
    struct ChasmBlock as "chasm" {
        gallery: GpuFrame,
        stone: GpuFrame,
        water: GpuFrame,
    }
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Chasm,
        name: "The Chasm",
        description: "Swing round linked suns, slide down the rose vaults, dive into luminous caves.",
        lighting: BiomeLighting {
            sun_direction: [-0.56, -0.71, 0.43],
            sun_color: [1.0, 0.88, 0.72],
            sun_illuminance: 29_000.0,
            fill_color: [0.43, 0.64, 1.0],
            fill_illuminance: 12_000.0,
            ambient_color: [0.22, 0.15, 0.32],
            ambient_brightness: 140.0,
            fog_color: [0.28, 0.31, 0.74, 0.65],
            fog_end: 4_000.0,
            sky_zenith: [0.04, 0.12, 0.35],
            sky_horizon: [0.82, 0.44, 0.40],
            exposure_ev100: 10.5,
        },
    },
    archetype: Archetype::Chasm,
    far_plane: 10_000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [ENAMEL; 3],
    grade: |_| WorldGrade::DEFAULT,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: |visit, origin| {
                let grow = f64::from(visit.grow);
                let period = 160. * grow;
                ChasmBlock {
                    // The home cell's centre is 80 m ahead of the lip.
                    gallery: GpuFrame::cubes(
                        origin + DVec3::new(112., 112., 192.) * grow,
                        224. * grow,
                    ),
                    stone: GpuFrame::cubes(origin, 3. * period),
                    water: GpuFrame::cubes(origin, period * std::f64::consts::GOLDEN_RATIO),
                }
                .pack()
            },
            block: ChasmBlock::wgsl,
            wgsl: include_str!("chasm.wgsl"),
            entry: "chasm_field",
        },
        family: [MaterialFamily::Wet; 3],
        grow: 1.0,
    },
};
