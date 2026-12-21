//! The canyons' closing in: rock over and round the carved canyon -- arches,
//! overhangs, roofs and pillars -- one field every canyon kit shares, its
//! paint and family the kit's own. The field is `caves.wgsl`: two gyroids
//! summed -- one a hall across, one a third of that, turned off its axes so
//! their grain never lines up -- and the rock the side of the sum over the
//! cut: halls joined every way, their walls broken into arches and
//! overhangs. Its seed turns each region's rock its own way, and rolls how
//! long its halls are, how much of space is rock, and how deep the finer
//! grain cuts.

use glam::{DVec3, Vec3};

use super::block::gpu_block;
use super::gpu::{GpuField, GpuFrame, GpuParams};
use super::{Interior, Visit};
use crate::art::MaterialFamily;

/// How long a period of the great caves is, metres, before the visit's
/// scale: a hall about a third of it across.
const CAVE_PERIOD: f32 = 900.0;

/// The finer period carved into their walls, to the great's.
const FINE: f32 = 0.31;

/// How much of space is rock: the level the summed field is cut at.
const CUT: f32 = 0.35;

gpu_block! {
    /// What the caves' field reads of a visit.
    struct CavesBlock as "caves" {
        period: f32,
        cut: f32,
        /// How deep the finer grain cuts, and its wavenumber.
        grain: f32,
        fine_k: f32,
        /// The finer grain's phase at the origin: the turned origin's,
        /// brought into one turn in `f64`, so it is continuous everywhere
        /// and exact far out.
        phase: Vec3,
        /// Its turn off the axes, as three columns.
        turn: [Vec3; 3],
        /// The cells the great caves fold into.
        cells: GpuFrame,
    }
}

fn caves(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = CAVE_PERIOD * visit.scale * visit.vary(0xCA7E_0001, 1.0, 0.75, 1.3);
    let start = f64::from(visit.roll(0xCA7E)) * 6.0;
    let fine_k = std::f32::consts::TAU / period / FINE;
    let turn = glam::DQuat::from_euler(glam::EulerRot::XYZ, 0.7, 0.4, 1.1);
    let phase = (turn * origin * f64::from(fine_k) + DVec3::splat(start))
        .map(|c| c.rem_euclid(std::f64::consts::TAU))
        .as_vec3();
    let m = glam::Mat3::from_quat(turn.as_quat());
    CavesBlock {
        period,
        cut: visit.vary(0xCA7E_0002, CUT, 0.2, 0.5),
        grain: visit.vary(0xCA7E_0003, 0.4, 0.2, 0.6),
        fine_k,
        phase,
        turn: [m.x_axis, m.y_axis, m.z_axis],
        cells: GpuFrame::cubes(origin, f64::from(period) * 2.0),
    }
    .pack()
}

/// The canyons' interior: the caves.
pub const CANYON: Interior = Interior {
    gpu: GpuField {
        params: caves,
        block: CavesBlock::wgsl,
        wgsl: include_str!("caves.wgsl"),
        entry: "caves_field",
    },
    family: [MaterialFamily::Rock; 3],
    grow: 1.0,
};
