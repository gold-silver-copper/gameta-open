//! Quasicrystal: an icosahedral quasicrystal's density -- six waves along
//! the icosahedron's six axes, and six more the golden ratio finer -- whose
//! level set is a labyrinth with five-fold symmetry that never repeats
//! (after the cut-and-project picture: Kramer and Neri 1984, Socolar and
//! Steinhardt 1986).

use super::def::prelude::*;
use glam::Vec4;

gpu_block! {
    /// What Quasicrystal's field reads of a visit (`quasicrystal.wgsl`): the
    /// density of an icosahedral quasicrystal -- six standing waves along
    /// the icosahedron's six axes, and six the golden ratio finer -- cut at
    /// a level: walls with five-fold, three-fold and two-fold symmetry about
    /// every axis, close to repeating everywhere and repeating nowhere. The
    /// ride finds the same hall again and again, never quite.
    ///
    /// - **Alloy**: the labyrinth's walls, silver and bronze.
    /// - **Holmium**: the denser side, chambers in grey metal.
    /// - **Diffraction**: dark walls whose edges glow.
    struct QuasiBlock as "quasicrystal" {
        /// The waves' wavelength, metres, at the visit's layout scale
        /// (`Visit::layout`); the finer waves' weight.
        wavelength: f32,
        finer: f32,
        /// The level the density is cut at, and the walls' thickness (0:
        /// the denser side solid), its authored share as many times less
        /// as the waves grow (`Interior::grow`), so the walls keep their
        /// thickness in metres.
        level: f32,
        wall: f32,
        /// Each wave's phase at the block's origin, radians, worked out in
        /// `f64`: the coarse six, then the fine six.
        phases: [Vec4; 3],
        glows: bool,
    }
}

/// The icosahedron's six axes, one to each pair of opposite vertices.
fn axes() -> [DVec3; 6] {
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    [
        DVec3::new(0.0, 1.0, phi),
        DVec3::new(0.0, -1.0, phi),
        DVec3::new(1.0, phi, 0.0),
        DVec3::new(-1.0, phi, 0.0),
        DVec3::new(phi, 0.0, 1.0),
        DVec3::new(phi, 0.0, -1.0),
    ]
    .map(DVec3::normalize)
}

fn quasi(visit: &Visit, origin: DVec3) -> GpuParams {
    let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let wavelength = 340.0 * visit.layout() * visit.vary(0x9A51_0001, 1.0, 0.8, 1.3);
    let k = std::f64::consts::TAU / f64::from(wavelength);
    // Each wave's phase at the origin: its own roll, plus how far along it
    // the origin is.
    let mut phases = [0.0f32; 12];
    for (n, slot) in phases.iter_mut().enumerate() {
        let axis = axes().get(n % 6).copied().unwrap_or(DVec3::Y);
        let k = if n < 6 { k } else { k * phi };
        let own = f64::from(visit.roll(0x9A51_0100 + u64::from(crate::num::index32(n))))
            * std::f64::consts::TAU;
        *slot = crate::num::narrow((axis.dot(origin) * k + own).rem_euclid(std::f64::consts::TAU));
    }
    let [a, b, c, d, e, f, g, h, i, j, l, m] = phases;
    let (level, wall) = visit.sub.pick([(0.0, 0.5), (0.8, 0.0), (0.0, 0.35)]);
    QuasiBlock {
        wavelength,
        finer: visit.vary(0x9A51_0002, 0.35, 0.0, 0.55),
        level: visit.vary(0x9A51_0003, level, level - 0.4, level + 0.4),
        wall: if wall > 0.0 {
            visit.vary(0x9A51_0004, wall, 0.25, 0.7) / visit.grow
        } else {
            0.0
        },
        phases: [
            Vec4::new(a, b, c, d),
            Vec4::new(e, f, g, h),
            Vec4::new(i, j, l, m),
        ],
        glows: visit.sub == SubStyle::Third,
    }
    .pack()
}

/// The world, in one place (`mega::def`).
pub(crate) const WORLD: WorldDef = WorldDef {
    kit: KitDef {
        id: BiomeKit::Quasicrystal,
        name: "Quasicrystal",
        description: "A labyrinth with five-fold symmetry that never repeats, anywhere.",
        lighting: BiomeLighting {
            // A pale clear light, the walls metallic.
            sun_direction: [-0.45, -0.75, 0.48],
            sun_color: [1.0, 0.98, 0.94],
            sun_illuminance: 24000.0,
            fill_color: [0.75, 0.82, 1.0],
            fill_illuminance: 11000.0,
            ambient_color: [0.14, 0.14, 0.17],
            ambient_brightness: 65.0,
            fog_color: [0.78, 0.8, 0.86, 0.5],
            fog_end: 8500.0,
            sky_zenith: [0.3, 0.4, 0.7],
            sky_horizon: [0.88, 0.88, 0.92],
            exposure_ev100: 10.9,
        },
    },
    archetype: Archetype::Quasicrystal,
    far_plane: 16000.0,
    bodies: &[crate::build::Body::Mirror],
    palettes: [
        // Alloy: aluminium-manganese, silver and bronze.
        &[
            (0.0, [0.4, 0.35, 0.3]),
            (0.5, [0.8, 0.8, 0.82]),
            (1.0, [1.0, 0.88, 0.6]),
        ],
        // Holmium: grey metal, its facets pink and green.
        &[
            (0.0, [0.25, 0.25, 0.28]),
            (0.4, [0.75, 0.45, 0.6]),
            (0.7, [0.45, 0.75, 0.55]),
            (1.0, [0.95, 0.95, 0.95]),
        ],
        // Diffraction: dark walls, their edges the colours of a diffraction pattern.
        &[
            (0.0, [0.02, 0.02, 0.04]),
            (0.6, [0.1, 0.1, 0.14]),
            (0.8, [0.4, 0.6, 1.0]),
            (1.0, [1.0, 0.95, 0.7]),
        ],
    ],
    grade,
    look: WorldLook { detail: &[] },
    interior: Interior {
        gpu: GpuField {
            params: quasi,
            block: QuasiBlock::wgsl,
            wgsl: include_str!("quasicrystal.wgsl"),
            entry: "quasicrystal_field",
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
        bloom: sub.pick([0.12, 0.14, 0.32]),
        saturation: sub.pick([0.95, 1.1, 1.15]),
        ..WorldGrade::DEFAULT
    }
}
