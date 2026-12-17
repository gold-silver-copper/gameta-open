//! The level of mathematics: its lenses, on the framework (`universe-core`), which this crate
//! re-exports (`crate::kit`, `crate::algebra`, `crate::Lens`). Nothing here can name a unit, a
//! law of physics or any science above: none of them is a dependency of this crate.
//!
//! The level's own lenses (a positive control):
//!
//! ```
//! assert!(!universe_math::math::LENSES.is_empty());
//! ```
//!
//! Mathematics cannot name a unit: it has the machinery of units (a pure number) and no unit
//! of physics …
//!
//! ```compile_fail
//! let _ = universe_math::units::Metre;
//! ```
//!
//! ```compile_fail
//! let _ = universe_physics::units::Metre;
//! ```
//!
//! … and its formulas are built without one: a form's parameter is a pure number.
//!
//! ```compile_fail
//! let mut f = universe_math::algebra::Form::new();
//! let _ = f.param(0, "x", "m");
//! ```
//!
//! A use of the level above does not compile: physics is not a module here …
//!
//! ```compile_fail
//! let _ = universe_math::phys::LENSES;
//! ```
//!
//! … nor a crate this one may reach:
//!
//! ```compile_fail
//! let _ = universe_physics::phys::LENSES;
//! ```
//!
//! A lens of a concept takes its key, title and parts from the spine, so it is made only for
//! a concept the spine has …
//!
//! ```
//! use universe_math::math::{number::COUNTING, spine::lens_of};
//! const LENS: universe_math::Lens = lens_of("counting", COUNTING.make);
//! assert_eq!(LENS.title, COUNTING.title);
//! ```
//!
//! … and a key the spine does not have does not compile:
//!
//! ```compile_fail
//! use universe_math::math::{number::COUNTING, spine::lens_of};
//! const LENS: universe_math::Lens = lens_of("no-such-concept", COUNTING.make);
//! assert_eq!(LENS.title, COUNTING.title);
//! ```
//!
//! The untyped path is forbidden at this crate's root, and an allow beneath a forbid does not
//! compile, so no file of the crate can take it back:
//!
//! ```compile_fail
//! #![forbid(deprecated)]
//! #[allow(deprecated)]
//! fn untyped() -> universe_math::Observable {
//!     universe_math::Observable::new("x", 1.)
//! }
//! ```
//!
//! (where nothing forbids it, as in biology, the same lines compile:
//!
//! ```
//! #[allow(deprecated)]
//! fn untyped() -> universe_math::Observable {
//!     universe_math::Observable::new("x", 1.)
//! }
//! ```
//!
//! ) nor use it without the allow:
//!
//! ```compile_fail
//! #![forbid(deprecated)]
//! fn untyped() -> universe_math::Param {
//!     universe_math::Param::new("x", 0., 1., 0.5)
//! }
//! ```

// The untyped path (`Param::new`, `Observable::new`, their unit setters, `Given::untyped`,
// `Form::param`) is forbidden here: no file of this crate can allow it back (a `forbid` is not
// lifted by an `allow` beneath it), so every slider and row of this level is made from a unit's
// type. Biology and above keep it until they are rebuilt.
#![forbid(deprecated)]

pub use universe_core::*;

pub mod math;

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
