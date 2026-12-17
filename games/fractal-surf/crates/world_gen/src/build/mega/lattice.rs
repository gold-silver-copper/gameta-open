//! Lattice: a mathematical void, a recursive cube fractal at cathedral
//! scale, holes within holes, lit only by its own edges (phase 10).

use super::def::prelude::*;

/// One period of the world's sponge, metres, before the visit's layout
/// scale (`Visit::layout`): its greatest holes a third of it across.
const SPONGE_PERIOD: f32 = 6_561.0;

gpu_block! {
    /// What Lattice's field reads of a visit (`lattice.wgsl`): the sponge
    /// filling all space, the ride inside it -- square halls kilometres
    /// across opening into halls a third the size, and those into smaller,
    /// down to holes the cell resolves. Lit by its own edges, where two
    /// faces of one of its greatest holes meet.
    struct SpongeBlock as "lattice" {
        period: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How wide its holes are (a third for Menger's), and whether its
        /// corners go too.
        hole: f32,
        corners: bool,
        /// The sponge's cells, a period a side.
        cells: GpuFrame,
    }
}

/// As authored its kit's; rolled, with or without its corners, its holes
/// anywhere from the Jerusalem cube's narrow crosses to wider than
/// Menger's.
fn sponge(visit: &Visit, origin: DVec3) -> GpuParams {
    let (hole, corners) = match visit.sub {
        // The Jerusalem cube's narrow crosses between great corners.
        SubStyle::Second => (0.2, false),
        // The Mosely snowflake: corners and middle gone.
        SubStyle::Third => (1.0 / 3.0, true),
        SubStyle::First => (1.0 / 3.0, false),
    };
    let corners = visit.choose(0x5B0E_0001, usize::from(corners), 2) == 1;
    let least = if corners { 0.28 } else { 0.18 };
    let period = SPONGE_PERIOD * visit.layout();
    SpongeBlock {
        period,
        grow: visit.grow,
        hole: visit.vary(0x5B0E_0002, hole, least, 0.37),
        corners,
        cells: GpuFrame::cubes(origin, f64::from(period)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Lattice,
        name: "Lattice",
        description: "A recursive cube fractal at cathedral scale.",
        lighting: BiomeLighting {
            // No sun to speak of: the fractal is lit by its own edges and
            // a cold fill from nowhere in particular.
            sun_direction: [-0.3, -0.5, -0.81],
            sun_color: [0.6, 0.72, 0.9],
            sun_illuminance: 5_000.0,
            fill_color: [0.2, 0.7, 0.8],
            fill_illuminance: 6_000.0,
            ambient_color: [0.04, 0.06, 0.08],
            ambient_brightness: 28.0,
            fog_color: [0.01, 0.02, 0.03, 0.7],
            fog_end: 9_500.0,
            sky_zenith: [0.0, 0.005, 0.01],
            sky_horizon: [0.02, 0.05, 0.07],
            exposure_ev100: 7.8,
        },
    },
    archetype: Archetype::Lattice,
    far_plane: 20_000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        &[
            (0.0, [0.55, 0.52, 0.48]),
            (0.6, [0.92, 0.9, 0.86]),
            (1.0, [1.0, 0.8, 0.3]),
        ],
        &[
            (0.0, [0.01, 0.0, 0.0]),
            (0.8, [0.08, 0.02, 0.02]),
            (1.0, [1.0, 0.35, 0.0]),
        ],
        &[
            (0.0, [0.0, 0.02, 0.03]),
            (0.8, [0.02, 0.1, 0.12]),
            (1.0, [0.3, 1.0, 0.9]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: sponge,
            block: SpongeBlock::wgsl,
            wgsl: include_str!("lattice.wgsl"),
            entry: "lattice_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
        // The sponge's own cubes four levels down: the ride's way through
        // opens them whole.
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    let s = sub.step();
    WorldGrade {
        bloom: 0.32 + 0.01 * s,
        saturation: 1.1,
        contrast: 1.1,
        ..WorldGrade::DEFAULT
    }
}
