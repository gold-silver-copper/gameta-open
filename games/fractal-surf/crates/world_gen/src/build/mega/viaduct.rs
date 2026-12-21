//! Viaduct: a colossal viaduct striding over a drowned valley.

use super::def::prelude::*;
use glam::Vec3;

/// The viaducts' grid: one bay -- a span between two piers -- and its
/// tier, metres, before the visit's layout scale (`Visit::layout`). Its
/// arches grow with it, the arcade taking as many more thirds; a viaduct's
/// breadth, its columns and deck keep their authored size.
const BAY: Vec3 = Vec3::new(300.0, 320.0, 300.0);

/// How much of a bay's height its own arch takes: over it stand three bays
/// a third its size, so the two fill it.
const ARCH_BAND: f32 = 2.0 / 3.0;

gpu_block! {
    /// What Viaduct's field reads of a visit (`viaduct.wgsl`): viaducts
    /// striding through all of space, along both axes of a grid and tier on
    /// tier, each tier's deck the next one's footing -- arcades on every
    /// side, crossing over and under the ride as it falls through their
    /// arches. A bay the ride would pass through gives way.
    ///
    /// Three kits:
    /// - **Arcade**: stone, each bay a tall arch and over it three arches a
    ///   third the size, over each of those three more, up to the deck;
    /// - **Girder**: twin round columns under a steel box girder lit along
    ///   its edges;
    /// - **Ruin**: the arcade fallen in places -- spans missing, piers
    ///   broken off short.
    ///
    /// A rolled visit takes any of the three, its bays taller or squatter,
    /// its viaducts more or fewer, broader or slighter, its arches wider or
    /// narrower, more of its spans fallen.
    struct ArcadesBlock as "viaduct" {
        /// The share of rows and columns with a viaduct down them; a
        /// viaduct's half breadth, metres (its breadth in bays of the bay as
        /// authored, at the visit's scale alone, so it keeps its size when
        /// the bays grow); its arches' span, in bays; the share of a ruin's
        /// spans fallen.
        lines: f32,
        width: f32,
        span: f32,
        falls: f32,
        /// `ARCH_BAND`.
        band: f32,
        salt: u32,
        /// The kit (its index).
        kit: u32,
        /// The bays.
        bays: GpuFrame,
    }
}

fn arcades(visit: &Visit, origin: DVec3) -> GpuParams {
    let tier = Vec3::new(1.0, visit.vary(0x71AD_0001, 1.0, 0.8, 1.3), 1.0);
    let authored = BAY * tier * visit.scale;
    ArcadesBlock {
        lines: visit.vary(0x71AD_0003, 0.4, 0.25, 0.6),
        width: authored.z * 0.5 * visit.vary(0x71AD_0004, 0.16, 0.1, 0.22),
        span: visit.vary(0x71AD_0005, 0.72, 0.6, 0.8),
        falls: visit.vary(0x71AD_0006, 0.3, 0.15, 0.55),
        band: ARCH_BAND,
        salt: crate::num::low32(visit.seed) ^ 0x71AD,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0x71AD_0002, visit.sub.index(), 3)).index(),
        ),
        bays: GpuFrame::new(origin, (BAY * tier * visit.layout()).as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Viaduct,
        name: "Viaduct",
        description: "A colossal viaduct striding over a drowned valley.",
        lighting: BiomeLighting {
            // High noon over a drowned valley: hard shadows under the
            // arches, warm stone, deep blue sky.
            sun_direction: [-0.3, -0.86, 0.4],
            sun_color: [1.0, 0.95, 0.86],
            sun_illuminance: 30_000.0,
            fill_color: [0.52, 0.66, 0.86],
            fill_illuminance: 7_500.0,
            ambient_color: [0.12, 0.13, 0.15],
            ambient_brightness: 52.0,
            fog_color: [0.62, 0.72, 0.84, 0.45],
            fog_end: 14_000.0,
            sky_zenith: [0.1, 0.28, 0.66],
            sky_horizon: [0.74, 0.84, 0.94],
            exposure_ev100: 11.4,
        },
    },
    archetype: Archetype::Viaduct,
    far_plane: 20_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.3, 0.24, 0.16]),
            (0.6, [0.74, 0.62, 0.44]),
            (1.0, [0.96, 0.9, 0.78]),
        ],
        &[
            (0.0, [0.22, 0.08, 0.06]),
            (0.6, [0.6, 0.26, 0.18]),
            (1.0, [0.9, 0.7, 0.56]),
        ],
        &[
            (0.0, [0.12, 0.3, 0.26]),
            (0.6, [0.78, 0.8, 0.78]),
            (1.0, [0.98, 0.98, 0.96]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[
            DetailRule {
                families: &[MaterialFamily::Built],
                sub: Some(SubStyle::First),
                kind: SurfaceDetail::Masonry,
                scale: 1.2,
            },
            DetailRule {
                families: &[MaterialFamily::Built],
                sub: Some(SubStyle::Second),
                kind: SurfaceDetail::Plating,
                scale: 2.0,
            },
            DetailRule {
                families: &[MaterialFamily::Built],
                sub: Some(SubStyle::Third),
                kind: SurfaceDetail::Masonry,
                scale: 1.2,
            },
            DetailRule {
                families: &[MaterialFamily::Rock],
                sub: None,
                kind: SurfaceDetail::Masonry,
                scale: 1.2,
            },
        ],
    },
    interior: Interior {
        gpu: GpuField {
            params: arcades,
            block: ArcadesBlock::wgsl,
            wgsl: include_str!("viaduct.wgsl"),
            entry: "viaduct_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.08,
        temperature: 0.04,
        saturation: 1.06,
        contrast: 1.04,
        ..WorldGrade::DEFAULT
    }
}
