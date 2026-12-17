//! `cargo run -p wgsl2rs --example transpile -- in.wgsl out.rs`: one WGSL
//! file transpiled to one Rust file, to read or to `include!`. With
//! `--strict` after the paths, anything that would be left out is an error.

use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        eprintln!("usage: transpile <in.wgsl> <out.rs> [--strict]");
        return ExitCode::FAILURE;
    };
    let options = wgsl2rs::Options {
        strict: args.iter().any(|a| a == "--strict"),
        ..Default::default()
    };
    let done = fs::read_to_string(input)
        .map_err(|e| format!("{input}: {e}"))
        .and_then(|wgsl| wgsl2rs::transpile(&wgsl, &options))
        .and_then(|rust| fs::write(output, rust).map_err(|e| format!("{output}: {e}")));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
