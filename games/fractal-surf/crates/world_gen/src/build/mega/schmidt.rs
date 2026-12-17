//! Schmidt Domes: the Schmidt arrangement of a Bianchi group -- every
//! image of the real line under `PSL2(O_K)` of an imaginary quadratic
//! field, an intricate packing of circles that draws the field's
//! arithmetic -- raised into hyperbolic space as the planes over it: a dome
//! over every circle, a wall over every line, domes nested in domes down to
//! the floor (Stange, "Visualising the arithmetic of imaginary quadratic
//! fields", 2017).

use super::def::prelude::*;

gpu_block! {
    /// What Schmidt Domes' field reads of a visit (`schmidt.wgsl`): storeys
    /// stacked through space, each floor the complex plane with the
    /// Schmidt arrangement of its kit's field drawn on it, and over every
    /// circle a dome, over every line a wall: shells of one thickness in
    /// hyperbolic space, so thin where they meet the floor and fat at their
    /// crowns. Domes stand in domes stand in domes; the walls run on up to
    /// the floor above. The ride runs the corridors and drops through the
    /// domes' gaps into smaller and smaller ones.
    ///
    /// - **Gaussian** (`Q(i)`): marble domes in parallel halls.
    /// - **Root two** (`Q(sqrt -2)`): terracotta, a dome and its two
    ///   daughters in each bay.
    /// - **Eisenstein** (`Q(sqrt -3)`): dark halls on a triangular plan,
    ///   the deep domes alight.
    struct SchmidtBlock as "schmidt" {
        /// One unit of the complex plane, metres, at the visit's layout
        /// scale (`Visit::layout`): the shells are hyperbolic, the same in
        /// every dome, so a grown plane only resolves more of its nested
        /// domes.
        unit: f32,
        /// The field: 0 `Q(i)`, 1 `Q(sqrt -2)`, 2 `Q(sqrt -3)`.
        kind: u32,
        /// The shells' hyperbolic thickness, each side of their plane.
        shell: f32,
        /// The least height of the floor, units: its authored share as
        /// many times less as the plane grows (`Interior::grow`), so the
        /// slab keeps its thickness in metres.
        floor: f32,
        glows: bool,
        /// The plane's cells, a period of `O_K` each way, a storey high.
        cells: GpuFrame,
    }
}

/// Each field's period along the imaginary axis, its largest dome's radius
/// (`schmidt.wgsl`'s tables), and its shells' thickness to the Gaussian
/// field's: the most room a point has from the arrangement is 0.66
/// hyperbolic units in `Q(i)`, 1.15 in `Q(sqrt -2)` and 0.35 in
/// `Q(sqrt -3)`, so the shells keep to their share of it.
const FIELDS: [(f64, f32, f32); 3] = [
    (1.0, 0.5, 1.0),
    (std::f64::consts::SQRT_2, 0.353_553_4, 1.3),
    (1.732_050_8, 0.577_350_3, 0.6),
];

fn schmidt(visit: &Visit, origin: DVec3) -> GpuParams {
    let kind = visit.sub.pick([0u32, 1, 2]);
    let (period, dome, thickness) = visit.sub.pick(FIELDS);
    let unit = 520.0 * visit.layout() * visit.vary(0x5C3D_0001, 1.0, 0.8, 1.25);
    // The walls run on a little over the highest dome.
    let storey = dome * visit.vary(0x5C3D_0002, 1.35, 1.15, 1.6);
    let unit64 = f64::from(unit);
    SchmidtBlock {
        unit,
        kind,
        shell: thickness * visit.vary(0x5C3D_0003, 0.06, 0.035, 0.09),
        floor: visit.vary(0x5C3D_0004, 0.012, 0.006, 0.02) / visit.grow,
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::new(
            origin,
            DVec3::new(unit64, unit64 * f64::from(storey), unit64 * period),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Schmidt,
        name: "Schmidt Domes",
        description: "Domes in domes in domes over the circles a number field draws.",
        lighting: BiomeLighting {
            // A high sun down the halls, the domes' undersides in a cool fill.
            sun_direction: [0.3, -0.85, 0.42],
            sun_color: [1.0, 0.95, 0.88],
            sun_illuminance: 25000.0,
            fill_color: [0.65, 0.72, 0.95],
            fill_illuminance: 11000.0,
            ambient_color: [0.14, 0.13, 0.15],
            ambient_brightness: 60.0,
            fog_color: [0.78, 0.74, 0.72, 0.45],
            fog_end: 9500.0,
            sky_zenith: [0.32, 0.4, 0.66],
            sky_horizon: [0.92, 0.86, 0.8],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::Schmidt,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Gaussian: white marble, grey-blue veins in the deep domes.
        &[
            (0.0, [0.3, 0.33, 0.4]),
            (0.5, [0.82, 0.8, 0.78]),
            (1.0, [0.98, 0.96, 0.92]),
        ],
        // Root two: terracotta walls, pale glazed domes within.
        &[
            (0.0, [0.4, 0.17, 0.1]),
            (0.5, [0.78, 0.45, 0.28]),
            (1.0, [0.6, 0.82, 0.8]),
        ],
        // Eisenstein: dark stone, the deep domes lit violet.
        &[
            (0.0, [0.04, 0.04, 0.06]),
            (0.6, [0.16, 0.14, 0.2]),
            (1.0, [0.85, 0.45, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: schmidt,
            block: SchmidtBlock::wgsl,
            wgsl: include_str!("schmidt.wgsl"),
            entry: "schmidt_field",
        },
        family: [
            MaterialFamily::Built,
            MaterialFamily::Built,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.1, 0.34]),
        saturation: sub.pick([0.8, 1.05, 1.15]),
        contrast: sub.pick([1.08, 1.0, 1.05]),
        ..WorldGrade::DEFAULT
    }
}
