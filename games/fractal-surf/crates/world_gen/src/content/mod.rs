//! The kits: every world a region can be, and how it is lit.

/// Declare a content enum together with the array of every variant, so a
/// variant can never exist without appearing in its `ALL_*`.
#[macro_export]
macro_rules! content_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident, all = $all:ident {
            $( $(#[$variant_meta:meta])* $variant:ident ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        $vis enum $name {
            $( $(#[$variant_meta])* $variant, )*
        }

        /// Every variant, in declaration order.
        pub const $all: [$name; $crate::content_enum!(@count $($variant)*)] =
            [ $( $name::$variant, )* ];
    };
    (@count) => { 0usize };
    (@count $head:ident $($tail:ident)*) => { 1usize + $crate::content_enum!(@count $($tail)*) };
}

pub mod biomes;

pub use biomes::{ALL_BIOME_KITS, Archetype, BiomeKit, BiomeLighting, FormScale, SubStyle};
