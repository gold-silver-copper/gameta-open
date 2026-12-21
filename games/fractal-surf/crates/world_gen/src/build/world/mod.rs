//! A world's style: its palettes and grade; and a region's sky.
//!
//! A canyon kit draws one of the canyon's styles by sub-style; a world
//! draws its own, read from its definition (`mega::def`).

use super::canyon::style::CanyonStyle;
use super::tint::Tint;
use crate::content::SubStyle;
use crate::art::field::Palette;

use crate::content::BiomeKit;
use crate::content::biomes::KitDefinition;

use super::mega::def::WorldDef;

mod sky;

pub use sky::{CosinePalette, Sky, SkyFractal, WorldGrade};

/// A world style: how a world is coloured, lit and graded. A canyon kit
/// draws one of the canyon's styles by sub-style; a world draws its own,
/// read from its definition.
#[derive(Clone, Copy)]
pub enum WorldStyle {
    Canyon(CanyonStyle),
    /// A megastructure or fractal world: its definition (`mega::def`)
    /// holds its look.
    World(&'static WorldDef),
}

/// Two styles are the same when they are the same canyon style or the same
/// world: a world has one definition.
impl PartialEq for WorldStyle {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Canyon(a), Self::Canyon(b)) => a == b,
            (Self::World(a), Self::World(b)) => a.archetype == b.archetype,
            (Self::Canyon(_), Self::World(_)) | (Self::World(_), Self::Canyon(_)) => false,
        }
    }
}

impl Eq for WorldStyle {}

impl std::fmt::Debug for WorldStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Canyon(style) => f.debug_tuple("Canyon").field(style).finish(),
            Self::World(world) => f.debug_tuple("World").field(&world.archetype).finish(),
        }
    }
}

impl WorldStyle {
    /// The style a kit and sub-style draw.
    pub fn of(kit: BiomeKit, sub: SubStyle) -> Self {
        match kit.definition() {
            KitDefinition::World(world) => Self::World(world),
            KitDefinition::Canyon(canyon) => Self::Canyon(sub.pick(canyon.styles)),
        }
    }

    /// The palette vertex colours come from, by sub-style.
    pub(crate) fn palette(self, sub: SubStyle) -> Palette {
        match self {
            Self::Canyon(style) => style.palette(sub),
            Self::World(world) => Palette::new(sub.pick(world.palettes).to_vec()),
        }
    }

    /// The palette a visit paints with: its kit's, as `tint` colours it,
    /// drifting toward the kits either side (`Tint::palette`).
    pub(crate) fn painted(self, sub: SubStyle, tint: Tint) -> Palette {
        let [previous, next] = match sub {
            SubStyle::First => [SubStyle::Third, SubStyle::Second],
            SubStyle::Second => [SubStyle::First, SubStyle::Third],
            SubStyle::Third => [SubStyle::Second, SubStyle::First],
        };
        tint.palette(
            self.palette(sub),
            &self.palette(previous),
            &self.palette(next),
        )
    }

    /// The post grade a world and sub-style wear.
    pub fn grade(self, sub: SubStyle) -> WorldGrade {
        match self {
            Self::Canyon(style) => style.grade(sub),
            Self::World(world) => (world.grade)(sub),
        }
    }
}
