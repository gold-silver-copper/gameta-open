//! Dam: the face of a dam a kilometre tall, its spillways roaring.

use super::def::prelude::*;
use glam::Vec3;
use crate::num::Portable;

/// The dams' grid, metres, before the visit's layout scale
/// (`Visit::layout`): a stretch of one dam face along `x`, and the gorge
/// from one face to the next along `z`. A tier is as tall as the batter
/// takes to lean back a whole gorge.
const STRETCH: f32 = 240.0;
const GORGE: f32 = 340.0;

gpu_block! {
    /// What Dam's field reads of a visit (`dam.wgsl`): dam faces filling all
    /// of space, rank behind rank across `z` and running on through every
    /// height, the gorges between them the canyons the ride falls down.
    /// Each face is battered back like a gravity dam's downstream face, at
    /// a surf ramp's angle, and a tier is as tall as the batter takes to
    /// lean back one gorge, so the face runs on unbroken from tier to tier
    /// -- spillways pouring white water down it in broad channels,
    /// galleries lit along it at every tier, buttresses under it.
    ///
    /// Three kits:
    /// - **Gravity**: one massive face, few deep buttresses;
    /// - **Buttress**: a thinner face carried on a close rank of deep ribs;
    /// - **Arch**: the face in a long curve, bowing back and forth along
    ///   `x`.
    ///
    /// A rolled visit takes any of the three, its gorges narrower, its
    /// batter steeper or shallower, its faces thicker or thinner, its ribs
    /// closer or further apart and deeper or shallower, its arches bowed
    /// less, more or fewer of its spillways running. (Its gorges never
    /// wider, nor its arches more bowed: a wider stretch outreaches the
    /// world's give, a deeper bow its slope.)
    struct DamsBlock as "dam" {
        /// How far a face leans back in `z` for each metre up (the batter),
        /// how thick the faces are, how many ribs to a stretch, how deep
        /// they stand, how far an arch bows and the share of spillways
        /// running.
        batter: f32,
        heft: f32,
        ribs: f32,
        deep: f32,
        bowed: f32,
        spills: f32,
        salt: u32,
        /// The kit (its index).
        kit: u32,
        /// A stretch's cell as authored, metres, at the visit's scale alone:
        /// the faces' thickness, the buttresses' width and the spillways'
        /// channels are sized to it, so they keep their size when the
        /// gorges grow (`Interior::grow`).
        stretch: Vec3,
        /// The stretches.
        stretches: GpuFrame,
    }
}

fn dams(visit: &Visit, origin: DVec3) -> GpuParams {
    let gorge = GORGE * visit.vary(0x0DA3_0001, 1.0, 0.75, 1.0);
    // The faces' angle off level, degrees: a surf ramp's, with room for
    // the ribs and channels that turn it a little either way (46–65°).
    let angle = visit.vary(0x0DA3_0008, 55.0, 52.0, 58.0).to_radians();
    let tier = gorge * angle.ptan();
    DamsBlock {
        batter: gorge / tier,
        heft: visit.vary(0x0DA3_0003, 1.0, 0.7, 1.35),
        ribs: crate::num::count(visit.choose(0x0DA3_0004, 1, 4) + 3),
        deep: visit.vary(0x0DA3_0005, 1.0, 0.7, 1.3),
        bowed: visit.vary(0x0DA3_0006, 0.25, 0.12, 0.25),
        spills: visit.vary(0x0DA3_0007, 0.7, 0.3, 0.9),
        salt: crate::num::low32(visit.seed) ^ 0xDA3,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0x0DA3_0002, visit.sub.index(), 3)).index(),
        ),
        stretch: Vec3::new(STRETCH, tier, gorge) * visit.scale,
        stretches: GpuFrame::new(
            origin,
            (Vec3::new(STRETCH, tier, gorge) * visit.layout()).as_dvec3(),
        ),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Dam,
        name: "Dam",
        description: "The face of a dam a kilometre tall, its spillways roaring.",
        lighting: BiomeLighting {
            // An overcast morning full of spray: flat cool light, the
            // concrete pale, the air thick white below.
            sun_direction: [0.42, -0.6, -0.68],
            sun_color: [0.86, 0.9, 0.94],
            sun_illuminance: 14_000.0,
            fill_color: [0.56, 0.62, 0.68],
            fill_illuminance: 9_000.0,
            ambient_color: [0.12, 0.13, 0.14],
            ambient_brightness: 50.0,
            fog_color: [0.66, 0.7, 0.74, 0.6],
            fog_end: 9_000.0,
            sky_zenith: [0.32, 0.36, 0.42],
            sky_horizon: [0.8, 0.83, 0.86],
            exposure_ev100: 10.4,
        },
    },
    archetype: Archetype::Dam,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.26, 0.27, 0.28]),
            (0.6, [0.66, 0.68, 0.7]),
            (1.0, [0.86, 0.6, 0.4]),
        ],
        &[
            (0.0, [0.08, 0.09, 0.1]),
            (0.6, [0.3, 0.33, 0.36]),
            (1.0, [0.82, 0.86, 0.9]),
        ],
        &[
            (0.0, [0.32, 0.2, 0.12]),
            (0.6, [0.72, 0.54, 0.38]),
            (1.0, [0.95, 0.88, 0.76]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[
                MaterialFamily::Rock,
                MaterialFamily::Built,
                MaterialFamily::Wet,
            ],
            sub: None,
            kind: SurfaceDetail::Concrete,
            scale: 1.5,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: dams,
            block: DamsBlock::wgsl,
            wgsl: include_str!("dam.wgsl"),
            entry: "dam_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.1,
        temperature: -0.05,
        saturation: 0.92,
        ..WorldGrade::DEFAULT
    }
}
