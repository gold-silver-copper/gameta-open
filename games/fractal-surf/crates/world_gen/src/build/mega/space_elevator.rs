//! Space Elevator: a tether kilometres tall, climbing out of a cloud floor
//! into the dark.

use super::def::prelude::*;
use crate::build::volume::hosted::Tethers;

/// Each kit's tethers.
///
/// - **Tether**: cables ringed every few hundred metres, climber cars
///   clamped to them at every height;
/// - **Anchor station**: decks a kilometre round stacked about each tether,
///   towers standing on them;
/// - **Broken**: severed tethers, their lengths leaning, gaps between,
///   no trusses left.
///
/// Trusses join the whole tethers to their neighbours every few hundred
/// metres up.
fn tethers_kit(sub: SubStyle) -> Tethers {
    let tether = Tethers {
        period: 550.0,
        radius: 45.0,
        rings: 260.0,
        climbers: false,
        decks: 0.0,
        broken: false,
        trusses: 420.0,
    };
    match sub {
        SubStyle::Second => Tethers {
            period: 760.0,
            decks: 450.0,
            ..tether
        },
        SubStyle::Third => Tethers {
            period: 420.0,
            broken: true,
            trusses: 0.0,
            ..tether
        },
        SubStyle::First => Tethers {
            climbers: true,
            ..tether
        },
    }
}

/// A visit's tethers: `kit`'s as authored, each part rolled.
fn rolled(visit: &Visit, kit: Tethers) -> Tethers {
    let has = |salt: u64, authored: bool| visit.choose(salt, usize::from(authored), 2) == 1;
    let broken = has(0x5E1E_0001, kit.broken);
    // A broken length's decks would lean past its ends.
    let decks = if !broken && has(0x5E1E_0002, kit.decks > 0.0) {
        visit.vary(0x5E1E_0003, kit.decks.max(450.0), 350.0, 550.0)
    } else {
        0.0
    };
    let trusses = if !broken && has(0x5E1E_0004, kit.trusses > 0.0) {
        visit.vary(0x5E1E_0005, kit.trusses.max(420.0), 300.0, 520.0)
    } else {
        0.0
    };
    Tethers {
        period: visit.vary(0x5E1E_0006, kit.period, 420.0, 760.0),
        radius: visit.vary(0x5E1E_0007, kit.radius, 32.0, 58.0),
        rings: visit.vary(0x5E1E_0008, kit.rings, 180.0, 340.0),
        climbers: has(0x5E1E_0009, kit.climbers),
        decks,
        broken,
        trusses,
    }
}

gpu_block! {
    /// What Space Elevator's field reads of a visit (`space_elevator.wgsl`):
    /// a forest of tethers rising out of the cloud floor into the dark, one
    /// to each cell of a grid -- the ride falling among them -- each ringed
    /// with lit rings and hung by kit with climbers, decks and their towers,
    /// or broken into leaning lengths.
    ///
    /// A rolled visit takes its tethers apart and puts them together again:
    /// any spacing, girth and ring step, with or without climbers, decks and
    /// trusses, whole or broken.
    struct ElevatorsBlock as "space_elevator" {
        /// `hosted::Tethers`.
        period: f32,
        radius: f32,
        rings: f32,
        decks: f32,
        trusses: f32,
        climbers: bool,
        broken: bool,
        salt: u32,
        /// The tethers' columns.
        columns: GpuFrame,
    }
}

/// The tethers' spacing, and the decks' and trusses' up them, are the
/// world's layout (`Visit::layout`; the decks reach out with the spacing);
/// a tether's girth, its rings, climbers, a deck's thickness and towers keep
/// their authored size.
fn elevators(visit: &Visit, origin: DVec3) -> GpuParams {
    let how = rolled(visit, tethers_kit(visit.sub));
    let period = how.period * visit.layout();
    ElevatorsBlock {
        period,
        radius: how.radius,
        rings: how.rings,
        decks: how.decks * visit.grow,
        trusses: how.trusses * visit.grow,
        climbers: how.climbers,
        broken: how.broken,
        salt: crate::num::low32(visit.seed) ^ 0x7E7E,
        columns: GpuFrame::columns(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::SpaceElevator,
        name: "Space Elevator",
        description: "A tether kilometres tall, climbing out of a cloud floor into the dark.",
        lighting: BiomeLighting {
            // Thin air at the edge of space: a hard white sun, a sky going black overhead, the cloud floor bright below.
            sun_direction: [0.5, -0.35, 0.79],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 30_000.0,
            fill_color: [0.3, 0.4, 0.7],
            fill_illuminance: 5_000.0,
            ambient_color: [0.04, 0.05, 0.1],
            ambient_brightness: 35.0,
            fog_color: [0.55, 0.65, 0.85, 0.4],
            fog_end: 16_000.0,
            sky_zenith: [0.02, 0.03, 0.09],
            sky_horizon: [0.45, 0.6, 0.85],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::SpaceElevator,
    far_plane: 30_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        &[
            (0.0, [0.12, 0.13, 0.16]),
            (0.5, [0.62, 0.64, 0.68]),
            (1.0, [0.98, 0.55, 0.2]),
        ],
        &[
            (0.0, [0.08, 0.1, 0.14]),
            (0.5, [0.5, 0.56, 0.66]),
            (1.0, [0.75, 0.88, 1.0]),
        ],
        &[
            (0.0, [0.04, 0.04, 0.05]),
            (0.5, [0.22, 0.22, 0.24]),
            (1.0, [1.0, 0.8, 0.3]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Plating,
            scale: 3.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: elevators,
            block: ElevatorsBlock::wgsl,
            wgsl: include_str!("space_elevator.wgsl"),
            entry: "space_elevator_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
        // A point asks for its own tether's axis, up to 0.71 of a period
        // off and a give step up, which reaches 0.45 further.
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        saturation: 0.95,
        temperature: -0.05,
        ..WorldGrade::DEFAULT
    }
}
