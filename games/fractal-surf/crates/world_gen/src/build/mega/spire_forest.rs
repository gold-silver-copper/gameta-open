//! Spire Forest: kilometre spires standing out of a bottomless haze, each
//! ringed by spires a third its height, each ringed again.

use super::def::prelude::*;
use glam::Vec3;

/// The forest's grid: one spire's ground and a stretch of its height,
/// metres, before the visit's layout scale (`Visit::layout`). The spires
/// grow with it; the bridges' girth and the storeys' windows keep their
/// authored size.
const STAND: Vec3 = Vec3::new(240.0, 420.0, 240.0);

/// The most generations of spires as authored: past these they are thinner
/// than the mesh resolves. A forest grown larger takes as many more as bring
/// its finest spires back to their authored size (`spire_forest.wgsl`).
const MOST: u32 = 4;

gpu_block! {
    /// What Spire Forest's field reads of a visit (`spire_forest.wgsl`):
    /// spires filling all of space -- one to each column of a grid, running
    /// through every height, each stretch of it its own spire -- and round
    /// the foot of each a ring of spires a third its height, round each of
    /// those a ring of its own, down to spires a few metres thick: the
    /// shikhara of a temple, the pinnacles of a cathedral. The ride falls
    /// down the aisles between them, a bridge strung now and then between
    /// two.
    struct ForestBlock as "spire_forest" {
        /// How each spire is ringed, every generation alike, in the units of
        /// a spire's own height: its girth at the foot, how far out from its
        /// axis the ringing spires stand (in its girths), how tall each is,
        /// and how high up it they stand.
        girth: f32,
        out: f32,
        size: f32,
        rise: f32,
        /// The spires' silhouette: 0 a round needle tapering to a point, 1 a
        /// square shaft and a pyramid cap (an obelisk), 2 a set-back tower
        /// crowned with a needle (a Gothic pinnacle).
        shape: u32,
        /// How many spires ring each.
        count: u32,
        salt: u32,
        /// Whether the finest spires' tips are lit.
        tips: bool,
        /// `MOST`.
        most: u32,
        /// How much larger than authored the stands are built
        /// (`Visit::grow`): the spires take as many more generations.
        grow: f32,
        /// The stands.
        stands: GpuFrame,
    }
}

fn forest(visit: &Visit, origin: DVec3) -> GpuParams {
    let roll = |salt: u64| visit.roll(0x5B12_0000 | salt);
    // - **Needles**: round spires, six round each.
    // - **Obelisks**: square shafts, one at each corner.
    // - **Cathedral**: pinnacles on pinnacles, a temple's shikhara.
    let (shape, count, out, size, rise) = visit.sub.pick([
        (0, 6.0, 1.15, 0.4, 0.0),
        (1, 4.0, 1.25, 0.36, 0.08),
        (2, 4.0, 1.1, 0.42, 0.2),
    ]);
    ForestBlock {
        girth: 0.075 + 0.04 * roll(1),
        out: out * (0.95 + 0.2 * roll(3)),
        size: size * (0.9 + 0.2 * roll(4)),
        rise: rise * (0.6 + 0.8 * roll(5)),
        shape,
        count: crate::num::floor_u32(count + 2.0 * roll(2)),
        salt: crate::num::low32(visit.seed) ^ 0x5B12,
        tips: visit.sub == SubStyle::Third,
        most: MOST,
        grow: visit.grow,
        stands: GpuFrame::new(origin, (STAND * visit.layout()).as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::SpireForest,
        name: "Spire Forest",
        description: "A forest of kilometre spires out of a bottomless haze, each ringed by spires ringed by spires.",
        lighting: BiomeLighting {
            // A low pale dawn through haze: the spires stand in long
            // lit edges and blue shadow, the abyss glowing below.
            sun_direction: [0.72, -0.22, 0.66],
            sun_color: [1.0, 0.86, 0.68],
            sun_illuminance: 18_000.0,
            fill_color: [0.42, 0.48, 0.72],
            fill_illuminance: 7_000.0,
            ambient_color: [0.08, 0.09, 0.14],
            ambient_brightness: 44.0,
            fog_color: [0.5, 0.52, 0.66, 0.55],
            fog_end: 12_000.0,
            sky_zenith: [0.18, 0.24, 0.42],
            sky_horizon: [0.88, 0.76, 0.64],
            exposure_ev100: 9.6,
        },
    },
    archetype: Archetype::SpireForest,
    far_plane: 24_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.08, 0.1, 0.16]),
            (0.5, [0.34, 0.38, 0.5]),
            (1.0, [0.98, 0.84, 0.6]),
        ],
        &[
            (0.0, [0.1, 0.06, 0.12]),
            (0.5, [0.42, 0.3, 0.46]),
            (1.0, [0.98, 0.74, 0.74]),
        ],
        &[
            (0.0, [0.02, 0.02, 0.04]),
            (0.5, [0.1, 0.14, 0.2]),
            (1.0, [0.4, 0.95, 1.0]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Ribs,
            scale: 2.5,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: forest,
            block: ForestBlock::wgsl,
            wgsl: include_str!("spire_forest.wgsl"),
            entry: "spire_forest_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    let s = sub.step();
    WorldGrade {
        bloom: 0.14 + 0.04 * s,
        saturation: 1.02,
        ..WorldGrade::DEFAULT
    }
}
