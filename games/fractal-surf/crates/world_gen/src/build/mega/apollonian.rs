//! Apollonian: balls of curved space, each a hyperbolic honeycomb seen
//! from inside -- rings within rings to the horizon.

use super::def::prelude::*;
use crate::build::volume::sdf::Honeycomb;

/// The radius of one of the world's balls of curved space, metres, before
/// the visit's layout scale (`Visit::layout`).
const BALL: f32 = 1_700.0;

/// The compact regular honeycombs of hyperbolic space a ball may hold.
///
/// - **Cubes**: `{4,3,5}`, cubes five to an edge.
/// - **Dodecahedra**: `{5,3,4}`, dodecahedra four to an edge.
/// - **Icosahedra**: `{3,5,3}`, icosahedra three to an edge.
/// - **Great dodecahedra**: `{5,3,5}`, dodecahedra five to an edge.
const HONEYCOMBS: [[f32; 3]; 4] = [
    [4.0, 3.0, 5.0],
    [5.0, 3.0, 4.0],
    [3.0, 5.0, 3.0],
    [5.0, 3.0, 5.0],
];

gpu_block! {
    /// What Apollonian's field reads of a visit (`apollonian.wgsl`): balls
    /// of hyperbolic space packed through all of it, and in each a regular
    /// honeycomb -- equal cells on every side, their faces windows round as
    /// rings, rings within rings receding to the ball's rim, where the cells
    /// grow too fine to see and close into one rind. The ride crosses from
    /// ball to ball through the gulfs between, the vertices of every cell
    /// lit.
    ///
    /// Each visit rolls the honeycomb, how far apart the balls stand, and
    /// how heavy the cells' beams and panels are and how wide their
    /// windows.
    struct UniversesBlock as "apollonian" {
        islands: GpuFrame,
        /// A ball's radius, metres.
        radius: f32,
        /// How thick a cell's beams and panels are, in ball radii: their
        /// authored metres at the visit's scale alone, so they keep their
        /// thickness when the balls grow (`Interior::grow`); and how wide
        /// its windows are, to the face's reach to its vertex.
        beam: f32,
        panel: f32,
        window: f32,
        /// Its honeycomb: its kit's as authored, any of them rolled.
        honeycomb: Honeycomb,
        salt: u32,
        /// The balls' two grids.
        grid: [GpuFrame; 2],
    }
}

fn universes(visit: &Visit, origin: DVec3) -> GpuParams {
    let radius = BALL * visit.layout();
    // Packed body-centred, so they all but touch -- or, some visits, stand
    // a little apart.
    let reach = visit.vary(0xA901_0001, 0.48, 0.4, 0.48);
    let pick = visit.choose(0xA901_0002, visit.sub.index(), HONEYCOMBS.len());
    let [p, q, r] = HONEYCOMBS.get(pick).copied().unwrap_or([4.0, 3.0, 5.0]);
    UniversesBlock {
        islands: super::atlas::islands(origin, visit),
        radius,
        beam: visit.vary(0xA901_0003, 0.012, 0.008, 0.02) / visit.grow,
        panel: visit.vary(0xA901_0004, 0.003, 0.002, 0.005) / visit.grow,
        window: visit.vary(0xA901_0005, 0.72, 0.55, 0.85),
        honeycomb: Honeycomb::new(p, q, r),
        salt: crate::num::low32(visit.seed) ^ 0xA9011,
        grid: GpuFrame::bcc(origin, f64::from(radius / reach)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Apollonian,
        name: "Apollonian",
        description: "Inside curved space: honeycombs of equal cells, ringed windows within ringed windows to the horizon.",
        lighting: BiomeLighting {
            // Night between the rings: deep blue air, the rings' own light.
            sun_direction: [-0.3, -0.55, -0.78],
            sun_color: [1.0, 0.92, 0.8],
            sun_illuminance: 14_000.0,
            fill_color: [0.55, 0.58, 0.72],
            fill_illuminance: 4_500.0,
            ambient_color: [0.06, 0.06, 0.08],
            ambient_brightness: 40.0,
            fog_color: [0.07, 0.09, 0.2, 0.45],
            fog_end: 7_500.0,
            sky_zenith: [0.02, 0.03, 0.09],
            sky_horizon: [0.22, 0.28, 0.52],
            exposure_ev100: 8.6,
        },
    },
    archetype: Archetype::Apollonian,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres, crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.1, 0.08, 0.05]),
            (0.5, [0.72, 0.52, 0.26]),
            (1.0, [1.0, 0.86, 0.56]),
        ],
        &[
            (0.0, [0.08, 0.04, 0.12]),
            (0.5, [0.5, 0.3, 0.7]),
            (1.0, [1.0, 0.85, 1.0]),
        ],
        &[
            (0.0, [0.1, 0.07, 0.04]),
            (0.5, [0.6, 0.45, 0.2]),
            (1.0, [1.0, 0.9, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: universes,
            block: UniversesBlock::wgsl,
            wgsl: include_str!("apollonian.wgsl"),
            entry: "apollonian_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.28,
        saturation: 1.05,
        ..WorldGrade::DEFAULT
    }
}
