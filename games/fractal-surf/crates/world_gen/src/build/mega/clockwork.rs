//! Clockwork: the inside of a clock the size of a country, every wheel turning.

use super::def::prelude::*;

/// How far apart the wheels' hubs stand, metres, before the visit's layout
/// scale (`Visit::layout`): one to a cell of each grid of a body-centred
/// lattice. Each wheel's train of planets goes on down to the cell, so a
/// larger wheel carries finer planets too.
const WHEEL_PERIOD: f64 = 560.0;

/// How far a wheel reaches from its hub, in periods.
const WHEEL_REACH: f32 = 0.48;

/// Metres of rim a tooth takes, at the visit's scale 1, whatever the
/// wheels' size: a larger wheel has more teeth.
const PITCH: f32 = 42.0;

/// A planet wheel's size to its great wheel's, and how far out from the
/// axle it turns, in the great wheel's radii.
const PLANET: f32 = 0.32;
const PLANET_ORBIT: f32 = 0.56;

gpu_block! {
    /// What Clockwork's field reads of a visit (`clockwork.wgsl`): the
    /// works of a clock the size of a country filling all of space --
    /// compound wheels, great wheel and pinion on one axle, every great
    /// wheel carrying wheels between its spokes and those carrying smaller,
    /// packed so their teeth all but mesh, most turned one way as in a
    /// movement, some standing across -- the ride falling through the
    /// works.
    ///
    /// - **Brass**: warm brass under a lamp-lit haze.
    /// - **Steel**: blued steel in a cold light.
    /// - **Jewelled**: dark wheels on ruby bearings that glow.
    ///
    /// Each visit rolls how near the wheels stand, how fine their teeth
    /// are, how large the least of them is, and how many share the
    /// movement's axis.
    struct WorksBlock as "clockwork" {
        /// How far a wheel reaches from its hub, metres.
        reach: f32,
        /// Metres of rim a tooth takes, the least of a great wheel's radius
        /// to its reach, and the share of the wheels on the movement's
        /// axis.
        pitch: f32,
        least: f32,
        aligned: f32,
        /// `PLANET` and `PLANET_ORBIT`.
        planet: f32,
        orbit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): the most teeth a wheel takes rise with it, so
        /// its teeth keep their size.
        grow: f32,
        salt: u32,
        jewelled: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn works(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = WHEEL_PERIOD * f64::from(visit.layout());
    WorksBlock {
        reach: crate::num::narrow(period) * visit.vary(0xC10C_0001, WHEEL_REACH, 0.4, WHEEL_REACH),
        pitch: PITCH * visit.vary(0xC10C_0002, 1.0, 0.65, 1.45),
        least: visit.vary(0xC10C_0003, 0.62, 0.52, 0.66),
        aligned: visit.vary(0xC10C_0004, 0.6, 0.3, 0.9),
        planet: PLANET,
        orbit: PLANET_ORBIT,
        grow: visit.grow,
        salt: crate::num::low32(visit.seed) ^ 0xC10C,
        jewelled: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Clockwork,
        name: "Clockwork",
        description: "The inside of a clock the size of a country, every wheel turning.",
        lighting: BiomeLighting {
            // Lamplight inside the case: gold, from high to one side, deep shadow.
            sun_direction: [0.5, -0.6, 0.62],
            sun_color: [1.0, 0.82, 0.55],
            sun_illuminance: 26_000.0,
            fill_color: [0.5, 0.45, 0.6],
            fill_illuminance: 6_000.0,
            ambient_color: [0.1, 0.08, 0.06],
            ambient_brightness: 50.0,
            fog_color: [0.55, 0.42, 0.28, 0.6],
            fog_end: 9_000.0,
            sky_zenith: [0.22, 0.15, 0.08],
            sky_horizon: [0.75, 0.55, 0.3],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::Clockwork,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        // Brass, from its shadow to its shine.
        &[
            (0.0, [0.12, 0.07, 0.02]),
            (0.45, [0.62, 0.42, 0.14]),
            (0.8, [0.92, 0.74, 0.36]),
            (1.0, [1.0, 0.92, 0.65]),
        ],
        // Blued steel.
        &[
            (0.0, [0.04, 0.06, 0.1]),
            (0.5, [0.22, 0.32, 0.5]),
            (0.85, [0.6, 0.68, 0.8]),
            (1.0, [0.92, 0.95, 1.0]),
        ],
        // Gunmetal and ruby.
        &[
            (0.0, [0.04, 0.03, 0.04]),
            (0.5, [0.28, 0.25, 0.26]),
            (0.8, [0.6, 0.55, 0.52]),
            (1.0, [1.0, 0.15, 0.2]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 3.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: works,
            block: WorksBlock::wgsl,
            wgsl: include_str!("clockwork.wgsl"),
            entry: "clockwork_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.06, 0.2]),
        saturation: 1.05,
        temperature: 0.12,
        ..WorldGrade::DEFAULT
    }
}
