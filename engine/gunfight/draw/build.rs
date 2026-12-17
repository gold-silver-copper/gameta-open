//! The bricks shader (`assets/shaders/bricks.wesl` and the modules it
//! imports) compiled from WESL to one WGSL module in `OUT_DIR`, its
//! constants given from `src/constants.rs` (those the renderer shares) and
//! from here (those only the shader reads so far: the lights' and the
//! air's, until the renderer feeds them), then parsed and validated by
//! naga, so a shader that would not build fails the crate's build, not the
//! game at its start.

use std::{error::Error, path::PathBuf};

#[path = "src/constants.rs"]
mod constants;

use constants::*;

/// Every constant by the name the shader knows it by.
const ALL: [(&str, u32); 18] = [
    ("T_PAL_LIN", T_PAL_LIN),
    ("T_UNSEEN", T_UNSEEN),
    ("T_SEEN", T_SEEN),
    ("T_MATERIALS", T_MATERIALS),
    ("T_GROUNDS", T_GROUNDS),
    ("T_GROUND", T_GROUND),
    ("MATERIAL_WORDS", MATERIAL_WORDS),
    ("OWNER_WORDS", OWNER_WORDS),
    ("R_SKY", R_SKY),
    ("R_VTOP", R_VTOP),
    ("THING", THING),
    // The lights' words each: a lamp's, a flash's, a tracer's streak's.
    ("LAMP_WORDS", 12),
    ("FLASH_WORDS", 5),
    ("STREAK_WORDS", 7),
    // The air's header's words, its cell (mm), its blocks' side (cells)
    // and its codes' steps an octave.
    ("SMOKE_HEAD", 8),
    ("SMOKE_CELL_MM", 250),
    ("SMOKE_SIDE", 8),
    ("SMOKE_STEPS", 12),
];

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let assets = manifest.join("../../../games/gunfight/assets");
    println!(
        "cargo::rerun-if-changed={}",
        assets.join("shaders").display()
    );
    println!("cargo::rerun-if-changed=src/constants.rs");
    let mut options = wesl::CompileOptions {
        validate: false,
        ..Default::default()
    };
    for (name, value) in ALL {
        options.constants.set(name, value);
    }
    let main: wesl::syntax::ModulePath = "package::shaders::bricks".parse()?;
    let wgsl = wesl::Compiler::new(options)
        .compile_module(&assets, &main)
        .map_err(|e| format!("assets/shaders/bricks.wesl: {e}"))?
        .to_string();
    let module = naga::front::wgsl::parse_str(&wgsl)
        .map_err(|e| format!("bricks.wgsl: {}", e.emit_to_string(&wgsl)))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| format!("bricks.wgsl: {}", e.emit_to_string(&wgsl)))?;
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("bricks.wgsl"), wgsl)?;
    models(&assets.join("models"), &out.join("models.rs"))
}

/// Every model file (`assets/models/*.ron`) embedded by its name: a list
/// of `(name, text)` the renderer reads and checks as it starts.
fn models(dir: &std::path::Path, out: &std::path::Path) -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ron"))
        .collect();
    files.sort();
    let mut code = String::from("pub const FILES: &[(&str, &str)] = &[\n");
    for path in files {
        println!("cargo::rerun-if-changed={}", path.display());
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a model's name")?;
        code.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            path.canonicalize()?
        ));
    }
    code.push_str("];\n");
    std::fs::write(out, code)?;
    Ok(())
}
