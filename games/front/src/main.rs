use board::{Setup, run};
use engine::geo::{Projection, Side};
use front::bots::Style;
use front::evidence::{self, Ask};
use front::game::Front;
use front::layer::BOUNDS;
use front::screen::{TABLE, THEME};
use front::sim::Rules;
use window::{Launch, Seeded};

/// A first war, as the pictures of it are taken.
const TOUR: &str = include_str!("tour.txt");

/// With no arguments, the game. `--seed N` picks its war; `--shots DIR`,
/// `--bench` and `--script WxH` are the kit's.
///
/// Without a window: `--evidence [--from SEED] [--seeds N] [--only e1,e2]
/// [--rule name=value]...`, or `--story SEED`.
fn main() -> Result<(), String> {
    let mut launch = Launch::from_env(Seeded::Yes)?;
    let mut ask = Ask {
        rules: Rules::default(),
        from: 1000,
        seeds: 24,
        only: None,
        cases: 8,
    };
    let (mut proof, mut told, mut rest) = (false, None, Vec::new());
    let mut args = std::mem::take(&mut launch.args).into_iter();
    while let Some(arg) = args.next() {
        let mut next = || args.next().ok_or_else(|| format!("{arg} wants a value"));
        let number = |s: String| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
        match arg.as_str() {
            "--evidence" => proof = true,
            "--from" => ask.from = number(next()?)?,
            "--seeds" => ask.seeds = number(next()?)?,
            "--only" => ask.only = Some(next()?),
            "--cases" => ask.cases = number(next()?)? as usize,
            "--rule" => ask.rules = ask.rules.with(&next()?)?,
            "--story" => told = Some(number(next()?)?),
            _ => rest.push(arg),
        }
    }
    launch.args = rest;
    if let Some(seed) = told {
        return evidence::story(
            &ask.rules,
            seed,
            [Style::Hammer, Style::Spear, Style::Jackal, Style::Planner],
            100,
        );
    }
    if proof {
        return evidence::run(&ask);
    }
    let seed = launch.seed::<u64>()?.unwrap_or(36);
    let setup = Setup {
        view: Side {
            zoom: 3.35,
            ..Side::new(Projection::Lambert, 48.5, 14.0)
        },
        zoom: [2.9, 6.5],
        bounds: Some([61.0, 36.0, -9.0, 43.0]),
        close: Some(BOUNDS),
        style: TABLE,
        theme: THEME,
        tour: TOUR,
        ..Setup::new("front", "FRONT")
    };
    run(setup, &launch, || Front::new(seed))
}
