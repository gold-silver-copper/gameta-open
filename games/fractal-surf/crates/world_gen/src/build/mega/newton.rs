//! Newton Basins: Newton's method for `z^n - 1` over the quaternions --
//! every point runs to a root, and the films between the basins of
//! different roots are the Julia set, lobe on lobe (after Sandin et al.'s
//! quaternion Julia sets, EVL, and Hart's distance estimate).

use super::def::prelude::*;
use super::menger_slice::spanning;
use glam::Vec4;
use crate::num::Portable;

/// How many units the mirrored cell reaches from its centre: the lobes
/// near the roots, within about twice their radius.
const REACH: f64 = 2.2;

gpu_block! {
    /// What Newton Basins' field reads of a visit (`newton.wgsl`): films
    /// filling space, the boundaries between the basins of Newton's method
    /// for `z^n - 1` over the quaternions -- the points that run to one
    /// root and those that run to another -- in a 3D slice, mirrored cell
    /// to cell. The polynomial is real, so each basin is the complex one
    /// turned about the real axis: chains of lobes strung on rings, every
    /// lobe budding smaller lobes where three basins meet. Each side of a
    /// film is painted by the root it runs to.
    ///
    /// - **Trefoil**: `z^3 - 1`, pearl films over a blue sky.
    /// - **Quatrefoil**: `z^4 - 1`, rose and slate.
    /// - **Cinquefoil**: `z^5 - 1`, dark films glowing where the method is
    ///   slowest, along the Julia set's finest lobes.
    ///
    /// Each visit rolls the slice (how far it tilts off the real axis, and
    /// where it cuts), the films' thickness and their size.
    struct NewtonBlock as "newton" {
        /// One unit of the complex plane, metres: the visit's layout scale
        /// (`Visit::layout`).
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The polynomial's degree.
        power: u32,
        /// How thick its films stand, metres: 8 to 12, membranes to ride
        /// on either face, never under the coarsest chunk's cell (8 m), so
        /// every chunk draws them whole (`thickened`).
        thick: f32,
        /// The slice: three orthonormal directions spanning it, and its
        /// offset along its normal.
        basis: [Vec4; 3],
        at: Vec4,
        glows: bool,
        /// The mirrored cells.
        cells: GpuFrame,
    }
}

fn basins(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = 130.0 * visit.layout() * visit.vary(0x4E37_0001, 1.0, 0.8, 1.25);
    // The normal leans off the imaginary space toward the real axis: at
    // no lean the slice holds the real axis, and the films are turned
    // about it exactly.
    let lean = visit.vary(0x4E37_0002, 0.25, 0.0, 0.6);
    let toward = visit.vary(0x4E37_0003, 0.5, 0.0, 1.5);
    let normal = Vec4::new(
        lean.psin(),
        lean.pcos() * toward.pcos(),
        lean.pcos() * toward.psin(),
        0.0,
    );
    let along = visit.vary(0x4E37_0004, 0.2, 0.0, 0.5);
    NewtonBlock {
        unit,
        grow: visit.grow,
        power: visit.sub.pick([3, 4, 5]),
        thick: visit.vary(0x4E37_0005, 10.0, 8.0, 12.0),
        basis: spanning(normal),
        at: normal * along,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, f64::from(unit) * REACH * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Newton,
        name: "Newton Basins",
        description: "The films between the basins of Newton's method: lobes budding lobes.",
        lighting: BiomeLighting {
            // A soft high sun through translucent-looking films, a pale sky.
            sun_direction: [0.2, -0.85, -0.45],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 18_000.0,
            fill_color: [0.65, 0.75, 1.0],
            fill_illuminance: 9_000.0,
            ambient_color: [0.13, 0.13, 0.16],
            ambient_brightness: 60.0,
            fog_color: [0.62, 0.66, 0.78, 0.5],
            fog_end: 7_500.0,
            sky_zenith: [0.22, 0.32, 0.6],
            sky_horizon: [0.82, 0.8, 0.86],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Newton,
    far_plane: 15_000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Trefoil: pearl, one basin warm and the others cool.
        &[
            (0.0, [0.95, 0.8, 0.62]),
            (0.45, [0.9, 0.9, 0.92]),
            (1.0, [0.45, 0.6, 0.95]),
        ],
        // Quatrefoil: rose and slate.
        &[
            (0.0, [0.85, 0.42, 0.5]),
            (0.5, [0.55, 0.55, 0.62]),
            (1.0, [0.25, 0.35, 0.45]),
        ],
        // Cinquefoil: dark films, cyan and magenta where they glow.
        &[
            (0.0, [0.05, 0.05, 0.08]),
            (0.5, [0.12, 0.08, 0.2]),
            (0.8, [0.2, 0.85, 0.95]),
            (1.0, [1.0, 0.3, 0.8]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: basins,
            block: NewtonBlock::wgsl,
            wgsl: include_str!("newton.wgsl"),
            entry: "newton_field",
        },
        family: [
            MaterialFamily::Organic,
            MaterialFamily::Organic,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.12, 0.34]),
        saturation: sub.pick([0.95, 1.05, 1.2]),
        ..WorldGrade::DEFAULT
    }
}
