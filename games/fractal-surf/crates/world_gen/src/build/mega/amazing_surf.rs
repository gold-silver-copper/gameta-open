//! Amazing Surf: Mandelbulber's `amazing_surf` (after Kali's Amazing
//! Surface, imaginary.org/node/2219) -- the Mandelbox with its box fold
//! across two axes only, so the set is natively a thin, warped sheet --
//! mirrored cell to cell, the sheets lying in layers.
//!
//! Not the `kali` world: that one folds every axis by `abs` and a shift,
//! never adds the point, and keeps a plane, an axis or a ball at a fixed
//! count of folds. This is an escape-time Mandelbox (the point added each
//! step) whose own set is the sheet.

use super::def::prelude::*;
use glam::{Mat3, Vec2, Vec3};

/// How many metres one unit of the set spans, before the visit's layout
/// scale (`Visit::layout`).
const UNIT: f32 = 48.0;

/// How far a cell reaches along the sheet from its centre, in units: the
/// sheet's heart, inside the eight or so it spans.
const ACROSS: f32 = 6.0;

gpu_block! {
    /// What Amazing Surf's field reads of a visit (`amazing_surf.wgsl`):
    /// the set of points whose orbit stays bounded under Mandelbulber's
    /// Amazing Surf -- a box fold across two axes (none across the third),
    /// a sphere fold, a scale, the point added, a small turn -- which is a
    /// sheet a fraction of a unit thick, warped and pierced, spanning
    /// about eight. Mirrored cell to cell, the sheets lie in layers a few
    /// units apart, joined where they warp.
    ///
    /// - **Silk**: low scale, soft pale ribbons over a lilac sky.
    /// - **Shale**: higher scale, flat layered plates, grey-green.
    /// - **Aurora**: dark ribbons, glowing where their orbits run close.
    ///
    /// Each visit rolls the scale, the fold's limits, the sphere fold's
    /// least radius, the turn, the layers' spacing and the sheets' thickness.
    struct SurfBlock as "amazing_surf" {
        /// One unit of the set, metres.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// The scale, the box fold's limits across `x` and `y`, and the
        /// least radius squared the sphere fold clamps to.
        scale: f32,
        limit: Vec2,
        least: f32,
        /// The turn after each step (three columns).
        twist: [Vec3; 3],
        /// How thick a sheet stands, metres: 8 to 16, to ride on either
        /// face, never under the coarsest chunk's cell (8 m), so every chunk
        /// draws it whole (`thickened`).
        thick: f32,
        glows: bool,
        /// The mirrored cells: `ACROSS` units each way along the sheet,
        /// the layers' spacing up.
        cells: GpuFrame,
    }
}

fn surf(visit: &Visit, origin: DVec3) -> GpuParams {
    let unit = UNIT * visit.layout() * visit.vary(0xA5F0_0001, 1.0, 0.85, 1.2);
    let scale = match visit.sub {
        SubStyle::First => visit.vary(0xA5F0_0002, 1.6, 1.5, 1.75),
        SubStyle::Second => visit.vary(0xA5F0_0002, 1.9, 1.75, 2.0),
        SubStyle::Third => visit.vary(0xA5F0_0002, 1.7, 1.5, 1.9),
    };
    let fold = visit.vary(0xA5F0_0003, 1.0, 0.8, 1.3);
    let axis = Vec3::new(
        visit.vary(0xA5F0_0004, 0.6, 0.2, 1.0),
        visit.vary(0xA5F0_0005, -0.4, -1.0, 1.0),
        visit.vary(0xA5F0_0006, 0.7, -1.0, 1.0),
    )
    .normalize_or(Vec3::X);
    let twist = Mat3::from_axis_angle(axis, visit.vary(0xA5F0_0007, 0.12, 0.04, 0.3));
    let spacing = visit.vary(0xA5F0_0008, 3.6, 3.0, 4.5);
    let size = DVec3::new(
        f64::from(ACROSS * 2.0 * unit),
        f64::from(spacing * unit),
        f64::from(ACROSS * 2.0 * unit),
    );
    SurfBlock {
        unit,
        grow: visit.grow,
        scale,
        limit: Vec2::new(fold, fold * visit.vary(0xA5F0_0009, 1.1, 0.85, 1.25)),
        least: visit.vary(0xA5F0_000A, 0.25, 0.15, 0.45),
        twist: [twist.x_axis, twist.y_axis, twist.z_axis],
        thick: visit.vary(0xA5F0_000B, 10.0, 8.0, 16.0),
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(origin, size),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::AmazingSurf,
        name: "Amazing Surf",
        description: "Warped sheets of a flattened Mandelbox, layer over layer.",
        lighting: BiomeLighting {
            // A low sun skimming the layers, light falling between them.
            sun_direction: [0.6, -0.35, 0.72],
            sun_color: [1.0, 0.9, 0.8],
            sun_illuminance: 21_000.0,
            fill_color: [0.75, 0.65, 0.95],
            fill_illuminance: 8_500.0,
            ambient_color: [0.12, 0.1, 0.14],
            ambient_brightness: 55.0,
            fog_color: [0.66, 0.6, 0.74, 0.5],
            fog_end: 7_000.0,
            sky_zenith: [0.3, 0.26, 0.55],
            sky_horizon: [0.9, 0.78, 0.82],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::AmazingSurf,
    far_plane: 14_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        // Silk: pale ribbons, peach at their hearts, a lilac fold.
        &[
            (0.0, [0.98, 0.72, 0.6]),
            (0.5, [0.95, 0.92, 0.9]),
            (1.0, [0.62, 0.55, 0.9]),
        ],
        // Shale: grey-green plates, ochre seams.
        &[
            (0.0, [0.75, 0.55, 0.25]),
            (0.35, [0.35, 0.4, 0.36]),
            (1.0, [0.62, 0.68, 0.6]),
        ],
        // Aurora: dark ribbons, green and magenta light.
        &[
            (0.0, [0.3, 1.0, 0.6]),
            (0.25, [0.06, 0.12, 0.14]),
            (0.8, [0.04, 0.04, 0.08]),
            (1.0, [0.9, 0.3, 0.85]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: surf,
            block: SurfBlock::wgsl,
            wgsl: include_str!("amazing_surf.wgsl"),
            entry: "amazing_surf_field",
        },
        family: [
            MaterialFamily::Organic,
            MaterialFamily::Rock,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.1, 0.34]),
        saturation: sub.pick([1.0, 0.9, 1.2]),
        ..WorldGrade::DEFAULT
    }
}
