//! Impossible Architecture: stairs that climb back to where they began,
//! arches that join themselves.

use super::def::prelude::*;
use glam::Vec3;

/// The dream's grid: one piece of building and the void about it, metres,
/// before the visit's layout scale (`Visit::layout`).
const ROOM: Vec3 = Vec3::new(240.0, 240.0, 240.0);

gpu_block! {
    /// What Impossible Architecture's field reads of a visit
    /// (`impossible.wgsl`): pale stone building filling a pale void, put
    /// together the way a dream puts it together, a piece to each cell of a
    /// grid on every side -- the ride falls through it all with nothing
    /// underneath.
    ///
    /// Three kits:
    /// - **Stairs**: flights climbing round a square, every landing a
    ///   quarter higher, the last arriving under the first, and so on up
    ///   forever;
    /// - **Arches**: rings of stone standing on edge in the void, in rows;
    /// - **Towers**: towers that turn a corner and go on sideways, then up
    ///   again into the tower of the cell above.
    ///
    /// A rolled visit takes any of the three in rooms larger or smaller,
    /// more or fewer of them empty, its flights of more or fewer steps, its
    /// arches wider or narrower, its towers stouter or slighter.
    struct DreamBlock as "impossible" {
        /// The share of rooms empty; how wide an arch is, to its room; how
        /// stout a tower is, to its room.
        empty: f32,
        arch: f32,
        stout: f32,
        salt: u32,
        /// The kit (its index), and how many steps a flight has: more the
        /// larger the rooms are built (`Interior::grow`), so a step keeps
        /// its authored tread.
        kit: u32,
        steps: u32,
        /// A room as authored, metres, at the visit's scale alone: the
        /// flights' width and steps' depth and the towers' thickness are
        /// sized to it, so they keep their size when the rooms grow.
        room: Vec3,
        /// The rooms.
        rooms: GpuFrame,
    }
}

fn dream(visit: &Visit, origin: DVec3) -> GpuParams {
    let vary = visit.vary(0x1A90_0001, 1.0, 0.85, 1.3);
    let size = ROOM * visit.layout() * vary;
    let steps = crate::num::count(visit.choose(0x1A90_0004, 2, 7) + 6) * visit.grow;
    DreamBlock {
        empty: visit.vary(0x1A90_0003, 0.12, 0.0, 0.3),
        arch: visit.vary(0x1A90_0005, 0.55, 0.4, 0.62),
        stout: visit.vary(0x1A90_0006, 0.16, 0.1, 0.22),
        salt: crate::num::low32(visit.seed) ^ 0x1A90,
        kit: crate::num::index32(
            SubStyle::at(visit.choose(0x1A90_0002, visit.sub.index(), 3)).index(),
        ),
        steps: crate::num::index32(crate::num::round_usize(steps)),
        room: ROOM * visit.scale * vary,
        rooms: GpuFrame::new(origin, size.as_dvec3()),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Impossible,
        name: "Impossible Architecture",
        description: "Stairs that climb back to where they began, arches that join themselves.",
        lighting: BiomeLighting {
            // Soft pale daylight with no source to speak of: long soft shadows, pastel stone, a dream lit evenly.
            sun_direction: [0.4, -0.5, 0.77],
            sun_color: [1.0, 0.96, 0.9],
            sun_illuminance: 22_000.0,
            fill_color: [0.85, 0.8, 0.9],
            fill_illuminance: 9_000.0,
            ambient_color: [0.18, 0.16, 0.18],
            ambient_brightness: 70.0,
            fog_color: [0.92, 0.86, 0.84, 0.4],
            fog_end: 9_000.0,
            sky_zenith: [0.55, 0.65, 0.85],
            sky_horizon: [0.98, 0.9, 0.86],
            exposure_ev100: 10.0,
        },
    },
    archetype: Archetype::Impossible,
    far_plane: 16_000.0,
    bodies: &[crate::build::Body::Tetra],
    palettes: [
        &[
            (0.0, [0.55, 0.5, 0.52]),
            (0.5, [0.92, 0.84, 0.78]),
            (1.0, [0.98, 0.62, 0.5]),
        ],
        &[
            (0.0, [0.4, 0.48, 0.55]),
            (0.5, [0.8, 0.86, 0.9]),
            (1.0, [0.98, 0.8, 0.55]),
        ],
        &[
            (0.0, [0.5, 0.45, 0.6]),
            (0.5, [0.85, 0.8, 0.92]),
            (1.0, [0.6, 0.85, 0.8]),
        ],
    ],
    grade,
    look: WorldLook {
        detail: &[DetailRule {
            families: &[MaterialFamily::Built],
            sub: None,
            kind: SurfaceDetail::Masonry,
            scale: 1.2,
        }],
    },
    interior: Interior {
        gpu: GpuField {
            params: dream,
            block: DreamBlock::wgsl,
            wgsl: include_str!("impossible.wgsl"),
            entry: "impossible_field",
        },
        family: [MaterialFamily::Built; 3],
        grow: 1.0,
    },
};

fn grade(_sub: SubStyle) -> WorldGrade {
    WorldGrade {
        saturation: 0.9,
        temperature: 0.02,
        ..WorldGrade::DEFAULT
    }
}
