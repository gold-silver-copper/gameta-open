//! Burning Bulb: the Burning Ship's fold in the Mandelbulb -- each step
//! folds the point onto its positive axes before the power -- so its bulbs
//! burn into flame-shaped spires and ship-hull ridges.

use super::def::prelude::*;

gpu_block! {
    /// What Burning Bulb's field reads of a visit (`burning.wgsl`): bulbs
    /// on every side, each the set of points whose orbit stays bounded when
    /// every step folds the point onto its positive axes (`|x|`, `|y|`,
    /// as the Burning Ship does in the plane) before raising it to the
    /// power -- its bulbs burnt into spires, keels and flames.
    ///
    /// - **Ember**: power 8, charcoal and flame.
    /// - **Brass**: power 3, ship-hull ridges in brass.
    /// - **Ash**: power 5, grey spires, blue fire at their tips.
    struct BurningBlock as "burning" {
        /// How far a bulb reaches from its centre, metres.
        radius: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        power: f32,
        /// Which axes the fold takes: 1 x and y, 2 all three.
        axes: u32,
        /// How thick its thinnest spires, keels and ridges stand, metres:
        /// 12, edges to ride and hook that read as burnt rock, never under
        /// the coarsest chunk's cell (8 m) (`thickened`).
        thick: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

fn burning(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 860.0 * f64::from(visit.layout());
    let power = visit.choose(0x8B07_0001, visit.sub.pick([5, 0, 2]), 6) + 3;
    BurningBlock {
        radius: crate::num::narrow(period) * 0.47,
        grow: visit.grow,
        power: crate::num::count(power),
        axes: crate::num::index32(visit.choose(0x8B07_0002, 0, 2) + 1),
        thick: 12.0,
        salt: crate::num::low32(visit.seed) ^ 0x8B07,
        glows: visit.sub != SubStyle::Second,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Burning,
        name: "Burning Bulb",
        description: "The Mandelbulb folded like the Burning Ship: bulbs burnt into spires.",
        lighting: BiomeLighting {
            // Firelight from below, smoke above.
            sun_direction: [0.2, 0.6, -0.77],
            sun_color: [1.0, 0.55, 0.25],
            sun_illuminance: 12000.0,
            fill_color: [0.5, 0.3, 0.6],
            fill_illuminance: 6000.0,
            ambient_color: [0.1, 0.06, 0.05],
            ambient_brightness: 45.0,
            fog_color: [0.3, 0.12, 0.08, 0.6],
            fog_end: 7500.0,
            sky_zenith: [0.06, 0.03, 0.05],
            sky_horizon: [0.6, 0.25, 0.12],
            exposure_ev100: 9.2,
        },
    },
    archetype: Archetype::Burning,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Bulb],
    palettes: [
        // Ember: charcoal and flame.
        &[
            (0.0, [0.04, 0.02, 0.02]),
            (0.6, [0.5, 0.12, 0.04]),
            (1.0, [1.0, 0.75, 0.25]),
        ],
        // Brass: hulls of brass and copper.
        &[
            (0.0, [0.2, 0.1, 0.05]),
            (0.5, [0.7, 0.45, 0.2]),
            (1.0, [1.0, 0.9, 0.55]),
        ],
        // Ash: grey spires, blue fire.
        &[
            (0.0, [0.08, 0.08, 0.1]),
            (0.7, [0.45, 0.45, 0.5]),
            (1.0, [0.4, 0.75, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: burning,
            block: BurningBlock::wgsl,
            wgsl: include_str!("burning.wgsl"),
            entry: "burning_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Built,
            MaterialFamily::Rock,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.3, 0.14, 0.26]),
        saturation: sub.pick([1.2, 1.05, 0.9]),
        temperature: sub.pick([0.2, 0.1, -0.1]),
        ..WorldGrade::DEFAULT
    }
}
