//! Skyline: the night megacity, a city of cities.

use super::def::prelude::*;
use glam::Vec3;

/// The city's grid: a block and its half of the streets about it, metres,
/// before the visit's layout scale (`Visit::layout`) -- `x` and `z` the
/// block's pitch, `y` one tower and the city on its roof. The towers and
/// their roofs' cities grow with it; the bridges' and lines' girth keeps
/// its authored size.
const BLOCK: Vec3 = Vec3::new(170.0, 220.0, 170.0);

gpu_block! {
    /// What Skyline's field reads of a visit (`skyline.wgsl`): a night
    /// megacity of cities filling all of space -- towers on a street grid,
    /// each carrying a city of towers a third its size on its roof, theirs
    /// carrying smaller, down to what the cell resolves, the next storey of
    /// the city standing on the tips; the streets between them canyons the
    /// ride falls down and along, sky bridges and elevated lines of light
    /// strung across them, now and then a block left open as a shaft of
    /// air. Lit towers glow.
    ///
    /// Each visit rolls the towers' habit, how tall a storey of the city
    /// is, how broad its towers, and how many shafts, bridges and lines of
    /// light it has.
    struct MegacityBlock as "skyline" {
        /// The towers' habit: how much of a tower's height is its own
        /// storeys -- the rest is the city on its roof, towers a third its
        /// size or less, so at most two thirds and the two fill it -- how
        /// much of its plot a tower stands on (the rest is its streets), and
        /// the least a roof's tower is shrunk by its own roll.
        body: f32,
        plot: f32,
        shrink: f32,
        /// How broad its towers are, and the shares of shafts, bridges and
        /// lines of light.
        broad: f32,
        shafts: f32,
        bridges: f32,
        lines: f32,
        salt: u32,
        /// How much larger than authored the blocks are built
        /// (`Visit::grow`): their roofs' cities count from the authored
        /// size, so the smallest towers keep theirs.
        grow: f32,
        /// The blocks.
        blocks: GpuFrame,
    }
}

fn megacity(visit: &Visit, origin: DVec3) -> GpuParams {
    let storey = Vec3::new(1.0, visit.vary(0x5C71_0001, 1.0, 0.8, 1.4), 1.0);
    MegacityBlock {
        body: visit.vary(0x5C71_0002, 2.0 / 3.0, 0.5, 2.0 / 3.0),
        plot: visit.vary(0x5C71_0003, 0.78, 0.65, 0.85),
        shrink: visit.vary(0x5C71_0004, 0.55, 0.4, 0.7),
        broad: visit.vary(0x5C71_0005, 0.26, 0.2, 0.3),
        shafts: visit.vary(0x5C71_0006, 0.12, 0.05, 0.25),
        bridges: visit.vary(0x5C71_0007, 0.18, 0.06, 0.3),
        lines: visit.vary(0x5C71_0008, 0.5, 0.2, 0.8),
        salt: crate::num::low32(visit.seed) ^ 0x5C71,
        grow: visit.grow,
        blocks: GpuFrame::new(origin, (BLOCK * storey * visit.layout()).as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Skyline,
        name: "Skyline",
        description: "A night megacity of supertall towers and avenues of light.",
        lighting: BiomeLighting {
            // Blue hour: the sun gone, a violet sky, and the city's own
            // light doing most of the work from below.
            sun_direction: [-0.58, -0.18, 0.79],
            sun_color: [0.95, 0.55, 0.42],
            sun_illuminance: 6_000.0,
            fill_color: [0.3, 0.36, 0.82],
            fill_illuminance: 7_500.0,
            ambient_color: [0.1, 0.09, 0.16],
            ambient_brightness: 62.0,
            fog_color: [0.2, 0.14, 0.26, 0.5],
            fog_end: 5_200.0,
            sky_zenith: [0.03, 0.03, 0.1],
            sky_horizon: [0.42, 0.22, 0.34],
            exposure_ev100: 8.4,
        },
    },
    archetype: Archetype::Skyline,
    far_plane: 12_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.02, 0.03, 0.06]),
            (0.5, [0.12, 0.16, 0.24]),
            (1.0, [0.9, 0.75, 0.4]),
        ],
        &[
            (0.0, [0.01, 0.02, 0.04]),
            (0.5, [0.05, 0.2, 0.26]),
            (1.0, [1.0, 0.3, 0.7]),
        ],
        &[
            (0.0, [0.04, 0.02, 0.02]),
            (0.5, [0.3, 0.16, 0.08]),
            (1.0, [1.0, 0.72, 0.3]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Windows,
            scale: 3.5,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: megacity,
            block: MegacityBlock::wgsl,
            wgsl: include_str!("skyline.wgsl"),
            entry: "skyline_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.3,
        temperature: 0.05,
        saturation: 1.1,
        contrast: 1.06,
        ..WorldGrade::DEFAULT
    }
}
