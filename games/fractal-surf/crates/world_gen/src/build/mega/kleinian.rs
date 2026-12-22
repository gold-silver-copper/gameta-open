//! Kleinian: cliffs of an inversion fractal, spheres packed into spheres.

use super::def::prelude::*;

/// How wide one cell of the cavern's packing is, metres, before the
/// visit's layout scale (`Visit::layout`): the space between the great
/// spheres.
const CAVERN_CELL: f64 = 300.0;

/// How thick the packing's sheets stand, metres: they are the cavern's
/// walls, ridden and hooked on both faces, and where they crowd closer than
/// this they close into rock.
const SHEET: f32 = 16.0;

gpu_block! {
    /// What Kleinian's field reads of a visit (`kleinian.wgsl`): an
    /// Apollonian packing kilometres across, periodic so it fills all of
    /// space -- the ride inside it, spheres packed into spheres on every
    /// side, arches between -- its deepest folds glowing. Each visit rolls
    /// the packing, its cell, and how far its glow reaches.
    struct PackingBlock as "kleinian" {
        /// The uninterrupted landscape, centred on its own lattice.
        landscape: GpuFrame,
        /// How hard each fold inverts -- its kit's as authored, anything
        /// between rolled.
        inversion: f32,
        /// The packing's cell, metres.
        scale: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How far its glow reaches, in the orbit trap.
        reach: f32,
        /// How thick its sheets stand, metres (`thickened`).
        thick: f32,
        /// The packing's cells, twice its scale.
        cells: GpuFrame,
    }
}

fn packing(visit: &Visit, origin: DVec3) -> GpuParams {
    let inversion = visit.sub.pick([1.05, 1.18, 1.3]);
    let packing = CAVERN_CELL * f64::from(visit.vary(0x6C31_0002, 1.0, 0.75, 1.35));
    let scale = packing * f64::from(visit.layout());
    PackingBlock {
        landscape: super::landscape(visit, origin, 520.0, 490.0, 550.0),
        inversion: visit.vary(0x6C31_0001, inversion, 1.0, 1.35),
        scale: crate::num::narrow(scale),
        grow: visit.grow,
        reach: visit.vary(0x6C31_0003, 0.12, 0.07, 0.2),
        thick: SHEET,
        cells: GpuFrame::cubes(origin, scale * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Kleinian,
        name: "Kleinian",
        description: "Walls of an inversion fractal: spheres packed into spheres, forever.",
        lighting: BiomeLighting {
            // A cold clear light through foam of crystal.
            sun_direction: [0.5, -0.55, 0.66],
            sun_color: [0.92, 0.96, 1.0],
            sun_illuminance: 28_000.0,
            fill_color: [0.7, 0.55, 0.9],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.11, 0.16],
            ambient_brightness: 55.0,
            fog_color: [0.6, 0.7, 0.9, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.12, 0.2, 0.42],
            sky_horizon: [0.62, 0.75, 0.92],
            exposure_ev100: 10.5,
        },
    },
    archetype: Archetype::Kleinian,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres, crate::build::Body::Mirror],
    palettes: [
        &[
            (0.0, [0.1, 0.15, 0.25]),
            (0.5, [0.55, 0.72, 0.88]),
            (1.0, [0.92, 0.97, 1.0]),
        ],
        &[
            (0.0, [0.08, 0.03, 0.14]),
            (0.5, [0.42, 0.2, 0.6]),
            (1.0, [0.95, 0.7, 1.0]),
        ],
        &[
            (0.0, [0.18, 0.1, 0.03]),
            (0.5, [0.7, 0.5, 0.2]),
            (1.0, [1.0, 0.9, 0.6]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: packing,
            block: PackingBlock::wgsl,
            wgsl: include_str!("kleinian.wgsl"),
            entry: "kleinian_field",
        },
        family: [MaterialFamily::Rock; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.2, 0.1]),
        temperature: -0.05,
        ..WorldGrade::DEFAULT
    }
}
