//! Branching: a tree that branches into itself, limb into limb, down to
//! twigs the size of houses.

use super::def::prelude::*;
use crate::build::volume::forest::Forest;
use crate::build::volume::sdf::Growth;
use glam::Vec3;

/// Each kit's forest.
///
/// - **Tree**: trunks from the haze below, limbs climbing and spreading
///   four ways from every tip.
/// - **Roots**: the trees hung from the sky, their roots reaching down past
///   the ride, a lantern at every fourth fork's tips.
/// - **Coral**: limbs out of a heart in every direction, wide and short,
///   their tips glowing.
fn habit(sub: SubStyle) -> Forest {
    let growth = Growth {
        spread: 0.55,
        ratio: 0.7,
        girth: 0.07,
        twist: 0.45,
        four: true,
        square: false,
    };
    match sub {
        SubStyle::Second => Forest {
            growth: Growth {
                spread: 0.45,
                ratio: 0.72,
                ..growth
            },
            hang: true,
            lamp: 14.0,
            ..TREES
        },
        SubStyle::Third => Forest {
            across: 560.0,
            tall: 560.0,
            trunk: 120.0,
            growth: Growth {
                spread: 0.95,
                ratio: 0.62,
                girth: 0.1,
                ..growth
            },
            heart: true,
            lamp: 18.0,
            ..TREES
        },
        SubStyle::First => Forest { growth, ..TREES },
    }
}

/// The trees of the first kit, which the others vary.
const TREES: Forest = Forest {
    across: 460.0,
    tall: 640.0,
    trunk: 175.0,
    growth: Growth {
        spread: 0.0,
        ratio: 0.0,
        girth: 0.0,
        twist: 0.0,
        four: true,
        square: false,
    },
    hang: false,
    heart: false,
    lamp: 0.0,
};

/// A visit's forest: a habit -- its kit's as authored, any of the three
/// rolled, root, coral or tree -- grown its own way (`Forest::varied`).
fn forest(visit: &Visit) -> Forest {
    habit(SubStyle::at(visit.choose(
        0xB4A2_0000,
        visit.sub.index(),
        3,
    )))
    .varied(visit, 0xB4A2_0000)
}

gpu_block! {
    /// What Branching's field reads of a visit (`branching.wgsl`): the visit's
    /// forest (`forest`, `forest.wgsl`).
    struct TreesBlock as "branching" {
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
    TreesBlock {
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
        id: BiomeKit::Branching,
        name: "Branching",
        description: "A tree that branches into itself, limb into limb, down to twigs the size of houses.",
        lighting: BiomeLighting {
            // Late sun through a canopy kilometres tall: gold light, green-gold haze.
            sun_direction: [-0.62, -0.32, 0.71],
            sun_color: [1.0, 0.84, 0.58],
            sun_illuminance: 26_000.0,
            fill_color: [0.5, 0.62, 0.55],
            fill_illuminance: 6_000.0,
            ambient_color: [0.1, 0.11, 0.07],
            ambient_brightness: 55.0,
            fog_color: [0.72, 0.7, 0.5, 0.55],
            fog_end: 5_200.0,
            sky_zenith: [0.32, 0.46, 0.58],
            sky_horizon: [0.96, 0.86, 0.6],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::Branching,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.12, 0.08, 0.05]),
            (0.3, [0.32, 0.22, 0.14]),
            (0.6, [0.36, 0.55, 0.2]),
            (1.0, [0.95, 0.78, 0.3]),
        ],
        &[
            (0.0, [0.08, 0.08, 0.1]),
            (0.5, [0.4, 0.38, 0.42]),
            (1.0, [1.0, 0.85, 0.55]),
        ],
        &[
            (0.0, [0.15, 0.05, 0.1]),
            (0.5, [0.85, 0.35, 0.4]),
            (1.0, [1.0, 0.85, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: gpu,
            block: TreesBlock::wgsl,
            wgsl: include_str!("branching.wgsl"),
            entry: "branching_field",
        },
        family: [
            MaterialFamily::Bark,
            MaterialFamily::Bark,
            MaterialFamily::Organic,
        ],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        saturation: 1.05,
        temperature: 0.1,
        ..WorldGrade::DEFAULT
    }
}
