//! Pearls: sphereflakes adrift, every sphere crowned with spheres a third
//! its size, each crowned again.

use super::def::prelude::*;
use glam::{Quat, Vec3};
use crate::num::Portable;

/// How far apart the flakes hang, metres, before the visit's layout scale
/// (`Visit::layout`): one to a cell of each grid of a body-centred lattice.
const FLAKE_PERIOD: f64 = 860.0;

/// How far a flake and all it carries reach from its centre, in periods.
const FLAKE_REACH: f32 = 0.48;

/// How many spheres crown each: six round its middle and three above.
const CROWN: usize = 9;

/// How a visit's flakes grow, every generation alike: each crowning
/// sphere's size to its parent's, and the frames they grow in -- their
/// directions out from the parent (up is away from its own parent) and a
/// turn about them, as the rotation from a child's frame to the parent's.
#[derive(Clone, Copy, Debug)]
struct Crown {
    size: f32,
    children: [(Vec3, Quat); CROWN],
}

impl Crown {
    fn of(visit: &Visit) -> Self {
        let roll = |salt: u64| visit.roll(0x9EA1_0000 | salt);
        // - **Pearl**: the classic flake, a third the size.
        // - **Chrome**: smaller crowns, more air between.
        // - **Lantern**: larger crowns, the smallest lit.
        let size = visit.sub.pick([0.33, 0.29, 0.36]) * (0.94 + 0.12 * roll(1));
        let rise = (0.6 + 0.4 * roll(2)) * std::f32::consts::FRAC_PI_4 + 0.25;
        let spin = roll(3) * std::f32::consts::TAU;
        let children = std::array::from_fn(|i| {
            let i = crate::num::index32(i);
            let (azimuth, elevation) = if i < 6 {
                (crate::num::count32(i) * std::f32::consts::FRAC_PI_3, 0.0)
            } else {
                (
                    crate::num::count32(i - 6) * std::f32::consts::TAU / 3.0
                        + std::f32::consts::FRAC_PI_6,
                    rise,
                )
            };
            let dir = Vec3::new(
                elevation.pcos() * azimuth.pcos(),
                elevation.psin(),
                elevation.pcos() * azimuth.psin(),
            );
            let frame = Quat::from_rotation_arc(Vec3::Y, dir) * Quat::from_rotation_y(spin);
            (dir, frame.inverse())
        });
        Self { size, children }
    }

    /// How far a sphere and all it carries reach from its centre, in its
    /// radii: its crown's centres at `1 + size`, and their reach at `size`
    /// its own -- `(1 + size) / (1 - size)`.
    fn extent(&self) -> f32 {
        (1.0 + self.size) / (1.0 - self.size)
    }
}

gpu_block! {
    /// What Pearls' field reads of a visit (`pearls.wgsl`): sphereflakes on
    /// every side, above as below, each turned its own way -- a great
    /// sphere crowned by nine a third its size, six round its middle and
    /// three above, each crowned the same, down to spheres a few metres
    /// across. The ride skims their curves and flies through the gaps
    /// between crowns.
    struct FlakesBlock as "pearls" {
        /// How far a flake reaches from its centre, metres.
        reach: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): it takes as many more generations as keep its
        /// smallest spheres their authored size.
        grow: f32,
        /// The crown's size to its parent's, and how far a sphere and all
        /// it carries reach from its centre, in its radii.
        size: f32,
        extent: f32,
        /// Each crowning sphere's turn into its frame (its direction is the
        /// turn's up).
        turns: [Quat; CROWN],
        lit: bool,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn flakes(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = FLAKE_PERIOD * f64::from(visit.layout());
    let crown = Crown::of(visit);
    FlakesBlock {
        reach: crate::num::narrow(period) * FLAKE_REACH,
        grow: visit.grow,
        size: crown.size,
        extent: crown.extent(),
        turns: crown.children.map(|(_, into)| into),
        lit: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed) ^ 0x9EA1,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Pearls,
        name: "Pearls",
        description: "Sphereflakes adrift: every sphere crowned with spheres, every crown crowned again.",
        lighting: BiomeLighting {
            // A bright sun and a strong sky fill: every sphere's highlight.
            sun_direction: [0.45, -0.7, 0.55],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 30_000.0,
            fill_color: [0.7, 0.75, 0.9],
            fill_illuminance: 12_000.0,
            ambient_color: [0.15, 0.14, 0.16],
            ambient_brightness: 65.0,
            fog_color: [0.85, 0.82, 0.86, 0.4],
            fog_end: 9_500.0,
            sky_zenith: [0.4, 0.5, 0.75],
            sky_horizon: [0.95, 0.88, 0.9],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::Pearls,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Pearl: nacre, rose and silver-blue.
        &[
            (0.0, [0.7, 0.66, 0.68]),
            (0.4, [0.92, 0.86, 0.86]),
            (0.7, [0.85, 0.9, 0.95]),
            (1.0, [1.0, 0.95, 0.88]),
        ],
        // Chrome: gunmetal to bright steel.
        &[
            (0.0, [0.12, 0.13, 0.15]),
            (0.5, [0.45, 0.48, 0.52]),
            (1.0, [0.9, 0.92, 0.95]),
        ],
        // Lantern: dark glass, the small spheres amber and red.
        &[
            (0.0, [0.06, 0.05, 0.08]),
            (0.4, [0.2, 0.12, 0.18]),
            (0.75, [0.95, 0.5, 0.15]),
            (1.0, [1.0, 0.85, 0.45]),
        ],
    ],
    grade,
    look: WorldLook {
        // Spheres are smooth: their sheen is their light.
        detail: &[],
    },
    interior: Interior {
        gpu: GpuField {
            params: flakes,
            block: FlakesBlock::wgsl,
            wgsl: include_str!("pearls.wgsl"),
            entry: "pearls_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Built,
            MaterialFamily::Crystal,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.12, 0.1, 0.3]),
        saturation: sub.pick([0.95, 0.8, 1.15]),
        temperature: sub.pick([0.03, -0.1, 0.15]),
        contrast: sub.pick([0.95, 1.15, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
