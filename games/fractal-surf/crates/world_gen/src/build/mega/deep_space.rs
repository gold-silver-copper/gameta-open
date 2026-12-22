//! Deep Space: the giant, its moons and the belt (phase 5).

use super::def::prelude::*;

gpu_block! {
    /// What Deep Space's field reads of a visit (`deep_space.wgsl`): the
    /// asteroid belt the ride is inside, filling all space -- rocks of every
    /// size, squashed and turned their own ways, above and below as well as
    /// beside, hills of rock among them, veined with glowing ice.
    struct BeltBlock as "deep_space" {
        /// The rocks' spacing, metres, at the visit's scale alone (each rock
        /// is sized to its spacing, so they keep their size when the world
        /// grows, `Interior::grow`), and the hills', at its layout scale
        /// (`Visit::layout`).
        rocks: f32,
        hills: f32,
        share: f32,
        veins: f32,
        salt: u32,
        /// The rocks' two grids, and the hills'.
        rock_grid: [GpuFrame; 2],
        hill_grid: [GpuFrame; 2],
    }
}

/// How far apart the belt's rocks stand, metres, by kit, and what share of
/// the places hold one: a belt; a thin one under the looming giant; a dense
/// one. A rolled visit takes any spacing and share between, its hills two
/// and a half to three times as far apart, its ice veins brighter or
/// dimmer.
fn belt(visit: &Visit, origin: DVec3) -> GpuParams {
    let (period, share) = visit.sub.pick([(340.0, 0.9), (420.0, 0.85), (300.0, 1.0)]);
    let period = visit.vary(0xA57E_0001, period, 280.0, 420.0);
    let share = visit.vary(0xA57E_0002, share, 0.7, 1.0);
    let hills = visit.vary(0xA57E_0003, 3.0, 2.4, 3.0);
    let (rocks, hills) = (period * visit.scale, period * hills * visit.layout());
    BeltBlock {
        rocks,
        hills,
        share: share * visit.density.clamp(0.5, 1.5),
        veins: visit.vary(0xA57E_0004, 0.8, 0.25, 1.0),
        salt: crate::num::low32(visit.seed) ^ 0xA57E,
        rock_grid: GpuFrame::bcc(origin, f64::from(rocks)),
        hill_grid: GpuFrame::bcc(origin, f64::from(hills)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::DeepSpace,
        name: "Deep Space",
        description: "Open space: a gas giant, moons, an asteroid belt, no ground at all.",
        lighting: BiomeLighting {
            // One hard white sun and nothing to scatter it: black
            // shadows, a thin cold fill standing in for starlight.
            sun_direction: [0.7, -0.3, 0.64],
            sun_color: [1.0, 0.98, 0.94],
            sun_illuminance: 28_000.0,
            fill_color: [0.3, 0.36, 0.6],
            fill_illuminance: 3_000.0,
            ambient_color: [0.04, 0.05, 0.09],
            ambient_brightness: 22.0,
            fog_color: [0.0, 0.0, 0.01, 0.2],
            fog_end: 40_000.0,
            sky_zenith: [0.0, 0.0, 0.005],
            sky_horizon: [0.02, 0.02, 0.05],
            exposure_ev100: 9.8,
        },
    },
    archetype: Archetype::DeepSpace,
    far_plane: 52_000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        &[
            (0.0, [0.03, 0.02, 0.05]),
            (0.5, [0.34, 0.3, 0.4]),
            (1.0, [0.9, 0.86, 0.94]),
        ],
        &[
            (0.0, [0.14, 0.02, 0.01]),
            (0.5, [0.7, 0.18, 0.06]),
            (1.0, [1.0, 0.62, 0.4]),
        ],
        &[
            (0.0, [0.05, 0.08, 0.14]),
            (0.5, [0.4, 0.5, 0.62]),
            (1.0, [0.92, 0.96, 1.0]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 2.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: belt,
            block: BeltBlock::wgsl,
            wgsl: include_str!("deep_space.wgsl"),
            entry: "deep_space_field",
        },
        family: [MaterialFamily::Rock; 3],
        grow: 1.0,
        // A rock asks for its cell's centre, up to 0.87 of a period off,
        // and reaches 0.46 further.
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.2,
        temperature: -0.05,
        saturation: 1.05,
        contrast: 1.1,
        ..WorldGrade::DEFAULT
    }
}
