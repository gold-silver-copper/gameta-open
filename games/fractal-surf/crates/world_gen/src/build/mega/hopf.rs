//! Hopf Fibration: the three-sphere as circles, every two of them linked
//! once -- the fibres of the Hopf map, stereographically projected to
//! three-space, on nested tori (Leys, Ghys and Alvarez, *Dimensions*,
//! 2008, chapters 7 and 8).

use super::def::prelude::*;
use crate::num::Portable;

gpu_block! {
    /// What Hopf Fibration's field reads of a visit (`hopf.wgsl`): flowers
    /// on every side, each the Hopf fibration of the three-sphere seen from
    /// inside -- its circles, the fibres over points of the two-sphere,
    /// each a ring in space, every two linked once -- the fibres over each
    /// of a few latitudes of the two-sphere filling a torus, the tori nested
    /// round one another. The ride flies through the rings.
    ///
    /// - **Spectrum**: the fibres as rings, each coloured by its base point.
    /// - **Brass**: the tori themselves, an orrery's nested shells.
    /// - **Neon**: dark rings, burning.
    struct HopfBlock as "hopf" {
        /// How far a flower reaches from its centre, metres, and the
        /// three-sphere's radius in it, at the visit's layout scale
        /// (`Visit::layout`).
        radius: f32,
        unit: f32,
        /// The latitudes of the two-sphere drawn, as polar angles from the
        /// fibration's axis: the first's, and the last's.
        first: f32,
        last: f32,
        /// How many latitudes, and fibres on each.
        bands: u32,
        fibres: u32,
        /// A fibre's tube's radius, in the sphere's units: its authored
        /// share as many times less as the flowers grow (`Interior::grow`),
        /// so it keeps its authored thickness in metres.
        tube: f32,
        /// Whether the tori are drawn, not the fibres.
        tori: bool,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn hopf(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 900.0 * f64::from(visit.layout());
    let radius = crate::num::narrow(period) * 0.47;
    let last = visit.vary(0x40BF_0001, 0.78, 0.65, 0.82) * std::f32::consts::PI;
    // The last torus reaches `(1 + sin) / cos` of a half-angle out.
    let half = last * 0.5;
    let reach = (1.0 + half.psin()) / half.pcos();
    HopfBlock {
        radius,
        unit: radius / reach,
        first: visit.vary(0x40BF_0002, 0.25, 0.15, 0.4),
        last,
        bands: crate::num::index32(visit.choose(0x40BF_0003, 3, 5) + 3),
        fibres: crate::num::index32(visit.choose(0x40BF_0004, 4, 8) + 8),
        tube: visit.vary(0x40BF_0005, 0.035, 0.02, 0.06) / visit.grow,
        tori: visit.sub == SubStyle::Second,
        salt: crate::num::low32(visit.seed) ^ 0x40BF,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Hopf,
        name: "Hopf Fibration",
        description: "Every circle linked with every other: the Hopf fibration, a ring at a time.",
        lighting: BiomeLighting {
            // A dark sky, the rings lit by their own colours.
            sun_direction: [0.3, -0.6, 0.74],
            sun_color: [0.9, 0.92, 1.0],
            sun_illuminance: 11000.0,
            fill_color: [0.6, 0.5, 0.9],
            fill_illuminance: 7000.0,
            ambient_color: [0.08, 0.08, 0.12],
            ambient_brightness: 45.0,
            fog_color: [0.1, 0.08, 0.18, 0.55],
            fog_end: 9000.0,
            sky_zenith: [0.02, 0.02, 0.06],
            sky_horizon: [0.2, 0.15, 0.35],
            exposure_ev100: 9.0,
        },
    },
    archetype: Archetype::Hopf,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Spectrum: each ring its own hue round the sphere.
        &[
            (0.0, [0.9, 0.25, 0.3]),
            (0.2, [0.95, 0.6, 0.2]),
            (0.4, [0.9, 0.9, 0.3]),
            (0.6, [0.3, 0.85, 0.5]),
            (0.8, [0.3, 0.55, 0.95]),
            (1.0, [0.7, 0.35, 0.9]),
        ],
        // Brass: an orrery's rings.
        &[
            (0.0, [0.35, 0.2, 0.08]),
            (0.5, [0.8, 0.6, 0.3]),
            (1.0, [1.0, 0.9, 0.6]),
        ],
        // Neon: dark tori, their circles burning.
        &[
            (0.0, [0.02, 0.02, 0.05]),
            (0.6, [0.08, 0.06, 0.16]),
            (1.0, [1.0, 0.4, 0.85]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: hopf,
            block: HopfBlock::wgsl,
            wgsl: include_str!("hopf.wgsl"),
            entry: "hopf_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Built,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.18, 0.12, 0.36]),
        saturation: sub.pick([1.2, 1.0, 1.2]),
        ..WorldGrade::DEFAULT
    }
}
