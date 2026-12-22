//! Inverted City: a city hanging upside down from the sky, its lights below
//! you.

use super::def::prelude::*;
use glam::Vec3;

/// The hanging city's grid: one block of land and the drop under it,
/// metres, before the visit's layout scale (`Visit::layout`). Its towers,
/// their tiers and the rings of light grow with it; the land's slab, the
/// storeys' windows, the rings' tube and the cables keep their authored
/// size.
const HANG: Vec3 = Vec3::new(200.0, 440.0, 200.0);

gpu_block! {
    /// What Inverted City's field reads of a visit (`inverted_city.wgsl`):
    /// cities hung from the undersides of land, layer over layer filling
    /// all of space -- in each block a slab of land at the top, now and then
    /// a hole in it, and from it towers hanging down, their spires pointing
    /// at the drop, their lit windows the brightest thing in the dark under
    /// them. The ride falls through the holes and down the streets between
    /// the towers.
    ///
    /// Three kits:
    /// - **Towers**: set-back blocks hanging root up, narrowing downward;
    /// - **Spires**: tapering needles hanging point down;
    /// - **Chandeliers**: shorter towers, and rings of light hung on cables
    ///   under the land between them.
    ///
    /// A rolled visit takes any of the three, its land more or less open,
    /// its towers broader or slighter, deeper or shallower, in more or
    /// fewer tiers.
    struct HangingBlock as "inverted_city" {
        /// The share of blocks open, and how broad and how deep the towers
        /// are.
        holes: f32,
        broad: f32,
        deep: f32,
        salt: u32,
        /// The kit (its index), and in how many tiers.
        kit: u32,
        tiers: u32,
        /// The blocks.
        blocks: GpuFrame,
    }
}

fn hanging(visit: &Visit, origin: DVec3) -> GpuParams {
    let drop = Vec3::new(1.0, visit.vary(0x1C17_0001, 1.0, 0.8, 1.2), 1.0);
    HangingBlock {
        holes: visit.vary(0x1C17_0003, 0.25, 0.12, 0.4),
        broad: visit.vary(0x1C17_0004, 0.38, 0.28, 0.42),
        deep: visit.vary(0x1C17_0005, 0.4, 0.25, 0.5),
        salt: crate::num::low32(visit.seed) ^ 0x1C17,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0x1C17_0002, visit.sub.index(), 3)).index(),
        ),
        tiers: crate::num::index32(visit.choose(0x1C17_0006, 1, 3) + 2),
        blocks: GpuFrame::new(origin, (HANG * drop * visit.layout()).as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::InvertedCity,
        name: "Inverted City",
        description: "A city hanging upside down from the sky, its lights below you.",
        lighting: BiomeLighting {
            // Night under the ceiling: moonlight from below the city, its windows the brightest thing in the dark.
            sun_direction: [0.3, -0.6, -0.74],
            sun_color: [0.6, 0.7, 1.0],
            sun_illuminance: 6_000.0,
            fill_color: [0.3, 0.25, 0.5],
            fill_illuminance: 3_000.0,
            ambient_color: [0.05, 0.05, 0.09],
            ambient_brightness: 30.0,
            fog_color: [0.18, 0.2, 0.32, 0.6],
            fog_end: 8_000.0,
            sky_zenith: [0.02, 0.02, 0.06],
            sky_horizon: [0.25, 0.2, 0.4],
            exposure_ev100: 7.2,
        },
    },
    archetype: Archetype::InvertedCity,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.03, 0.03, 0.05]),
            (0.5, [0.18, 0.18, 0.26]),
            (1.0, [1.0, 0.78, 0.45]),
        ],
        &[
            (0.0, [0.02, 0.03, 0.04]),
            (0.5, [0.12, 0.2, 0.24]),
            (1.0, [0.5, 0.95, 1.0]),
        ],
        &[
            (0.0, [0.04, 0.02, 0.04]),
            (0.5, [0.25, 0.12, 0.22]),
            (1.0, [1.0, 0.45, 0.7]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Windows,
            scale: 3.5,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: hanging,
            block: HangingBlock::wgsl,
            wgsl: include_str!("inverted_city.wgsl"),
            entry: "inverted_city_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.25,
        temperature: -0.08,
        ..WorldGrade::DEFAULT
    }
}
