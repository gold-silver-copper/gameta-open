//! Juliabulb: the Mandelbulb's Julia sets -- each head the set of points
//! whose orbit under `z^n + c` stays bounded, for its own fixed `c` --
//! stringy, filamentary growths where the Mandelbulb is all bulbs.

use super::def::prelude::*;

/// How thick a strand stands, metres: something to ride along or hook, not
/// a wall, and never under the coarsest chunk's cell (8 m), so every chunk
/// draws it whole.
const STRAND: f32 = 10.0;

gpu_block! {
    /// What Juliabulb's field reads of a visit (`juliabulb.wgsl`): heads on
    /// every side, each a Julia set of the Mandelbulb's power -- the points
    /// whose orbit under `z^n + c` stays bounded, `c` its own -- turned its
    /// own way: tangles of filaments and whorled strands the ride threads.
    ///
    /// - **Moss**: power 8, green filaments tipped with gold.
    /// - **Frost**: power 4 to 6, blue-white strands.
    /// - **Bioluminescent**: power 3, dark strands lit at their tips.
    struct JuliasBlock as "juliabulb" {
        /// How far a head reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The power, and how far `c` is from the origin and how much it
        /// varies head to head.
        power: f32,
        reach: f32,
        spread: f32,
        /// How thick its strands stand, metres: thick enough to ride and
        /// hook, and to stand in every chunk (`thickened`).
        thick: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn julias(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 860.0 * f64::from(visit.layout());
    let power = visit.choose(0x7B1B_0001, visit.sub.pick([5, 2, 0]), 6) + 3;
    JuliasBlock {
        radius: crate::num::narrow(period) * 0.47,
        grow: visit.grow,
        power: crate::num::count(power),
        reach: visit.vary(0x7B1B_0002, 0.75, 0.55, 0.95),
        spread: visit.vary(0x7B1B_0003, 0.15, 0.05, 0.3),
        thick: STRAND,
        salt: crate::num::low32(visit.seed) ^ 0x7B1B,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Juliabulb,
        name: "Juliabulb",
        description: "The Mandelbulb's Julia sets: filament jungles hanging in the dark.",
        lighting: BiomeLighting {
            // A dim green-blue deep, the filaments catching a cold light.
            sun_direction: [0.3, -0.8, -0.5],
            sun_color: [0.75, 0.9, 1.0],
            sun_illuminance: 9000.0,
            fill_color: [0.3, 0.8, 0.6],
            fill_illuminance: 7000.0,
            ambient_color: [0.05, 0.08, 0.08],
            ambient_brightness: 40.0,
            fog_color: [0.06, 0.14, 0.14, 0.6],
            fog_end: 7500.0,
            sky_zenith: [0.02, 0.05, 0.06],
            sky_horizon: [0.1, 0.25, 0.22],
            exposure_ev100: 8.8,
        },
    },
    archetype: Archetype::Juliabulb,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Moss: green filaments, gold tips.
        &[
            (0.0, [0.05, 0.12, 0.06]),
            (0.6, [0.3, 0.6, 0.25]),
            (1.0, [1.0, 0.9, 0.4]),
        ],
        // Frost: blue-white strands.
        &[
            (0.0, [0.1, 0.18, 0.3]),
            (0.6, [0.6, 0.8, 0.95]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Bioluminescent: dark strands, their tips glowing.
        &[
            (0.0, [0.01, 0.02, 0.04]),
            (0.7, [0.05, 0.12, 0.2]),
            (1.0, [0.3, 1.0, 0.8]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: julias,
            block: JuliasBlock::wgsl,
            wgsl: include_str!("juliabulb.wgsl"),
            entry: "juliabulb_field",
        },
        family: [
            MaterialFamily::Organic,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.16, 0.12, 0.34]),
        saturation: sub.pick([1.1, 0.9, 1.2]),
        ..WorldGrade::DEFAULT
    }
}
