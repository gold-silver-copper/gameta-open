//! Colossus: a statue as tall as a mountain, half buried in the plain.

use super::def::prelude::*;
use glam::Vec3;

/// The colossi's grid: one figure and the plain it stands in, metres,
/// before the visit's layout scale (`Visit::layout`): the figure is the
/// large form the ride falls past, sized to its cell.
const FIGURE: Vec3 = Vec3::new(620.0, 680.0, 620.0);

gpu_block! {
    /// What Colossus' field reads of a visit (`colossus.wgsl`): figures the
    /// size of mountains on every side, one to each cell of a grid -- each
    /// turned its own way, half buried in a plain of stone at the foot of
    /// its cell, a plain in three broken open, the way down -- their eyes
    /// lit. The ride falls past their shoulders and fingers.
    ///
    /// Three kits:
    /// - **Seated**: a torso on its knees, shoulders squared, the head
    ///   bowed;
    /// - **Face**: only the head above the plain, tilted, as if sinking;
    /// - **Standing**: legs, torso and head, one arm raised to the sky.
    ///
    /// A rolled visit takes any of the three, its figures larger or smaller
    /// in their cells, stouter or slighter of limb, more or fewer of their
    /// plains broken open.
    struct ColossiBlock as "colossus" {
        broken: f32,
        head: f32,
        girth: f32,
        /// The kit (`SubStyle::index`).
        kit: u32,
        salt: u32,
        /// The figures' cells.
        cells: GpuFrame,
    }
}

fn colossi(visit: &Visit, origin: DVec3) -> GpuParams {
    let size = FIGURE * visit.layout() * visit.vary(0xC0A5_0001, 1.0, 0.85, 1.2);
    ColossiBlock {
        broken: visit.vary(0xC0A5_0003, 0.33, 0.15, 0.55),
        head: visit.vary(0xC0A5_0004, 0.2, 0.16, 0.21),
        girth: visit.vary(0xC0A5_0005, 1.0, 0.75, 1.3),
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0xC0A5_0002, visit.sub.index(), 3)).index(),
        ),
        salt: crate::num::low32(visit.seed) ^ 0xC0A5,
        cells: GpuFrame::new(origin, size.as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Colossus,
        name: "Colossus",
        description: "A statue as tall as a mountain, half buried in the plain.",
        lighting: BiomeLighting {
            // Golden hour: the figure lit on one cheek, its shadow kilometres long across the plain.
            sun_direction: [0.75, -0.2, 0.63],
            sun_color: [1.0, 0.8, 0.55],
            sun_illuminance: 20_000.0,
            fill_color: [0.45, 0.5, 0.7],
            fill_illuminance: 6_000.0,
            ambient_color: [0.1, 0.08, 0.06],
            ambient_brightness: 45.0,
            fog_color: [0.85, 0.72, 0.55, 0.45],
            fog_end: 9_000.0,
            sky_zenith: [0.25, 0.35, 0.6],
            sky_horizon: [0.98, 0.8, 0.55],
            exposure_ev100: 9.6,
        },
    },
    archetype: Archetype::Colossus,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.1, 0.12, 0.1]),
            (0.5, [0.36, 0.46, 0.38]),
            (1.0, [0.9, 0.82, 0.6]),
        ],
        &[
            (0.0, [0.2, 0.12, 0.08]),
            (0.5, [0.62, 0.44, 0.3]),
            (1.0, [0.98, 0.88, 0.7]),
        ],
        &[
            (0.0, [0.25, 0.25, 0.28]),
            (0.5, [0.7, 0.7, 0.72]),
            (1.0, [0.98, 0.96, 0.92]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[
            DetailRule {
                families: &[MaterialFamily::Rock],
                sub: None,
                kind: SurfaceDetail::Masonry,
                scale: 2.5,
            },
            DetailRule {
                families: &[MaterialFamily::Built],
                sub: None,
                kind: SurfaceDetail::Plating,
                scale: 2.0,
            },
        ],
    },
    interior: Interior {
        gpu: GpuField {
            params: colossi,
            block: ColossiBlock::wgsl,
            wgsl: include_str!("colossus.wgsl"),
            entry: "colossus_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.1,
        saturation: 1.05,
        temperature: 0.08,
        ..WorldGrade::DEFAULT
    }
}
