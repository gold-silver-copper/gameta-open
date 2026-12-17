//! Every megastructure and fractal world a region can be.
//!
//! A world is an archetype ([`crate::content::Archetype`]) -- the kind of
//! space it is -- and one kit ([`crate::content::BiomeKit`]), its look. Each
//! world defines itself in one file here: its [`def::WorldDef`], with the
//! field it fills all of space with (`build::volume`).

pub mod def;

/// Each world's module and the definitions' lookup, from the world list
/// (`worlds.rs`): a world is its file (its [`def::WorldDef`])
/// and its line there.
macro_rules! worlds {
    ($($world:ident => $module:ident),* $(,)?) => {
        $(pub(crate) mod $module;)*

        impl Archetype {
            /// The world's definition; `None` for the canyon, whose kits are
            /// defined in `build::canyon`.
            pub const fn world(self) -> Option<&'static def::WorldDef> {
                match self {
                    Self::Canyon => None,
                    $(Self::$world => Some(&$module::WORLD),)*
                }
            }
        }

        /// Every world, in the kits' order.
        pub(crate) const WORLDS: &[&def::WorldDef] = &[$(&$module::WORLD),*];
    };
}

use crate::content::Archetype;
use def::prelude::{DVec3, GpuFrame, Visit};

with_worlds!(worlds);

/// Shift the neighbours without moving the launch or warping any of the
/// folds. Whole metres keep the mirrored seams exact across view changes.
fn landscape(visit: &Visit, origin: DVec3, reach: f32, lo: f32, hi: f32) -> GpuFrame {
    let half = f64::from(visit.vary(0xF01D_0001, reach, lo, hi).round());
    GpuFrame::cubes(origin + DVec3::splat(half), half * 2.0)
}
