//! Mixed Atlas: a single continuous field with frontiers at hook scale.
//! The survey map's 2.2 km regions are great for vistas but a long way
//! apart on foot. Give the islands a common tide and an open sky instead.

use super::def::prelude::*;

// Group colours by silhouette. The connectors traverse the same scale.
const LAGOON: &[(f32, [f32; 3])] = &[
    (0.0, [0.14, 0.17, 0.34]),
    (0.17, [0.22, 0.45, 0.59]),
    (0.33, [0.13, 0.87, 0.77]),
    (0.42, [0.90, 0.99, 0.80]),
    (0.54, [0.44, 0.38, 0.72]),
    (0.64, [0.86, 0.77, 1.00]),
    (0.72, [0.63, 0.21, 0.36]),
    (0.83, [1.00, 0.52, 0.32]),
    (1.0, [1.00, 0.96, 0.73]),
];

/// The coast ramps share endpoints: ivory through amber to wet earth,
/// up through leaf greens, then a cold indigo-to-silver scale.
pub(crate) fn colours() -> crate::art::field::Palette {
    let coast = [
        (0.63, [1.0, 0.40, 0.10]),
        (0.70, [0.21, 0.12, 0.16]),
        (0.77, [0.12, 0.51, 0.29]),
        (0.84, [0.94, 1.0, 0.48]),
        (0.86, [0.12, 0.12, 0.38]),
        (0.92, [0.43, 0.68, 0.98]),
        (1.0, [0.92, 1.0, 1.0]),
    ];
    crate::art::field::Palette::new(
        LAGOON
            .iter()
            .map(|&(at, rgb)| (at * 0.56, rgb))
            .chain(coast)
            .collect(),
    )
}

pub(super) fn islands(origin: DVec3, visit: &Visit) -> GpuFrame {
    // Offset the launch towards the forward lip of its island.
    // --grow changes the spacing, not the radii of the bodies. The
    // shader recovers the factor from this frame's physical period.
    let grow = f64::from(visit.grow);
    GpuFrame::cubes(origin + DVec3::new(112., 148., 40.) * grow, 224. * grow)
}

gpu_block! {
    struct AtlasBlock as "atlas" {
        islands: GpuFrame,
    }
}

pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Atlas,
        name: "Mixed Atlas",
        description: "Dive through a gyroid, swing under a reef and skim a sea of pearls.",
        lighting: BiomeLighting {
            sun_direction: [-0.74, -0.44, 0.5],
            sun_color: [1.0, 0.86, 0.65],
            sun_illuminance: 32_000.0,
            fill_color: [0.58, 0.74, 0.97],
            fill_illuminance: 10_000.0,
            ambient_color: [0.19, 0.21, 0.33],
            ambient_brightness: 120.0,
            fog_color: [0.50, 0.63, 0.82, 0.6],
            fog_end: 3_100.0,
            sky_zenith: [0.07, 0.17, 0.37],
            sky_horizon: [0.97, 0.73, 0.55],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Atlas,
    far_plane: 10_000.0,
    bodies: &[crate::build::Body::Mirror, crate::build::Body::Spheres],
    palettes: [LAGOON; 3],
    grade: |_| WorldGrade {
        bloom: 0.11,
        ..WorldGrade::DEFAULT
    },
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: |visit, origin| {
                AtlasBlock {
                    islands: islands(origin, visit),
                }
                .pack()
            },
            block: AtlasBlock::wgsl,
            wgsl: include_str!("coasts.wgsl"),
            entry: "atlas_field",
        },
        family: [MaterialFamily::Wet; 3],
        grow: 1.0,
    },
};
