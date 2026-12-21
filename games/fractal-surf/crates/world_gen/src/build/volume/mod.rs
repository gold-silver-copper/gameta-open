//! The volume engine: a world as a field filling all of space
//! (`docs/fractals.md`, `docs/gpu-fields.md`).
//!
//! A world with an [`Interior`] has a field over world space -- a fractal at
//! a scale of kilometres, a container's walls -- that is a **signed distance
//! bound**, written in WGSL only. Here is what the CPU keeps of it: what a
//! visit rolls ([`Visit`]), and the block its field reads (`gpu`, `block`).
//! The world service meshes and probes the field on the GPU
//! (`explore::service`).

pub mod block;
pub mod caves;
pub(crate) mod forest;
pub mod gpu;
pub(crate) mod hosted;
pub(crate) mod sdf;
pub(crate) mod terrain;

use crate::content::SubStyle;

use crate::art::MaterialFamily;

/// A world's interior: the field it fills space with (on the GPU only,
/// `docs/gpu-fields.md`) and how it is built.
#[derive(Clone, Copy, Debug)]
pub struct Interior {
    /// The world's field in WGSL, and what it reads of a visit. Resolved to
    /// a cell, a fractal evaluates the folds that size of cell resolves and
    /// no more (band-limited: `iterations_for` in `sdf.wgsl`), so a coarse
    /// level is a true coarse version of the fine one.
    pub gpu: gpu::GpuField,
    /// The family the interior is drawn in, one for each sub-style
    /// (`Region::family`).
    pub family: [MaterialFamily; 3],
    /// How much larger than authored the world's layout is built: the
    /// spacing between its forms, its periods, its whole extent, and a
    /// fractal whose whole form is its layout (it takes the folds the
    /// larger size needs, `iterations_for` in `sdf.wgsl`). Its elements --
    /// crystals, steps, shelves, rings, sphere radii, walls' thickness --
    /// stay their authored size. Chosen for each world by measurement
    /// (`fractal-surf --measure-worlds --grow`); 1 is as authored.
    pub grow: f32,
}

/// The interior a kit's regions are built of: its world's, or for a
/// canyon kit the canyons' rock.
pub fn interior_of(biome: crate::content::BiomeKit) -> Interior {
    match biome.definition() {
        crate::content::biomes::KitDefinition::World(world) => world.interior,
        crate::content::biomes::KitDefinition::Canyon(_) => caves::CANYON,
    }
}

/// What a field reads of the visit: the region's seed, kit and dials.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub seed: u64,
    pub sub: SubStyle,
    /// The structural dials (`Dials`): 1 is as authored. Every size of
    /// the world is built this much larger: its elements' (crystals, steps,
    /// shelves, rings, walls) by this alone, its layout's by `layout`.
    pub scale: f32,
    /// How much larger than authored the world's layout is built beyond
    /// `scale` (its `Interior::grow`, or a measurement's): see `layout`.
    pub grow: f32,
    pub density: f32,
    /// Where along the fourth axis a 4D field is cut, and how far the cut
    /// moves along it a metre of height (`sdf::julia4`): a different
    /// section each visit, changing with height.
    pub slice: f32,
    pub tilt: f32,
    /// How the field takes its own parameters (`Visit::vary`).
    pub rolls: Vary,
}

/// How a visit's field takes its own parameters -- a fractal's power, its
/// folds, its constants, its walls' thickness -- each within the range its
/// world sets (`Visit::vary`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vary {
    /// As authored: the world exactly as its file writes it. The map's
    /// regions always roll, so no visit is authored today.
    Authored,
    /// Each from the visit's seed, anywhere in its range.
    Rolled,
    /// Each at one end of its range or the other, by the visit's seed: the
    /// corners of the range, for the checks that every visit holds.
    Corners,
    /// Each at the same point of its range, 0 to 1: for a preview.
    Pinned(f32),
}

impl Visit {
    /// A region's visit: its seed's rolls, its world's layout built `grow`
    /// times its authored size (`Interior::grow`).
    pub fn of(seed: u64, sub: SubStyle, dials: super::Dials, grow: f32) -> Self {
        let roll = |salt: u64| crate::rng::unit_hash(seed, salt);
        Self {
            seed,
            sub,
            scale: dials.scale,
            grow,
            density: dials.density,
            slice: roll(0x51CE_0001) * 0.6 - 0.3,
            tilt: (roll(0x51CE_0002) - 0.5) * 0.000_2,
            rolls: dials.rolls,
        }
    }

    /// The scale the world's layout is built at: the spacing between its
    /// forms, its periods, its extent (`scale` times `grow`). Its elements'
    /// sizes take `scale` alone.
    pub fn layout(&self) -> f32 {
        self.scale * self.grow
    }

    /// A stable roll in `[0, 1)` for this visit, salted.
    pub fn roll(&self, salt: u64) -> f32 {
        crate::rng::unit_hash(self.seed, salt)
    }

    /// One of the field's own parameters this visit, salted: `authored` in
    /// an authored visit, else between `lo` and `hi` (`Vary`). The range
    /// is the world's promise: its field stays a true bound anywhere in it
    /// (`every_world_stays_a_bound_when_its_layout_grows` in `world_cpu`).
    pub fn vary(&self, salt: u64, authored: f32, lo: f32, hi: f32) -> f32 {
        let t = match self.rolls {
            Vary::Authored => return authored,
            Vary::Rolled => self.roll(salt),
            Vary::Corners => crate::num::int(i32::from(self.roll(salt) >= 0.5)),
            Vary::Pinned(t) => t.clamp(0.0, 1.0),
        };
        lo + (hi - lo) * t
    }

    /// One of `count` options this visit, salted, as [`Visit::vary`]:
    /// `authored` in an authored visit.
    pub fn choose(&self, salt: u64, authored: usize, count: usize) -> usize {
        if self.rolls == Vary::Authored {
            return authored;
        }
        crate::num::cell_index(
            self.vary(salt, 0.0, 0.0, 1.0) * crate::num::count(count),
            count,
        )
    }
}
