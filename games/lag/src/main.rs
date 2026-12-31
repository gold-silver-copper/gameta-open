use lag::sim::evidence;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let number = |s: &str| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
    match args.as_slice() {
        ["--evidence"] => println!("{}", evidence::report(1000, 120)),
        ["--evidence", games] => println!("{}", evidence::report(1000, number(games)? as usize)),
        ["--evidence", games, first] => {
            println!(
                "{}",
                evidence::report(number(first)?, number(games)? as usize)
            );
        }
        other => return Err(format!("unknown arguments {other:?}")),
    }
    Ok(())
}
