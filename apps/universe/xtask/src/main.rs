//! `cargo xtask fetch | build | check [--strict]`: the corpus and the pack;
//! `cargo xtask new-lens LEVEL KEY [TOPIC] [--solid | --algebra]`: a new lens's file, registry line and test.
//!
//! `fetch` is the only command that uses the network. `build` reads only
//! `corpus/`, `sources.lock` and `crosswalk.toml` and writes `content/atlas.pack`.
//! `check` reads the pack back and proves its rules.
//! `census` prints the loose ends of mathematics and physics and writes `reports/census.md`
//! and `reports/census.tsv` (with `--hold`, the held list its test keeps too).

#[allow(dead_code)]
mod model;
mod build;
mod census;
mod check;
mod cnxml;
mod fetch;
mod lock;
mod math;
mod new_lens;
mod proof;
#[cfg(test)]
mod tests;
mod wiki;
mod xml;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// An error is a sentence for the person running the command.
pub type Result<T> = std::result::Result<T, String>;

/// The repository root: the parent of this crate.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

pub const PACK: &str = "content/atlas.pack";

fn main() -> ExitCode {
    universe::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let strict = args.iter().any(|a| a == "--strict");
    let run = match args.first().map(String::as_str) {
        Some("fetch") => fetch::run(&root()),
        Some("build") => build::write(&root()),
        Some("check") => check::run(&root(), strict),
        Some("census") => census::run(&root(), args.iter().any(|a| a == "--hold")),
        Some("new-lens") => new_lens::run(&root(), args.get(1..).unwrap_or_default()),
        _ => Err(
            "usage: cargo xtask fetch | build | check [--strict] | census [--hold] | new-lens LEVEL KEY [TOPIC] [--solid | --algebra]"
                .into(),
        ),
    };
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::FAILURE
        }
    }
}
