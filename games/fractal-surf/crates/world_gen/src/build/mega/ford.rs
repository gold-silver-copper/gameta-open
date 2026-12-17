//! Ford Spheres: a sphere resting on the plane at every Gaussian rational
//! `a / b`, its radius `1 / (2 |b|^2)` -- every two of them kissing or
//! apart, never crossing -- a floor of bubbles of every size
//! (Northshield, "Ford Circles and Spheres", 2015).

use super::def::prelude::*;

gpu_block! {
    /// What Ford Spheres' field reads of a visit (`ford.wgsl`): floors
    /// stacked through space, and on each, above and below, a sphere
    /// resting at every Gaussian rational `a / b` of it, its radius
    /// `1 / (2 |b|^2)` -- the great spheres at the whole numbers, half the
    /// size between, smaller and smaller toward the floor, every two
    /// kissing or apart. The ride rolls over the bubbles and dives into the
    /// gaps to the floor.
    ///
    /// - **Pearl**: white on a dark floor.
    /// - **Mercury**: chrome.
    /// - **Lantern**: dark glass, the smallest spheres lit.
    struct FordBlock as "ford" {
        /// One unit of the plane, metres: the whole numbers' spacing.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its least spheres are as small as authored.
        grow: f32,
        /// How far apart the floors are, in units, and how thick: their
        /// authored metres at the visit's scale alone, so a floor keeps its
        /// thickness when the plane grows (`Interior::grow`).
        storey: f32,
        floor: f32,
        glows: bool,
        /// The plane's unit cells, and the floors.
        cells: GpuFrame,
    }
}

fn ford(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = 420.0 * visit.layout() * visit.vary(0xF02D_0001, 1.0, 0.8, 1.3);
    let storey = visit.vary(0xF02D_0002, 2.6, 2.2, 3.2);
    FordBlock {
        unit,
        grow: visit.grow,
        storey,
        floor: visit.vary(0xF02D_0003, 0.04, 0.02, 0.08) / visit.grow,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(
            origin,
            DVec3::new(f64::from(unit), f64::from(unit * storey), f64::from(unit)),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Ford,
        name: "Ford Spheres",
        description: "A sphere at every Gaussian fraction: floors of kissing bubbles of every size.",
        lighting: BiomeLighting {
            // A high soft light over floors of pearls.
            sun_direction: [0.25, -0.88, 0.4],
            sun_color: [1.0, 0.97, 0.93],
            sun_illuminance: 26000.0,
            fill_color: [0.8, 0.82, 0.95],
            fill_illuminance: 12000.0,
            ambient_color: [0.15, 0.15, 0.17],
            ambient_brightness: 70.0,
            fog_color: [0.82, 0.82, 0.86, 0.45],
            fog_end: 8500.0,
            sky_zenith: [0.4, 0.5, 0.75],
            sky_horizon: [0.92, 0.9, 0.9],
            exposure_ev100: 11.0,
        },
    },
    archetype: Archetype::Ford,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Pearl: white spheres on a dark floor.
        &[
            (0.0, [0.15, 0.13, 0.14]),
            (0.4, [0.8, 0.78, 0.78]),
            (1.0, [1.0, 0.98, 0.96]),
        ],
        // Mercury: chrome balls, blue below.
        &[
            (0.0, [0.1, 0.15, 0.3]),
            (0.5, [0.6, 0.65, 0.7]),
            (1.0, [0.95, 0.95, 1.0]),
        ],
        // Lantern: dark glass, the smallest spheres lit.
        &[
            (0.0, [0.03, 0.03, 0.05]),
            (0.75, [0.15, 0.12, 0.2]),
            (1.0, [1.0, 0.8, 0.45]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: ford,
            block: FordBlock::wgsl,
            wgsl: include_str!("ford.wgsl"),
            entry: "ford_field",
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
        bloom: sub.pick([0.12, 0.14, 0.34]),
        saturation: sub.pick([0.9, 0.85, 1.15]),
        ..WorldGrade::DEFAULT
    }
}
