//! Menger Slices: a four-dimensional Menger sponge, filling all of 4D space,
//! cut by a three-dimensional slice (Hocking, "Diagonal cross-sections of
//! 4D Menger sponges", Bridges 2023).

use super::def::prelude::*;
use glam::Vec4;

/// How many metres one unit of the sponge spans, before the visit's layout
/// scale (`Visit::layout`): a period of it is two units, its greatest holes
/// two thirds of a unit across.
const UNIT: f32 = 360.0;

/// The slices a kit cuts, as the hyperplane's normal: the main diagonal,
/// which cuts the sponge's lattice in the face-centred cubic one so the
/// slice repeats; a plane through two axes; and a direction no lattice
/// vector lies along, so the slice never repeats at all.
const NORMALS: [[f32; 4]; 3] = [
    [1.0, 1.0, 1.0, 1.0],
    [1.0, 1.0, 0.0, 0.0],
    [1.0, 2.0, 3.0, 5.0],
];

gpu_block! {
    /// What Menger Slices' field reads of a visit (`menger_slice.wgsl`): a
    /// four-dimensional Menger sponge -- a hypercube whose every cell with
    /// enough of its coordinates in their middle thirds is cut away, again
    /// in every cell left, without end -- repeated through all of 4D space,
    /// and the 3D slice of it the ride is in. Where the slice crosses the
    /// sponge's tunnels they open as star-shaped halls, hexagram and
    /// rhombic voids the 3D sponge never has; every wall is cut again a
    /// third the size.
    ///
    /// - **Diagonal**: the slice across all four axes alike: hexagram
    ///   halls repeating on a face-centred lattice, white stone and gold.
    /// - **Edge**: a slice through two axes, a sparser sponge (three middle
    ///   coordinates to cut): rust walls over teal light.
    /// - **Skew**: a slice along no lattice direction, so no hall is ever
    ///   seen twice: obsidian, its greatest edges burning violet.
    ///
    /// Each visit rolls where along its normal the slice is cut, how many
    /// middle coordinates cut a cell, and the sponge's size.
    struct SliceBlock as "menger_slice" {
        /// The uninterrupted landscape, centred on its own lattice.
        landscape: GpuFrame,
        /// One unit of the sponge, metres.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How many of a point's four coordinates must lie in their middle
        /// thirds for its cell to be cut.
        holes: u32,
        /// The slice: three orthonormal directions spanning it, and the
        /// point of 4D space its origin is.
        basis: [Vec4; 3],
        at: Vec4,
        /// Whether its greatest edges glow.
        glows: bool,
    }
}

/// Three unit vectors spanning the hyperplane normal to `n`: the axes with
/// `n`'s part taken out, made orthonormal, the first three that are not
/// lost.
pub(super) fn spanning(n: Vec4) -> [Vec4; 3] {
    let n = n.normalize();
    let mut out: Vec<Vec4> = Vec::new();
    for axis in [Vec4::X, Vec4::Y, Vec4::Z, Vec4::W] {
        let mut v = axis - n * n.dot(axis);
        for u in &out {
            v -= *u * u.dot(v);
        }
        if v.length() > 1e-3 && out.len() < 3 {
            out.push(v.normalize());
        }
    }
    [0, 1, 2].map(|k| out.get(k).copied().unwrap_or(Vec4::ZERO))
}

fn slice(visit: &Visit, origin: DVec3) -> GpuParams {
    let kit = visit.choose(0x3E26_0001, visit.sub.index(), NORMALS.len());
    let normal = Vec4::from_array(NORMALS.get(kit).copied().unwrap_or([1.0; 4]));
    let holes = visit.choose(0x3E26_0002, usize::from(visit.sub == SubStyle::Second), 2) + 2;
    let unit = UNIT * visit.layout() * visit.vary(0x3E26_0003, 1.0, 0.8, 1.3);
    let basis = spanning(normal);
    // The slice's origin in 4D: anywhere along the normal within a period
    // (every cut is another sponge), moved to where the block's origin is
    // in the slice -- in `f64`, each coordinate brought into one period of
    // the sponge, so far out it is as exact as at home.
    let along = f64::from(visit.vary(0x3E26_0004, 0.37, 0.0, 2.0));
    let at = origin / f64::from(unit);
    let n = normal.normalize().as_dvec4();
    let [u, v, w] = basis.map(Vec4::as_dvec4);
    let at = (n * along + u * at.x + v * at.y + w * at.z).map(|c| c.rem_euclid(2.0));
    SliceBlock {
        landscape: super::landscape(visit, origin, 608.0, 548.0, 642.0),
        unit,
        grow: visit.grow,
        holes: crate::num::index32(holes),
        basis,
        at: at.as_vec4(),
        glows: visit.sub == SubStyle::Third,
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::MengerSlice,
        name: "Menger Slices",
        description: "A slice through a four-dimensional sponge: star-shaped halls of halls.",
        lighting: BiomeLighting {
            // A low warm sun raking the cut faces, a cool sky in the holes.
            sun_direction: [0.45, -0.55, -0.7],
            sun_color: [1.0, 0.9, 0.75],
            sun_illuminance: 22_000.0,
            fill_color: [0.55, 0.7, 0.95],
            fill_illuminance: 9_000.0,
            ambient_color: [0.12, 0.12, 0.14],
            ambient_brightness: 55.0,
            fog_color: [0.7, 0.72, 0.8, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.3, 0.42, 0.7],
            sky_horizon: [0.85, 0.82, 0.8],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::MengerSlice,
    far_plane: 18_000.0,
    bodies: &[crate::build::Body::Box, crate::build::Body::Mirror],
    palettes: [
        // Diagonal: white stone, warm in its depths, gold at its edges.
        &[
            (0.0, [0.62, 0.56, 0.5]),
            (0.55, [0.93, 0.91, 0.87]),
            (1.0, [1.0, 0.82, 0.38]),
        ],
        // Edge: rust and iron, teal where the light comes through.
        &[
            (0.0, [0.25, 0.1, 0.06]),
            (0.5, [0.62, 0.3, 0.16]),
            (0.8, [0.2, 0.55, 0.55]),
            (1.0, [0.45, 0.95, 0.88]),
        ],
        // Skew: obsidian, its edges violet fire.
        &[
            (0.0, [0.02, 0.01, 0.04]),
            (0.75, [0.1, 0.06, 0.16]),
            (1.0, [0.8, 0.35, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: slice,
            block: SliceBlock::wgsl,
            wgsl: include_str!("menger_slice.wgsl"),
            entry: "menger_slice_field",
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
        bloom: sub.pick([0.12, 0.14, 0.3]),
        saturation: sub.pick([1.0, 1.1, 1.15]),
        contrast: 1.05,
        ..WorldGrade::DEFAULT
    }
}
