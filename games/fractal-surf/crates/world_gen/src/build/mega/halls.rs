//! Mandelbox Halls: inside a Mandelbox, its folded chambers the halls.

use super::def::prelude::*;

/// How many metres one unit of the box's own frame spans, before the
/// visit's layout scale (`Visit::layout`): its halls come out tens of
/// metres to a few hundred.
const UNIT: f64 = 300.0;

gpu_block! {
    /// What Mandelbox Halls' field reads of a visit (`halls.wgsl`): the
    /// heart of a Mandelbox -- space folded at a box's faces, inverted in a
    /// sphere and scaled, again and again -- mirrored cell to cell so it
    /// fills space, the ride inside it: halls walled by slabs pierced with
    /// round windows, opening off halls, every wall folded again. Citadel
    /// stands its boxes apart as keeps; here there is no outside.
    ///
    /// - **Bronze**: scale 2.8, broad halls, verdigris on bronze.
    /// - **Marble**: scale 2.6, denser galleries in pale veined stone.
    /// - **Furnace**: scale 3.2, sparse walls and beams, its deepest folds
    ///   glowing like coals.
    struct HallsBlock as "halls" {
        /// The box's scale: positive, so the folds hollow the box into
        /// halls walled by pierced slabs (Citadel's negative scales stand
        /// it in keeps). A rolled visit takes any from 2.4 to 3.4.
        s: f32,
        /// One unit of the box's frame, metres.
        unit: f32,
        /// How far out from the box's centre a cell reaches, in its units:
        /// a little inside its outer faces (at `2 (s + 1) / (s - 1)`), so a
        /// cell holds the whole of the box's heart.
        heart: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How thick its thinnest walls and ribs stand, metres: 12, walls
        /// to ride with every hole under that closed, never under the
        /// coarsest chunk's cell (8 m) (`thickened`).
        thick: f32,
        furnace: bool,
        /// The cells the heart is mirrored through, so it fills all of
        /// space.
        cells: GpuFrame,
    }
}

fn halls(visit: &Visit, origin: DVec3) -> GpuParams {
    let s = visit.vary(0x4A11_5001, visit.sub.pick([2.8, 2.6, 3.2]), 2.4, 3.4);
    let unit = UNIT * f64::from(visit.layout() * visit.vary(0x4A11_5002, 1.0, 0.8, 1.25));
    let heart = 1.8 * (s + 1.0) / (s - 1.0);
    HallsBlock {
        s,
        unit: crate::num::narrow(unit),
        heart,
        grow: visit.grow,
        thick: 12.0,
        furnace: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, unit * f64::from(heart) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Halls,
        name: "Mandelbox Halls",
        description: "Inside a Mandelbox: folded chambers opening off folded chambers.",
        lighting: BiomeLighting {
            // Light falling steeply down shafts into the halls, warm, the
            // walls lit mostly by each other.
            sun_direction: [-0.25, -0.92, 0.3],
            sun_color: [1.0, 0.82, 0.58],
            sun_illuminance: 22_000.0,
            fill_color: [0.35, 0.55, 0.5],
            fill_illuminance: 9_000.0,
            ambient_color: [0.12, 0.1, 0.07],
            ambient_brightness: 70.0,
            fog_color: [0.3, 0.36, 0.3, 0.6],
            fog_end: 6_000.0,
            sky_zenith: [0.1, 0.12, 0.1],
            sky_horizon: [0.45, 0.36, 0.24],
            exposure_ev100: 9.9,
        },
    },
    archetype: Archetype::Halls,
    far_plane: 12_000.0,
    bodies: &[crate::build::Body::Box, crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.08, 0.16, 0.13]),
            (0.4, [0.22, 0.45, 0.38]),
            (0.75, [0.62, 0.42, 0.2]),
            (1.0, [0.95, 0.75, 0.42]),
        ],
        &[
            (0.0, [0.25, 0.22, 0.24]),
            (0.5, [0.72, 0.7, 0.68]),
            (1.0, [0.98, 0.95, 0.9]),
        ],
        &[
            (0.0, [0.08, 0.05, 0.04]),
            (0.5, [0.38, 0.24, 0.18]),
            (0.85, [0.95, 0.38, 0.1]),
            (1.0, [1.0, 0.7, 0.3]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: halls,
            block: HallsBlock::wgsl,
            wgsl: include_str!("halls.wgsl"),
            entry: "halls_field",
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
        bloom: sub.pick([0.08, 0.05, 0.28]),
        saturation: sub.pick([1.05, 0.9, 1.1]),
        temperature: sub.pick([0.1, -0.02, 0.2]),
        contrast: 1.08,
        ..WorldGrade::DEFAULT
    }
}
