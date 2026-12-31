//! `collapse`: the game. `--shots DIR` plays a tour of it and saves pictures.
//! `collapse --evidence` plays many centuries with bots and prints what they
//! show; `--seeds N`, `--first N`, `--parts 1,2`, `--set rule=value` change what is
//! measured, and `--story SEED` tells one century instead.

use board::{Setup, Style, Theme};
use collapse::evidence::{Plan, report, story};
use collapse::game::{Game, TICKS};
use collapse::sim::Rules;
use engine::geo::{Projection, Side};
use window::{Launch, Seeded};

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

/// The tour `--shots` takes: the title, the lessons, a crisis, the dig.
const TOUR: &str = "\
frames 30
shot 1-title
cursor #Begin_the_century
mouse tap left
frames 60
shot 2-first-year
cursor @35.4,33.9
mouse tap left
frames 6
shot 3-court
cursor #Write_a_tablet
mouse tap left
frames 6
shot 4-tablet
cursor #Press_your_seal
mouse tap left
frames 6
key tap Enter
frames 6
key tap Enter
frames 40
status
shot 5-answered
key tap Enter
frames 2
key tap Enter
frames 2
key tap Enter
frames 60
status
shot 6-years
key tap KeyH
frames 4
shot 7-help
key tap Escape
frames 2
";

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::Yes)?;
    if let Some((flag, rest)) = launch.args.split_first()
        && flag == "--evidence"
    {
        return evidence(rest);
    }
    let seed = match launch.seed::<u64>()? {
        Some(seed) => seed,
        None if window::scripted() || launch.args.iter().any(|a| a == "--shots") => 7,
        None => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(7, |t| t.as_secs() % 1_000_000),
    };
    // The century passes year by year under the tour's keys, then the dig.
    let years = "key tap Enter\nframes 1\n".repeat(48);
    let tour = format!(
        "{TOUR}{years}frames 60\nstatus\nshot 8-crisis\n{years}{years}frames 30\nstatus\nshot 9-dig\ncursor #Dig_out_the_rest\nmouse tap left\nframes 20\nshot 10-found\ncursor #Close_the_dig:_what_was_it_worth?\nmouse tap left\nframes 6\nshot 11-verdict\nstatus\n"
    );
    let mut view = Side::new(Projection::Lambert, 35.0, 32.5);
    view.zoom = 3.55;
    let setup = Setup {
        view,
        zoom: [2.8, 6.0],
        bounds: Some([42.0, 28.0, 19.0, 46.0]),
        close: Some([46.0, 24.0, 12.0, 54.0]),
        ticks: TICKS,
        style: Style::CLAY,
        theme: Theme::CLAY,
        tour: tour.leak(),
        ..Setup::new("collapse", "COLLAPSE")
    };
    board::run(setup, &launch, || Ok(Game::new(seed)))
}
