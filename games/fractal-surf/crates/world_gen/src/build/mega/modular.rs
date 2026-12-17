//! Modular Labyrinth: walls along the tessellation of the upper half-plane
//! by the modular group -- every tile congruent to every other in the
//! hyperbolic plane, so in ours they shrink without end toward a line --
//! each tile's walls as tall as the tile is wide (Serre, *A Course in
//! Arithmetic*, VII).

use super::def::prelude::*;

gpu_block! {
    /// What Modular Labyrinth's field reads of a visit (`modular.wgsl`):
    /// decks stacked through space, and on each the modular group's tiling
    /// of the upper half-plane raised in walls -- the plane's `x` its real
    /// part, a band of its `z` the imaginary, mirrored band to band -- every
    /// tile the same in the hyperbolic plane, so here they halve and halve
    /// again toward the band's edge, each tile's walls as tall and as thick
    /// as it is wide: corridors kilometres high narrowing into a fractal
    /// fringe the ride can follow into infinite detail.
    ///
    /// - **Escher**: black and white.
    /// - **Terracotta**: clay walls on a sand floor.
    /// - **Circuit**: dark walls, their crests traced in light.
    struct ModularBlock as "modular" {
        /// One unit of the half-plane, metres, at the visit's layout scale
        /// (`Visit::layout`): the tiles' walls are the tiling's own, sized
        /// to their tiles, so a grown plane only resolves more of its
        /// fringe. How far up it a band reaches, in units.
        unit: f32,
        band: f32,
        /// A wall's thickness and height, to its tile's scale, and how far
        /// apart the decks are, metres.
        wall: f32,
        height: f32,
        storey: f32,
        glows: bool,
        /// The plane's cells: a unit along `x`, a band along `z`, a storey
        /// high.
        cells: GpuFrame,
    }
}

fn modular(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = 900.0 * visit.layout() * visit.vary(0x30D1_0001, 1.0, 0.8, 1.3);
    let band = visit.vary(0x30D1_0002, 1.6, 1.2, 2.2);
    let storey = unit * visit.vary(0x30D1_0003, 0.9, 0.7, 1.2);
    ModularBlock {
        unit,
        band,
        wall: visit.vary(0x30D1_0004, 0.06, 0.04, 0.1),
        height: visit.vary(0x30D1_0005, 0.5, 0.35, 0.7),
        storey,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(
            origin,
            DVec3::new(f64::from(unit), f64::from(storey), f64::from(unit * band)),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Modular,
        name: "Modular Labyrinth",
        description: "The modular group's tiles as a labyrinth, shrinking without end toward a line.",
        lighting: BiomeLighting {
            // Low raking light down the long walls.
            sun_direction: [0.65, -0.45, 0.6],
            sun_color: [1.0, 0.9, 0.78],
            sun_illuminance: 20000.0,
            fill_color: [0.6, 0.7, 0.9],
            fill_illuminance: 9000.0,
            ambient_color: [0.13, 0.12, 0.13],
            ambient_brightness: 55.0,
            fog_color: [0.72, 0.68, 0.66, 0.5],
            fog_end: 9000.0,
            sky_zenith: [0.3, 0.38, 0.62],
            sky_horizon: [0.9, 0.84, 0.76],
            exposure_ev100: 10.5,
        },
    },
    archetype: Archetype::Modular,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Escher: black and white walls, alternate tiles.
        &[
            (0.0, [0.08, 0.08, 0.09]),
            (0.5, [0.5, 0.5, 0.52]),
            (1.0, [0.97, 0.96, 0.94]),
        ],
        // Terracotta: fired clay walls on a sand floor.
        &[
            (0.0, [0.45, 0.2, 0.1]),
            (0.5, [0.8, 0.45, 0.25]),
            (1.0, [0.95, 0.85, 0.65]),
        ],
        // Circuit: dark walls, their crests traced in light.
        &[
            (0.0, [0.02, 0.03, 0.04]),
            (0.7, [0.06, 0.1, 0.12]),
            (1.0, [0.3, 1.0, 0.7]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: modular,
            block: ModularBlock::wgsl,
            wgsl: include_str!("modular.wgsl"),
            entry: "modular_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Built,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.1, 0.32]),
        saturation: sub.pick([0.6, 1.05, 1.15]),
        contrast: sub.pick([1.15, 1.0, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
