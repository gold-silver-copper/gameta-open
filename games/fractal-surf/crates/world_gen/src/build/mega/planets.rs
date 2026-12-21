//! A hand-shaped launch inside an endless, seed-addressed volume.
//! Only the launch uses absolute coordinates; outer worlds use local metres.

use super::def::prelude::*;
use glam::Vec4;

const AURORA: &[(f32, [f32; 3])] = &[
    (0.00, [0.09, 0.07, 0.24]),
    (0.10, [0.14, 0.23, 0.49]),
    (0.19, [0.13, 0.64, 0.77]),
    (0.27, [0.22, 0.97, 0.80]),
    (0.32, [0.96, 1.00, 0.83]),
    (0.34, [0.21, 0.07, 0.26]),
    (0.44, [0.72, 0.19, 0.37]),
    (0.55, [1.00, 0.49, 0.24]),
    (0.65, [1.00, 0.92, 0.52]),
    (0.67, [0.14, 0.10, 0.31]),
    (0.76, [0.36, 0.19, 0.62]),
    (0.86, [0.81, 0.49, 0.94]),
    (0.95, [1.00, 0.79, 0.89]),
    (1.00, [1.00, 0.98, 0.88]),
];

pub(crate) fn colours() -> crate::art::field::Palette {
    crate::art::field::Palette::new(AURORA.to_vec())
}

gpu_block! {
    struct PlanetsBlock as "planets" {
        orbits: GpuFrame,
        origin: Vec4,
        tilt: f32,
        flare: f32,
        swell: f32,
        reach: f32,
        drop: f32,
        phase: f32,
    }
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Planets,
        name: "Fractal Planets",
        description: "Ride the Mandelbrot wave into a web of interlocking fractal worlds.",
        lighting: BiomeLighting {
            sun_direction: [-0.55, -0.60, -0.58],
            sun_color: [1.0, 0.85, 0.67],
            sun_illuminance: 31_000.0,
            fill_color: [0.43, 0.60, 1.0],
            fill_illuminance: 12_000.0,
            ambient_color: [0.16, 0.21, 0.33],
            ambient_brightness: 160.0,
            fog_color: [0.21, 0.24, 0.57, 0.40],
            fog_end: 15_000.0,
            sky_zenith: [0.035, 0.07, 0.24],
            sky_horizon: [0.64, 0.33, 0.52],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Planets,
    far_plane: 20_000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [AURORA; 3],
    grade: |_| WorldGrade {
        bloom: 0.10,
        ..WorldGrade::DEFAULT
    },
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: |visit, origin| {
                PlanetsBlock {
                    orbits: GpuFrame::cubes(origin, 3584.0),
                    origin: origin.as_vec3().extend(0.0),
                    tilt: visit.vary(0xCA57_0001, 0.27, 0.15, 0.39),
                    flare: visit.vary(0xCA57_0002, 90.0, 74.0, 106.0),
                    swell: visit.vary(0xCA57_0003, 0.0, -45.0, 45.0),
                    reach: visit.vary(0xCA57_0004, 3390.0, 2540.0, 4330.0),
                    drop: visit.vary(0xCA57_0005, 1110.0, 880.0, 1500.0),
                    phase: visit.vary(0xCA57_0006, 0.0, -3.0, 3.0),
                }
                .pack()
            },
            block: PlanetsBlock::wgsl,
            wgsl: include_str!("planets.wgsl"),
            entry: "planets_field",
        },
        family: [MaterialFamily::Wet; 3],
        grow: 1.0,
    },
};
