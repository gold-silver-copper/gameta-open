//! Klein Bottles: the Klein bottle, the closed surface with one side,
//! immersed in space as the zero set of Stewart's sextic -- its neck
//! passing through its own wall to open into its base -- as a shell of
//! even thickness, on every side (Stewart, *Game, Set and Math*, 1989; the
//! sextic as Wolfram `MathWorld` gives it).
//!
//! The prompt's other immersions, Boy's surface (Apéry's sextic) and
//! Enneper's surface (its nonic), were tried and dropped: their implicit
//! forms are too unevenly steep for a Lipschitz bound to march
//! (`docs/fractals.md`, `references/papers/worlds/immersions.md`).

use super::def::prelude::*;

gpu_block! {
    /// What Klein Bottles' field reads of a visit (`immersion.wgsl`):
    /// bottles on every side, each turned its own way, each the zero set
    /// of Stewart's sextic as a shell `shell` either side of the surface
    /// -- the neck bending down through the bottle's own wall and opening
    /// into its base, inside and outside one surface. The ride runs down
    /// the neck, through the wall where it crosses itself, and out of the
    /// base onto the outside.
    ///
    /// - **Porcelain**: glazed white, blue on the other side.
    /// - **Glassworks**: green bottle glass, amber on the other side.
    /// - **Seam**: dark glass, the circle where it passes through itself
    ///   alight.
    struct ImmersionBlock as "immersion" {
        /// How far a bottle reaches from its centre, metres, at the visit's
        /// layout scale (`Visit::layout`); its shell's half thickness, in
        /// its own units (the bottle 8 across): its authored share as many
        /// times less as the bottles grow (`Interior::grow`), so the shell
        /// keeps its thickness in metres.
        reach: f32,
        shell: f32,
        /// The most `|grad g|` and `|hess g|` over the bottle's ball.
        steepest: f32,
        bend: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

/// The most the evened sextic `g` climbs (7.70) and its gradient turns
/// (49.2, as the Hessian's Frobenius norm) a unit anywhere in the
/// bottle's ball, found by search on a grid of 25 a side and 60,000
/// points, each held a third higher.
const STEEPEST: f32 = 10.0;
const BEND: f32 = 64.0;

fn immersion(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 900.0 * f64::from(visit.layout() * visit.vary(0x1A3E_0001, 1.0, 0.85, 1.2));
    ImmersionBlock {
        reach: crate::num::narrow(period) * 0.42,
        shell: visit.vary(0x1A3E_0002, 0.09, 0.06, 0.12) / visit.grow,
        steepest: STEEPEST,
        bend: BEND,
        salt: crate::num::low32(visit.seed) ^ 0x1A3E,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Immersion,
        name: "Klein Bottles",
        description: "Bottles whose necks pass through their own walls: one surface, no inside.",
        lighting: BiomeLighting {
            // A gallery's light: a soft key, a cool fill, a bright rim.
            sun_direction: [0.5, -0.7, 0.5],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 23000.0,
            fill_color: [0.62, 0.72, 0.98],
            fill_illuminance: 11000.0,
            ambient_color: [0.13, 0.13, 0.15],
            ambient_brightness: 60.0,
            fog_color: [0.7, 0.72, 0.78, 0.45],
            fog_end: 9000.0,
            sky_zenith: [0.28, 0.34, 0.55],
            sky_horizon: [0.86, 0.86, 0.88],
            exposure_ev100: 10.7,
        },
    },
    archetype: Archetype::Immersion,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Porcelain: white on one side, cobalt on the other.
        &[
            (0.0, [0.12, 0.22, 0.6]),
            (0.45, [0.55, 0.62, 0.85]),
            (1.0, [0.98, 0.97, 0.94]),
        ],
        // Glassworks: bottle green and amber.
        &[
            (0.0, [0.1, 0.35, 0.18]),
            (0.5, [0.45, 0.6, 0.35]),
            (1.0, [0.95, 0.65, 0.25]),
        ],
        // Seam: dark glass, the double circle lit.
        &[
            (0.0, [0.03, 0.04, 0.06]),
            (0.6, [0.12, 0.16, 0.2]),
            (1.0, [0.4, 1.0, 0.85]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: immersion,
            block: ImmersionBlock::wgsl,
            wgsl: include_str!("immersion.wgsl"),
            entry: "immersion_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.14, 0.36]),
        saturation: sub.pick([0.95, 1.1, 1.15]),
        ..WorldGrade::DEFAULT
    }
}
