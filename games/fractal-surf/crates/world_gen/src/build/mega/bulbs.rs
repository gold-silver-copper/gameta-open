//! Mandelbulb: continents of the 3D Mandelbrot set adrift in a deep sky.

use super::def::prelude::*;

/// How far apart the bulbs stand, metres, before the visit's layout scale
/// (`Visit::layout`): one to a cell of each grid of a body-centred lattice.
const BULB_PERIOD: f64 = 820.0;

/// How far a bulb reaches from its centre, in periods: nearly to its
/// neighbours.
const BULB_REACH: f32 = 0.48;

gpu_block! {
    /// What Mandelbulb's field reads of a visit (`bulbs.wgsl`): bulbs of the
    /// 3D Mandelbrot set packed on every side, above as below -- each turned
    /// its own way -- the ride threading the gulfs between them, every
    /// whorl standing in the light, and the deepest folds of each glowing.
    ///
    /// - **Classic**: power 8, the bulb as it is drawn in every book.
    /// - **Smooth**: power 4 and 5, rounder, lobed like fruit.
    /// - **Thorned**: power 10 to 12, all spines and crowns.
    ///
    /// Each visit rolls the bulbs' powers, how near they stand to their
    /// neighbours, how much their sizes differ, and how deep their glow
    /// runs.
    struct BulbsBlock as "bulbs" {
        /// The uninterrupted landscape, centred on its own lattice.
        landscape: GpuFrame,
        /// How far a bulb reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The least power of its bulbs and how many powers above it they
        /// spread over: its kit's as authored, any from 3 to 12 rolled.
        least: f32,
        spread: f32,
        sizes: f32,
        deep: f32,
        /// How thick its thinnest buds and whorls stand, metres: 10, to
        /// ride along and hook, and never under the coarsest chunk's cell
        /// (8 m), so every chunk draws them whole (`thickened`).
        thick: f32,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn bulbs(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = BULB_PERIOD * f64::from(visit.layout());
    let authored = match visit.sub {
        SubStyle::First => (8, 1),
        SubStyle::Second => (4, 2),
        SubStyle::Third => (10, 3),
    };
    let least = visit.choose(0xB0B5_0001, authored.0 - 3, 8) + 3;
    let spread = visit.choose(0xB0B5_0002, authored.1 - 1, 3) + 1;
    BulbsBlock {
        landscape: super::landscape(visit, origin, 300.0, 282.0, 322.0),
        radius: crate::num::narrow(period) * visit.vary(0xB0B5_0003, BULB_REACH, 0.4, BULB_REACH),
        grow: visit.grow,
        least: crate::num::count(least),
        spread: crate::num::count(spread),
        sizes: visit.vary(0xB0B5_0004, 0.15, 0.05, 0.3),
        deep: visit.vary(0xB0B5_0005, 0.5, 0.3, 0.65),
        thick: 10.0,
        salt: crate::num::low32(visit.seed) ^ 0xB0B5,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Bulbs,
        name: "Mandelbulb",
        description: "Continents of the 3D Mandelbrot set adrift in a deep sky.",
        lighting: BiomeLighting {
            // A cold high light raking the whorls, a warm bounce under them.
            sun_direction: [0.45, -0.62, 0.64],
            sun_color: [1.0, 0.94, 0.86],
            sun_illuminance: 30_000.0,
            fill_color: [0.85, 0.55, 0.62],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.1, 0.16],
            ambient_brightness: 50.0,
            fog_color: [0.42, 0.5, 0.78, 0.55],
            fog_end: 9_000.0,
            sky_zenith: [0.05, 0.08, 0.2],
            sky_horizon: [0.5, 0.58, 0.85],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Bulbs,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Bulb, crate::build::Body::Spheres],
    palettes: [
        // Bone and ivory under a blue sky.
        &[
            (0.0, [0.18, 0.12, 0.1]),
            (0.45, [0.7, 0.6, 0.5]),
            (1.0, [1.0, 0.95, 0.86]),
        ],
        // Verdigris and copper.
        &[
            (0.0, [0.08, 0.16, 0.14]),
            (0.5, [0.22, 0.55, 0.48]),
            (1.0, [0.95, 0.62, 0.38]),
        ],
        // Obsidian with violet fire in its crowns.
        &[
            (0.0, [0.03, 0.02, 0.05]),
            (0.55, [0.25, 0.12, 0.35]),
            (1.0, [0.95, 0.55, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: bulbs,
            block: BulbsBlock::wgsl,
            wgsl: include_str!("bulbs.wgsl"),
            entry: "bulbs_field",
        },
        family: [MaterialFamily::Organic; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.1, 0.22]),
        saturation: 1.05,
        temperature: -0.04,
        ..WorldGrade::DEFAULT
    }
}
