//! Minimal Surfaces: the triply periodic minimal surfaces of crystals and
//! block copolymers -- Schwarz's P and D, Neovius's, Schoen's I-WP,
//! Fischer and Koch's S, the Lidinoid -- as labyrinths filling space, one
//! turning into another as the ride falls (Schoen 1970; nodal forms after
//! Wohlgemuth et al. 2001, Schwarz and Gompper 1999).

use super::def::prelude::*;
use glam::Vec3;

/// How long one period of a labyrinth is, metres, before the visit's layout
/// scale (`Visit::layout`).
const PERIOD: f32 = 520.0;

/// The surfaces, by their number in `minimal.wgsl`.
const SCHWARZ_P: u32 = 0;
const SCHWARZ_D: u32 = 1;
const NEOVIUS: u32 = 2;
const IWP: u32 = 3;
const FISCHER_KOCH: u32 = 4;
const LIDINOID: u32 = 5;
const SURFACES: u32 = 6;

gpu_block! {
    /// What Minimal Surfaces' field reads of a visit (`minimal.wgsl`): one
    /// of the two labyrinths a triply periodic minimal surface splits space
    /// into, its walls curving everywhere and saddle-shaped everywhere --
    /// and as the ride falls it turns into another surface's, the tunnels
    /// meeting six ways becoming tunnels meeting four, or eight, while the
    /// walls are pierced by a finer surface's labyrinth.
    ///
    /// - **Neovius**: Schwarz's P turning into Neovius's -- round chambers
    ///   whose necks grow into a lattice of their own -- in pale porcelain.
    /// - **I-WP**: Schoen's I-WP, eight-way junctions in a body-centred
    ///   lattice, in bronze, turning into Schwarz's D.
    /// - **Lidinoid**: the Lidinoid's and Fischer and Koch's S's
    ///   interlocked helices, in green glass, their pierced rims lit.
    ///
    /// Each visit rolls the two surfaces, how far a fall takes to turn one
    /// into the other, the walls' thickness, which side of the surface they
    /// lean to, and how finely they are pierced.
    struct LabyrinthsBlock as "minimal" {
        /// One period, metres.
        period: f32,
        /// The surfaces at the turn's two ends (`SCHWARZ_P` ...).
        first: u32,
        second: u32,
        /// How far a fall from one to the other is, metres.
        morph: f32,
        /// The level the surfaces are cut at, and the walls' thickness, in
        /// the surfaces' own units (each held to `[-1, 1]`): the thickness
        /// a share of it as many times less as the labyrinth grows
        /// (`Interior::grow`), so the walls keep their thickness in metres.
        level: f32,
        wall: f32,
        /// The piercing surface, how many of its periods to the greater's
        /// (as many times more as the labyrinth grows, so its tunnels keep
        /// about their authored size), and how wide its tunnels are.
        fine: u32,
        times: f32,
        pierce: f32,
        /// The phase of a period at the block's origin, radians, worked out
        /// in `f64`: so the labyrinth is the world's, exact far out.
        phase: Vec3,
        glows: bool,
    }
}

fn labyrinths(visit: &Visit, origin: DVec3) -> GpuParams {
    let (first, second, fine) = visit.sub.pick([
        (SCHWARZ_P, NEOVIUS, SCHWARZ_D),
        (IWP, SCHWARZ_D, SCHWARZ_P),
        (LIDINOID, FISCHER_KOCH, IWP),
    ]);
    let pick = |salt: u64, authored: u32| {
        crate::num::index32(visit.choose(
            salt,
            crate::num::usize32(authored),
            crate::num::usize32(SURFACES),
        ))
    };
    let period = PERIOD * visit.layout() * visit.vary(0x3171_0001, 1.0, 0.8, 1.3);
    let k = std::f64::consts::TAU / f64::from(period);
    LabyrinthsBlock {
        period,
        first: pick(0x3171_0002, first),
        second: pick(0x3171_0003, second),
        morph: period * visit.vary(0x3171_0004, 4.0, 2.5, 8.0),
        level: visit.vary(0x3171_0005, 0.0, -0.3, 0.3),
        wall: visit.vary(0x3171_0006, 0.12, 0.07, 0.2) / visit.grow,
        fine: pick(0x3171_0007, fine),
        times: crate::num::count(
            crate::num::round_usize(
                crate::num::count(visit.choose(0x3171_0008, 1, 3) + 3) * visit.grow,
            )
            .max(1),
        ),
        pierce: visit.vary(0x3171_0009, 0.35, 0.2, 0.5),
        phase: (origin * k)
            .map(|c| c.rem_euclid(std::f64::consts::TAU))
            .as_vec3(),
        glows: visit.sub == SubStyle::Third,
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Minimal,
        name: "Minimal Surfaces",
        description: "Saddle-shaped labyrinths that turn into one another as you fall.",
        lighting: BiomeLighting {
            // A soft high light, so every saddle reads by its gradient.
            sun_direction: [0.2, -0.9, 0.35],
            sun_color: [1.0, 0.97, 0.92],
            sun_illuminance: 26_000.0,
            fill_color: [0.75, 0.82, 0.95],
            fill_illuminance: 12_000.0,
            ambient_color: [0.16, 0.16, 0.18],
            ambient_brightness: 70.0,
            fog_color: [0.8, 0.83, 0.88, 0.45],
            fog_end: 8_000.0,
            sky_zenith: [0.4, 0.55, 0.8],
            sky_horizon: [0.9, 0.9, 0.92],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::Minimal,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Neovius: porcelain, blue in its shadows.
        &[
            (0.0, [0.45, 0.55, 0.7]),
            (0.5, [0.9, 0.92, 0.94]),
            (1.0, [1.0, 0.98, 0.95]),
        ],
        // I-WP: bronze and verdigris.
        &[
            (0.0, [0.2, 0.38, 0.32]),
            (0.45, [0.55, 0.38, 0.18]),
            (1.0, [0.95, 0.75, 0.42]),
        ],
        // Lidinoid: green glass, its rims gold.
        &[
            (0.0, [0.04, 0.2, 0.14]),
            (0.6, [0.2, 0.7, 0.5]),
            (1.0, [0.95, 0.9, 0.5]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: labyrinths,
            block: LabyrinthsBlock::wgsl,
            wgsl: include_str!("minimal.wgsl"),
            entry: "minimal_field",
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
        bloom: sub.pick([0.1, 0.12, 0.24]),
        saturation: sub.pick([0.95, 1.05, 1.15]),
        contrast: 0.95,
        ..WorldGrade::DEFAULT
    }
}
