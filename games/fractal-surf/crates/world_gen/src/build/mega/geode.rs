//! Geode: geodes the size of hills split open, lined with crystal.

use super::def::prelude::*;
use glam::{Vec2, Vec4};

/// How far apart the geode's chambers stand, metres, before the visit's
/// layout scale (`Visit::layout`): one to a cell of each grid of a
/// body-centred lattice.
const CHAMBER_PERIOD: f64 = 820.0;

/// A chamber's radius, in periods: past half the distance to its eight
/// nearest neighbours, so each opens into them through a round window,
/// short of its six next, so rock stands between.
const CHAMBER: f32 = 0.455;

/// Where the crystals stand in one fundamental domain of a chamber's cube
/// symmetry (`x >= y >= z >= 0`), as unit directions from its middle, with
/// each one's length and thickness to the chamber's radius. Every
/// direction is repeated 48 times by the symmetry.
const CRYSTALS: [([f32; 3], f32, f32); 8] = [
    ([0.977577, 0.195515, 0.078206], 0.3, 0.04),
    ([0.908153, 0.408669, 0.090815], 0.18, 0.028),
    ([0.810468, 0.567327, 0.145884], 0.24, 0.034),
    ([0.893249, 0.339435, 0.294772], 0.14, 0.024),
    ([0.782205, 0.484967, 0.391103], 0.26, 0.036),
    ([0.718997, 0.632717, 0.287599], 0.16, 0.026),
    ([0.638252, 0.587192, 0.497836], 0.21, 0.03),
    ([0.992681, 0.119122, 0.019854], 0.12, 0.022),
];

gpu_block! {
    /// What Geode's field reads of a visit (`geode.wgsl`): the inside of a
    /// geode without end -- chambers of banded rock, each opening into its
    /// neighbours through round windows, every one lined with crystals
    /// pointing in to its heart, their tips lit. The ride passes from
    /// chamber to chamber, through the windows and the rock between.
    ///
    /// - **Amethyst**: grey agate, purple crystal.
    /// - **Citrine**: brown rock, gold crystal.
    /// - **Celestite**: white rock, pale blue crystal, glowing.
    ///
    /// Each visit rolls how wide the windows between chambers open, how
    /// long and thick the crystals grow, and how broad the agate's bands
    /// are.
    struct ChambersBlock as "geode" {
        /// A chamber's radius, metres.
        radius: f32,
        /// The radius the crystals are sized to, metres: the chamber's as
        /// authored, at the visit's scale alone, so they keep their size
        /// when the chambers grow (`Interior::grow`).
        size: f32,
        /// The crystals' habit: how long and how thick to the authored.
        habit: Vec2,
        /// How broad the agate's bands are, metres.
        bands: f32,
        /// How brightly the crystals' tips are lit.
        lit: f32,
        /// The crystals: each one's direction and length, and its
        /// thickness (`CRYSTALS`).
        shapes: [Vec4; CRYSTALS.len()],
        thicks: [f32; CRYSTALS.len()],
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn chambers(visit: &Visit, origin: DVec3) -> GpuParams {
    block(visit, origin).pack()
}

fn block(visit: &Visit, origin: DVec3) -> ChambersBlock {
    let period = CHAMBER_PERIOD * f64::from(visit.layout());
    // Always past half the way to the eight nearest, short of the six next.
    let reach = visit.vary(0x6E0D_0001, CHAMBER, 0.442, 0.49);
    ChambersBlock {
        radius: crate::num::narrow(period) * reach,
        size: crate::num::narrow(CHAMBER_PERIOD * f64::from(visit.scale)) * reach,
        habit: Vec2::new(
            visit.vary(0x6E0D_0002, 1.0, 0.7, 1.5),
            visit.vary(0x6E0D_0003, 1.0, 0.7, 1.4),
        ),
        bands: visit.vary(0x6E0D_0004, 14.0, 7.0, 26.0),
        lit: if visit.sub == SubStyle::Third {
            1.0
        } else {
            0.45
        },
        shapes: CRYSTALS.map(|([x, y, z], length, _)| Vec4::new(x, y, z, length)),
        thicks: CRYSTALS.map(|(_, _, thick)| thick),
        salt: crate::num::low32(visit.seed) ^ 0x6E0D,
        grid: GpuFrame::bcc(origin, period),
    }
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Geode,
        name: "Geode",
        description: "Geodes the size of hills split open towards the ride, lined with crystal.",
        lighting: BiomeLighting {
            // A soft light in a violet dusk: the crystals catch it, the rock drinks it.
            sun_direction: [-0.5, -0.55, 0.67],
            sun_color: [1.0, 0.9, 0.85],
            sun_illuminance: 26_000.0,
            fill_color: [0.65, 0.5, 0.85],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.08, 0.12],
            ambient_brightness: 55.0,
            fog_color: [0.5, 0.42, 0.6, 0.55],
            fog_end: 9_000.0,
            sky_zenith: [0.12, 0.08, 0.25],
            sky_horizon: [0.62, 0.45, 0.7],
            exposure_ev100: 10.3,
        },
    },
    archetype: Archetype::Geode,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Mirror, crate::build::Body::Spheres],
    palettes: [
        // Agate grey to amethyst.
        &[
            (0.0, [0.12, 0.12, 0.14]),
            (0.35, [0.42, 0.4, 0.44]),
            (0.65, [0.42, 0.2, 0.62]),
            (1.0, [0.88, 0.7, 1.0]),
        ],
        // Brown rock to citrine.
        &[
            (0.0, [0.14, 0.08, 0.05]),
            (0.35, [0.42, 0.28, 0.18]),
            (0.65, [0.85, 0.55, 0.12]),
            (1.0, [1.0, 0.9, 0.5]),
        ],
        // White rock to celestite.
        &[
            (0.0, [0.35, 0.36, 0.4]),
            (0.35, [0.82, 0.82, 0.84]),
            (0.65, [0.5, 0.7, 0.92]),
            (1.0, [0.85, 0.95, 1.0]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Crystal],
            sub: None,
            kind: SurfaceDetail::Carpet,
            scale: 3.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: chambers,
            block: ChambersBlock::wgsl,
            wgsl: include_str!("geode.wgsl"),
            entry: "geode_field",
        },
        family: [MaterialFamily::Rock; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.16, 0.12, 0.22]),
        saturation: 1.06,
        temperature: -0.02,
        ..WorldGrade::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Built larger, the chambers stand further apart and are larger, and
    /// their crystals keep their authored size.
    #[test]
    fn the_crystals_keep_their_size_when_the_chambers_grow() {
        for seed in 0..32 {
            let dials = crate::build::Dials::of(seed);
            let at = |grow| block(&Visit::of(seed, SubStyle::First, dials, grow), DVec3::ZERO);
            let (one, two) = (at(1.0), at(2.0));
            assert_eq!(one.size, one.radius, "as authored");
            assert_eq!(two.size, one.size);
            assert!((two.radius / one.radius - 2.0).abs() < 1e-5);
            assert_eq!(two.grid.map(|g| g.size), one.grid.map(|g| g.size * 2.0));
        }
    }
}
