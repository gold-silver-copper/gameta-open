//! Medieval folk, made by code alone: no image and no data file.
//!
//! - [`palette`]: the 64 colours (eight ramps of eight) and the rule that
//!   lights a texel and presses it back to them.
//! - [`material`]: what things are made of, as traits and numbers.
//! - [`item`]: garments, weapons and tools, each a list of parts that say
//!   what their material must be able to do; made only by `craft`.
//! - [`character`]: a body, a face and a [`Wardrobe`]; presets and a
//!   seeded generator.
//! - [`raster`]: a character drawn from eight sides at five elevations,
//!   and as the first-person hands and what they hold, 192 x 144: solids
//!   with depth, so what is in front hides what is behind. A sprite is
//!   not colours but what a shader lights: ramp, shade, luster and a
//!   normal for each texel.
//!
//! ```
//! use folk::{Character, CraftedGarment, GarmentKind, MaterialId, Pose, ViewDir};
//!
//! // A cloak is anything that drapes: bear fur does, an oak board does not.
//! let cloak = CraftedGarment::craft(
//!     GarmentKind::Cloak,
//!     &[Some(MaterialId::BearFur), Some(MaterialId::Bronze)],
//! )?;
//! assert_eq!(cloak.display_name(), "bear fur cloak with bronze clasp");
//! assert!(CraftedGarment::craft(GarmentKind::Cloak, &[Some(MaterialId::Oak)]).is_err());
//!
//! let mut who = Character::bare("Edda");
//! who.wardrobe.wear(cloak);
//! let sprite = folk::render_character(&who, ViewDir::FRONT, Pose::Idle, 0);
//! assert_eq!([sprite.width, sprite.height], folk::SPRITE_SIZE);
//! # Ok::<(), folk::CraftError>(())
//! ```

/// An enum written down once: each value with the name it is shown by.
/// Gives the enum, `ALL` (every value, in the order written) and `name`, so
/// that no value can be left out of either.
macro_rules! named {
    ($(#[$meta:meta])* pub enum $name:ident { $($(#[$of:meta])* $value:ident = $shown:literal,)* }) => {
        $(#[$meta])*
        pub enum $name {
            $($(#[$of])* $value,)*
        }

        impl $name {
            pub const ALL: [$name; [$($name::$value),*].len()] = [$($name::$value),*];

            pub fn name(self) -> &'static str {
                match self {
                    $($name::$value => $shown,)*
                }
            }
        }
    };
}

pub mod character;
pub mod item;
pub mod material;
pub mod palette;
pub mod raster;

pub use character::{
    Age, BeardStyle, Body, Brow, Character, Cheeks, Ears, EyeColor, EyeShape, EyeSpacing, Eyewear,
    Face, HairColor, HairStyle, Jaw, Mark, Mouth, Nose, Posture, SkinTone, Skull, Wardrobe,
};
pub use item::{
    ActionKind, CraftError, CraftedGarment, CraftedTool, GarmentKind, Item, ItemKind, LightSpec,
    PartSpec, Slot, ToolKind,
};
pub use material::{Material, MaterialId, Origin, Pattern, Traits, materials_matching};
pub use palette::Ramp;
pub use raster::{
    Elevation, FIRST_PERSON_SIZE, HEAD_REACH, Pose, SPRITE_SIZE, SpriteSurface, ViewDir,
    head_bounds, head_middle, render_character, render_first_person,
};
