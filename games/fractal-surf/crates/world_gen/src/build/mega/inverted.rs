//! Inverted Kaleidoscope: a kaleidoscopic IFS with a sphere inversion in
//! every fold, its hard crystals bent into living curves (after
//! Hvidtfeldt, "Folding Space II: Kaleidoscopic Fractals", 2010).

use super::def::prelude::*;
use glam::Vec3;

gpu_block! {
    /// What Inverted Kaleidoscope's field reads of a visit
    /// (`inverted.wgsl`): space folded in a polyhedron's mirrors, turned,
    /// inverted in a sphere where it lies inside it, and scaled toward a
    /// corner, again and again, mirrored cell to cell so it fills space --
    /// the Kaleidoscope's crystal, every facet bent by the inversion into
    /// curling, coral-like growth.
    ///
    /// - **Coral**: the cube's mirrors, pink and cream.
    /// - **Nacre**: the icosahedron's, shell white over green.
    /// - **Ember**: the tetrahedron's, black, its innermost curls alight.
    struct InvertedBlock as "inverted" {
        /// One unit of the folds' frame, metres, and how far a cell reaches
        /// in it.
        unit: f32,
        half: f32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its folds count from the authored size.
        grow: f32,
        /// How much each fold shrinks, the corner it scales toward, the
        /// block standing at every fold, and the inverting sphere's radius
        /// and the least radius it inverts.
        scale: f32,
        offset: Vec3,
        block: Vec3,
        sphere: f32,
        least: f32,
        /// The turn between folds, as three columns.
        twist: [Vec3; 3],
        /// The mirrors: 0 the cube's, 1 the icosahedron's, 2 the
        /// tetrahedron's.
        mirrors: u32,
        /// How thick its plates and bars stand, metres: 10. The inversion
        /// shrinks them to almost nothing, so this is their thickness: to
        /// ride along and hook, and never under the coarsest chunk's cell
        /// (8 m) (`thickened`).
        thick: f32,
        glows: bool,
        /// The mirrored cells.
        cells: GpuFrame,
    }
}

/// Each kit's folds as authored -- mirrors, scale, corner, block -- and a
/// rolled visit's: any kit's mirrors, the scale, the sphere and the turn
/// moved about them.
fn inverted(visit: &Visit, origin: DVec3) -> GpuParams {
    const PHI: f32 = std::f32::consts::GOLDEN_RATIO;
    let kit = visit.choose(0x1E7E_0001, visit.sub.index(), 3);
    let (mirrors, scale, offset, block) = match kit {
        1 => (1, 2.1, Vec3::new(PHI, 1.0, 0.0), Vec3::new(0.9, 0.12, 0.9)),
        2 => (2, 1.85, Vec3::ONE, Vec3::new(0.14, 1.0, 0.14)),
        _ => (0, 2.0, Vec3::ONE, Vec3::new(1.0, 1.0, 0.08)),
    };
    let axis = Vec3::new(
        visit.roll(0x1E7E_0002) - 0.5,
        visit.roll(0x1E7E_0003) - 0.5,
        visit.roll(0x1E7E_0004) - 0.5,
    )
    .normalize_or(Vec3::Y);
    let twist = glam::Mat3::from_axis_angle(axis, 0.06 + 0.25 * visit.roll(0x1E7E_0005));
    let unit = 380.0 * f64::from(visit.layout());
    let half = offset.length() * 0.6;
    InvertedBlock {
        unit: crate::num::narrow(unit),
        half,
        grow: visit.grow,
        scale: scale + visit.vary(0x1E7E_0006, 0.0, -0.15, 0.15),
        offset,
        block,
        sphere: visit.vary(0x1E7E_0007, 1.0, 0.8, 1.25),
        least: visit.vary(0x1E7E_0008, 0.35, 0.25, 0.5),
        twist: [twist.x_axis, twist.y_axis, twist.z_axis],
        mirrors,
        thick: 10.0,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, unit * f64::from(half) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Inverted,
        name: "Inverted Kaleidoscope",
        description: "A kaleidoscope folded through a sphere: crystal grown into coral.",
        lighting: BiomeLighting {
            // A warm low light through a violet haze.
            sun_direction: [0.5, -0.55, 0.67],
            sun_color: [1.0, 0.85, 0.7],
            sun_illuminance: 16000.0,
            fill_color: [0.6, 0.5, 0.95],
            fill_illuminance: 9000.0,
            ambient_color: [0.12, 0.1, 0.15],
            ambient_brightness: 55.0,
            fog_color: [0.55, 0.45, 0.65, 0.55],
            fog_end: 8000.0,
            sky_zenith: [0.25, 0.2, 0.5],
            sky_horizon: [0.9, 0.7, 0.8],
            exposure_ev100: 10.2,
        },
    },
    archetype: Archetype::Inverted,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        // Coral: pink and cream, its depths red.
        &[
            (0.0, [0.45, 0.08, 0.12]),
            (0.5, [0.95, 0.55, 0.55]),
            (1.0, [1.0, 0.92, 0.82]),
        ],
        // Nacre: shell white, its folds green and blue.
        &[
            (0.0, [0.2, 0.35, 0.45]),
            (0.5, [0.7, 0.85, 0.85]),
            (1.0, [0.98, 0.96, 0.92]),
        ],
        // Ember: black shell, its innermost curls alight.
        &[
            (0.0, [0.02, 0.02, 0.03]),
            (0.75, [0.25, 0.08, 0.05]),
            (1.0, [1.0, 0.55, 0.1]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: inverted,
            block: InvertedBlock::wgsl,
            wgsl: include_str!("inverted.wgsl"),
            entry: "inverted_field",
        },
        family: [
            MaterialFamily::Organic,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.14, 0.1, 0.32]),
        saturation: sub.pick([1.1, 0.95, 1.15]),
        ..WorldGrade::DEFAULT
    }
}
