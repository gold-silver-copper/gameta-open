//! Radiolaria: chambers walled in lace, the lace's bands laced again, the
//! skeleton of a creature the size of a country.

use super::def::prelude::*;

/// How far apart the chambers' centres are, about, metres before the
/// visit's layout scale (`Visit::layout`): one to a cell of a grid,
/// jittered.
const CHAMBER: f64 = 620.0;

gpu_block! {
    /// What Radiolaria's field reads of a visit (`radiolaria.wgsl`):
    /// chambers on every side, each a Voronoi cell of a jittered grid six
    /// hundred metres across, walled by plates of lace -- each plate pierced
    /// by the openings of a grid of cells a quarter or a fifth its size,
    /// their rims kept, and each rim pierced again by cells a quarter of
    /// those -- with struts along the chambers' edges where three plates
    /// meet. Every term is a distance or never changes faster than one, so
    /// their intersection is a bound. The ride flies chamber to chamber
    /// through the plates.
    struct GrowthBlock as "radiolaria" {
        /// The chambers' walls' half thickness, the share of a lace cell its
        /// rim keeps, and the struts along the chambers' edges.
        wall: f32,
        rim: f32,
        strut: f32,
        salt: u32,
        lit: bool,
        /// The chambers' grid, and the lace's two generations' (each
        /// `finer` times finer than the chambers' as authored, at the
        /// visit's scale alone, so the lace keeps its size when the
        /// chambers grow, `Interior::grow`).
        chambers: GpuFrame,
        lace: [GpuFrame; 2],
    }
}

fn growth(visit: &Visit, origin: DVec3) -> GpuParams {
    let roll = |salt: u64| visit.roll(0x7AD1_0000 | salt);
    // - **Silica**: glass lace, broad openings, slender struts.
    // - **Bone**: thick ivory, small openings, heavy struts.
    // - **Abyss**: dark lace, its rims alight.
    let (wall, rim, strut) =
        visit
            .sub
            .pick([(11.0, 0.13, 13.0), (16.0, 0.22, 22.0), (11.0, 0.16, 16.0)]);
    let finer = f64::from(4.0 + 1.5 * roll(2));
    let period = CHAMBER * f64::from(visit.layout());
    let authored = CHAMBER * f64::from(visit.scale);
    GrowthBlock {
        wall: wall * (0.85 + 0.3 * roll(1)),
        rim: rim * (0.8 + 0.4 * roll(3)),
        strut: strut * (0.7 + 0.6 * roll(4)),
        salt: crate::num::low32(visit.seed) ^ 0x7AD1,
        lit: visit.sub == SubStyle::Third,
        chambers: GpuFrame::cubes(origin, period),
        lace: [
            GpuFrame::cubes(origin, authored / finer),
            GpuFrame::cubes(origin, authored / finer / finer),
        ],
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Radiolaria,
        name: "Radiolaria",
        description: "Inside a skeleton the size of a country: chambers walled in lace, the lace laced again.",
        lighting: BiomeLighting {
            // Light from far above, through water, blue and soft.
            sun_direction: [0.1, -0.95, 0.3],
            sun_color: [0.85, 0.95, 1.0],
            sun_illuminance: 24_000.0,
            fill_color: [0.35, 0.6, 0.75],
            fill_illuminance: 11_000.0,
            ambient_color: [0.08, 0.13, 0.16],
            ambient_brightness: 60.0,
            fog_color: [0.3, 0.55, 0.68, 0.5],
            fog_end: 8_500.0,
            sky_zenith: [0.15, 0.4, 0.6],
            sky_horizon: [0.55, 0.78, 0.85],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Radiolaria,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Silica: clear glass, faintly blue, white at the rims.
        &[
            (0.0, [0.45, 0.6, 0.7]),
            (0.4, [0.7, 0.85, 0.9]),
            (0.75, [0.88, 0.95, 0.98]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Bone: ivory, ochre in the deep lace.
        &[
            (0.0, [0.45, 0.35, 0.22]),
            (0.4, [0.78, 0.68, 0.5]),
            (0.75, [0.92, 0.88, 0.76]),
            (1.0, [0.98, 0.96, 0.9]),
        ],
        // Abyss: black lace, its rims violet and green.
        &[
            (0.0, [0.02, 0.03, 0.06]),
            (0.4, [0.08, 0.1, 0.2]),
            (0.75, [0.45, 0.2, 0.85]),
            (1.0, [0.3, 1.0, 0.7]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: growth,
            block: GrowthBlock::wgsl,
            wgsl: include_str!("radiolaria.wgsl"),
            entry: "radiolaria_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Organic,
            MaterialFamily::Organic,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.06, 0.32]),
        saturation: sub.pick([0.95, 0.95, 1.15]),
        temperature: sub.pick([-0.1, 0.06, -0.05]),
        ..WorldGrade::DEFAULT
    }
}
