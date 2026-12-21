//! Arcology: a terraced arcology climbing out of the plain in stepped tiers.

use super::def::prelude::*;
use glam::Vec3;

/// The arcology's grid: a terrace block and its half of the streets about
/// it, metres, before the visit's layout scale (`Visit::layout`) -- `y` one
/// stack of terraces. A stack holds four tiers as authored, as many more as
/// it grows, so a tier keeps its height; the towers and rings grow with the
/// block, the storeys, gardens, bridges' and rings' girth keep their size.
const TERRACE: Vec3 = Vec3::new(230.0, 240.0, 230.0);

gpu_block! {
    /// What Arcology's field reads of a visit (`arcology.wgsl`): a city
    /// built as one structure filling all of space -- terraces stacked on
    /// terraces through every height on a grid of streets, gardens on every
    /// step, sky bridges between facing terraces -- the ride falling down
    /// the streets between them.
    ///
    /// Three kits:
    /// - **Ziggurat**: broad stepped pyramids, each tier set back from the
    ///   one under it and planted on top;
    /// - **Hive**: a dense cluster of set-back towers, four to a block,
    ///   close and tall;
    /// - **Rings**: slimmer terraces, and in the streets habitat rings
    ///   standing on edge, which the ride flies through.
    ///
    /// A rolled visit takes any of the three, its terraces broader or
    /// slimmer and set back more or less, its stacks taller or squatter, its
    /// bridges and rings fewer or more.
    struct TerracesBlock as "arcology" {
        /// How broad the terraces are, how far each tier is set back, and
        /// the share of streets bridged and ringed.
        broad: f32,
        setback: f32,
        bridges: f32,
        rings: f32,
        salt: u32,
        /// The kit (its index).
        kit: u32,
        /// How much larger than authored the blocks are built
        /// (`Visit::grow`): a stack takes as many more tiers.
        grow: f32,
        /// The blocks.
        blocks: GpuFrame,
    }
}

fn terraces(visit: &Visit, origin: DVec3) -> GpuParams {
    let stack = Vec3::new(1.0, visit.vary(0xA2C0_0001, 1.0, 0.8, 1.2), 1.0);
    TerracesBlock {
        broad: visit.vary(0xA2C0_0003, 1.0, 0.75, 1.1),
        setback: visit.vary(0xA2C0_0004, 0.17, 0.1, 0.22),
        bridges: visit.vary(0xA2C0_0005, 0.22, 0.08, 0.35),
        rings: visit.vary(0xA2C0_0006, 0.35, 0.15, 0.6),
        salt: crate::num::low32(visit.seed) ^ 0xA2C0,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0xA2C0_0002, visit.sub.index(), 3)).index(),
        ),
        grow: visit.grow,
        blocks: GpuFrame::new(origin, (TERRACE * stack * visit.layout()).as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Arcology,
        name: "Arcology",
        description: "A terraced arcology climbing out of the plain in stepped tiers.",
        lighting: BiomeLighting {
            // A hot golden afternoon: the terraces lit along their
            // edges, deep teal shade under the sky bridges.
            sun_direction: [-0.66, -0.4, 0.63],
            sun_color: [1.0, 0.84, 0.6],
            sun_illuminance: 24_000.0,
            fill_color: [0.38, 0.62, 0.66],
            fill_illuminance: 6_500.0,
            ambient_color: [0.12, 0.1, 0.08],
            ambient_brightness: 46.0,
            fog_color: [0.7, 0.6, 0.48, 0.5],
            fog_end: 11_000.0,
            sky_zenith: [0.14, 0.34, 0.48],
            sky_horizon: [0.96, 0.8, 0.58],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Arcology,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.3, 0.14, 0.08]),
            (0.5, [0.78, 0.46, 0.3]),
            (1.0, [0.3, 0.78, 0.74]),
        ],
        &[
            (0.0, [0.18, 0.28, 0.14]),
            (0.5, [0.84, 0.84, 0.78]),
            (1.0, [0.98, 0.98, 0.94]),
        ],
        &[
            (0.0, [0.06, 0.06, 0.08]),
            (0.5, [0.32, 0.3, 0.3]),
            (1.0, [1.0, 0.72, 0.36]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Windows,
            scale: 4.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: terraces,
            block: TerracesBlock::wgsl,
            wgsl: include_str!("arcology.wgsl"),
            entry: "arcology_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    let s = sub.step();
    WorldGrade {
        bloom: 0.12 + 0.03 * s,
        temperature: 0.08,
        saturation: 1.08,
        ..WorldGrade::DEFAULT
    }
}
