//! Zeta Landscape: the Riemann zeta function as land -- `log |zeta(s)|`
//! over the strip `-1 <= sigma <= 3`, its zeros sinkholes down the
//! critical line, its pole a mesa, the plateau of the functional
//! equation's growth to the west and the flat of the Euler product to the
//! east (Edwards, *Riemann's Zeta Function*, 6.4; Borwein 2000).

use crate::num::Portable;

use super::def::prelude::*;

gpu_block! {
    /// What Zeta Landscape's field reads of a visit (`zeta.wgsl`): decks
    /// stacked through space, and on each the land `log |zeta(s)|` -- east
    /// to west `sigma` from 3 to -1, north `t` from 0 up the critical
    /// strip, mirrored band to band -- softened at the zeros to
    /// `log eps`, capped at the pole. The ride drops into the sinkholes
    /// strung along the critical line and climbs the walls of the
    /// plateau where `|zeta|` grows.
    ///
    /// - **Phase**: the land painted by the phase of `zeta`.
    /// - **Clay**: the same in fired earth.
    /// - **Zeros**: dark land, every zero a lit well.
    struct ZetaBlock as "zeta" {
        /// Metres a unit of `sigma` and of `t`, and a unit of
        /// `log |zeta|`, at the visit's layout scale (`Visit::layout`); the
        /// deck's own height under the land, as authored at the visit's
        /// scale alone, so the decks keep their thickness when the land
        /// grows (`Interior::grow`).
        unit: f32,
        relief: f32,
        base: f32,
        /// The softening at the zeros (`log (|zeta|^2 + eps^2) / 2`) and
        /// the cap at the pole.
        soft: f32,
        cap: f32,
        /// The steepest the softened land climbs a unit of `s` (searched
        /// over the strip, with a quarter more for what the search missed).
        steepest: f32,
        glows: bool,
        /// Cells four units of `sigma` across, `span` of `t`, a storey
        /// high.
        cells: GpuFrame,
    }
}

/// The softening and the cap every visit draws with, and the steepest the
/// land gets with them anywhere in the strip `-1 <= sigma <= 3`,
/// `0 <= t <= 50` (7.41 per unit of `s` on a grid of 0.02, held at 9.3).
const SOFT: f32 = 0.15;
const CAP: f32 = 1.5;
const STEEPEST: f32 = 9.3;

fn zeta(visit: &Visit, origin: DVec3) -> GpuParams {
    let stretch = visit.vary(0x2E7A_0001, 1.0, 0.8, 1.25);
    let unit = 150.0 * visit.layout() * stretch;
    let rise = visit.vary(0x2E7A_0002, 0.27, 0.2, 0.35);
    let relief = unit * rise;
    let span = visit.vary(0x2E7A_0003, 42.0, 34.0, 50.0);
    let base = 150.0 * visit.scale * stretch * rise * 0.4;
    // The highest land, and the air over it to the deck above.
    let top = base + relief * (CAP - SOFT.pln());
    let storey = top * visit.vary(0x2E7A_0004, 1.8, 1.5, 2.3);
    ZetaBlock {
        unit,
        relief,
        base,
        soft: SOFT,
        cap: CAP,
        steepest: STEEPEST,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(
            origin,
            DVec3::new(
                f64::from(unit) * 4.0,
                f64::from(storey),
                f64::from(unit * span),
            ),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Zeta,
        name: "Zeta Landscape",
        description: "The Riemann zeta function as land: its zeros sinkholes down the critical line.",
        lighting: BiomeLighting {
            // A low evening sun across the sinkholes.
            sun_direction: [0.7, -0.38, 0.6],
            sun_color: [1.0, 0.86, 0.7],
            sun_illuminance: 20000.0,
            fill_color: [0.55, 0.62, 0.9],
            fill_illuminance: 9000.0,
            ambient_color: [0.12, 0.11, 0.13],
            ambient_brightness: 55.0,
            fog_color: [0.7, 0.62, 0.62, 0.5],
            fog_end: 9000.0,
            sky_zenith: [0.25, 0.3, 0.55],
            sky_horizon: [0.92, 0.78, 0.66],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Zeta,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Phase: teal where zeta is negative, coral where positive.
        &[
            (0.0, [0.1, 0.45, 0.5]),
            (0.5, [0.85, 0.82, 0.7]),
            (1.0, [0.9, 0.4, 0.3]),
        ],
        // Clay: fired earth, ochre to umber.
        &[
            (0.0, [0.35, 0.2, 0.12]),
            (0.5, [0.7, 0.5, 0.3]),
            (1.0, [0.92, 0.8, 0.55]),
        ],
        // Zeros: dark land, the wells lit gold.
        &[
            (0.0, [0.03, 0.03, 0.07]),
            (0.6, [0.12, 0.1, 0.2]),
            (1.0, [1.0, 0.75, 0.3]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: zeta,
            block: ZetaBlock::wgsl,
            wgsl: include_str!("zeta.wgsl"),
            entry: "zeta_field",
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
        bloom: sub.pick([0.1, 0.08, 0.36]),
        saturation: sub.pick([1.1, 0.95, 1.15]),
        ..WorldGrade::DEFAULT
    }
}
