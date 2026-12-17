//! The level of sociology: its lenses, each built from lenses of its own level or the levels
//! below. This crate depends only on `universe-psychology` and re-exports it, so `crate::psych`,
//! `crate::math`, `crate::kit` and `crate::Lens` all resolve here; nothing above it does.
//!
//! The level's own lenses (a positive control):
//!
//! ```
//! assert!(!universe_sociology::socio::LENSES.is_empty());
//! ```

// Biology and above keep the untyped path (`Param::new`, `Observable::new`) until they are
// rebuilt on typed physics.
#![allow(deprecated)]

pub use universe_psychology::*;

pub mod socio;
