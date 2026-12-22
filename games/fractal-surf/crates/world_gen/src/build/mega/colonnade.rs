//! Colonnade: Knighty's pseudo-Kleinian folds, a temple of twisted columns
//! and pierced discs without end.

use super::def::prelude::*;
use glam::Vec3;

/// How many metres one unit of the folds' frame spans, before the visit's
/// layout scale (`Visit::layout`): its columns come out tens of metres
/// thick, its halls hundreds.
const UNIT: f64 = 170.0;

/// How thick the folds' discs and columns stand, metres: they have no
/// bulk of their own, so this is all of it -- a column to ride round, a
/// disc to land on, the same in every chunk.
const THICK: f32 = 12.0;

gpu_block! {
    /// What Colonnade's field reads of a visit (`colonnade.wgsl`): the
    /// pseudo-Kleinian -- the folds of a Kleinian group's limit set traded
    /// for a box fold and a sphere's inversion, which make something like
    /// architecture -- mirrored cell to cell so it fills space (the box fold
    /// is itself a mirror, so the cells are its own). Columns stand on every
    /// side, twisted and fluted at every scale, carrying discs pierced by
    /// smaller columns, the ride through the aisles between.
    struct FoldsBlock as "colonnade" {
        /// The half-width of the box space is folded into, how large the
        /// sphere it is inverted in, and how thick the columns stand.
        half: f32,
        sphere: f32,
        column: f32,
        /// How thick the discs and the columns stand, metres
        /// (`thickened`).
        thick: f32,
        /// One unit of the folds' frame, metres.
        unit: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): it takes more folds, so its finest columns keep
        /// their authored size.
        grow: f32,
        /// The shift after each fold.
        shift: Vec3,
        glows: bool,
        /// The mirrored cells.
        cells: GpuFrame,
    }
}

/// The visit's folds: each kit an anchor, every visit rolled about it.
fn folds(visit: &Visit, origin: DVec3) -> GpuParams {
    let roll = |salt: u64| visit.roll(0xC01A_0000 | salt);
    // - **Marble**: a broad box, slender columns.
    // - **Basalt**: a squat box, thick drums, the shift leaning them.
    // - **Gilt**: a tall sphere, lacework discs.
    let (half, sphere, column) =
        visit
            .sub
            .pick([(0.93, 1.0, 0.92), (0.86, 1.1, 1.1), (0.96, 0.92, 0.8)]);
    let half = half + 0.05 * (roll(1) - 0.5);
    let unit = UNIT * f64::from(visit.layout());
    FoldsBlock {
        half,
        sphere: sphere + 0.12 * (roll(2) - 0.5),
        column: column * (0.9 + 0.2 * roll(6)),
        thick: THICK,
        unit: crate::num::narrow(unit),
        grow: visit.grow,
        shift: Vec3::new(roll(3) - 0.5, roll(4) - 0.5, roll(5) - 0.5) * 0.08,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, unit * f64::from(half) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Colonnade,
        name: "Colonnade",
        description: "A temple without end: twisted columns carrying pierced discs, every column columns.",
        lighting: BiomeLighting {
            // A low clear sun raking down the aisles, the shadows long.
            sun_direction: [0.7, -0.35, 0.62],
            sun_color: [1.0, 0.92, 0.8],
            sun_illuminance: 30_000.0,
            fill_color: [0.55, 0.62, 0.8],
            fill_illuminance: 9_000.0,
            ambient_color: [0.12, 0.11, 0.1],
            ambient_brightness: 55.0,
            fog_color: [0.82, 0.78, 0.72, 0.4],
            fog_end: 9_500.0,
            sky_zenith: [0.3, 0.45, 0.72],
            sky_horizon: [0.9, 0.85, 0.78],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Colonnade,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Marble: white veined grey, warm in the hollows.
        &[
            (0.0, [0.42, 0.38, 0.34]),
            (0.45, [0.82, 0.8, 0.76]),
            (0.8, [0.95, 0.94, 0.92]),
            (1.0, [0.88, 0.84, 0.95]),
        ],
        // Basalt: black and slate, a green patina on the drums.
        &[
            (0.0, [0.05, 0.05, 0.06]),
            (0.5, [0.2, 0.22, 0.24]),
            (0.85, [0.3, 0.45, 0.4]),
            (1.0, [0.55, 0.7, 0.6]),
        ],
        // Gilt: lacquer red and gold, the deepest folds alight.
        &[
            (0.0, [0.25, 0.04, 0.04]),
            (0.4, [0.6, 0.12, 0.08]),
            (0.75, [0.9, 0.62, 0.25]),
            (1.0, [1.0, 0.9, 0.55]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: folds,
            block: FoldsBlock::wgsl,
            wgsl: include_str!("colonnade.wgsl"),
            entry: "colonnade_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Rock,
            MaterialFamily::Built,
        ],
        grow: 2.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.06, 0.24]),
        saturation: sub.pick([0.95, 0.9, 1.12]),
        temperature: sub.pick([0.04, -0.06, 0.14]),
        contrast: 1.06,
        ..WorldGrade::DEFAULT
    }
}
