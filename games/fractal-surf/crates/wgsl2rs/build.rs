//! The tests' fixtures (`tests/fixtures/*.wgsl`) transpiled into `OUT_DIR`,
//! where the tests `include!` them and call the functions natively. The
//! transpiler is this crate's own source, taken in as a module: a build
//! script cannot depend on the crate it builds.

use std::{env, error::Error, fs, path::PathBuf};

#[allow(dead_code)]
#[path = "src/lib.rs"]
mod wgsl2rs;

fn main() -> Result<(), Box<dyn Error>> {
    let fixtures = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("tests/fixtures");
    let out = PathBuf::from(env::var("OUT_DIR")?);
    println!("cargo::rerun-if-changed=tests/fixtures");
    println!("cargo::rerun-if-changed=src");
    // Strict: a fixture has nothing that may be left out.
    let options = wgsl2rs::Options {
        strict: true,
        ..Default::default()
    };
    for name in ["sdf", "ints", "builtins"] {
        let wgsl = fs::read_to_string(fixtures.join(format!("{name}.wgsl")))?;
        let rust = wgsl2rs::transpile(&wgsl, &options).map_err(|e| format!("{name}.wgsl: {e}"))?;
        fs::write(out.join(format!("{name}.rs")), rust)?;
    }
    Ok(())
}
