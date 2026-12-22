//! Hoops: rings threaded with rings threaded with rings, adrift.

use super::def::prelude::*;

/// How far apart the greatest hoops hang, metres, before the visit's layout
/// scale (`Visit::layout`): one to a cell of each grid of a body-centred
/// lattice.
const HOOP_PERIOD: f64 = 900.0;

/// How far a hoop and all it carries reach from its centre, in periods.
const HOOP_REACH: f32 = 0.48;

/// The most generations of hoops as authored: past these they are thinner
/// than the mesh resolves. Larger hoops take more (`grown_levels`).
const MOST: u32 = 5;

gpu_block! {
    /// What Hoops' field reads of a visit (`hoops.wgsl`): great hoops adrift
    /// on every side, above as below, each turned its own way, and threaded
    /// on each a ring of hoops a third its size, linked through it like a
    /// chain's, each threaded with its own, down to rings a few metres
    /// thick. The ride flies through the hoops and between their chains.
    struct HoopsBlock as "hoops" {
        /// How far a hoop and all it carries reach from its centre, and the
        /// greatest hoops' radius, metres.
        reach: f32,
        radius: f32,
        /// How each is threaded, every generation alike, in the units of a
        /// hoop's own radius: its tube's radius, how big each threaded hoop
        /// is, how far each is turned about its own axis from its parent's
        /// frame, and how far a hoop and everything threaded on it reach
        /// from its centre.
        tube: f32,
        child: f32,
        turn: f32,
        extent: f32,
        /// How many hoops are threaded on each.
        count: u32,
        lit: bool,
        salt: u32,
        /// `MOST`.
        most: u32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its generations count from the authored size.
        grow: f32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn hoops(visit: &Visit, origin: DVec3) -> GpuParams {
    let roll = |salt: u64| visit.roll(0x400B_0000 | salt);
    // - **Iron**: heavy links, few to a hoop.
    // - **Gilt**: slender rings, many.
    // - **Neon**: thin hoops, the smallest lit.
    let (tube, count, child) =
        visit
            .sub
            .pick([(0.11, 6.0, 0.34), (0.07, 9.0, 0.3), (0.06, 7.0, 0.33)]);
    let tube = tube * (0.85 + 0.3 * roll(1));
    let child = child * (0.9 + 0.15 * roll(3));
    // Its own rim, or its hoops' centres on it and their reach, at `child`
    // its size -- `1 / (1 - child)`.
    let extent = (1.0 / (1.0 - child)).max(1.0 + tube);
    let period = HOOP_PERIOD * f64::from(visit.layout());
    let reach = crate::num::narrow(period) * HOOP_REACH;
    HoopsBlock {
        reach,
        radius: reach / extent,
        tube,
        child,
        turn: roll(4) * std::f32::consts::PI,
        extent,
        count: crate::num::floor_u32(count + 3.0 * roll(2)),
        lit: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed) ^ 0x400B,
        most: MOST,
        grow: visit.grow,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Hoops,
        name: "Hoops",
        description: "Rings threaded with rings threaded with rings, hanging in the air like chains.",
        lighting: BiomeLighting {
            // A clear sun from the side, glinting along every ring.
            sun_direction: [-0.6, -0.5, 0.62],
            sun_color: [1.0, 0.9, 0.78],
            sun_illuminance: 28_000.0,
            fill_color: [0.5, 0.6, 0.8],
            fill_illuminance: 9_000.0,
            ambient_color: [0.1, 0.1, 0.12],
            ambient_brightness: 55.0,
            fog_color: [0.7, 0.72, 0.78, 0.45],
            fog_end: 9_500.0,
            sky_zenith: [0.25, 0.35, 0.6],
            sky_horizon: [0.8, 0.78, 0.8],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Hoops,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Iron: black iron, rust on the small links.
        &[
            (0.0, [0.08, 0.08, 0.09]),
            (0.45, [0.25, 0.24, 0.24]),
            (0.8, [0.55, 0.28, 0.14]),
            (1.0, [0.8, 0.45, 0.2]),
        ],
        // Gilt: gold and silver.
        &[
            (0.0, [0.4, 0.28, 0.1]),
            (0.4, [0.85, 0.65, 0.28]),
            (0.7, [0.75, 0.76, 0.8]),
            (1.0, [1.0, 0.92, 0.7]),
        ],
        // Neon: dark rings, the small ones pink to cyan.
        &[
            (0.0, [0.05, 0.04, 0.1]),
            (0.4, [0.15, 0.1, 0.3]),
            (0.75, [0.95, 0.25, 0.7]),
            (1.0, [0.3, 0.95, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: hoops,
            block: HoopsBlock::wgsl,
            wgsl: include_str!("hoops.wgsl"),
            entry: "hoops_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.14, 0.32]),
        saturation: sub.pick([0.9, 1.05, 1.15]),
        temperature: sub.pick([0.02, 0.1, -0.08]),
        contrast: sub.pick([1.1, 1.0, 1.1]),
        ..WorldGrade::DEFAULT
    }
}
