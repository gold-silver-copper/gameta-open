//! Mandalay: a Mandelbox whose box fold is a mandala's -- space folded
//! into a few sectors about the vertical before every fold -- so its halls
//! are temples of arches in rings (after `DarkBeam`'s Mandalay formulas in
//! Mandelbulber).

use super::def::prelude::*;

gpu_block! {
    /// What Mandalay's field reads of a visit (`mandalay.wgsl`): the heart
    /// of a positive-scale Mandelbox -- space folded at a box's faces,
    /// inverted in a sphere and scaled, again and again -- with each box
    /// fold taken in a mandala's frame: first folded about the vertical
    /// into one of a few sectors, so every hall is ringed with its arches
    /// four, six or eight ways. Mirrored cell to cell, it fills space.
    ///
    /// - **Sandstone**: eight sectors, rose stone and gilt.
    /// - **Jade**: six, green stone inlaid with marble.
    /// - **Lacquer**: four, black and vermilion, its heart gold.
    struct MandalaBlock as "mandalay" {
        /// The box's scale, its unit, metres, and its heart's reach in its
        /// units.
        s: f32,
        unit: f32,
        heart: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How many sectors the mandala folds into.
        sectors: f32,
        /// How thick its thinnest walls and ribs stand, metres: 12, walls
        /// to ride with every hole under that closed, never under the
        /// coarsest chunk's cell (8 m) (`thickened`).
        thick: f32,
        glows: bool,
        /// The cells the heart is mirrored through.
        cells: GpuFrame,
    }
}

/// Each kit's mandala as authored; a rolled visit's any number of sectors
/// from four to nine, any scale between.
fn mandala(visit: &Visit, origin: DVec3) -> GpuParams {
    let s = visit.vary(0x3A4D_0001, visit.sub.pick([2.7, 2.9, 2.5]), 2.4, 3.2);
    let unit = 260.0 * f64::from(visit.layout() * visit.vary(0x3A4D_0002, 1.0, 0.8, 1.25));
    let heart = 1.8 * (s + 1.0) / (s - 1.0);
    let sectors = visit.choose(0x3A4D_0003, visit.sub.pick([4, 2, 0]), 6) + 4;
    MandalaBlock {
        s,
        unit: crate::num::narrow(unit),
        heart,
        grow: visit.grow,
        sectors: crate::num::count(sectors),
        thick: 12.0,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, unit * f64::from(heart) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Mandalay,
        name: "Mandalay",
        description: "Temple halls of a Mandelbox folded like a mandala: arcades in rings.",
        lighting: BiomeLighting {
            // Late warm light, incense haze in the arcades.
            sun_direction: [-0.4, -0.5, 0.77],
            sun_color: [1.0, 0.82, 0.6],
            sun_illuminance: 15000.0,
            fill_color: [0.9, 0.6, 0.45],
            fill_illuminance: 7000.0,
            ambient_color: [0.14, 0.1, 0.08],
            ambient_brightness: 50.0,
            fog_color: [0.75, 0.55, 0.4, 0.5],
            fog_end: 7500.0,
            sky_zenith: [0.35, 0.25, 0.45],
            sky_horizon: [0.95, 0.7, 0.5],
            exposure_ev100: 10.0,
        },
    },
    archetype: Archetype::Mandalay,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        // Sandstone: rose and ochre, gilt where the folds turn.
        &[
            (0.0, [0.45, 0.22, 0.15]),
            (0.5, [0.88, 0.6, 0.45]),
            (1.0, [1.0, 0.85, 0.45]),
        ],
        // Jade: green stone, white marble inlay.
        &[
            (0.0, [0.05, 0.2, 0.15]),
            (0.5, [0.3, 0.6, 0.45]),
            (1.0, [0.95, 0.95, 0.9]),
        ],
        // Lacquer: black and vermilion, gold at the heart.
        &[
            (0.0, [0.03, 0.02, 0.02]),
            (0.6, [0.6, 0.06, 0.04]),
            (1.0, [1.0, 0.8, 0.3]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: mandala,
            block: MandalaBlock::wgsl,
            wgsl: include_str!("mandalay.wgsl"),
            entry: "mandalay_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Rock,
            MaterialFamily::Built,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.1, 0.24]),
        saturation: sub.pick([1.05, 1.0, 1.15]),
        temperature: sub.pick([0.12, 0.0, 0.05]),
        ..WorldGrade::DEFAULT
    }
}
