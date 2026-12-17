//! The roads of many seeds as a table, no world made: what each day of a
//! journey is (its scenario, what it asks, its ground and the way it is
//! left), then how often each scenario was met.
//!
//! `cargo run -p gunfight-sim --example roads -- [FIRST] [COUNT]`
#![expect(clippy::print_stdout, reason = "a table for a reader")]

use std::collections::BTreeMap;

use gunfight_sim::campaign::journey;

fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<u32>().ok());
    let (first, count) = (args.next().unwrap_or(1), args.next().unwrap_or(12));
    let mut met: BTreeMap<(u8, &str), u32> = BTreeMap::new();
    println!("| seed | out | day | scenario | place | asks | ground | in, out |");
    println!("|---|---|---|---|---|---|---|---|");
    for seed in first..first.saturating_add(count) {
        let j = journey(seed);
        for d in &j.days {
            let ground = match d.building() {
                Some(b) => format!("{} storeys {}", d.floors, if b.down { "down" } else { "up" }),
                None => format!("{:?}: {}", d.shape, d.sites.join(", ")),
            };
            println!(
                "| {seed} | {} | {} | {} | {} | {} | {ground} | {}, {} |",
                j.way.name(),
                d.number,
                d.scenario.title,
                d.scenario.place,
                d.order(),
                d.frame.heading.name(),
                d.leaves().name(),
            );
            *met.entry((d.number, d.scenario.title)).or_default() += 1;
        }
    }
    println!("\n| day | scenario | of {count} |\n|---|---|---|");
    for ((day, title), n) in met {
        println!("| {day} | {title} | {n} |");
    }
}
