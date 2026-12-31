//! `collapse`: the game. `collapse --evidence` plays many centuries with bots and prints what they
//! show; `--seeds N`, `--first N`, `--parts 1,2`, `--set rule=value` change what is
//! measured, and `--story SEED` tells one century instead.

use collapse::evidence::{Plan, report, story};
use collapse::sim::Rules;

fn evidence(args: &[String]) -> Result<(), String> {
    let mut told = None;
    let mut plan = Plan {
        first: 1000,
        seeds: 200,
        rules: Rules::default(),
        parts: Vec::new(),
    };
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{pair:?} needs a value"));
        };
        let whole = || {
            value
                .parse::<u64>()
                .map_err(|e| format!("{flag} {value}: {e}"))
        };
        match flag.as_str() {
            "--story" => told = Some(whole()?),
            "--seeds" => plan.seeds = whole()?,
            "--first" => plan.first = whole()?,
            "--parts" => plan.parts = value.split(',').filter_map(|p| p.parse().ok()).collect(),
            "--set" => {
                let (name, number) = value.split_once('=').ok_or("--set takes rule=value")?;
                let number = number.parse().map_err(|e| format!("{value}: {e}"))?;
                if !plan.rules.set(name, number) {
                    return Err(format!("there is no rule {name}"));
                }
            }
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    let text = match told {
        Some(seed) => story(seed, &plan.rules),
        None => report(&plan),
    };
    println!("{text}");
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((flag, rest)) if flag == "--evidence" => evidence(rest),
        _ => Err("only --evidence yet".into()),
    }
}
