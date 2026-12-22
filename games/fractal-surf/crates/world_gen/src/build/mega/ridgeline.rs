//! Ridgeline: floating ranges of knife-edged mountains, their roots
//! hanging below them as ranges upside down.

use super::def::prelude::*;
use crate::build::volume::terrain::{GROWN, Octaves};

/// How far apart the ranges float, metres, before the visit's layout scale
/// (`Visit::layout`): one to a cell of each grid of a body-centred lattice.
/// A range is its layout -- its reach, heights and ridges grow with it, its
/// ridges taking as many more octaves, so the finest keep their authored
/// wavelength -- and only its foot and rim keep their authored size.
const RANGE_PERIOD: f64 = 750.0;

/// How far a range reaches from its centre, in periods.
const RANGE_REACH: f32 = 0.48;

/// A range's heights over its centre, metres before the visit's layout
/// scale, at its middle (they fall to nothing at its rim): the most its
/// peaks stand over its root, and the most its root hangs under it.
const RELIEF: f32 = 320.0;
const ROOT: f32 = 225.0;

/// How much of the ridges' height is the low ground, sharpened away.
const SHARP: f32 = 0.3;

/// The ranges' ridges: a ridged multifractal, its greatest ridges most of a
/// range across.
const RIDGES: Octaves = Octaves {
    wavelength: 700.0,
    count: 6,
    gain: 0.42,
    salt: 0x41D6,
};

gpu_block! {
    /// What Ridgeline's field reads of a visit (`ridgeline.wgsl`): ranges of
    /// mountains floating on every side, above as below, each its own
    /// massif: ridges folded to knife edges, peaks, couloirs between,
    /// falling away to a thin rim, and under it a root of rock hanging as
    /// another range upside down, its peaks pointing at the ranges below.
    /// The ride runs the air between them -- past their faces, over their
    /// summits, under their roots.
    ///
    /// - **Alpine**: granite and snow under a hard blue sky.
    /// - **Basalt**: black ridges at night, their valleys glowing with
    ///   fire.
    /// - **Polar**: blue ice under an aurora.
    ///
    /// Each visit rolls how high the peaks stand and how deep the roots
    /// hang, how sharp the ridges are, how broad and how rough, and how
    /// narrow a range is.
    struct RangesBlock as "ridgeline" {
        scale: f32,
        /// How much larger than authored the ranges are built
        /// (`Visit::grow`): their ridges take as many more octaves.
        grow: f32,
        /// How far a range reaches from its centre, metres.
        reach: f32,
        relief: f32,
        root: f32,
        sharp: f32,
        /// A range's rim, its long and wide axes, unscaled metres.
        long: f32,
        wide: f32,
        /// The ridges' wavelength, unscaled metres, and their gain.
        wavelength: f32,
        gain: f32,
        salt: u32,
        basalt: bool,
        /// The salts of the rising and the hanging ridges, and how many
        /// octaves they take.
        rising: u32,
        hanging: u32,
        octaves: u32,
        /// The lattice's two grids, and the ridges' octaves, on the plane in
        /// unscaled metres.
        grid: [GpuFrame; 2],
        ridges: [GpuFrame; (RIDGES.count + GROWN) as usize],
    }
}

fn ranges(visit: &Visit, origin: DVec3) -> GpuParams {
    let scale = visit.scale;
    let grow = visit.grow;
    let period = RANGE_PERIOD * f64::from(visit.layout());
    let reach = crate::num::narrow(period) * RANGE_REACH;
    let ridged = Octaves {
        wavelength: RIDGES.wavelength
            * f64::from(visit.vary(0x41D6_0004, 1.0, 0.6, 1.3))
            * f64::from(grow),
        gain: visit.vary(0x41D6_0005, RIDGES.gain, 0.32, 0.55),
        ..RIDGES
    };
    let salt = crate::num::low32(visit.seed) ^ 0x41D6_E11E;
    let octaves = GpuFrame::octaves(
        origin / f64::from(scale),
        &Octaves {
            count: ridged.count + GROWN,
            ..ridged
        },
    );
    RangesBlock {
        scale,
        grow,
        reach,
        relief: visit.vary(0x41D6_0001, RELIEF, 200.0, 360.0) * grow,
        root: visit.vary(0x41D6_0002, ROOT, 120.0, 300.0) * grow,
        sharp: visit.vary(0x41D6_0003, SHARP, 0.15, 0.45),
        // A range is long and narrow: its rim an ellipse, its long axis most
        // of the reach, unscaled metres.
        long: reach * 0.98 / scale,
        wide: reach * visit.vary(0x41D6_0006, 0.42, 0.3, 0.6) / scale,
        wavelength: crate::num::narrow(ridged.wavelength),
        gain: ridged.gain,
        salt,
        basalt: visit.sub == SubStyle::Second,
        rising: RIDGES.salt ^ salt,
        hanging: RIDGES.salt ^ (salt.rotate_left(11) ^ 0x7E11),
        octaves: ridged.count,
        grid: GpuFrame::bcc(origin, period),
        ridges: std::array::from_fn(|k| octaves.get(k).copied().unwrap_or_default()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Ridgeline,
        name: "Ridgeline",
        description: "Knife-edged ranges rising and hanging, tier on tier.",
        lighting: BiomeLighting {
            // A low, hard alpine sun raking across the ridges.
            sun_direction: [0.7, -0.32, 0.64],
            sun_color: [1.0, 0.95, 0.88],
            sun_illuminance: 34_000.0,
            fill_color: [0.5, 0.62, 0.9],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.12, 0.16],
            ambient_brightness: 55.0,
            fog_color: [0.66, 0.74, 0.88, 0.45],
            fog_end: 10_000.0,
            sky_zenith: [0.1, 0.24, 0.55],
            sky_horizon: [0.7, 0.8, 0.92],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::Ridgeline,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        // Granite to snow.
        &[
            (0.0, [0.26, 0.26, 0.28]),
            (0.45, [0.42, 0.4, 0.38]),
            (0.7, [0.6, 0.58, 0.55]),
            (0.78, [0.92, 0.94, 0.98]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Embers to basalt to ash.
        &[
            (0.0, [1.0, 0.35, 0.08]),
            (0.18, [0.3, 0.08, 0.04]),
            (0.3, [0.06, 0.06, 0.07]),
            (0.8, [0.2, 0.19, 0.2]),
            (1.0, [0.55, 0.52, 0.5]),
        ],
        // Deep ice to rime.
        &[
            (0.0, [0.03, 0.08, 0.18]),
            (0.5, [0.25, 0.5, 0.7]),
            (0.85, [0.7, 0.88, 0.95]),
            (1.0, [0.95, 1.0, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: ranges,
            block: RangesBlock::wgsl,
            wgsl: include_str!("ridgeline.wgsl"),
            entry: "ridgeline_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Rock,
            MaterialFamily::Crystal,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.05, 0.3, 0.18]),
        saturation: sub.pick([1.0, 1.1, 1.05]),
        temperature: sub.pick([-0.06, 0.12, -0.15]),
        contrast: 1.08,
        ..WorldGrade::DEFAULT
    }
}
