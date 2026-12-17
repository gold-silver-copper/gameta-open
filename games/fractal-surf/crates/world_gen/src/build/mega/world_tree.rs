//! World Tree: one colossal tree in a canopy of other giants.

use super::def::prelude::*;
use crate::build::volume::forest::Forest;
use crate::build::volume::sdf::Growth;
use glam::Vec3;

/// Each kit's canopy about the world tree: the canopy as it grows; a few
/// long bare boughs with small crowns; or a dense canopy of short limbs,
/// lamps of glowing fruit at its forks.
fn canopy_kit(sub: SubStyle) -> Forest {
    let canopy = Forest {
        across: 1_020.0,
        tall: 1_120.0,
        trunk: 360.0,
        growth: Growth {
            spread: 0.6,
            ratio: 0.68,
            girth: 0.08,
            twist: 0.5,
            four: true,
            square: false,
        },
        hang: false,
        heart: false,
        lamp: 0.0,
    };
    match sub {
        SubStyle::Second => Forest {
            across: 1_380.0,
            trunk: 490.0,
            growth: Growth {
                spread: 0.75,
                ratio: 0.6,
                girth: 0.06,
                four: false,
                ..canopy.growth
            },
            ..canopy
        },
        SubStyle::Third => Forest {
            across: 800.0,
            tall: 900.0,
            trunk: 240.0,
            growth: Growth {
                spread: 0.85,
                ratio: 0.7,
                ..canopy.growth
            },
            lamp: 16.0,
            ..canopy
        },
        SubStyle::First => canopy,
    }
}

/// A visit's canopy: a kit's -- its own as authored, any rolled -- grown
/// its own way (`Forest::varied`).
fn canopy_of(visit: &Visit) -> Forest {
    canopy_kit(SubStyle::at(visit.choose(
        0x7EE0_0000,
        visit.sub.index(),
        3,
    )))
    .varied(visit, 0x7EE0_0000)
}

gpu_block! {
    /// What World Tree's field reads of a visit (`world_tree.wgsl`): the
    /// canopy -- boughs of other giants branching limb into limb on every
    /// side, above and below, crown over root -- that the world tree's
    /// trunk rises through.
    struct CanopyBlock as "world_tree" {
        across: f32,
        tall: f32,
        trunk: f32,
        spread: f32,
        ratio: f32,
        girth: f32,
        twist: f32,
        lamp: f32,
        /// The visit's scale: the lamps' glow's, and the trees' before
        /// they grow.
        scale: f32,
        /// How much larger than authored its cells and trees are built
        /// (`Visit::grow`): their limbs count from the authored size.
        grow: f32,
        four: bool,
        square: bool,
        hang: bool,
        heart: bool,
        /// The trees' cells.
        cells: GpuFrame,
    }
}

fn canopy(visit: &Visit, origin: DVec3) -> GpuParams {
    let forest = canopy_of(visit);
    let g = forest.growth;
    let size = Vec3::new(forest.across, forest.tall, forest.across) * visit.layout();
    CanopyBlock {
        across: forest.across,
        tall: forest.tall,
        trunk: forest.trunk,
        spread: g.spread,
        ratio: g.ratio,
        girth: g.girth,
        twist: g.twist,
        lamp: forest.lamp,
        scale: visit.scale,
        grow: visit.grow,
        four: g.four,
        square: g.square,
        hang: forest.hang,
        heart: forest.heart,
        cells: GpuFrame::new(origin, size.as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::WorldTree,
        name: "World Tree",
        description: "One colossal tree rising out of mist.",
        lighting: BiomeLighting {
            // Late gold through a canopy: warm shafts from the side,
            // green-gold bounce, blue mist below.
            sun_direction: [0.52, -0.56, 0.64],
            sun_color: [1.0, 0.84, 0.52],
            sun_illuminance: 20_000.0,
            fill_color: [0.42, 0.6, 0.34],
            fill_illuminance: 8_000.0,
            ambient_color: [0.12, 0.14, 0.08],
            ambient_brightness: 50.0,
            fog_color: [0.42, 0.52, 0.64, 0.55],
            fog_end: 6_800.0,
            sky_zenith: [0.24, 0.36, 0.3],
            sky_horizon: [0.9, 0.78, 0.5],
            exposure_ev100: 9.3,
        },
    },
    archetype: Archetype::WorldTree,
    far_plane: 12_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.1, 0.06, 0.03]),
            (0.5, [0.35, 0.24, 0.12]),
            (1.0, [0.5, 0.7, 0.25]),
        ],
        &[
            (0.0, [0.2, 0.2, 0.18]),
            (0.5, [0.6, 0.58, 0.52]),
            (1.0, [0.2, 0.95, 0.8]),
        ],
        &[
            (0.0, [0.18, 0.05, 0.03]),
            (0.5, [0.6, 0.2, 0.08]),
            (1.0, [1.0, 0.75, 0.2]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 2.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: canopy,
            block: CanopyBlock::wgsl,
            wgsl: include_str!("world_tree.wgsl"),
            entry: "world_tree_field",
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
        bloom: 0.16,
        temperature: 0.05,
        saturation: 1.1,
        ..WorldGrade::DEFAULT
    }
}
