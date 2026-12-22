//! Infinite Library: hexagonal galleries of books without end.

use super::def::prelude::*;

/// A gallery's apothem, metres, before the visit's layout scale
/// (`Visit::layout`): from the middle of its well to its bookcases.
const APOTHEM: f32 = 110.0;

/// A tier of the galleries: how tall one ring of bookcases stands, metres,
/// before the visit's layout scale.
const TIER: f32 = 110.0;

gpu_block! {
    /// What Infinite Library's field reads of a visit (`library.wgsl`):
    /// Borges' library filling all of space -- hexagonal galleries side by
    /// side without end, each a well ringed tier on tier by bookcases, a
    /// floor round the well with its railing, a doorway through every wall
    /// into the next gallery, a lamp floating in the middle of every tier.
    /// The ride falls down the wells and through the walls.
    ///
    /// - **Walnut**: dark wood, the books every colour, lamplight.
    /// - **Marble**: white cases, gilt and vellum books, daylight, no lamps.
    /// - **Midnight**: blue-black cases whose books glow.
    ///
    /// Each visit rolls how tall a tier stands to a gallery's width, how
    /// many shelves its cases have, how wide its doorways and its well, how
    /// many of its books glow, and whether its lamps are lit.
    struct LibraryBlock as "library" {
        /// A gallery's apothem and a tier, metres.
        apothem: f32,
        tier: f32,
        /// The apothem and the tier as authored, metres, at the visit's
        /// scale alone: the bookcases' and floors' thickness, the railings,
        /// the books' runs and the lamps are sized to them, so they keep
        /// their size when the galleries grow (`Interior::grow`).
        own: f32,
        storey: f32,
        /// How many shelves a bookcase has a tier (more the taller the
        /// tiers are built, so a shelf keeps its authored height), how wide
        /// its doorways are and its well, to the apothem, and the share of
        /// its books that glow.
        rows: f32,
        doorway: f32,
        well: f32,
        lit: f32,
        salt: u32,
        /// Whether its galleries hang lamps: as authored, every kit but
        /// Marble's; and whether its books glow (Midnight).
        lamps: bool,
        midnight: bool,
        /// The galleries' hexagons, and the tiers (cubes a tier a side).
        galleries: GpuFrame,
        tiers: GpuFrame,
    }
}

fn library(visit: &Visit, origin: DVec3) -> GpuParams {
    block(visit, origin).pack()
}

fn block(visit: &Visit, origin: DVec3) -> LibraryBlock {
    let apothem = APOTHEM * visit.layout();
    let vary = visit.vary(0x11B2_0005, 1.0, 0.75, 1.35);
    let tier = TIER * visit.layout() * vary;
    LibraryBlock {
        apothem,
        tier,
        own: APOTHEM * visit.scale,
        storey: TIER * visit.scale * vary,
        rows: crate::num::count(visit.choose(0x11B2_0001, 6, 13) + 10) * visit.grow,
        doorway: visit.vary(0x11B2_0002, 0.22, 0.14, 0.3),
        well: visit.vary(0x11B2_0003, 0.68, 0.5, 0.78),
        lit: visit.vary(0x11B2_0004, 0.45, 0.2, 0.6),
        salt: crate::num::low32(visit.seed) ^ 0x11B2,
        lamps: visit.choose(0x11B2_0006, usize::from(visit.sub != SubStyle::Second), 2) == 1,
        midnight: visit.sub == SubStyle::Third,
        galleries: GpuFrame::hex(origin, f64::from(apothem)),
        tiers: GpuFrame::cubes(origin, f64::from(tier)),
    }
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Library,
        name: "Infinite Library",
        description: "Hexagonal galleries of bookcases rising out of the dark without end.",
        lighting: BiomeLighting {
            // Warm light from high windows no one can see, a cool dark below.
            sun_direction: [-0.35, -0.75, 0.56],
            sun_color: [1.0, 0.88, 0.7],
            sun_illuminance: 24_000.0,
            fill_color: [0.45, 0.5, 0.7],
            fill_illuminance: 7_000.0,
            ambient_color: [0.09, 0.08, 0.08],
            ambient_brightness: 50.0,
            fog_color: [0.42, 0.34, 0.28, 0.6],
            fog_end: 9_000.0,
            sky_zenith: [0.14, 0.1, 0.08],
            sky_horizon: [0.6, 0.45, 0.32],
            exposure_ev100: 10.1,
        },
    },
    archetype: Archetype::Library,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        // Walnut and leather bindings.
        &[
            (0.0, [0.1, 0.05, 0.03]),
            (0.3, [0.3, 0.16, 0.08]),
            (0.6, [0.55, 0.18, 0.12]),
            (0.8, [0.2, 0.35, 0.3]),
            (1.0, [0.95, 0.8, 0.5]),
        ],
        // Marble, vellum and gilt.
        &[
            (0.0, [0.55, 0.52, 0.5]),
            (0.3, [0.85, 0.83, 0.8]),
            (0.7, [0.92, 0.86, 0.72]),
            (1.0, [0.95, 0.75, 0.35]),
        ],
        // Midnight, the books lit.
        &[
            (0.0, [0.02, 0.03, 0.07]),
            (0.3, [0.06, 0.08, 0.18]),
            (0.7, [0.25, 0.4, 0.9]),
            (1.0, [0.75, 0.9, 1.0]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Ribs,
            scale: 3.0,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: library,
            block: LibraryBlock::wgsl,
            wgsl: include_str!("library.wgsl"),
            entry: "library_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Built,
            MaterialFamily::Paper,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.05, 0.24]),
        temperature: 0.08,
        ..WorldGrade::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Built larger, the galleries are wider and their tiers taller, and
    /// their shelves, bookcases and floors keep their authored size.
    #[test]
    fn the_shelves_keep_their_size_when_the_galleries_grow() {
        for seed in 0..32 {
            let dials = crate::build::Dials::of(seed);
            let at = |grow| block(&Visit::of(seed, SubStyle::First, dials, grow), DVec3::ZERO);
            let (one, two) = (at(1.0), at(2.0));
            assert_eq!(two.apothem, one.apothem * 2.0);
            assert_eq!(two.tier, one.tier * 2.0);
            assert_eq!((two.own, two.storey), (one.own, one.storey));
            assert_eq!((one.own, one.storey), (one.apothem, one.tier));
            assert_eq!(two.tier / two.rows, one.tier / one.rows, "a shelf's height");
        }
    }
}
