//! Julia Reef: coral of quaternion Julia sets rising out of the deep.

use super::def::prelude::*;
use glam::Vec4;

/// How far apart the reef's heads stand, metres, before the visit's layout
/// scale (`Visit::layout`): one to a cell of each grid of a body-centred
/// lattice.
const REEF_PERIOD: f64 = 760.0;

/// How far a head reaches from its centre, in periods: nearly to its
/// neighbours (half a period off across a face).
const REEF_REACH: f32 = 0.48;

/// The quaternion constants a head may take: each a connected set, coral
/// of a different habit.
const CONSTANTS: [[f32; 4]; 6] = [
    [-0.2, 0.6, 0.2, 0.2],
    [-0.45, 0.45, 0.2, 0.0],
    [-0.137, -0.63, -0.338, -0.18],
    [-0.291, -0.399, 0.339, 0.437],
    [-0.2, 0.4, -0.4, -0.4],
    [0.185, 0.478, 0.125, -0.392],
];

gpu_block! {
    /// What Julia Reef's field reads of a visit (`julia.wgsl`): heads of
    /// coral -- quaternion Julia sets, each its own constant and turn --
    /// packed on every side, above as below, the ride threading the grottoes
    /// between them. Each is a 3D section of a 4D set: where along the
    /// fourth axis it is cut is the visit's (`Visit::slice`), and the cut
    /// moves with height (`Visit::tilt`), so the reef changes habit as the
    /// ride falls through it.
    ///
    /// - **Sunlit**: warm corals under a shallow-water sky.
    /// - **Twilight**: teal and violet, the light from above.
    /// - **Abyss**: bioluminescent heads in a dark blue deep, their tips
    ///   lit.
    ///
    /// Each visit rolls which of the habits its heads take -- one, a few,
    /// or all six -- nudges every constant its own way, and rolls how near
    /// the heads stand, how much their sizes differ and how far their glow
    /// runs.
    struct ReefBlock as "julia" {
        islands: GpuFrame,
        /// How far a head reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        sizes: f32,
        tips: f32,
        slice: f32,
        tilt: f32,
        /// The height of the origin the block is seen from, metres.
        height: f32,
        /// Each habit's constant, nudged.
        constants: [Vec4; CONSTANTS.len()],
        /// How many habits its heads take.
        habits: u32,
        /// How thick its thinnest branches and tips stand, metres: 10, to
        /// ride along and hook, and never under the coarsest chunk's cell
        /// (8 m), so every chunk draws them whole (`thickened`).
        thick: f32,
        glows: bool,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn reef(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = REEF_PERIOD * f64::from(visit.layout());
    let habits = visit.choose(0x7E1F_0002, CONSTANTS.len() - 1, CONSTANTS.len()) + 1;
    let first = visit.choose(0x7E1F_0003, 0, CONSTANTS.len());
    let nudge =
        Vec4::from_array([4, 5, 6, 7].map(|salt| visit.vary(0x7E1F_0000 + salt, 0.0, -0.03, 0.03)));
    // Habit `k` is the constant `first + k` on, nudged.
    let constants = std::array::from_fn(|k| {
        CONSTANTS
            .get((first + k) % CONSTANTS.len())
            .map_or(Vec4::ZERO, |&c| Vec4::from_array(c))
            + nudge
    });
    ReefBlock {
        islands: super::atlas::islands(origin, visit),
        radius: crate::num::narrow(period) * visit.vary(0x7E1F_0001, REEF_REACH, 0.38, REEF_REACH),
        grow: visit.grow,
        sizes: visit.vary(0x7E1F_0008, 0.2, 0.05, 0.35),
        tips: visit.vary(0x7E1F_0009, 0.6, 0.4, 0.8),
        slice: visit.slice,
        tilt: visit.tilt,
        height: crate::num::narrow(origin.y),
        constants,
        habits: crate::num::index32(habits),
        thick: 10.0,
        glows: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed),
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Julia,
        name: "Julia Reef",
        description: "Coral of quaternion Julia sets rising out of a bottomless deep.",
        lighting: BiomeLighting {
            // Light from a bright surface far above, broken and warm.
            sun_direction: [0.2, -0.9, 0.38],
            sun_color: [1.0, 0.9, 0.75],
            sun_illuminance: 26_000.0,
            fill_color: [0.3, 0.6, 0.8],
            fill_illuminance: 10_000.0,
            ambient_color: [0.06, 0.12, 0.16],
            ambient_brightness: 55.0,
            fog_color: [0.25, 0.55, 0.7, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.12, 0.42, 0.6],
            sky_horizon: [0.55, 0.8, 0.82],
            exposure_ev100: 10.3,
        },
    },
    archetype: Archetype::Julia,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Bulb, crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.35, 0.1, 0.12]),
            (0.5, [0.95, 0.45, 0.35]),
            (1.0, [1.0, 0.85, 0.6]),
        ],
        &[
            (0.0, [0.06, 0.12, 0.2]),
            (0.5, [0.3, 0.55, 0.6]),
            (1.0, [0.8, 0.6, 1.0]),
        ],
        &[
            (0.0, [0.01, 0.02, 0.06]),
            (0.5, [0.05, 0.25, 0.4]),
            (1.0, [0.3, 1.0, 0.85]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: reef,
            block: ReefBlock::wgsl,
            wgsl: include_str!("julia.wgsl"),
            entry: "julia_field",
        },
        family: [MaterialFamily::Organic; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.1, 0.3]),
        saturation: 1.08,
        temperature: 0.02,
        ..WorldGrade::DEFAULT
    }
}
