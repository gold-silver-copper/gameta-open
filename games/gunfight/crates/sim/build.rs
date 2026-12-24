//! For a browser, which has no files: the content (`assets/data`) built into
//! the program, a list of `(file, text)` by the paths the manifest uses.
//! Everywhere else the list is empty and the files are read as they are.

use std::error::Error;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    let mut code = String::from("pub const FILES: &[(&str, &str)] = &[\n");
    if std::env::var("CARGO_CFG_TARGET_FAMILY").is_ok_and(|f| f == "wasm") {
        let data = Path::new("../../assets/data").canonicalize()?;
        println!("cargo::rerun-if-changed={}", data.display());
        let mut files = Vec::new();
        walk(&data, &mut files)?;
        files.sort();
        for file in files {
            let name = file.strip_prefix(&data)?.to_str().ok_or("a data file's name")?;
            code.push_str(&format!("    ({name:?}, include_str!({file:?})),\n"));
        }
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("content.rs"), code)?;
    Ok(())
}

/// Every `.ron` file under `dir`.
fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, files)?;
        } else if path.extension().is_some_and(|x| x == "ron") {
            files.push(path);
        }
    }
    Ok(())
}
