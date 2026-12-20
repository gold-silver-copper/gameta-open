//! How long the songs come out for the length asked: each world's seeds
//! at each length, in seconds, and its sections counted.
//!
//! ```text
//! cargo run --release -p pattern --example length -- FROM TO
//! ```

use pattern::breakcore::{self, BcField, BcSettings, World};
use pattern::draw::Takes;
use pattern::settings::{Settings, Value};

fn main() {
    let mut range = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let (from, to) = (range.next().unwrap_or(1), range.next().unwrap_or(4));
    let asked = [90.0, 120.0, 140.0, 170.0, 200.0, 240.0, 300.0, 360.0];
    println!("asked: {asked:?}");
    for world in World::ALL {
        for seed in from..=to {
            let mut row = Vec::new();
            for length in asked {
                let mut set = BcSettings {
                    world: Some(world),
                    ..BcSettings::default()
                };
                let said = match set.set(BcField::Length, Value::Number(length)) {
                    Err(e) => format!("set: {e}"),
                    Ok(()) => match breakcore::breakcore(&Takes::of(seed), &set) {
                        Ok(s) => {
                            let seconds = s.chart.end.to_f64() * 240.0 / s.chart.bpm.get();
                            format!("{seconds:.0}/{}", s.chart.sections.len())
                        }
                        Err(e) => format!("refused: {e}"),
                    },
                };
                row.push(said);
            }
            println!("{world:?} {seed}: {}", row.join("  "));
        }
    }
}
