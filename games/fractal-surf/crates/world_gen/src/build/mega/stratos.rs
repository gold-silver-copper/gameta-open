//! Stratos: floating islands over an endless sea of cloud (phase 8).

use super::def::prelude::*;

gpu_block! {
    /// What Stratos's field reads of a visit (`stratos.wgsl`): islands
    /// floating at every height -- above the ride as well as below and
    /// beside it, great ones among them -- each a flat top of grass, a band
    /// of cliff and a spire hanging to a point.
    struct SkiesBlock as "stratos" {
        /// How far apart the islands float, metres, at the visit's scale
        /// alone (each island is sized to its spacing, so they keep their
        /// size when the world grows, `Interior::grow`), and the great ones,
        /// at its layout scale (`Visit::layout`); and what share of the
        /// places hold one.
        near: f32,
        great: f32,
        share: f32,
        salt: u32,
        /// The near islands' lattice, and the great ones'.
        near_grid: [GpuFrame; 2],
        great_grid: [GpuFrame; 2],
    }
}

/// How far apart the islands float, metres, by kit, and what share of the
/// places hold one: islands of every size; an archipelago of small ones; a
/// few giants. A rolled visit takes any spacing between and leaves more
/// places empty, its great islands two and a half to three times as far
/// apart.
fn skies(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = visit.sub.pick([330.0, 220.0, 560.0]);
    let period = visit.vary(0x15A1_0001, period, 200.0, 560.0);
    let share = visit.vary(0x15A1_0002, 0.95, 0.7, 0.98);
    let great = visit.vary(0x15A1_0003, 3.0, 2.4, 3.0);
    let (near, great) = (period * visit.scale, period * great * visit.layout());
    SkiesBlock {
        near,
        great,
        share: share * visit.density.clamp(0.5, 1.4),
        salt: crate::num::low32(visit.seed) ^ 0x15A1,
        near_grid: GpuFrame::bcc(origin, f64::from(near)),
        great_grid: GpuFrame::bcc(origin, f64::from(great)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Stratos,
        name: "Stratos",
        description: "Floating islands over an endless sea of cloud.",
        lighting: BiomeLighting {
            // Above the weather: a high blazing sun, the cloud sea
            // throwing white light back up into every shadow.
            sun_direction: [-0.4, -0.8, -0.44],
            sun_color: [1.0, 0.97, 0.9],
            sun_illuminance: 38_000.0,
            fill_color: [0.9, 0.92, 1.0],
            fill_illuminance: 15_000.0,
            ambient_color: [0.26, 0.3, 0.38],
            ambient_brightness: 120.0,
            fog_color: [0.72, 0.82, 0.96, 0.25],
            fog_end: 20_000.0,
            sky_zenith: [0.12, 0.3, 0.72],
            sky_horizon: [0.78, 0.86, 0.98],
            exposure_ev100: 11.2,
        },
    },
    archetype: Archetype::Stratos,
    far_plane: 26_000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        &[
            (0.0, [0.3, 0.28, 0.24]),
            (0.5, [0.35, 0.62, 0.3]),
            (1.0, [0.98, 0.98, 0.95]),
        ],
        &[
            (0.0, [0.25, 0.32, 0.42]),
            (0.5, [0.62, 0.74, 0.62]),
            (1.0, [1.0, 0.98, 0.9]),
        ],
        &[
            (0.0, [0.18, 0.18, 0.26]),
            (0.5, [0.55, 0.5, 0.7]),
            (1.0, [0.92, 0.88, 1.0]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Masonry,
            scale: 1.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: skies,
            block: SkiesBlock::wgsl,
            wgsl: include_str!("stratos.wgsl"),
            entry: "stratos_field",
        },
        family: [MaterialFamily::Organic; 3],
        grow: 1.0,
        // An island asks for its cell's centre, up to 0.87 of a period
        // off, and reaches 0.46 further.
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.1,
        exposure: 0.06,
        saturation: 1.04,
        ..WorldGrade::DEFAULT
    }
}
