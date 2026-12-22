//! What a world is, in one place.
//!
//! Every megastructure and fractal world is one [`WorldDef`] in its own file
//! under `build/mega/`, registered with one line in the world list
//! (`worlds.rs`). Every kit, a world's or a canyon kit's (`build::canyon`),
//! is a [`KitDef`]: its name and light. The kit and archetype accessors
//! (`content::biomes`), the world styles (`build::world`) and the game's
//! surface-detail tables read the definitions; none of
//! them has a row of its own for a world.

use crate::build::WorldGrade;
use crate::content::{Archetype, BiomeKit, BiomeLighting, SubStyle};
use crate::art::MaterialFamily;

/// What every world's file is written with: the definition's parts and the
/// field's, so a world's file opens with this one line and what is its own.
pub(crate) mod prelude {
    pub(crate) use super::{DetailRule, KitDef, SurfaceDetail, WorldDef, WorldLook};
    pub(crate) use crate::build::WorldGrade;
    pub(crate) use crate::build::volume::block::gpu_block;
    pub(crate) use crate::build::volume::gpu::{GpuField, GpuFrame, GpuParams};
    pub(crate) use crate::build::volume::{Interior, Visit};
    pub(crate) use crate::content::{Archetype, BiomeKit, BiomeLighting, SubStyle};
    pub(crate) use glam::DVec3;
    pub(crate) use crate::art::MaterialFamily;
}

/// What every kit has, a world's or a canyon's: its name, a sentence for
/// the player, and the light and air it is seen under.
#[derive(Clone, Copy)]
pub struct KitDef {
    pub id: BiomeKit,
    /// The name the kit goes by.
    pub name: &'static str,
    pub description: &'static str,
    pub lighting: BiomeLighting,
}

/// One world: its kit, its reach, its look and the field it fills space
/// with.
#[derive(Clone, Copy)]
pub struct WorldDef {
    pub kit: KitDef,
    pub archetype: Archetype,
    /// The camera's far plane, metres.
    pub far_plane: f32,
    /// The bodies its creatures may take (`build::life`), at least one.
    pub bodies: &'static [crate::build::Body],
    /// One palette per sub-style: colour stops from 0 (dark) to 1.
    pub palettes: [&'static [(f32, [f32; 3])]; 3],
    pub grade: fn(SubStyle) -> WorldGrade,
    pub look: WorldLook,
    /// The field it fills all of space with (`build::volume`).
    pub interior: crate::build::volume::Interior,
}

/// What the game draws a world with beyond its geometry: the detail on
/// its surfaces. The sky is the region's (`build::world::Sky`), made from
/// its palette and light rather than authored per world.
#[derive(Clone, Copy, Debug)]
pub struct WorldLook {
    /// The detail its surfaces carry, first match wins; nothing matching
    /// is plain.
    pub detail: &'static [DetailRule],
}

/// The detail a surface family carries in a world: on `families`, in
/// sub-style `sub` (or every one), `kind` at `scale` metres.
#[derive(Clone, Copy, Debug)]
pub struct DetailRule {
    pub families: &'static [MaterialFamily],
    pub sub: Option<SubStyle>,
    pub kind: SurfaceDetail,
    pub scale: f32,
}

/// What a built surface is made of at the scale of a person: the world
/// shader's detail kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SurfaceDetail {
    #[default]
    None,
    /// Staggered plates, rivet-dark seams.
    Plating,
    /// Storeys of windows, a few lit.
    Windows,
    /// Stone courses, blocks staggered.
    Masonry,
    /// Vertical fins, ringed every few storeys.
    Ribs,
    /// Poured concrete: lift lines, formwork joints, water stains.
    Concrete,
    /// A Sierpinski carpet cut in the face, its holes' rims lit.
    Carpet,
}

impl SurfaceDetail {
    /// The number the world shader's `structure_detail` reads.
    pub const fn code(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Plating => 1.0,
            Self::Windows => 2.0,
            Self::Masonry => 3.0,
            Self::Ribs => 4.0,
            Self::Concrete => 5.0,
            Self::Carpet => 6.0,
        }
    }
}

impl WorldLook {
    /// The detail a surface of `family` carries in sub-style `sub`.
    pub fn detail(&self, family: MaterialFamily, sub: SubStyle) -> (SurfaceDetail, f32) {
        self.detail
            .iter()
            .find(|rule| rule.families.contains(&family) && rule.sub.is_none_or(|only| only == sub))
            .map_or((SurfaceDetail::None, 0.0), |rule| (rule.kind, rule.scale))
    }
}
