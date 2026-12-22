//! Penta Slices: Hocking's pentagonal relatives of the Menger slice
//! ("Menger-slice inspired fractals based on the pentagon, dodecahedron,
//! and 120-cell", Bridges 2024) -- a dodecahedron, or a pentagon, with a
//! star cut through it and a copy a scale smaller at each vertex and edge
//! midpoint cut again, without end. Not periodic, so they stand on a
//! lattice as great objects.

use super::def::prelude::*;
use super::menger_slice::spanning;
use glam::Vec4;
use crate::num::Portable;

gpu_block! {
    /// What Penta Slices' field reads of a visit (`penta_slice.wgsl`):
    /// great objects on every side, each a pentagonal sponge -- a
    /// dodecahedron tunnelled through every face by a pentagram, a copy of
    /// it `scale` times smaller standing at each of its 20 vertices and 30
    /// edge midpoints, tunnelled the same way, and so on down -- turned its
    /// own way. Star windows open in star windows; inside, the tunnels meet
    /// in a cavern with five-fold walls.
    ///
    /// - **Dodecahedra**: the sponge in pale stone, gold in its depths.
    /// - **Duoprism**: a 3D slice of the 4D sponge whose points are pairs
    ///   of points of two pentagon sponges (Hocking's pentagon-pentagram
    ///   fractal) -- two of them crossed through the fourth dimension, the
    ///   slice turned its own way each visit: verdigris and copper.
    /// - **Lanterns**: the sponge in dark bronze, wider stars, the rims of
    ///   its great star windows burning.
    ///
    /// Each visit rolls the scale between copies and how far the stars'
    /// tips reach.
    struct PentaBlock as "penta_slice" {
        /// How far an object reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How many times smaller each copy is than the shape it stands on.
        scale: f32,
        /// How far a star's tips reach, as a share of a face's (or the
        /// pentagon's) circumradius.
        tip: f32,
        /// The 4D slice: three orthonormal directions spanning it, and its
        /// offset along its normal.
        basis: [Vec4; 3],
        at: Vec4,
        /// Whether the object is the 4D slice.
        four: bool,
        glows: bool,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn pentas(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 900.0 * f64::from(visit.layout());
    let four = visit.sub == SubStyle::Second;
    // The duoprism: a normal leaning into both planes, so each pentagon
    // sponge is seen as a prism along its own direction.
    let lean = visit.vary(0x9E57_0004, 0.8, 0.55, 1.05);
    let turn_u = visit.vary(0x9E57_0005, 0.3, 0.0, 1.2);
    let turn_v = visit.vary(0x9E57_0006, 0.9, 0.0, 1.2);
    let normal = Vec4::new(
        lean.pcos() * turn_u.pcos(),
        lean.pcos() * turn_u.psin(),
        lean.psin() * turn_v.pcos(),
        lean.psin() * turn_v.psin(),
    );
    let along = visit.vary(0x9E57_0007, 0.05, -0.15, 0.15);
    let (scale, tip) = match visit.sub {
        SubStyle::First => (
            visit.vary(0x9E57_0001, 4.0, 3.6, 4.4),
            visit.vary(0x9E57_0002, 0.5, 0.42, 0.6),
        ),
        SubStyle::Second => (
            visit.vary(0x9E57_0001, 3.25, 3.1, 3.6),
            visit.vary(0x9E57_0002, 0.62, 0.5, 0.72),
        ),
        SubStyle::Third => (
            visit.vary(0x9E57_0001, 3.6, 3.3, 3.9),
            visit.vary(0x9E57_0002, 0.62, 0.55, 0.72),
        ),
    };
    PentaBlock {
        radius: crate::num::narrow(period) * 0.47,
        grow: visit.grow,
        scale,
        tip,
        basis: spanning(normal),
        at: normal * along,
        four,
        glows: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed) ^ 0x9E57,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::PentaSlice,
        name: "Penta Slices",
        description: "Pentagonal sponges: star windows in star windows, hanging in the haze.",
        lighting: BiomeLighting {
            // A high white sun down the star tunnels, a warm haze between.
            sun_direction: [-0.35, -0.8, 0.45],
            sun_color: [1.0, 0.95, 0.85],
            sun_illuminance: 24_000.0,
            fill_color: [0.6, 0.75, 0.95],
            fill_illuminance: 8_000.0,
            ambient_color: [0.12, 0.11, 0.12],
            ambient_brightness: 55.0,
            fog_color: [0.78, 0.72, 0.68, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.28, 0.36, 0.62],
            sky_horizon: [0.9, 0.8, 0.72],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::PentaSlice,
    far_plane: 17_000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        // Dodecahedra: pale stone, gold in the deep stars, a blue fold.
        &[
            (0.0, [0.55, 0.52, 0.5]),
            (0.45, [0.9, 0.88, 0.82]),
            (0.8, [0.95, 0.75, 0.35]),
            (1.0, [0.35, 0.5, 0.95]),
        ],
        // Duoprism: verdigris and copper.
        &[
            (0.0, [0.12, 0.3, 0.28]),
            (0.5, [0.3, 0.7, 0.6]),
            (0.8, [0.8, 0.45, 0.25]),
            (1.0, [1.0, 0.7, 0.45]),
        ],
        // Lanterns: dark bronze, its star rims burning amber, a violet fold.
        &[
            (0.0, [0.05, 0.03, 0.04]),
            (0.6, [0.28, 0.18, 0.1]),
            (0.85, [1.0, 0.62, 0.2]),
            (1.0, [0.6, 0.35, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: pentas,
            block: PentaBlock::wgsl,
            wgsl: include_str!("penta_slice.wgsl"),
            entry: "penta_slice_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Rock,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.14, 0.32]),
        saturation: sub.pick([1.0, 1.1, 1.15]),
        contrast: 1.05,
        ..WorldGrade::DEFAULT
    }
}
