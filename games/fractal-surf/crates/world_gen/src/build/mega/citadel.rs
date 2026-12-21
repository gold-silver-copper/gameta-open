//! Mandelbox: a citadel of boxes folded into towers of towers.

use super::def::prelude::*;

/// How far apart the keeps stand, metres, before the visit's layout scale
/// (`Visit::layout`): one to a cell of each grid of a body-centred lattice.
const KEEP_PERIOD: f64 = 900.0;

/// How far a keep reaches from its centre, in periods.
const KEEP_REACH: f32 = 0.48;

gpu_block! {
    /// What Citadel's field reads of a visit (`citadel.wgsl`): keeps of a
    /// Mandelbox -- a box folded at its faces and inverted in a sphere,
    /// again and again -- standing upright on every side, above as below,
    /// the ride threading the courts between them, every face a city of
    /// smaller faces.
    ///
    /// - **Keep**: scale -2.5, castellated, its faces cities of faces.
    /// - **Lattice**: scale -3, open frames of frames.
    /// - **Filigree**: scale -2.8 to -2.6, all struts and lace.
    ///
    /// Each visit rolls the keeps' scale, how much it differs keep to keep,
    /// and how close the keeps stand.
    struct KeepsBlock as "citadel" {
        /// How far a keep reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The keeps' scale and how far a keep's own roll moves it.
        scale: f32,
        spread: f32,
        /// How thick its thinnest slabs and ribs stand, metres: 12, walls
        /// to ride with every hole under that closed, never under the
        /// coarsest chunk's cell (8 m) (`thickened`).
        thick: f32,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn keeps(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = KEEP_PERIOD * f64::from(visit.layout());
    let (scale, spread) = visit.sub.pick([(-2.5, 0.0), (-3.0, 0.0), (-2.8, 0.2)]);
    KeepsBlock {
        radius: crate::num::narrow(period) * visit.vary(0xC17A_0003, KEEP_REACH, 0.4, KEEP_REACH),
        grow: visit.grow,
        scale: visit.vary(0xC17A_0001, scale, -3.3, -2.1),
        spread: visit.vary(0xC17A_0002, spread, 0.0, 0.3),
        thick: 12.0,
        salt: crate::num::low32(visit.seed) ^ 0xC17A,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Citadel,
        name: "Mandelbox",
        description: "A citadel of boxes folded into towers of towers.",
        lighting: BiomeLighting {
            // Late gold light across stone keeps.
            sun_direction: [0.62, -0.38, 0.68],
            sun_color: [1.0, 0.85, 0.66],
            sun_illuminance: 30_000.0,
            fill_color: [0.55, 0.6, 0.85],
            fill_illuminance: 8_000.0,
            ambient_color: [0.12, 0.1, 0.1],
            ambient_brightness: 55.0,
            fog_color: [0.85, 0.72, 0.6, 0.55],
            fog_end: 9_000.0,
            sky_zenith: [0.3, 0.42, 0.65],
            sky_horizon: [0.95, 0.8, 0.62],
            exposure_ev100: 10.7,
        },
    },
    archetype: Archetype::Citadel,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box, crate::build::Body::Mirror],
    palettes: [
        &[
            (0.0, [0.22, 0.18, 0.15]),
            (0.5, [0.62, 0.55, 0.46]),
            (1.0, [0.95, 0.88, 0.75]),
        ],
        &[
            (0.0, [0.12, 0.13, 0.16]),
            (0.5, [0.42, 0.45, 0.5]),
            (1.0, [0.85, 0.88, 0.92]),
        ],
        &[
            (0.0, [0.1, 0.03, 0.04]),
            (0.5, [0.5, 0.18, 0.15]),
            (1.0, [1.0, 0.75, 0.5]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: keeps,
            block: KeepsBlock::wgsl,
            wgsl: include_str!("citadel.wgsl"),
            entry: "citadel_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.06, 0.12]),
        saturation: 1.02,
        temperature: 0.12,
        ..WorldGrade::DEFAULT
    }
}
