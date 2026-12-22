//! Maelstrom: an endless storm ocean, and in it a whirlpool spiralling down
//! to a glowing eye (phase 11).

use super::def::prelude::*;

gpu_block! {
    /// What Maelstrom's field reads of a visit (`maelstrom.wgsl`): round the
    /// whirlpool the sea stacks -- columns of rock out of the waves,
    /// thinning up into the storm and on past sight -- and wrecked
    /// megaships rolled on their sides among them, a lamp's band of light on
    /// a few stacks.
    struct StormBlock as "maelstrom" {
        /// How far apart the sea stacks stand, metres, at the visit's layout
        /// scale (`Visit::layout`: each stack is sized to its spacing, the
        /// large form the ride is among), what share of the places hold
        /// one, and what share a wreck instead.
        period: f32,
        share: f32,
        wrecks: f32,
        salt: u32,
        columns: GpuFrame,
    }
}

/// Each kit's storm:
///
/// - **Storm**: stacks and a few wrecked megaships.
/// - **Stacks**: a forest of sea stacks, no wrecks.
/// - **Graveyard**: wrecks among a few stacks.
///
/// A rolled visit takes any spacing, share and share of wrecks between.
fn storm(visit: &Visit, origin: DVec3) -> GpuParams {
    let (period, share, wrecks) =
        visit
            .sub
            .pick([(420.0, 0.75, 0.12), (300.0, 0.9, 0.0), (480.0, 0.4, 0.45)]);
    let period = visit.vary(0x5EA5_0001, period, 280.0, 520.0) * visit.layout();
    StormBlock {
        period,
        share: visit.vary(0x5EA5_0002, share, 0.35, 0.92),
        wrecks: visit.vary(0x5EA5_0003, wrecks, 0.0, 0.45),
        salt: crate::num::low32(visit.seed) ^ 0x5EA5,
        columns: GpuFrame::columns(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Maelstrom,
        name: "Maelstrom",
        description: "A storm ocean around a kilometre-wide whirlpool.",
        lighting: BiomeLighting {
            // Storm light: a hidden sun behind bruised cloud, grey-green
            // air, the sea darker than the sky.
            sun_direction: [0.2, -0.62, -0.76],
            sun_color: [0.72, 0.78, 0.8],
            sun_illuminance: 9_000.0,
            fill_color: [0.3, 0.42, 0.48],
            fill_illuminance: 7_000.0,
            ambient_color: [0.08, 0.1, 0.12],
            ambient_brightness: 40.0,
            fog_color: [0.18, 0.22, 0.25, 0.6],
            fog_end: 16_000.0,
            sky_zenith: [0.08, 0.09, 0.12],
            sky_horizon: [0.3, 0.36, 0.38],
            exposure_ev100: 8.9,
        },
    },
    archetype: Archetype::Maelstrom,
    far_plane: 25_000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        &[
            (0.0, [0.02, 0.05, 0.06]),
            (0.5, [0.12, 0.24, 0.26]),
            (1.0, [0.75, 0.85, 0.85]),
        ],
        &[
            (0.0, [0.01, 0.02, 0.08]),
            (0.5, [0.08, 0.14, 0.4]),
            (1.0, [0.6, 0.7, 0.95]),
        ],
        &[
            (0.0, [0.08, 0.06, 0.05]),
            (0.5, [0.35, 0.2, 0.12]),
            (1.0, [0.9, 0.92, 0.9]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 1.5,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: storm,
            block: StormBlock::wgsl,
            wgsl: include_str!("maelstrom.wgsl"),
            entry: "maelstrom_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Rock,
            MaterialFamily::Built,
        ],
        grow: 1.0,
        // A point asks for the columns of the nine cells about it, up to
        // 2.1 periods off and a give step up, each reaching 0.42 further.
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        temperature: -0.12,
        saturation: 0.9,
        contrast: 1.08,
        ..WorldGrade::DEFAULT
    }
}
