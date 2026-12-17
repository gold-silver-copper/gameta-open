//! The level of physics: its lenses, each built from lenses of its own level or the levels
//! below. This crate depends only on `universe-math` and re-exports it, so `crate::math`, `crate::kit`
//! and `crate::Lens` all resolve here; nothing above it does.
//!
//! The level's own lenses (a positive control):
//!
//! ```
//! assert!(!universe_physics::phys::LENSES.is_empty());
//! ```
//!
//! A use of the level above does not compile: chemistry is not a module here …
//!
//! ```compile_fail
//! let _ = universe_physics::chem::LENSES;
//! ```
//!
//! … nor a crate this one may reach:
//!
//! ```compile_fail
//! let _ = universe_chemistry::chem::LENSES;
//! ```
//!
//! The untyped path is forbidden at this crate's root, and an allow beneath a forbid does not
//! compile, so no file of the crate can take it back:
//!
//! ```compile_fail
//! #![forbid(deprecated)]
//! #[allow(deprecated)]
//! fn untyped() -> universe_physics::Observable {
//!     universe_physics::Observable::new("x", 1.)
//! }
//! ```
//!
//! (where nothing forbids it, as in biology, the same lines compile:
//!
//! ```
//! #[allow(deprecated)]
//! fn untyped() -> universe_physics::Observable {
//!     universe_physics::Observable::new("x", 1.)
//! }
//! ```
//!
//! ) nor use it without the allow:
//!
//! ```compile_fail
//! #![forbid(deprecated)]
//! fn untyped() -> universe_physics::Param {
//!     universe_physics::Param::new("x", 0., 1., 0.5)
//! }
//! ```

// The untyped path (`Param::new`, `Observable::new`, their unit setters, `Given::untyped`,
// `Form::param`) is forbidden here: no file of this crate can allow it back (a `forbid` is not
// lifted by an `allow` beneath it), so every slider and row of this level is made from a unit's
// type. Biology and above keep it until they are rebuilt.
#![forbid(deprecated)]

pub use universe_math::*;

pub mod nuclides;
pub mod phys;
pub mod units;

pub use phys::{AVOGADRO, BOLTZMANN, CHARGE, FARADAY, GAS};

/// The untyped path stays forbidden: the root forbids it and no line of code in this crate
/// allows it (its doc examples apart).
#[cfg(test)]
mod untyped {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn the_untyped_path_is_forbidden_and_allowed_nowhere() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let root = std::fs::read_to_string(src.join("lib.rs")).unwrap_or_default();
        assert!(root.lines().any(|l| l.trim() == "#![forbid(deprecated)]"));
        let mut all = Vec::new();
        files(&src, &mut all);
        let allowing: Vec<_> = all
            .iter()
            .filter(|p| {
                std::fs::read_to_string(p).is_ok_and(|s| {
                    s.lines().any(|l| {
                        !l.trim_start().starts_with("//")
                            && l.contains(concat!("allow(", "deprecated)"))
                    })
                })
            })
            .collect();
        assert!(allowing.is_empty(), "{allowing:?}");
    }
}
