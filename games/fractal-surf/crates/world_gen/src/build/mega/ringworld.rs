//! Ringworld: the band, its walls and its floor (phase 7).

use super::def::prelude::*;

gpu_block! {
    /// What Ringworld's field reads of a visit (`ringworld.wgsl`): rim walls
    /// standing across the land every so often, rising out of sight,
    /// stepping back in terraces as they climb, pierced by arches the band
    /// shows through, the crest of every terrace lit.
    struct RimsBlock as "ringworld" {
        /// How far apart, metres, at the visit's layout scale
        /// (`Visit::layout`); how thick at their foot and how wide their
        /// arches, metres, at its scale alone, so the walls keep their size
        /// when the band grows (`Interior::grow`).
        period: f32,
        thick: f32,
        arch: f32,
        /// The walls' columns.
        columns: GpuFrame,
    }
}

/// Each kit's rim walls: the classic rim; low and far apart, opening the
/// view across the band; or towering and close, walling it in. A rolled
/// visit takes any spacing, thickness and arch between.
fn rims(visit: &Visit, origin: DVec3) -> GpuParams {
    let (period, thick, arch) = visit.sub.pick([
        (1_300.0, 120.0, 420.0),
        (1_900.0, 90.0, 760.0),
        (900.0, 170.0, 300.0),
    ]);
    let period = visit.vary(0x2135_0001, period, 900.0, 1_900.0) * visit.layout();
    RimsBlock {
        period,
        thick: visit.vary(0x2135_0002, thick, 80.0, 180.0) * visit.scale,
        arch: visit.vary(0x2135_0003, arch, 280.0, 760.0) * visit.scale,
        columns: GpuFrame::columns(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Ringworld,
        name: "Ringworld",
        description: "The inside of a rotating band that curves up overhead.",
        lighting: BiomeLighting {
            // The sun-line runs down the axis and lights the whole band
            // from its middle. Approximated: a fixed near-vertical sun
            // lights the band's low stretch, and a strong ambient and
            // fill light the stretch overhead, which that sun meets from
            // behind (`docs/worlds.md`, Ringworld).
            sun_direction: [0.08, -0.97, 0.22],
            sun_color: [1.0, 0.97, 0.88],
            sun_illuminance: 32_000.0,
            fill_color: [0.62, 0.74, 0.94],
            fill_illuminance: 13_000.0,
            ambient_color: [0.3, 0.32, 0.28],
            ambient_brightness: 900.0,
            fog_color: [0.05, 0.06, 0.1, 0.12],
            fog_end: 14_000.0,
            sky_zenith: [0.005, 0.006, 0.018],
            sky_horizon: [0.03, 0.035, 0.07],
            exposure_ev100: 10.6,
        },
    },
    archetype: Archetype::Ringworld,
    far_plane: 25_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.12, 0.2, 0.08]),
            (0.5, [0.36, 0.55, 0.2]),
            (1.0, [0.85, 0.8, 0.45]),
        ],
        &[
            (0.0, [0.2, 0.2, 0.05]),
            (0.5, [0.62, 0.6, 0.18]),
            (1.0, [0.92, 0.95, 0.62]),
        ],
        &[
            (0.0, [0.04, 0.14, 0.2]),
            (0.5, [0.2, 0.45, 0.4]),
            (1.0, [0.7, 0.9, 0.75]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 4.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: rims,
            block: RimsBlock::wgsl,
            wgsl: include_str!("ringworld.wgsl"),
            entry: "ringworld_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.08,
        exposure: 0.04,
        ..WorldGrade::DEFAULT
    }
}
