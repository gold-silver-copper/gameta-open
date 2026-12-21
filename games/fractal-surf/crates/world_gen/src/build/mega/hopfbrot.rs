//! Hopfbrot: the Mandelbulb of four dimensions in the Hopf coordinates of
//! the 3-sphere (Nylander's name; Knill, "Mandelbulb, Mandelbrot, Mandelring
//! and Hopfbrot", arXiv 2305.17848), cut by 3D slices that are not the
//! Mandelbulb's own.

use super::def::prelude::*;
use super::menger_slice::spanning;
use glam::Vec4;
use crate::num::Portable;

gpu_block! {
    /// What Hopfbrot's field reads of a visit (`hopfbrot.wgsl`): bodies on
    /// every side, each a 3D slice of the Hopfbrot -- the `c` in four
    /// dimensions whose orbit under "`z^m + c`" stays bounded, the power
    /// taken in the Hopf coordinates of the 3-sphere: the radius to the
    /// `m`th, each of the three Hopf angles times `m`. Its slices through
    /// the two Hopf circles are Mandelbulbs; these lean across both, so
    /// the bulbs twist into one another along the Hopf fibres.
    ///
    /// - **Ivory**: power 3, a few great twisted lobes.
    /// - **Lapis**: power 5, lobes in rings of five.
    /// - **Ember**: power 7, dark knots with glowing hearts.
    ///
    /// Each visit rolls the slice: how it leans across the two Hopf
    /// circles, and where along its normal it cuts.
    struct HopfbrotBlock as "hopfbrot" {
        /// How far a body reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The power: odd, so the map is continuous where a Hopf circle
        /// shrinks to a point.
        power: f32,
        /// The slice: three orthonormal directions spanning it, and its
        /// offset along its normal.
        basis: [Vec4; 3],
        at: Vec4,
        /// How thick its thinnest lobes stand, metres: 10, to ride along and
        /// hook, and never under the coarsest chunk's cell (8 m), so every
        /// chunk draws them whole (`thickened`).
        thick: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn hopfbrots(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 880.0 * f64::from(visit.layout());
    let power = visit.sub.pick([3u8, 5, 7]);
    // The slice's normal leans into both Hopf planes and off their axes:
    // a normal along an axis cuts a Mandelbulb.
    let lean = visit.vary(0x40B7_0002, 0.7, 0.4, 1.17);
    let first = visit.vary(0x40B7_0003, 0.6, 0.3, 1.27);
    let second = visit.vary(0x40B7_0004, 1.0, 0.3, 1.27);
    let normal = Vec4::new(
        lean.pcos() * first.pcos(),
        lean.pcos() * first.psin(),
        lean.psin() * second.pcos(),
        lean.psin() * second.psin(),
    );
    let along = visit.vary(0x40B7_0005, 0.15, -0.4, 0.4);
    HopfbrotBlock {
        radius: crate::num::narrow(period) * 0.47,
        grow: visit.grow,
        power: f32::from(power),
        basis: spanning(normal),
        at: normal * along,
        thick: 10.0,
        salt: crate::num::low32(visit.seed) ^ 0x40B7,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Hopfbrot,
        name: "Hopfbrot",
        description: "Slices of the four-dimensional Mandelbulb: bulbs twisting along the Hopf fibres.",
        lighting: BiomeLighting {
            // A low gold sun across the lobes, a deep blue sky in the gaps.
            sun_direction: [0.55, -0.45, -0.7],
            sun_color: [1.0, 0.88, 0.7],
            sun_illuminance: 20_000.0,
            fill_color: [0.45, 0.55, 0.95],
            fill_illuminance: 8_000.0,
            ambient_color: [0.09, 0.09, 0.13],
            ambient_brightness: 50.0,
            fog_color: [0.32, 0.36, 0.55, 0.55],
            fog_end: 8_000.0,
            sky_zenith: [0.08, 0.12, 0.32],
            sky_horizon: [0.62, 0.55, 0.62],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::Hopfbrot,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Ivory: bone and cream, a blue fold in the creases.
        &[
            (0.0, [0.25, 0.32, 0.55]),
            (0.35, [0.72, 0.66, 0.58]),
            (1.0, [0.98, 0.94, 0.86]),
        ],
        // Lapis: deep blue, gold flecks at the tips.
        &[
            (0.0, [0.04, 0.07, 0.25]),
            (0.6, [0.15, 0.3, 0.75]),
            (0.85, [0.5, 0.65, 1.0]),
            (1.0, [1.0, 0.8, 0.35]),
        ],
        // Ember: charcoal knots, their hearts burning orange, a teal fold.
        &[
            (0.0, [1.0, 0.45, 0.12]),
            (0.25, [0.35, 0.1, 0.05]),
            (0.75, [0.06, 0.05, 0.06]),
            (1.0, [0.2, 0.6, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: hopfbrots,
            block: HopfbrotBlock::wgsl,
            wgsl: include_str!("hopfbrot.wgsl"),
            entry: "hopfbrot_field",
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
        bloom: sub.pick([0.12, 0.16, 0.34]),
        saturation: sub.pick([0.95, 1.15, 1.1]),
        ..WorldGrade::DEFAULT
    }
}
