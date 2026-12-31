use front::bots::Style;
use front::evidence::{Ask, run, story};
use front::sim::Rules;

/// `--evidence [--from SEED] [--seeds N] [--only e1,e2] [--rule name=value]...`
/// or `--story SEED`.
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut ask = Ask {
        rules: Rules::default(),
        from: 1000,
        seeds: 24,
        only: None,
    };
    let (mut evidence, mut told) = (false, None);
    while let Some(arg) = args.next() {
        let mut next = || args.next().ok_or_else(|| format!("{arg} wants a value"));
        let number = |s: String| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
        match arg.as_str() {
            "--evidence" => evidence = true,
            "--from" => ask.from = number(next()?)?,
            "--seeds" => ask.seeds = number(next()?)?,
            "--only" => ask.only = Some(next()?),
            "--rule" => ask.rules = ask.rules.with(&next()?)?,
            "--story" => told = Some(number(next()?)?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if let Some(seed) = told {
        return story(
            &ask.rules,
            seed,
            [Style::Hammer, Style::Spear, Style::Jackal, Style::Planner],
            100,
        );
    }
    if evidence {
        return run(&ask);
    }
    Ok(())
}
