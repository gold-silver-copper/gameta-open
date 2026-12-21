//! Giant Things: doors, chairs and clocks the size of mountains, standing
//! in fog.

use super::def::prelude::*;
use glam::Vec3;

/// The giant room's grid: one thing and the floor under it, metres, before
/// the visit's layout scale (`Visit::layout`).
const THING: Vec3 = Vec3::new(520.0, 560.0, 520.0);

gpu_block! {
    /// What Giant Things' field reads of a visit (`giant_things.wgsl`):
    /// rooms the size of a country stacked through all of space, a floor of
    /// boards to each -- a board or two missing, the way down -- and on
    /// every floor ordinary things a few hundred metres tall, one to each
    /// cell of a grid, each turned its own way. The ride falls past them and
    /// through the gaps in the floors.
    ///
    /// Three kits:
    /// - **Doors**: doorframes standing alone, the doors ajar;
    /// - **Furniture**: chairs and tables, some on their sides;
    /// - **Clocks**: clock faces on their stands, their hands at all hours,
    ///   their faces lit.
    ///
    /// A rolled visit takes any of the three in rooms larger or smaller, its
    /// floors more or less broken, of broader or narrower boards; its doors
    /// further ajar, more of its chairs and tables over, its clocks bigger.
    struct ThingsBlock as "giant_things" {
        /// The share of floors' blocks left open, how many boards to a
        /// floor (more the larger the rooms are built, `Interior::grow`, so
        /// a board keeps its authored breadth), how far the doors stand
        /// ajar, the share of furniture over, and how much of its stand a
        /// clock's face spans.
        holes: f32,
        boards: f32,
        ajar: f32,
        over: f32,
        face: f32,
        salt: u32,
        /// The kit (its index).
        kit: u32,
        /// A room as authored, metres, at the visit's scale alone: the
        /// things' posts, legs, stands, faces' thickness and hands are sized
        /// to it, so they keep their size when the rooms and the things in
        /// them grow.
        room: Vec3,
        /// The rooms.
        rooms: GpuFrame,
    }
}

fn things(visit: &Visit, origin: DVec3) -> GpuParams {
    let vary = visit.vary(0x6143_0001, 1.0, 0.85, 1.2);
    let size = THING * visit.layout() * vary;
    ThingsBlock {
        holes: visit.vary(0x6143_0003, 0.33, 0.15, 0.5),
        boards: crate::num::count(visit.choose(0x6143_0004, 3, 8) + 5) * visit.grow,
        ajar: visit.vary(0x6143_0005, 0.3, 0.1, 0.6),
        over: visit.vary(0x6143_0006, 0.25, 0.05, 0.5),
        face: visit.vary(0x6143_0007, 0.75, 0.6, 0.8),
        salt: crate::num::low32(visit.seed) ^ 0x6143,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0x6143_0002, visit.sub.index(), 3)).index(),
        ),
        room: THING * visit.scale * vary,
        rooms: GpuFrame::new(origin, size.as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::GiantThings,
        name: "Giant Things",
        description: "Doors, chairs and clocks the size of mountains, standing in fog.",
        lighting: BiomeLighting {
            // Lamplight at dusk in a room with no walls: warm and dim, the far furniture lost in fog.
            sun_direction: [-0.5, -0.4, 0.77],
            sun_color: [1.0, 0.78, 0.5],
            sun_illuminance: 12_000.0,
            fill_color: [0.5, 0.45, 0.6],
            fill_illuminance: 5_000.0,
            ambient_color: [0.1, 0.08, 0.06],
            ambient_brightness: 40.0,
            fog_color: [0.62, 0.52, 0.45, 0.6],
            fog_end: 5_500.0,
            sky_zenith: [0.3, 0.25, 0.28],
            sky_horizon: [0.85, 0.68, 0.5],
            exposure_ev100: 8.8,
        },
    },
    archetype: Archetype::GiantThings,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        &[
            (0.0, [0.12, 0.07, 0.04]),
            (0.5, [0.45, 0.3, 0.18]),
            (1.0, [0.95, 0.88, 0.72]),
        ],
        &[
            (0.0, [0.08, 0.06, 0.05]),
            (0.5, [0.3, 0.32, 0.28]),
            (1.0, [0.85, 0.7, 0.35]),
        ],
        &[
            (0.0, [0.1, 0.05, 0.05]),
            (0.5, [0.5, 0.2, 0.16]),
            (1.0, [0.95, 0.9, 0.85]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: things,
            block: ThingsBlock::wgsl,
            wgsl: include_str!("giant_things.wgsl"),
            entry: "giant_things_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: 0.1,
        saturation: 0.95,
        temperature: 0.06,
        ..WorldGrade::DEFAULT
    }
}
