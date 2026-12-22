//! Frozen Wave: a sea of breaking waves frozen as they broke.

use super::def::prelude::*;
use glam::Vec2;

/// One cell of the frozen sea, metres, before the visit's layout scale
/// (`Visit::layout`): a barrel to each, across its run and up; along its
/// run it goes on.
const SWELL: f64 = 620.0;

/// How long a slot of spray along a lip is, in swells as authored.
const SLOT: f32 = 0.15;

gpu_block! {
    /// What Frozen Wave's field reads of a visit (`frozen_wave.wgsl`): a sea
    /// of breaking waves frozen as they broke, filling all of space -- rows
    /// on rows of barrels, each curling over from the trough it rises from,
    /// its lip thrown over, its spray caught in the air, the barrel
    /// breathing and its mouth turning along its run; each row of waves
    /// running its own way. A barrel's inside rises from the trough as a
    /// face to surf along its run, under the curl; its back is another.
    ///
    /// - **Glacier**: blue-white ice in a hard noon.
    /// - **Aurora**: teal ice lit from within, along every lip.
    /// - **Glass**: a green glass sea at sunset.
    ///
    /// Each visit rolls the swell's size, how big and thick its barrels
    /// are, and how slowly they peel.
    struct SeaBlock as "frozen_wave" {
        /// A barrel's radius to its cell at its mean, how thick its back is
        /// to its cell (its authored share, times `fine`), and how many
        /// cells of run it takes to peel (never quicker than authored: the
        /// bound allows for that lean).
        bore: f32,
        thick: f32,
        peel: f32,
        /// A swell's size, metres.
        size: f32,
        /// How much finer to the swell than authored its elements are: one
        /// over `Visit::grow`, so the backs, the trough and the spray keep
        /// their authored size when the swell grows (`Interior::grow`).
        fine: f32,
        /// The origin's `x` and `z` in the period of the peel's wave (so the
        /// waves' phases far out stay as exact).
        peel_at: Vec2,
        salt: u32,
        /// Whether its lips are lit (aurora).
        lit: bool,
        /// The swell's cells, and the spray's slots along the run.
        swells: GpuFrame,
        slots: GpuFrame,
    }
}

fn sea(visit: &Visit, origin: DVec3) -> GpuParams {
    let swell = SWELL * f64::from(visit.layout() * visit.vary(0xF2E2_0004, 1.0, 0.8, 1.25));
    let fine = 1.0 / visit.grow;
    let peel = visit.vary(0xF2E2_0003, 0.9, 0.9, 1.5);
    let size = crate::num::narrow(swell);
    let tau = std::f64::consts::TAU;
    let peel_period = f64::from(size * peel) * tau;
    let wrap = |period: f64| {
        Vec2::new(
            crate::num::narrow(origin.x.rem_euclid(period)),
            crate::num::narrow(origin.z.rem_euclid(period)),
        )
    };
    SeaBlock {
        bore: visit.vary(0xF2E2_0001, 0.3, 0.22, 0.36),
        thick: visit.vary(0xF2E2_0002, 0.07, 0.045, 0.1) * fine,
        peel,
        size,
        fine,
        peel_at: wrap(peel_period),
        salt: crate::num::low32(visit.seed) ^ 0xF2E2,
        lit: visit.sub == SubStyle::Second,
        swells: GpuFrame::cubes(origin, swell),
        slots: GpuFrame::cubes(origin, f64::from(size * (SLOT * fine))),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::FrozenWave,
        name: "Frozen Wave",
        description: "A sea of breaking waves frozen as they broke, spray and all.",
        lighting: BiomeLighting {
            // A low cold sun through ice: long blue shadows, bright crests.
            sun_direction: [0.62, -0.42, 0.66],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 32_000.0,
            fill_color: [0.5, 0.72, 0.95],
            fill_illuminance: 10_000.0,
            ambient_color: [0.1, 0.13, 0.17],
            ambient_brightness: 60.0,
            fog_color: [0.7, 0.82, 0.92, 0.5],
            fog_end: 9_000.0,
            sky_zenith: [0.28, 0.48, 0.78],
            sky_horizon: [0.82, 0.9, 0.98],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::FrozenWave,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Glacier ice: deep blue to white.
        &[
            (0.0, [0.05, 0.15, 0.35]),
            (0.45, [0.35, 0.62, 0.85]),
            (0.8, [0.78, 0.9, 0.98]),
            (1.0, [1.0, 1.0, 1.0]),
        ],
        // Aurora ice.
        &[
            (0.0, [0.0, 0.06, 0.1]),
            (0.5, [0.05, 0.45, 0.5]),
            (0.85, [0.35, 0.95, 0.8]),
            (1.0, [0.85, 1.0, 0.95]),
        ],
        // Bottle glass at sunset.
        &[
            (0.0, [0.02, 0.08, 0.05]),
            (0.45, [0.12, 0.4, 0.3]),
            (0.8, [0.55, 0.8, 0.55]),
            (1.0, [1.0, 0.85, 0.6]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Crystal],
            sub: None,
            kind: SurfaceDetail::Ribs,
            scale: 3.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: sea,
            block: SeaBlock::wgsl,
            wgsl: include_str!("frozen_wave.wgsl"),
            entry: "frozen_wave_field",
        },
        family: [MaterialFamily::Crystal; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.28, 0.14]),
        saturation: 1.02,
        temperature: -0.06,
        ..WorldGrade::DEFAULT
    }
}
