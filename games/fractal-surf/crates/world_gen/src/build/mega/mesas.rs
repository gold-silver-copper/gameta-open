//! Mesas: a desert stacked in decks, each a floor without edge cut into
//! buttes on buttes, hoodoos at their cliffs, the next desert's roots
//! hanging overhead.

use super::def::prelude::*;
use crate::build::volume::terrain::{GROWN, Octaves};

/// How far apart the decks lie, metres, before the visit's layout scale
/// (`Visit::layout`): one desert to each. Its steps, hoodoos, roots and beds
/// keep their authored size (the visit's scale alone); its land's plan and
/// the hoodoos' grid grow with the decks.
const DECK: f64 = 1_500.0;

/// Where the first butte's plan starts in the land's units, and how much
/// higher each step over it (by the visit's roll).
const FIRST: f32 = 0.1;
const RISE: f32 = 0.05;

/// The land the steps are cut from: features from half a kilometre down to
/// tens of metres, so each butte's edge is buttes (`mesas.wgsl` holds its
/// count, gain and salt).
const LAND: Octaves = Octaves {
    wavelength: 420.0,
    count: 7,
    gain: 0.56,
    salt: 0x3E5A,
};

/// The hoodoos' grid, metres before the visit's layout scale.
const HOODOO_CELL: f64 = 40.0;

gpu_block! {
    /// What Mesas' field reads of a visit (`mesas.wgsl`): deserts stacked
    /// through all of space, a deck every kilometre and a half, each its
    /// own land cut into terraces -- a floor without edge, broken only by
    /// canyons, and on it every step a hard bed's cliff, battered back,
    /// then a soft bed's -- so its high ground is tables and buttes standing
    /// on broader tables, their edges ragged at every scale. Hoodoos stand
    /// off the cliffs, shafts under caprock; the rock is banded in sediment
    /// the whole way up; and under each deck its roots hang, deeper under
    /// its mesas, over the desert below. The ride crosses a desert between
    /// its buttes and falls through it to the next.
    ///
    /// - **Painted**: red, orange and cream beds under a noon sun.
    /// - **Bentonite**: grey, violet and ochre clays under a storm.
    /// - **Gypsum**: white and rose at dusk, the moon up.
    struct DesertsBlock as "mesas" {
        scale: f32,
        /// How much larger than authored the decks, the land's plan and the
        /// hoodoos' grid are built (`Visit::grow`): the land takes as many
        /// more octaves, so its finest keeps its authored wavelength.
        grow: f32,
        /// Where the steps' plans start, and how much higher each.
        first: f32,
        rise: f32,
        /// The land's longest wavelength, unscaled metres (grown).
        wavelength: f32,
        /// The salt each deck's own is hashed from.
        salt: u32,
        /// The decks (cubes a deck a side), the hoodoos' grid and the land's
        /// octaves, both on the plane in unscaled metres.
        decks: GpuFrame,
        hoodoo_grid: GpuFrame,
        land: [GpuFrame; (LAND.count + GROWN) as usize],
    }
}

fn deserts(visit: &Visit, origin: DVec3) -> GpuParams {
    let scale = visit.scale;
    let grow = f64::from(visit.grow);
    let wavelength = LAND.wavelength * f64::from(0.75 + 0.5 * visit.roll(0x3E5A_0003)) * grow;
    let unscaled = origin / f64::from(scale);
    let octaves = GpuFrame::octaves(
        unscaled,
        &Octaves {
            wavelength,
            count: LAND.count + GROWN,
            ..LAND
        },
    );
    DesertsBlock {
        scale,
        grow: visit.grow,
        first: FIRST + 0.12 * (visit.roll(0x3E5A_0001) - 0.5),
        rise: RISE * (0.7 + 0.6 * visit.roll(0x3E5A_0002)),
        wavelength: crate::num::narrow(wavelength),
        salt: crate::num::low32(visit.seed) ^ 0x3E5A,
        decks: GpuFrame::cubes(origin, DECK * f64::from(visit.layout())),
        hoodoo_grid: GpuFrame::new(
            DVec3::new(unscaled.x, 0.0, unscaled.z),
            DVec3::new(HOODOO_CELL * grow, 1.0, HOODOO_CELL * grow),
        ),
        land: std::array::from_fn(|k| octaves.get(k).copied().unwrap_or_default()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Mesas,
        name: "Mesas",
        description: "A desert stacked in decks: buttes and hoodoos on a floor without edge, the next desert's roots overhead.",
        lighting: BiomeLighting {
            // A high desert sun, hard shadows under every step.
            sun_direction: [0.35, -0.82, 0.45],
            sun_color: [1.0, 0.93, 0.8],
            sun_illuminance: 38_000.0,
            fill_color: [0.55, 0.7, 0.95],
            fill_illuminance: 7_000.0,
            ambient_color: [0.16, 0.12, 0.1],
            ambient_brightness: 55.0,
            fog_color: [0.9, 0.76, 0.62, 0.45],
            fog_end: 10_000.0,
            sky_zenith: [0.18, 0.36, 0.68],
            sky_horizon: [0.95, 0.82, 0.66],
            exposure_ev100: 11.0,
        },
    },
    archetype: Archetype::Mesas,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        // Red, orange and cream beds.
        &[
            (0.0, [0.3, 0.14, 0.08]),
            (0.25, [0.62, 0.24, 0.12]),
            (0.45, [0.85, 0.45, 0.22]),
            (0.6, [0.7, 0.3, 0.16]),
            (0.8, [0.95, 0.8, 0.6]),
            (1.0, [1.0, 0.92, 0.8]),
        ],
        // Grey, violet and ochre clays.
        &[
            (0.0, [0.12, 0.12, 0.14]),
            (0.3, [0.42, 0.4, 0.48]),
            (0.5, [0.55, 0.42, 0.55]),
            (0.65, [0.75, 0.6, 0.32]),
            (0.85, [0.6, 0.62, 0.66]),
            (1.0, [0.85, 0.82, 0.78]),
        ],
        // Gypsum and rose.
        &[
            (0.0, [0.4, 0.3, 0.32]),
            (0.35, [0.85, 0.7, 0.68]),
            (0.6, [0.96, 0.9, 0.86]),
            (0.8, [0.9, 0.62, 0.6]),
            (1.0, [1.0, 0.98, 0.95]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: deserts,
            block: DesertsBlock::wgsl,
            wgsl: include_str!("mesas.wgsl"),
            entry: "mesas_field",
        },
        family: [MaterialFamily::Rock; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.04, 0.06, 0.08]),
        saturation: sub.pick([1.12, 0.9, 1.0]),
        temperature: sub.pick([0.14, -0.04, 0.08]),
        contrast: sub.pick([1.08, 1.0, 0.98]),
        ..WorldGrade::DEFAULT
    }
}
