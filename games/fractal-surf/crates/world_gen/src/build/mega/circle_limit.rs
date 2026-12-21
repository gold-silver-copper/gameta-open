//! Circle Limit: discs of the hyperbolic plane hung in the sky, each a
//! tiling of equal tiles shrinking without end towards its rim.

use super::def::prelude::*;
use glam::Vec4;
use crate::num::Portable;

/// How far apart the discs hang, metres, before the visit's layout scale
/// (`Visit::layout`): one to a cell of each grid of a body-centred lattice.
const DISC_PERIOD: f64 = 820.0;

/// How far a disc reaches from its centre, in periods.
const DISC_REACH: f32 = 0.47;

/// The tilings a disc may take, `{p, q}`: `p`-gons, `q` about each vertex,
/// every one hyperbolic (`1/p + 1/q < 1/2`).
const TILINGS: [(f32, f32); 7] = [
    (7.0, 3.0),
    (5.0, 4.0),
    (4.0, 5.0),
    (6.0, 4.0),
    (8.0, 3.0),
    (4.0, 6.0),
    (3.0, 7.0),
];

/// A regular tiling `{p, q}` of the Poincaré disc, built by folding
/// (`circle_limit_at`): two mirror lines through the centre at `pi / p`
/// and a mirror circle square to the disc's rim, the fundamental triangle
/// the side of each holding the centre (Coxeter's construction;
/// `sdf::Honeycomb` is the same in 3D). As the GPU takes it: the second
/// mirror line's normal (the first is `y = 0`), and the mirror circle's
/// centre, on `+x`, and radius.
fn tiling(p: f32, q: f32) -> Vec4 {
    use std::f32::consts::PI;
    let a = PI / p;
    // Square to the rim (`d^2 = 1 + r^2`), meeting the second line at
    // `pi / q`: `d sin(pi / p) = r cos(pi / q)`.
    let ratio = (PI / q).pcos() / a.psin();
    let radius = 1.0 / (ratio * ratio - 1.0).max(1e-4).sqrt();
    Vec4::new(-a.psin(), a.pcos(), (1.0 + radius * radius).sqrt(), radius)
}

gpu_block! {
    /// What Circle Limit's field reads of a visit (`circle_limit.wgsl`):
    /// discs on every side, above as below, each the Poincaré disc tiled by
    /// equal `{p, q}` tiles (its own tiling, by its roll) -- built as beams
    /// along the tiles' edges, finer and finer out to a rim where they run
    /// together -- each hung at its own tilt, so the ride threads between
    /// screens of lace, through their great central tiles, past their rims.
    ///
    /// - **Lace**: white beams under a high, pale sky, the spokes drawn too.
    /// - **Escher**: black and cream, every other ring of tiles glazed.
    /// - **Rose**: a rose window's leading at dusk, the tiles alight.
    struct DiscsBlock as "circle_limit" {
        /// How far a disc reaches from its centre, metres, and the beams'
        /// half width at its centre, a share of the disc as authored.
        reach: f32,
        beam: f32,
        /// How far a disc reaches as authored, metres, at the visit's scale
        /// alone: its beams and its thickness are sized to it, so they keep
        /// their size when the discs and their tiles grow
        /// (`Interior::grow`).
        authored: f32,
        /// The tilings this visit's discs take: a run of three from the
        /// list, so a visit has its own family of discs.
        tilings: [Vec4; 3],
        salt: u32,
        /// The kit (its index).
        kit: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn discs(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = DISC_PERIOD * f64::from(visit.layout());
    let first = crate::num::cell_index(visit.roll(0xC1C1_0002) * 7.0, TILINGS.len());
    DiscsBlock {
        reach: crate::num::narrow(period) * DISC_REACH,
        beam: 0.009 + 0.015 * visit.roll(0xC1C1_0001),
        authored: crate::num::narrow(DISC_PERIOD * f64::from(visit.scale)) * DISC_REACH,
        tilings: std::array::from_fn(|k| {
            let (tp, tq) = TILINGS
                .get((first + k) % TILINGS.len())
                .copied()
                .unwrap_or((7.0, 3.0));
            tiling(tp, tq)
        }),
        salt: crate::num::low32(visit.seed) ^ 0xC1C1,
        kit: crate::num::index32(visit.sub.index()),
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::CircleLimit,
        name: "Circle Limit",
        description: "Discs of the hyperbolic plane hung in the sky: equal tiles shrinking forever to each rim.",
        lighting: BiomeLighting {
            // A high sun straight through the lace, its shadow a tiling.
            sun_direction: [0.15, -0.95, 0.27],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 32_000.0,
            fill_color: [0.6, 0.65, 0.85],
            fill_illuminance: 11_000.0,
            ambient_color: [0.15, 0.15, 0.18],
            ambient_brightness: 65.0,
            fog_color: [0.8, 0.84, 0.92, 0.4],
            fog_end: 10_000.0,
            sky_zenith: [0.32, 0.5, 0.85],
            sky_horizon: [0.88, 0.9, 0.96],
            exposure_ev100: 11.0,
        },
    },
    archetype: Archetype::CircleLimit,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Lace: bone white to a pale blue at the rim.
        &[
            (0.0, [0.55, 0.6, 0.7]),
            (0.5, [0.85, 0.86, 0.88]),
            (1.0, [0.98, 0.97, 0.94]),
        ],
        // Escher: black to cream, a rust between.
        &[
            (0.0, [0.06, 0.05, 0.05]),
            (0.35, [0.18, 0.15, 0.13]),
            (0.65, [0.6, 0.32, 0.18]),
            (1.0, [0.95, 0.88, 0.72]),
        ],
        // Rose: lead and jewel colours.
        &[
            (0.0, [0.08, 0.06, 0.1]),
            (0.3, [0.15, 0.2, 0.6]),
            (0.6, [0.7, 0.12, 0.2]),
            (0.85, [0.95, 0.7, 0.2]),
            (1.0, [0.3, 0.8, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: discs,
            block: DiscsBlock::wgsl,
            wgsl: include_str!("circle_limit.wgsl"),
            entry: "circle_limit_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.1, 0.3]),
        saturation: sub.pick([0.9, 1.0, 1.15]),
        temperature: sub.pick([-0.04, 0.05, 0.12]),
        contrast: sub.pick([1.0, 1.15, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
