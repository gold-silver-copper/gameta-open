//! Print Gallery: Escher's *Prentententoonstelling* as de Smit and Lenstra
//! read it -- a picture that contains itself, the Droste effect turned by a
//! spiral similarity -- in three dimensions: a room that holds a smaller
//! copy of itself, turned, which holds another, forever (de Smit and
//! Lenstra, "The Mathematical Structure of Escher's Print Gallery", Notices
//! AMS 50(4), 2003).

use super::def::prelude::*;
use glam::Vec3;

/// The turn between Escher's copies, radians: de Smit and Lenstra's
/// `gamma = 256^(2 pi i / (2 pi i + log 256))` has argument
/// `2 pi (log 256)^2 / ((log 256)^2 + 4 pi^2)`, about 157.6 degrees. (Its
/// modulus, 22.58, would leave the next room too small to see; the visit's
/// ratio is its own.)
const ESCHER_TURN: f32 = 2.751;

gpu_block! {
    /// What Print Gallery's field reads of a visit (`gallery.wgsl`): a grid
    /// of galleries, each a cubic room `2 unit` across sharing its walls
    /// with its neighbours, a window through every wall; and in each, a
    /// copy of the room `1 / ratio` the size, turned `angle` about `axis`,
    /// and in that another, turned again -- the spiral similarity's orbit
    /// of one room, down to the cell, the innermost a solid block.
    ///
    /// - **Square**: square windows on every face.
    /// - **Round**: round windows.
    /// - **Storey**: windows in the walls only, floors and ceilings whole;
    ///   the innermost rooms lit.
    struct GalleryBlock as "gallery" {
        /// Half a gallery, metres: the outermost room's half-size, at the
        /// visit's layout scale (`Visit::layout`). Every room is a copy of
        /// it, walls and all, so a grown gallery holds more rooms down to
        /// the cell, the least as small as before.
        unit: f32,
        /// How much smaller each room is than the one holding it, and the
        /// turn from one to the next.
        ratio: f32,
        axis: Vec3,
        angle: f32,
        /// The walls' thickness and the windows' half-width, in a room's
        /// half-size.
        wall: f32,
        window: f32,
        /// The windows: 0 square, 1 round, 2 square in the walls only.
        windows: u32,
        glows: bool,
        /// The galleries' cells.
        cells: GpuFrame,
    }
}

/// Each kit's windows, and a rolled visit's: any kit's, the ratio, turn,
/// walls and windows moved within the range where a room turned any way
/// fits inside the one holding it (`ratio > sqrt 3 / (1 - wall)`).
fn gallery(visit: &Visit, origin: DVec3) -> GpuParams {
    let windows = visit.choose(0x6A11_0001, visit.sub.index(), 3);
    let axis = Vec3::new(
        visit.roll(0x6A11_0002) - 0.5,
        visit.roll(0x6A11_0003) * 0.5 + 1.0,
        visit.roll(0x6A11_0004) - 0.5,
    )
    .normalize_or(Vec3::Y);
    let unit = 380.0 * visit.layout() * visit.vary(0x6A11_0005, 1.0, 0.8, 1.25);
    GalleryBlock {
        unit,
        ratio: visit.vary(0x6A11_0006, 2.9, 2.4, 3.4),
        axis,
        angle: visit.vary(0x6A11_0007, ESCHER_TURN, 0.3, ESCHER_TURN),
        wall: visit.vary(0x6A11_0008, 0.07, 0.05, 0.1),
        window: visit.vary(0x6A11_0009, 0.55, 0.4, 0.7),
        windows: crate::num::index32(windows),
        glows: visit.sub == SubStyle::Third,
        cells: GpuFrame::cubes(origin, f64::from(unit) * 2.0),
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::PrintGallery,
        name: "Print Gallery",
        description: "A room that holds itself, turned, and that room itself again: Escher's Droste, forever inward.",
        lighting: BiomeLighting {
            // A low warm afternoon through tall windows.
            sun_direction: [0.6, -0.45, 0.66],
            sun_color: [1.0, 0.88, 0.72],
            sun_illuminance: 22000.0,
            fill_color: [0.6, 0.7, 0.9],
            fill_illuminance: 9000.0,
            ambient_color: [0.14, 0.12, 0.11],
            ambient_brightness: 65.0,
            fog_color: [0.8, 0.72, 0.62, 0.45],
            fog_end: 9000.0,
            sky_zenith: [0.3, 0.38, 0.55],
            sky_horizon: [0.92, 0.84, 0.72],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::PrintGallery,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Box],
    palettes: [
        // Square: sandstone and slate, Escher's grey-blue in the depths.
        &[
            (0.0, [0.3, 0.38, 0.48]),
            (0.5, [0.78, 0.7, 0.58]),
            (1.0, [0.95, 0.9, 0.8]),
        ],
        // Round: terracotta, its smallest rooms sea-green.
        &[
            (0.0, [0.25, 0.55, 0.5]),
            (0.5, [0.8, 0.45, 0.3]),
            (1.0, [0.95, 0.75, 0.55]),
        ],
        // Storey: dark oak, the innermost rooms lamp-lit.
        &[
            (0.0, [0.12, 0.08, 0.06]),
            (0.6, [0.4, 0.26, 0.16]),
            (1.0, [1.0, 0.78, 0.45]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: gallery,
            block: GalleryBlock::wgsl,
            wgsl: include_str!("gallery.wgsl"),
            entry: "gallery_field",
        },
        family: [
            MaterialFamily::Rock,
            MaterialFamily::Rock,
            MaterialFamily::Edge,
        ],
        grow: 1.0,
    },
};

fn grade(sub: SubStyle) -> WorldGrade {
    WorldGrade {
        bloom: sub.pick([0.08, 0.1, 0.3]),
        saturation: sub.pick([0.9, 1.05, 1.1]),
        ..WorldGrade::DEFAULT
    }
}
