//! Torus Knots: knots that wind `p` times round a torus's axis and `q`
//! times through its hole, as tubes the size of viaducts hanging on every
//! side -- trefoils, cinquefoils and their kin.

use super::def::prelude::*;

gpu_block! {
    /// What Torus Knots' field reads of a visit (`knots.wgsl`): knots on
    /// every side, each turned its own way, each a `(p, q)` torus knot --
    /// winding `p` times round its torus's axis and `q` times through its
    /// hole -- as a tube; the ride threads their loops and surfs along them.
    ///
    /// - **Rope**: trefoils and their kin in hemp.
    /// - **Porcelain**: glazed white, cobalt in the turns.
    /// - **Filament**: black tubes, their cores alight.
    struct KnotsBlock as "knots" {
        /// How far a knot reaches from its centre, metres, at the visit's
        /// layout scale (`Visit::layout`); its torus's two radii, and its
        /// tube's, in its units: the tube's its authored share as many
        /// times less as the knots grow (`Interior::grow`), so it keeps
        /// about its authored thickness in metres.
        radius: f32,
        big: f32,
        small: f32,
        tube: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn knots(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 860.0 * f64::from(visit.layout());
    let small = visit.vary(0x4A07_0001, 0.42, 0.3, 0.55);
    let tube = visit.vary(0x4A07_0002, 0.14, 0.09, 0.2) / visit.grow;
    KnotsBlock {
        radius: crate::num::narrow(period) * 0.47,
        big: 1.0,
        small,
        tube,
        salt: crate::num::low32(visit.seed) ^ 0x4A07,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Knots,
        name: "Torus Knots",
        description: "Knotted tubes the size of viaducts: trefoils and their kin on every side.",
        lighting: BiomeLighting {
            // Studio light: a key, a fill, a rim.
            sun_direction: [0.55, -0.6, 0.58],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 22000.0,
            fill_color: [0.6, 0.7, 0.95],
            fill_illuminance: 10000.0,
            ambient_color: [0.12, 0.12, 0.14],
            ambient_brightness: 55.0,
            fog_color: [0.62, 0.64, 0.7, 0.5],
            fog_end: 8500.0,
            sky_zenith: [0.25, 0.3, 0.45],
            sky_horizon: [0.8, 0.8, 0.84],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Knots,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Rope: hemp and tar.
        &[
            (0.0, [0.25, 0.18, 0.1]),
            (0.5, [0.7, 0.58, 0.4]),
            (1.0, [0.95, 0.88, 0.7]),
        ],
        // Porcelain: glazed white, cobalt in its turns.
        &[
            (0.0, [0.1, 0.2, 0.6]),
            (0.5, [0.85, 0.88, 0.95]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Filament: black tubes, their cores alight.
        &[
            (0.0, [0.02, 0.02, 0.03]),
            (0.7, [0.1, 0.08, 0.12]),
            (1.0, [1.0, 0.6, 0.2]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: knots,
            block: KnotsBlock::wgsl,
            wgsl: include_str!("knots.wgsl"),
            entry: "knots_field",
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
        bloom: sub.pick([0.1, 0.12, 0.34]),
        saturation: sub.pick([1.0, 1.05, 1.2]),
        ..WorldGrade::DEFAULT
    }
}
