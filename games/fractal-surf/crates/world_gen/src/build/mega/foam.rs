//! Foam: bubbles packed in bubbles, a world of thin bright films.

use super::def::prelude::*;

/// The radius of the world's greatest bubbles, metres, before the visit's
/// layout scale (`Visit::layout`).
const BUBBLE: f32 = 1_000.0;

/// How far apart the greatest bubbles stand, in their radii: packed
/// body-centred a little tighter than touching, so neighbours share a
/// stretch of wall as a foam's cells do.
const BUBBLE_REACH: f32 = 0.48;

/// A film's thickness, in its bubble's radii.
const FILM: f32 = 0.025;

gpu_block! {
    /// What Foam's field reads of a visit (`foam.wgsl`): great bubbles
    /// packed through all of space, their films meeting where they press
    /// together, and inside each the first generations of an Apollonian
    /// packing -- four bubbles touching it and one another, four in the
    /// gaps against its wall, one in the middle -- each holding the same
    /// again, turned so every generation stands in the last one's gaps, down
    /// to bubbles a hundred metres across. The ride bursts through the
    /// films, from bubble into bubble, the bands of colour on each film
    /// turning with its height.
    ///
    /// - **Soap**: rainbow films under a high bright sky.
    /// - **Sea foam**: white and aqua films, salt spray, a pale overcast.
    /// - **Champagne**: gold films, the smallest bubbles lit from within.
    ///
    /// Each visit rolls how closely the great bubbles pack, how thick their
    /// films are, how much their sizes differ, and how many bands of colour
    /// a film carries.
    struct FrothBlock as "foam" {
        /// The greatest bubbles' radius, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its generations count from the authored size.
        grow: f32,
        film: f32,
        sizes: f32,
        bands: f32,
        lit: bool,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn froth(visit: &Visit, origin: DVec3) -> GpuParams {
    let radius = BUBBLE * visit.layout();
    let period = f64::from(radius / visit.vary(0xF0A3_0001, BUBBLE_REACH, 0.4, BUBBLE_REACH));
    FrothBlock {
        radius,
        grow: visit.grow,
        film: visit.vary(0xF0A3_0002, FILM, 0.015, 0.04),
        sizes: visit.vary(0xF0A3_0003, 0.15, 0.05, 0.3),
        bands: visit.vary(0xF0A3_0004, 5.0, 2.5, 9.0),
        lit: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed) ^ 0xF0A3,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Foam,
        name: "Foam",
        description: "Bubbles packed in bubbles: ride through film after shining film.",
        lighting: BiomeLighting {
            // A high soft sun through a bright sky, light everywhere.
            sun_direction: [0.25, -0.85, 0.45],
            sun_color: [1.0, 0.98, 0.95],
            sun_illuminance: 34_000.0,
            fill_color: [0.85, 0.8, 0.95],
            fill_illuminance: 14_000.0,
            ambient_color: [0.2, 0.2, 0.24],
            ambient_brightness: 80.0,
            fog_color: [0.88, 0.9, 0.96, 0.45],
            fog_end: 8_500.0,
            sky_zenith: [0.45, 0.62, 0.9],
            sky_horizon: [0.95, 0.92, 0.98],
            exposure_ev100: 11.2,
        },
    },
    archetype: Archetype::Foam,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Soap: a film's interference colours, violet through blue and
        // mint to gold -- the reds left to the course.
        &[
            (0.0, [0.55, 0.45, 0.95]),
            (0.25, [0.45, 0.75, 1.0]),
            (0.5, [0.5, 0.95, 0.8]),
            (0.75, [0.85, 0.95, 0.5]),
            (1.0, [1.0, 0.85, 0.45]),
        ],
        // Sea foam: white, aqua, a grey-green shadow.
        &[
            (0.0, [0.62, 0.72, 0.74]),
            (0.5, [0.86, 0.96, 0.95]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Champagne: straw, gold, rose.
        &[
            (0.0, [0.55, 0.38, 0.15]),
            (0.5, [0.98, 0.82, 0.45]),
            (1.0, [1.0, 0.86, 0.78]),
        ],
    ],
    grade,
    look: WorldLook {
        // Films are smooth: their colour is their bands.
        detail: &[],
    },
    interior: Interior {
        gpu: GpuField {
            params: froth,
            block: FrothBlock::wgsl,
            wgsl: include_str!("foam.wgsl"),
            entry: "foam_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Cloud,
            MaterialFamily::Crystal,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.16, 0.12, 0.26]),
        exposure: 0.1,
        saturation: sub.pick([1.15, 0.95, 1.05]),
        temperature: sub.pick([0.0, -0.05, 0.1]),
        contrast: 0.92,
        ..WorldGrade::DEFAULT
    }
}
