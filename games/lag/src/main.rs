use lag::app::{App, setup};
use lag::sim::evidence;
use window::{Launch, Seeded};

/// `lag [--seed N]` plays; `--shots DIR` plays the tour and keeps pictures;
/// `--evidence [GAMES [FIRST-SEED]]` prints what the headless games show.
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((first, rest)) = args.split_first()
        && first == "--evidence"
    {
        let number = |i: usize, or: u64| {
            rest.get(i)
                .map_or(Ok(or), |s| s.parse().map_err(|e| format!("{s}: {e}")))
        };
        println!(
            "{}",
            evidence::report(number(1, 1000)?, number(0, 120)? as usize)
        );
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--quick") {
        let n = |i: usize, or: u64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
        println!("{}", evidence::quick(n(2, 0), n(1, 48) as usize));
        return Ok(());
    }
    let launch = Launch::from_env(Seeded::Yes)?;
    let seed = match launch.seed::<u64>()? {
        Some(s) => s,
        None if launch.args.is_empty() => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |t| t.as_secs() % 1_000_000),
        None => 1,
    };
    board::run(setup(), &launch, || Ok(App::new(seed)))
}
