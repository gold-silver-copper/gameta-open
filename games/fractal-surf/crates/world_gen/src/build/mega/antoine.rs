//! Antoine's Necklace: a solid torus holding a closed chain of linked tori,
//! each holding a chain of its own, and so on -- the construction whose
//! limit is Antoine's wild Cantor set, a dust no plane can separate from
//! the space round it (Antoine 1921).

use std::f32::consts::PI;

use crate::num::Portable;

use super::def::prelude::*;

gpu_block! {
    /// What Antoine's Necklace's field reads of a visit (`antoine.wgsl`):
    /// necklaces on every side, each turned its own way -- a torus a
    /// kilometre across whose tube holds `count` tori linked in a closed
    /// chain, upright and flat in turn, each of them holding its own chain
    /// `shrink` its size, down to tori a few metres thick. The ride threads
    /// the links and dives through them into the next chain down.
    ///
    /// - **Iron**: forged links, rust in the deep ones.
    /// - **Gold**: a jeweller's chain.
    /// - **Neon**: dark links, the finest chain alight.
    struct AntoineBlock as "antoine" {
        /// How far a necklace reaches from its centre, and its core's
        /// radius, metres, at the visit's layout scale (`Visit::layout`).
        reach: f32,
        ring: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): it draws as many more levels as keep its finest
        /// tori their authored size.
        grow: f32,
        /// Each torus's tube to its core; a child to its parent; and how
        /// many children a chain has (even, so upright and flat alternate
        /// all the way round).
        tube: f32,
        shrink: f32,
        count: f32,
        salt: u32,
        glows: bool,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

/// The chain inside a torus of tube `a` (its core 1): how many links, and
/// their size. A link's centre is `delta` of its size from its neighbours',
/// so neighbours thread each other (`delta < 2`), their tubes clear each
/// other (`delta < 2 - 2a`) and so do every other link's
/// (`delta > 1 + a`); and a link reaches `size (1 + a)` from the core, so
/// it lies inside its parent's tube.
fn chain(a: f32) -> (f32, f32) {
    let delta = (2.0 - 2.0 * a - 0.08).min(1.42);
    let largest = 0.92 * a / (1.0 + a);
    // The fewest links (an even number) that fit at their largest size.
    let half = (PI / (0.5 * delta * largest).pasin() * 0.5).ceil().max(3.0);
    let count = half * 2.0;
    (count, 2.0 * (PI / count).psin() / delta)
}

fn antoine(visit: &Visit, origin: DVec3) -> GpuParams {
    let period = 3400.0 * f64::from(visit.layout() * visit.vary(0xA770_0001, 1.0, 0.85, 1.2));
    let tube = visit.vary(0xA770_0002, 0.22, 0.18, 0.26);
    let (count, shrink) = chain(tube);
    let reach = crate::num::narrow(period) * 0.45;
    AntoineBlock {
        reach,
        ring: reach / (1.0 + tube),
        grow: visit.grow,
        tube,
        shrink,
        count,
        salt: crate::num::low32(visit.seed) ^ 0xA770,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::bcc(origin, period),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Antoine,
        name: "Antoine's Necklace",
        description: "Linked tori of linked tori of linked tori: a chain no plane can cut free.",
        lighting: BiomeLighting {
            // A warm key from high on one side, a cold fill under the links.
            sun_direction: [0.45, -0.75, 0.48],
            sun_color: [1.0, 0.93, 0.84],
            sun_illuminance: 24000.0,
            fill_color: [0.55, 0.65, 0.95],
            fill_illuminance: 10000.0,
            ambient_color: [0.12, 0.12, 0.14],
            ambient_brightness: 55.0,
            fog_color: [0.6, 0.62, 0.7, 0.5],
            fog_end: 11000.0,
            sky_zenith: [0.22, 0.28, 0.48],
            sky_horizon: [0.84, 0.8, 0.78],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Antoine,
    far_plane: 18000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Iron: dark forged links, rust in the deep chains.
        &[
            (0.0, [0.12, 0.12, 0.14]),
            (0.5, [0.42, 0.4, 0.42]),
            (1.0, [0.78, 0.4, 0.18]),
        ],
        // Gold: a jeweller's chain, rose to pale gold.
        &[
            (0.0, [0.45, 0.25, 0.12]),
            (0.5, [0.85, 0.62, 0.3]),
            (1.0, [1.0, 0.92, 0.7]),
        ],
        // Neon: dark links, the finest chain alight in cyan.
        &[
            (0.0, [0.03, 0.02, 0.06]),
            (0.6, [0.18, 0.08, 0.3]),
            (1.0, [0.3, 0.95, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: antoine,
            block: AntoineBlock::wgsl,
            wgsl: include_str!("antoine.wgsl"),
            entry: "antoine_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.16, 0.36]),
        saturation: sub.pick([0.9, 1.1, 1.2]),
        ..WorldGrade::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::chain;
    use crate::num::Portable;

    /// Across the tube's range the links thread their neighbours, clear
    /// every other link, and stay inside their parent's tube.
    #[test]
    fn the_chain_holds_together() {
        for i in 0..=8u8 {
            let a = 0.18 + 0.01 * f32::from(i);
            let (count, s) = chain(a);
            let delta = 2.0 * (std::f32::consts::PI / count).psin() / s;
            assert!(count >= 6.0 && count % 2.0 == 0.0, "{a}: {count}");
            assert!(delta < 2.0 - 2.0 * a, "{a}: neighbours touch");
            assert!(delta > 1.0 + a + 0.05, "{a}: every other link touches");
            assert!(s * (1.0 + a) < a, "{a}: a link leaves its parent");
        }
    }
}
