//! Hybrid: forms grown by two fractal formulas taking turns.

use super::def::prelude::*;

/// The hybrid's unit, metres, before the visit's layout scale
/// (`Visit::layout`): its hollow is about two across.
const UNIT: f32 = 320.0;

/// Half a room's side, in units: where the hybrid's walls are solid
/// against the next room's.
const ROOM_HALF: f32 = 1.7;

gpu_block! {
    /// What Hybrid's field reads of a visit (`hybrid.wgsl`): rooms of a
    /// hybrid fractal filling all of space. A Mandelbox's fold and a
    /// Mandelbulb's power taken in turn, every iteration, make a hollow
    /// block: the box's folds its walls, ledges and frames, the bulb's power
    /// breaking every edge of them into whorls, and a small whorled seed at
    /// its heart. Stacked side by side the blocks' walls meet, so space is
    /// rooms 600 m across, each turned its own way (the bulb's axis along x,
    /// y or z); the ride crosses from room to room through their walls.
    /// Each surface is painted by which formula held its orbit, so the two
    /// read apart on one wall.
    struct RoomsBlock as "hybrid" {
        /// The hybrid's unit, metres.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The pair of formulas: the bulb's power and the box's scale.
        ///
        /// - **Bulbbox**: power 8 and scale -1.5, walls of ledges whose
        ///   every ledge breaks into whorls.
        /// - **Trefoil**: power 3 and scale -1.6, lace: three-lobed holes
        ///   through frames of frames.
        /// - **Quartic**: power 4 and scale -1.3, heavy and four-fold, its
        ///   creases glowing.
        ///
        /// A rolled visit takes any whole power from 3 to 8 and any scale
        /// from -1.75 to -1.25.
        power: f32,
        scale: f32,
        /// How thick its thinnest ribs and filaments stand, metres: 10, to
        /// ride along and hook, and never under the coarsest chunk's cell
        /// (8 m), so every chunk draws them whole (`thickened`).
        thick: f32,
        salt: u32,
        glows: bool,
        /// The rooms.
        rooms: GpuFrame,
    }
}

fn rooms(visit: &Visit, origin: DVec3) -> GpuParams {
    let (power, scale) = visit.sub.pick([(8, -1.5), (3, -1.6), (4, -1.3)]);
    let unit = UNIT * visit.layout() * visit.vary(0x4B1D_0003, 1.0, 0.85, 1.2);
    RoomsBlock {
        unit,
        grow: visit.grow,
        power: crate::num::count(visit.choose(0x4B1D_0001, power - 3, 6) + 3),
        scale: visit.vary(0x4B1D_0002, scale, -1.75, -1.25),
        thick: 10.0,
        salt: crate::num::low32(visit.seed) ^ 0x4B1D,
        glows: visit.sub == SubStyle::Third,
        rooms: GpuFrame::cubes(origin, f64::from(unit * ROOM_HALF * 2.0)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Hybrid,
        name: "Hybrid",
        description: "Rooms of a hybrid fractal: two formulas taking turns, box folds breaking into whorls.",
        lighting: BiomeLighting {
            // A high white sun, hard shadows in the folds.
            sun_direction: [-0.35, -0.8, -0.48],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 32_000.0,
            fill_color: [0.75, 0.5, 0.4],
            fill_illuminance: 12_000.0,
            ambient_color: [0.1, 0.08, 0.08],
            ambient_brightness: 80.0,
            fog_color: [0.78, 0.62, 0.5, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.22, 0.38, 0.62],
            sky_horizon: [0.92, 0.75, 0.58],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Hybrid,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Bulb, crate::build::Body::Box],
    // Under a half the box's folds, over it the bulb's whorls: two
    // materials on one form.
    palettes: [
        // Sandstone ledges, rust and white whorls.
        &[
            (0.0, [0.3, 0.16, 0.08]),
            (0.45, [0.85, 0.62, 0.4]),
            (0.55, [0.55, 0.2, 0.12]),
            (1.0, [0.95, 0.92, 0.86]),
        ],
        // Jade frames, bone lace.
        &[
            (0.0, [0.04, 0.18, 0.14]),
            (0.45, [0.25, 0.6, 0.45]),
            (0.55, [0.6, 0.55, 0.45]),
            (1.0, [0.95, 0.9, 0.8]),
        ],
        // Obsidian, its creases ember and violet.
        &[
            (0.0, [1.0, 0.45, 0.15]),
            (0.3, [0.32, 0.24, 0.26]),
            (0.55, [0.3, 0.27, 0.42]),
            (1.0, [0.75, 0.65, 0.95]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: rooms,
            block: RoomsBlock::wgsl,
            wgsl: include_str!("hybrid.wgsl"),
            entry: "hybrid_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Organic,
            MaterialFamily::Crystal,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.1, 0.3]),
        saturation: sub.pick([1.05, 1.0, 1.1]),
        temperature: sub.pick([0.06, -0.02, 0.0]),
        contrast: 1.06,
        exposure: sub.pick([0.0, 0.1, 0.3]),
        ..WorldGrade::DEFAULT
    }
}
