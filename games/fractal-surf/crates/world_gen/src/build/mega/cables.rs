//! Cables: ropes the size of hills laid crosswise, layer on layer, each
//! twisted of strands twisted of strands.

use super::def::prelude::*;
use glam::{Vec2, Vec3};
use crate::num::Portable;

/// The ropes' grid, metres, before the visit's layout scale
/// (`Visit::layout`): how far apart the ropes of a layer lie, and how far
/// apart the layers.
const SPACING: f32 = 760.0;
const LAYER: f32 = 680.0;

gpu_block! {
    /// What Cables' field reads of a visit (`cables.wgsl`): ropes hundreds
    /// of metres thick filling all of space, laid in layers -- each layer's
    /// ropes side by side along one axis, the next layer's across them, a
    /// crib of rope without end -- every rope twisted of strands, every
    /// strand twisted of strands the other way, down to wires a few metres
    /// thick. The ride falls between them, layer through layer, along the
    /// grooves of their lay; a rope here and there is missing.
    struct RopesBlock as "cables" {
        /// How long one turn of the lay is, in the bundle's radii.
        pitch: f32,
        /// Where a bundle's strands lie (their centres' distance from its
        /// axis) and how thick they are, in its radii: touching round the
        /// axis, and for six or more a core of the same size touching them
        /// all.
        at: f32,
        thick: f32,
        /// The origin's x and z, each as an `f32` and the rest.
        x: Vec2,
        z: Vec2,
        /// How many strands lie round each (with a core among six or more).
        strands: u32,
        /// How much larger than authored its layout is built
        /// (`Visit::grow`): its generations of strands count from the
        /// authored size.
        grow: f32,
        salt: u32,
        glows: bool,
        /// The ropes' grid: a layer high, a rope apart on both axes of the
        /// ground.
        grid: GpuFrame,
    }
}

fn ropes(visit: &Visit, origin: DVec3) -> GpuParams {
    let roll = |salt: u64| visit.roll(0xCAB1_0000 | salt);
    // - **Hemp**: three strands of three, a long lay.
    // - **Steel**: six strands round a core, tight.
    // - **Fibre**: three strands, the cores alight.
    let (strands, pitch) = visit.sub.pick([(3, 14.0), (6, 11.0), (3, 12.0)]);
    let strands = if roll(1) < 0.25 { 9 - strands } else { strands };
    let s = (std::f32::consts::PI / crate::num::count32(strands)).psin();
    let at = 1.0 / (1.0 + s);
    let split = |v: f64| {
        let whole = crate::num::narrow(v);
        Vec2::new(whole, crate::num::narrow(v - f64::from(whole)))
    };
    let size = (Vec3::new(SPACING, LAYER, SPACING) * visit.layout()).as_dvec3();
    RopesBlock {
        pitch: pitch * (0.8 + 0.4 * roll(2)),
        at,
        thick: at * s,
        x: split(origin.x),
        z: split(origin.z),
        strands,
        grow: visit.grow,
        salt: crate::num::low32(visit.seed) ^ 0xCAB1,
        glows: visit.sub == SubStyle::Third,
        grid: GpuFrame::new(origin, DVec3::new(size.x, size.y, size.x)),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Cables,
        name: "Cables",
        description: "Ropes the size of hills laid crosswise, layer on layer, twisted of strands twisted of strands.",
        lighting: BiomeLighting {
            // A warm sun low along the lay, every groove in shadow.
            sun_direction: [0.5, -0.4, -0.77],
            sun_color: [1.0, 0.88, 0.7],
            sun_illuminance: 28_000.0,
            fill_color: [0.5, 0.58, 0.72],
            fill_illuminance: 9_000.0,
            ambient_color: [0.11, 0.1, 0.09],
            ambient_brightness: 55.0,
            fog_color: [0.72, 0.66, 0.58, 0.45],
            fog_end: 9_000.0,
            sky_zenith: [0.28, 0.38, 0.55],
            sky_horizon: [0.85, 0.75, 0.6],
            exposure_ev100: 10.5,
        },
    },
    archetype: Archetype::Cables,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Kali],
    palettes: [
        // Hemp: straw, tan and tarred brown.
        &[
            (0.0, [0.22, 0.14, 0.07]),
            (0.4, [0.55, 0.4, 0.22]),
            (0.75, [0.78, 0.66, 0.42]),
            (1.0, [0.9, 0.82, 0.6]),
        ],
        // Steel: galvanised grey, a blue sheen, rust in the core.
        &[
            (0.0, [0.3, 0.18, 0.12]),
            (0.35, [0.35, 0.37, 0.4]),
            (0.7, [0.62, 0.66, 0.7]),
            (1.0, [0.82, 0.86, 0.92]),
        ],
        // Fibre: black sheathing, the cores cyan and white.
        &[
            (0.0, [0.03, 0.03, 0.05]),
            (0.45, [0.1, 0.1, 0.14]),
            (0.8, [0.1, 0.7, 0.85]),
            (1.0, [0.85, 1.0, 1.0]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: ropes,
            block: RopesBlock::wgsl,
            wgsl: include_str!("cables.wgsl"),
            entry: "cables_field",
        },
        family: [
            MaterialFamily::Organic,
            MaterialFamily::Built,
            MaterialFamily::Built,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.06, 0.08, 0.3]),
        saturation: sub.pick([1.05, 0.85, 1.1]),
        temperature: sub.pick([0.12, -0.08, -0.04]),
        contrast: 1.08,
        ..WorldGrade::DEFAULT
    }
}
