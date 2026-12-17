//! The level of psychology: its lenses, each built from lenses of its own level or the levels
//! below. This crate depends only on `universe-biology` and re-exports it, so `crate::bio`,
//! `crate::math`, `crate::kit` and `crate::Lens` all resolve here; nothing above it does.
//!
//! The level's own lenses (a positive control):
//!
//! ```
//! assert!(!universe_psychology::psych::LENSES.is_empty());
//! ```
//!
//! A use of the level above does not compile: sociology is not a module here …
//!
//! ```compile_fail
//! let _ = universe_psychology::socio::LENSES;
//! ```
//!
//! … nor a crate this one may reach:
//!
//! ```compile_fail
//! let _ = universe_sociology::socio::LENSES;
//! ```

// Biology and above keep the untyped path (`Param::new`, `Observable::new`) until they are
// rebuilt on typed physics.
#![allow(deprecated)]

pub use universe_biology::*;

pub mod psych;
