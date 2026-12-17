//! Workspace safety and test conventions. Run with `cargo test -p rules`.

pub mod json;
pub mod layout;

use std::path::{Path, PathBuf};

/// The workspace root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
