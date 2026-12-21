//! Ziggurats: the Mandelbrot set raised in terraces, step on step, and
//! mirrored below, floating.

use super::def::prelude::*;
use crate::num::Portable;

/// How far apart the ziggurats stand, metres, before the visit's layout
/// scale (`Visit::layout`): one to a cell of each grid of a body-centred
/// lattice.
const ZIGGURAT_PERIOD: f64 = 800.0;

/// How far a ziggurat reaches from its centre, in periods.
const ZIGGURAT_REACH: f32 = 0.48;

/// How many terraces a ziggurat steps up in as authored (`ziggurat.wgsl`),
/// and how much shorter each riser is than the one under it.
const TERRACES: u32 = 9;
const RISER: f32 = 0.8;

gpu_block! {
    /// What Ziggurats' field reads of a visit (`ziggurat.wgsl`): ziggurats
    /// on every side, above as below, each the Multibrot set raised in
    /// terraces -- the outer steps smooth ovals, the inner ones gathering
    /// the set's bulbs and spirals, the set its summit -- and mirrored
    /// underneath, so each floats as a stepped diamond. They lie level, each
    /// turned its own way about the vertical, and the ride threads the air
    /// between them, over their summits and down their steps.
    ///
    /// - **Jade**: the Mandelbrot set in jade and gold at dusk, its summit
    ///   lit.
    /// - **Obsidian**: the cubic set's two-fold temples, black glass edged
    ///   in cyan light, at night.
    /// - **Terracotta**: the quartic's three-fold temples, red clay and
    ///   turquoise under a noon sun.
    ///
    /// Each visit rolls the power, how near the ziggurats stand, and how
    /// high their summits rise.
    struct TemplesBlock as "ziggurat" {
        /// How far a ziggurat reaches from its centre, metres, and a unit of
        /// its plan's.
        radius: f32,
        unit: f32,
        /// How high its summit rises, in units.
        summit: f32,
        /// Where the set's plan is centred on the ziggurat's.
        centre: f32,
        /// The lowest riser.
        first: f32,
        /// How many terraces it steps up in: more the larger it is built
        /// (`Interior::grow`), each riser `RISER` the one under it, so the
        /// least keeps its authored height and the inner plans gather the
        /// set's finer bulbs.
        steps: u32,
        salt: u32,
        /// The power: its kit's as authored, any from 2 to 4 rolled (at 5
        /// the terraces' bound runs long).
        power: u32,
        /// The kit (its index).
        kit: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn temples(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = ZIGGURAT_PERIOD * f64::from(visit.layout());
    let radius =
        crate::num::narrow(period) * visit.vary(0x2166_0002, ZIGGURAT_REACH, 0.4, ZIGGURAT_REACH);
    // The lowest terrace's plan reaches about 2.2 from its centre (the
    // Mandelbrot set's centred on its own): most of the reach, the summit a
    // third of it high, so the whole diamond keeps within it.
    let unit = radius * 0.9 / 2.2;
    let authored = match visit.sub {
        SubStyle::First => 2,
        SubStyle::Second => 3,
        SubStyle::Third => 4,
    };
    let power = 2 + crate::num::index32(visit.choose(0x2166_0001, authored - 2, 3));
    let summit = visit.vary(0x2166_0003, 0.33, 0.22, 0.42) * radius / unit;
    // The risers the larger size takes to shrink back to the authored least
    // (as `grown_levels` counts folds, `sdf.wgsl`).
    let grown = visit.grow.max(1.0).pln() / RISER.recip().pln();
    let terraces = TERRACES + crate::num::index32(crate::num::ceil_usize(grown));
    TemplesBlock {
        radius,
        unit,
        summit,
        centre: if power == 2 { -0.5 } else { 0.0 },
        first: summit * (1.0 - RISER) / (1.0 - RISER.ppowf(crate::num::count32(terraces))),
        steps: terraces,
        salt: crate::num::low32(visit.seed) ^ 0x2166,
        power,
        kit: crate::num::index32(visit.sub.index()),
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Ziggurat,
        name: "Ziggurats",
        description: "The Mandelbrot set raised in terraces, mirrored, floating.",
        lighting: BiomeLighting {
            // A low warm light across the steps, every riser in shadow.
            sun_direction: [0.66, -0.3, 0.69],
            sun_color: [1.0, 0.82, 0.6],
            sun_illuminance: 30_000.0,
            fill_color: [0.45, 0.55, 0.85],
            fill_illuminance: 9_000.0,
            ambient_color: [0.12, 0.1, 0.12],
            ambient_brightness: 55.0,
            fog_color: [0.78, 0.6, 0.55, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.2, 0.18, 0.42],
            sky_horizon: [0.98, 0.66, 0.45],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Ziggurat,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        // Jade to gold.
        &[
            (0.0, [0.04, 0.16, 0.12]),
            (0.5, [0.2, 0.55, 0.4]),
            (0.85, [0.55, 0.8, 0.6]),
            (1.0, [1.0, 0.8, 0.35]),
        ],
        // Obsidian to cyan.
        &[
            (0.0, [0.02, 0.02, 0.04]),
            (0.6, [0.1, 0.11, 0.16]),
            (0.9, [0.2, 0.5, 0.65]),
            (1.0, [0.3, 1.0, 1.0]),
        ],
        // Terracotta to turquoise.
        &[
            (0.0, [0.3, 0.1, 0.06]),
            (0.45, [0.75, 0.35, 0.2]),
            (0.75, [0.9, 0.7, 0.5]),
            (1.0, [0.2, 0.75, 0.7]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: temples,
            block: TemplesBlock::wgsl,
            wgsl: include_str!("ziggurat.wgsl"),
            entry: "ziggurat_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.3, 0.05]),
        saturation: sub.pick([1.08, 1.05, 1.1]),
        temperature: sub.pick([0.1, -0.1, 0.08]),
        ..WorldGrade::DEFAULT
    }
}
