//! The audio substrate's lab, with no window: etudes played through the new
//! engine, to WAV.
//!
//! ```text
//! substrate-lab --list
//! substrate-lab --render NAME out.wav       # NAME, or NAME:dry, or tour
//! substrate-lab --contact-sheet out.wav     # and out.txt beside it
//! substrate-lab --cost                      # what playing costs
//! ```
//!
//! Neither writes over a file that is there.

mod barrage;
mod black_metal;
mod breakcore;
mod breakcore_two;
mod cost;
mod dark_band;
mod blackout;
mod drop;
mod dubstep;
mod etudes;
mod gaze_band;
mod industrial_band;
mod kick_riser;
mod melodic_band;
mod metal;
mod metal_break;
mod metal_hits;
mod sheet;
mod thall;
mod tour;
mod trap;
mod treatments;
mod war_band;
mod witch_band;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "substrate-lab --list | --render NAME[:dry] OUT.wav | --contact-sheet OUT.wav | --cost";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["--list"] => {
            list();
            Ok(())
        }
        ["--render", "tour", out] => tour::write(Path::new(out)).map(|lines| {
            println!("{}", tour::HEADER);
            for l in lines {
                println!("{}\t{}\t{:.3}\t{:.3}", l.name, l.kind, l.start, l.duration);
            }
        }),
        ["--render", name, out] => render(name, Path::new(out)),
        ["--contact-sheet", out] => contact_sheet(Path::new(out)),
        ["--cost"] => cost::report().map(|lines| {
            for l in lines {
                println!("{l}");
            }
        }),
        _ => Err(USAGE.to_string()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("substrate-lab: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The etudes, then every preset of the catalogue: its kind, shape and
/// role, its hit kinds, and each port (unit, range, default, rate, scope,
/// roles).
fn list() {
    println!("etudes:");
    for e in etudes::ETUDES {
        println!("  {}\t{}", e.name, e.says);
    }
    println!("presets:");
    for e in instruments::node::catalogue() {
        println!(
            "  {}\t{}\t{}\t{:?}\t{}",
            e.name(),
            e.kind(),
            e.shape(),
            e.role(),
            e.says()
        );
        println!("    hits: {}", e.hits().join(", "));
        for p in e.ports() {
            println!("    port {}", instruments::node::catalogue::describe(p));
        }
    }
}

fn render(name: &str, out: &Path) -> Result<(), String> {
    let (name, dry) = match name.strip_suffix(":dry") {
        Some(n) => (n, true),
        None => (name, false),
    };
    let etude = etudes::named(name).ok_or_else(|| format!("no etude {name} (--list)"))?;
    let samples = sheet::whole(etude, dry)?;
    sheet::write_new(out, &samples)?;
    println!(
        "{}: {:.1} s",
        out.display(),
        samples.len() as f32 / 2.0 / etudes::RATE as f32
    );
    Ok(())
}

fn contact_sheet(out: &Path) -> Result<(), String> {
    let (_, rows) = sheet::sheet(etudes::ETUDES, out)?;
    println!("{}", sheet::HEADER);
    for r in &rows {
        println!("{}", r.line());
    }
    println!("{} and {}", out.display(), sheet::table_path(out).display());
    Ok(())
}
