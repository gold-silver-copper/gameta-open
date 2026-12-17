//! The world's look and fields.
//!
//! Every world is a field filling all of space (`volume`, the worlds under
//! `mega` and the canyons' rock), painted from its palettes (`world`,
//! `tint`) under its sky, and seen differently each visit (`dials`). Nothing
//! here knows what an entity, a material or a renderer is.

pub(crate) mod canyon;
mod dials;
mod life;
pub mod mega;
mod tint;
pub mod volume;
pub mod world;

pub use crate::content::SubStyle;
pub use canyon::style::CanyonStyle;
pub use dials::{Dials, MAX_HUE_SHIFT, TimeOfDay};
pub use life::{Body, Life};
pub use mega::def::{DetailRule, KitDef, SurfaceDetail, WorldDef, WorldLook};
pub use tint::Tint;
pub use world::*;

/// The hook's ball: how fast it leaves the hand, how fast it falls
/// (m/s^2), how big it is, and how long it flies before it is recalled.
/// The game throws it; the world is built out to its reach, and a spawn
/// looks for holds it can bite (`explore::spawn_near`).
pub const HOOK_SPEED: f32 = 110.0;
pub const HOOK_FALL: f32 = 7.0;
pub const HOOK_RADIUS: f32 = 0.18;
pub const HOOK_LIFE: f32 = 2.5;

/// How far a thrown hook ball flies, metres, rounded up: `HOOK_SPEED` ×
/// `HOOK_LIFE` (275 m) plus a margin for the throw starting a little above
/// the player.
pub const HOOK_REACH: f32 = 290.0;

// The world collides out past `HOOK_REACH` (every chunk, out to
// `chunks::VIEW`), and the trace covers a flight of that length whole
// (`service::FLIGHT_SPANS`): the throw must outgrow neither.
const _: () = assert!(HOOK_SPEED * HOOK_LIFE <= HOOK_REACH);
const _: () = assert!(
    (HOOK_SPEED + HOOK_FALL * HOOK_LIFE) * HOOK_LIFE <= crate::explore::service::FLIGHT_LONGEST
);
