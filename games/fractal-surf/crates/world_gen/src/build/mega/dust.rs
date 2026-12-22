//! Cantor Dust: blocks of blocks of blocks: Cantor dust, Vicsek crosses and Koch growths.

use super::def::prelude::*;

/// One period of the world's box fractal, metres, before the visit's
/// layout scale (`Visit::layout`): its greatest blocks a third of it across.
const DUST_PERIOD: f32 = 1_215.0;

gpu_block! {
    /// What Cantor Dust's field reads of a visit (`dust.wgsl`): the kit's box
    /// fractal filling all space, the ride falling through it, the cut faces
    /// of its finest blocks lit.
    struct DustBlock as "dust" {
        period: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The kind of each level, level `k`'s in bits `2k` (`boxes` in
        /// `sdf.wgsl`): 0 dust, 1 cross, 2 diamond -- eight levels, the
        /// finer for a grown fractal's added folds.
        kinds: u32,
        /// The fractal's cells, a period a side.
        cells: GpuFrame,
    }
}

/// Each kit's fractal, its kind at every level as authored; a rolled visit
/// takes each level's kind on its own -- dust of crosses, crosses of
/// spikes.
///
/// - **Cantor**: Cantor dust -- a cube is its eight corner thirds, again
///   and again -- a cloud of blocks of blocks the ride falls through.
/// - **Vicsek**: the Vicsek cross -- a cube is its centre third and the six
///   about it -- arms of arms reaching every way, joined into one frame.
/// - **Koch**: the cross again in bars of diamond section, spikes on
///   spikes, a crystal growth.
fn dust(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = DUST_PERIOD * visit.layout();
    let kinds = (0..8u64).rev().fold(0, |bits, level| {
        bits << 2 | crate::num::index32(visit.choose(0xD057_0000 + level, visit.sub.index(), 3))
    });
    DustBlock {
        period,
        grow: visit.grow,
        kinds,
        cells: GpuFrame::cubes(origin, f64::from(period)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Dust,
        name: "Cantor Dust",
        description: "Blocks of blocks of blocks: Cantor dust, Vicsek crosses, Koch growths.",
        lighting: BiomeLighting {
            // A hard white light in a clear sky: every block casts a clean shadow.
            sun_direction: [0.42, -0.7, 0.58],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 32_000.0,
            fill_color: [0.6, 0.66, 0.85],
            fill_illuminance: 8_000.0,
            ambient_color: [0.11, 0.11, 0.13],
            ambient_brightness: 55.0,
            fog_color: [0.72, 0.76, 0.86, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.26, 0.42, 0.72],
            sky_horizon: [0.86, 0.88, 0.92],
            exposure_ev100: 10.7,
        },
    },
    archetype: Archetype::Dust,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra, crate::build::Body::Box],
    palettes: [
        // Concrete, chalk and signal orange.
        &[
            (0.0, [0.18, 0.18, 0.2]),
            (0.5, [0.62, 0.62, 0.62]),
            (0.85, [0.92, 0.9, 0.86]),
            (1.0, [1.0, 0.55, 0.25]),
        ],
        // Ice crystal.
        &[
            (0.0, [0.1, 0.16, 0.28]),
            (0.5, [0.5, 0.7, 0.9]),
            (1.0, [0.92, 0.98, 1.0]),
        ],
        // Sandstone to lapis.
        &[
            (0.0, [0.3, 0.18, 0.1]),
            (0.45, [0.82, 0.62, 0.4]),
            (0.8, [0.25, 0.35, 0.7]),
            (1.0, [0.55, 0.7, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: dust,
            block: DustBlock::wgsl,
            wgsl: include_str!("dust.wgsl"),
            entry: "dust_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
        // The fractal's own cells three levels down: the ride's way through
        // opens them whole.
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.12, 0.06]),
        ..WorldGrade::DEFAULT
    }
}
