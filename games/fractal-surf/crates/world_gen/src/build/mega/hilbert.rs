//! Hilbert: conduits laid along a space-filling curve, turning at every
//! scale.

use super::def::prelude::*;

/// How wide one tile of the curve is, metres, before the visit's scale:
/// the coarsest level built has cells a quarter of it, the finest a
/// sixteenth.
const TILE: f64 = 1_600.0;

gpu_block! {
    /// What Hilbert's field reads of a visit (`hilbert.wgsl`): a 3D Hilbert
    /// curve filling all of space, built as conduits -- trunks a hundred
    /// metres across that turn every 400 m, and beside them the next
    /// level's curve, half the size, turning twice as often, and the next,
    /// down to pipes twenty-odd metres across turning every hundred. Every
    /// level threads the same cells in the same order. The palette runs
    /// along the curve, so a pipe's colour says where on it you are. The
    /// tiles are mirrored by parity so their curves join into one endless
    /// line. The ride threads the bends.
    ///
    /// Each visit also rolls the tile's size, whether the coarsest curve is
    /// built, and how often the palette runs along the curve and back.
    struct ConduitsBlock as "hilbert" {
        /// The conduits' radius in their cells, how brightly their turns
        /// are lit, and how often the palette runs along the curve and back.
        radius: f32,
        lamps: f32,
        runs: f32,
        /// Whether square in section, and the coarsest level built.
        square: bool,
        coarsest: u32,
        /// The tiles.
        tiles: GpuFrame,
    }
}

/// Each kit's conduits:
///
/// - **Conduit**: round pipes of copper and brass, lamps at the elbows.
/// - **Circuit**: square traces of dark metal, every turn glowing.
/// - **Aqueduct**: square channels of pale stone, unlit.
///
/// A rolled visit takes any radius between, round or square, lit or not.
fn conduits(visit: &Visit, origin: DVec3) -> GpuParams {
    let (radius, square, lamps) =
        visit
            .sub
            .pick([(0.13, false, 0.6), (0.09, true, 1.0), (0.15, true, 0.0)]);
    ConduitsBlock {
        radius: visit.vary(0x41B7_0001, radius, 0.07, 0.17),
        lamps: visit.vary(0x41B7_0003, lamps, 0.0, 1.0),
        runs: visit.vary(0x41B7_0006, 512.0, 128.0, 1_024.0),
        square: visit.choose(0x41B7_0002, usize::from(square), 2) == 1,
        coarsest: 1 + crate::num::index32(visit.choose(0x41B7_0005, 1, 2)),
        tiles: GpuFrame::cubes(
            origin,
            TILE * f64::from(visit.scale * visit.vary(0x41B7_0004, 1.0, 0.8, 1.25)),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Hilbert,
        name: "Hilbert",
        description: "Conduits laid along a space-filling curve: every bend holds smaller bends.",
        lighting: BiomeLighting {
            // A low hard light down the runs, a cool bounce off the metal.
            sun_direction: [-0.55, -0.45, 0.7],
            sun_color: [1.0, 0.88, 0.72],
            sun_illuminance: 24_000.0,
            fill_color: [0.45, 0.6, 0.75],
            fill_illuminance: 7_000.0,
            ambient_color: [0.09, 0.09, 0.1],
            ambient_brightness: 50.0,
            fog_color: [0.72, 0.64, 0.55, 0.45],
            fog_end: 10_000.0,
            sky_zenith: [0.2, 0.24, 0.3],
            sky_horizon: [0.62, 0.55, 0.48],
            exposure_ev100: 10.0,
        },
    },
    archetype: Archetype::Hilbert,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Along the curve: copper through brass to verdigris.
        &[
            (0.0, [0.35, 0.12, 0.06]),
            (0.35, [0.8, 0.42, 0.2]),
            (0.65, [0.85, 0.7, 0.35]),
            (1.0, [0.3, 0.62, 0.52]),
        ],
        // Dark metal, the traces running cyan to magenta.
        &[
            (0.0, [0.14, 0.16, 0.22]),
            (0.4, [0.1, 0.55, 0.65]),
            (0.75, [0.6, 0.3, 0.8]),
            (1.0, [1.0, 0.5, 0.82]),
        ],
        // Pale stone, warm to cool.
        &[
            (0.0, [0.45, 0.4, 0.34]),
            (0.5, [0.85, 0.8, 0.7]),
            (1.0, [0.7, 0.76, 0.8]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: conduits,
            block: ConduitsBlock::wgsl,
            wgsl: include_str!("hilbert.wgsl"),
            entry: "hilbert_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Void,
            MaterialFamily::Rock,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.14, 0.32, 0.06]),
        exposure: sub.pick([0.0, 0.3, 0.0]),
        temperature: sub.pick([0.08, -0.08, 0.0]),
        contrast: sub.pick([1.08, 1.12, 1.0]),
        ..WorldGrade::DEFAULT
    }
}
