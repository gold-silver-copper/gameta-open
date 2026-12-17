//! Compiles the world's WGSL library (every world's field, the map and the
//! hollows: `world_gen::explore::gpu::library`) to Rust, so the CPU runs
//! the very source the GPU draws.

use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    let wgsl = world_gen::explore::gpu::library(world_gen::explore::gpu::Fields::All);
    let rust = wgsl2rs::transpile(
        &wgsl,
        &wgsl2rs::Options {
            strict: true,
            ..Default::default()
        },
    )?;
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("library.rs"), rust)?;
    Ok(())
}
