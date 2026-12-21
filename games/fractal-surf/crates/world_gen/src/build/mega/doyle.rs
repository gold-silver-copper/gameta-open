//! Doyle Spirals: Coxeter's loxodromic sequence of tangent spheres -- each
//! sphere kissing the four before it and the four after, every five
//! consecutive a Descartes configuration -- a spiral similarity's orbit of
//! one sphere, winding inward forever to the similarity's fixed point
//! (Coxeter, "Loxodromic sequences of tangent spheres", Aequationes Math.
//! 1, 1968; Chen, "Apollonian ball packings and stacked polytopes",
//! arXiv 1306.2515).

use super::def::prelude::*;

/// Coxeter's sequence in three dimensions, the outermost sphere of radius
/// one: each sphere `RATIO` times the last, carried to the next by turning
/// `TURN` radians about the axis and reflecting in the plane across it (the
/// loxodromic map is orientation-reversing), its centre `SPREAD` from the
/// axis and `LIFT` off that plane. `RATIO` is the root of the Descartes
/// relation `(sum x^i)^2 = 3 sum x^2i` over five consecutive curvatures
/// `x^i`; the rest solve "each kisses the next four" (refined by Newton's
/// method; `LIFT^2 = 3 / 7`).
const RATIO: f32 = 1.883_203_5;
const TURN: f32 = 1.779_413;
const SPREAD: f32 = 0.944_354_7;
const LIFT: f32 = 0.654_653_7;

gpu_block! {
    /// What Doyle Spirals' field reads of a visit (`doyle.wgsl`): on a
    /// body-centred lattice, each point turned its own way, a horn of
    /// Coxeter's loxodromic sequence of spheres -- the outermost `unit`
    /// across, each next `1 / ratio` of the last, turned and reflected,
    /// kissing the four before and after it -- spiralling in to the
    /// lattice point, down to the cell, the rest a solid core.
    ///
    /// - **Pearl**: solid spheres, five colours round each Descartes five.
    /// - **Bubble**: shells, each open on its side away from the axis: a
    ///   tunnel of bubbles to fly down.
    /// - **Lantern**: solid, the innermost alight.
    struct DoyleBlock as "doyle" {
        /// The outermost sphere's radius, metres.
        unit: f32,
        /// The sequence (`RATIO`, `TURN`, `SPREAD`, `LIFT`), the turn
        /// signed by the visit's hand; how far a sphere reaches from the
        /// fixed point, outermost and innermost, in its own radii.
        ratio: f32,
        turn: f32,
        spread: f32,
        lift: f32,
        outer: f32,
        inner: f32,
        /// A shell's wall, in its radii (0: solid), and how far its
        /// opening's rim stands from its centre.
        wall: f32,
        opening: f32,
        glows: bool,
        salt: u32,
        /// The lattice's two grids.
        grid: [GpuFrame; 2],
    }
}

/// Each kit's spheres, and a rolled visit's: any kit's walls, either hand,
/// the horn's size and the lattice's spacing about them.
fn doyle(visit: &Visit, origin: DVec3) -> GpuParams {
    let kit = visit.choose(0xD071_0001, visit.sub.index(), 3);
    let (wall, opening) = match kit {
        1 => (
            visit.vary(0xD071_0002, 0.08, 0.05, 0.12),
            visit.vary(0xD071_0003, 0.35, 0.1, 0.55),
        ),
        _ => (0.0, 0.0),
    };
    let hand = if visit.choose(0xD071_0004, 0, 2) == 0 {
        1.0
    } else {
        -1.0
    };
    let centre = (SPREAD * SPREAD + LIFT * LIFT).sqrt();
    let outer = centre + 1.0;
    let period = 700.0 * visit.layout() * visit.vary(0xD071_0005, 1.0, 0.8, 1.25);
    // The horn fills its point's share of the lattice, short of the
    // neighbours.
    let reach = period * visit.vary(0xD071_0006, 0.42, 0.34, 0.45);
    DoyleBlock {
        unit: reach / outer,
        ratio: RATIO,
        turn: TURN * hand,
        spread: SPREAD,
        lift: LIFT,
        outer,
        inner: centre - 1.0,
        wall,
        opening,
        glows: visit.sub == SubStyle::Third,
        salt: crate::num::low32(visit.seed) ^ 0xD071,
        grid: GpuFrame::bcc(origin, f64::from(period)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::DoyleSpirals,
        name: "Doyle Spirals",
        description: "Horns of kissing bubbles, each sphere touching the four before and after, spiralling in forever.",
        lighting: BiomeLighting {
            // A clear blue light, warm from below.
            sun_direction: [0.35, -0.75, 0.56],
            sun_color: [0.95, 0.97, 1.0],
            sun_illuminance: 24000.0,
            fill_color: [1.0, 0.75, 0.55],
            fill_illuminance: 9000.0,
            ambient_color: [0.11, 0.12, 0.16],
            ambient_brightness: 60.0,
            fog_color: [0.6, 0.68, 0.85, 0.5],
            fog_end: 8500.0,
            sky_zenith: [0.12, 0.22, 0.45],
            sky_horizon: [0.75, 0.82, 0.95],
            exposure_ev100: 10.8,
        },
    },
    archetype: Archetype::DoyleSpirals,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Spheres],
    palettes: [
        // Pearl: five hues round the wheel, teal to coral.
        &[
            (0.0, [0.15, 0.55, 0.6]),
            (0.25, [0.35, 0.4, 0.85]),
            (0.5, [0.85, 0.85, 0.9]),
            (0.75, [0.95, 0.55, 0.45]),
            (1.0, [0.95, 0.8, 0.35]),
        ],
        // Bubble: soap film, blue and amber.
        &[
            (0.0, [0.3, 0.5, 0.85]),
            (0.5, [0.8, 0.85, 0.9]),
            (1.0, [0.95, 0.7, 0.35]),
        ],
        // Lantern: dark blue glass, the core gold.
        &[
            (0.0, [0.02, 0.04, 0.1]),
            (0.6, [0.1, 0.18, 0.4]),
            (1.0, [1.0, 0.8, 0.4]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: doyle,
            block: DoyleBlock::wgsl,
            wgsl: include_str!("doyle.wgsl"),
            entry: "doyle_field",
        },
        family: [
            MaterialFamily::Crystal,
            MaterialFamily::Crystal,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.1, 0.14, 0.36]),
        saturation: sub.pick([1.15, 0.95, 1.1]),
        ..WorldGrade::DEFAULT
    }
}
