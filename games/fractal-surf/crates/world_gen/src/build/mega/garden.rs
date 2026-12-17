//! Fractal Garden: trees, ferns and walls that are themselves again, smaller.

use super::def::prelude::*;
use crate::build::volume::forest::Forest;
use crate::build::volume::sdf::Growth;
use glam::Vec3;

/// Each kit's forest.
///
/// - **Pythagoras**: the Pythagoras tree -- a block with two smaller blocks
///   on the sides of a right triangle on its top, and so on -- each
///   generation turned a quarter about its own axis so it fills space, not
///   a plane. Blossom at the tips.
/// - **Fern**: fronds -- a stem, the frond again at its end a little
///   smaller and curled to one side, and so on -- arching over the ride.
/// - **Thicket**: four thin limbs from every tip, turned hard, a tangle of
///   briars on every side.
fn habit(sub: SubStyle) -> Forest {
    match sub {
        SubStyle::Second => Forest {
            across: 300.0,
            tall: 560.0,
            trunk: 150.0,
            growth: Growth {
                spread: 0.32,
                ratio: 0.8,
                girth: 0.05,
                twist: 0.25,
                four: false,
                square: false,
            },
            hang: false,
            heart: false,
            lamp: 0.0,
        },
        SubStyle::Third => Forest {
            across: 280.0,
            tall: 440.0,
            trunk: 115.0,
            growth: Growth {
                spread: 0.9,
                ratio: 0.68,
                girth: 0.06,
                twist: 1.1,
                four: true,
                square: false,
            },
            hang: false,
            heart: false,
            lamp: 0.0,
        },
        SubStyle::First => Forest {
            across: 330.0,
            tall: 560.0,
            trunk: 140.0,
            growth: Growth {
                spread: std::f32::consts::FRAC_PI_4,
                ratio: std::f32::consts::FRAC_1_SQRT_2,
                girth: 0.22,
                twist: std::f32::consts::FRAC_PI_2,
                four: false,
                square: true,
            },
            hang: false,
            heart: false,
            lamp: 12.0,
        },
    }
}

/// A visit's forest: a habit -- its kit's as authored, any of the three
/// rolled, Pythagoras tree, fern or thicket -- grown its own way (`Forest::varied`).
fn forest(visit: &Visit) -> Forest {
    habit(SubStyle::at(visit.choose(
        0x6A4D_0000,
        visit.sub.index(),
        3,
    )))
    .varied(visit, 0x6A4D_0000)
}

gpu_block! {
    /// What Fractal Garden's field reads of a visit (`garden.wgsl`): the visit's
    /// forest (`forest`, `forest.wgsl`).
    struct GardenBlock as "garden" {
        across: f32,
        tall: f32,
        trunk: f32,
        lamp: f32,
        /// The visit's scale: the lamps' glow's, and the trees' before
        /// they grow.
        scale: f32,
        /// How much larger than authored its cells and trees are built
        /// (`Visit::grow`): their limbs count from the authored size.
        grow: f32,
        spread: f32,
        ratio: f32,
        girth: f32,
        twist: f32,
        hang: bool,
        heart: bool,
        four: bool,
        square: bool,
        /// The forest's cells.
        cells: GpuFrame,
    }
}

fn gpu(visit: &Visit, origin: DVec3) -> GpuParams {
    let forest = forest(visit);
    let g = forest.growth;
    let size = Vec3::new(forest.across, forest.tall, forest.across) * visit.layout();
    GardenBlock {
        across: forest.across,
        tall: forest.tall,
        trunk: forest.trunk,
        lamp: forest.lamp,
        scale: visit.scale,
        grow: visit.grow,
        spread: g.spread,
        ratio: g.ratio,
        girth: g.girth,
        twist: g.twist,
        hang: forest.hang,
        heart: forest.heart,
        four: g.four,
        square: g.square,
        cells: GpuFrame::new(origin, size.as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Garden,
        name: "Fractal Garden",
        description: "A garden grown from rules: Pythagoras trees, Barnsley ferns and dragon walls.",
        lighting: BiomeLighting {
            // A soft morning in a walled garden: low gold sun, green-blue shade.
            sun_direction: [-0.55, -0.4, 0.73],
            sun_color: [1.0, 0.88, 0.7],
            sun_illuminance: 28_000.0,
            fill_color: [0.55, 0.7, 0.65],
            fill_illuminance: 8_000.0,
            ambient_color: [0.1, 0.12, 0.1],
            ambient_brightness: 55.0,
            fog_color: [0.75, 0.82, 0.78, 0.55],
            fog_end: 9_000.0,
            sky_zenith: [0.35, 0.5, 0.7],
            sky_horizon: [0.95, 0.86, 0.8],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Garden,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali, crate::build::Body::Tetra],
    palettes: [
        // Pale stone to blossom.
        &[
            (0.0, [0.25, 0.2, 0.18]),
            (0.45, [0.72, 0.66, 0.58]),
            (0.8, [0.95, 0.75, 0.78]),
            (1.0, [1.0, 0.6, 0.7]),
        ],
        // Fern green, from the dark of the stem.
        &[
            (0.0, [0.05, 0.1, 0.05]),
            (0.4, [0.16, 0.36, 0.12]),
            (0.75, [0.45, 0.68, 0.22]),
            (1.0, [0.85, 0.95, 0.45]),
        ],
        // Terracotta and jade.
        &[
            (0.0, [0.25, 0.1, 0.06]),
            (0.45, [0.72, 0.38, 0.22]),
            (0.75, [0.3, 0.62, 0.52]),
            (1.0, [0.7, 0.95, 0.8]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: gpu,
            block: GardenBlock::wgsl,
            wgsl: include_str!("garden.wgsl"),
            entry: "garden_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Organic,
            MaterialFamily::Bark,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.14, 0.06, 0.08]),
        saturation: 1.06,
        temperature: 0.06,
        ..WorldGrade::DEFAULT
    }
}
