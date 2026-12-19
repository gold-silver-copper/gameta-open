//! Whether every song can be played: each world's seeds of a range written
//! and lowered (not rendered), and every one that is refused, with why.
//!
//! ```text
//! cargo run --release -p pattern --example plays -- FROM TO
//! ```

use pattern::breakcore::{self, BcSettings, World};
use pattern::draw::Takes;
use pattern::lower;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut range = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let (from, to) = (range.next().unwrap_or(0), range.next().unwrap_or(63));
    let mut refused = 0;
    for world in World::ALL {
        let mut here = Vec::new();
        for seed in from..=to {
            let set = BcSettings {
                world: Some(world),
                ..BcSettings::default()
            };
            let made = breakcore::breakcore(&Takes::of(seed), &set)
                .map_err(|e| format!("written: {e}"))
                .and_then(|score| {
                    lower::lower(&score)
                        .map(|_| ())
                        .map_err(|e| format!("lowered: {e}"))
                });
            if let Err(e) = made {
                println!("  {world:?} {seed}: {e}");
                here.push(seed);
            }
        }
        refused += here.len();
        println!("{world:?} {from}..{to}: refused {} {here:?}", here.len());
    }
    println!("refused in all: {refused}");
    ExitCode::SUCCESS
}
