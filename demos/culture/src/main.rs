fn usage() {
    println!("culture PIECE [ARGS...]\n\npieces:");
    for p in &culture::PIECES {
        println!("  {}", p.key);
    }
}

fn main() {
    let mut args = match engine::args() {
        Ok(args) => args.into_iter(),
        Err(e) => {
            eprintln!("culture: {e}");
            return;
        }
    };
    let Some(name) = args.next() else {
        usage();
        return;
    };
    if matches!(name.as_str(), "-h" | "--help" | "--list") {
        usage();
        return;
    }
    let Some(piece) = culture::PIECES.iter().find(|p| p.key == name) else {
        eprintln!("culture: unknown piece {name}");
        usage();
        std::process::exit(2);
    };
    let rest: Vec<String> = args.collect();
    (piece.run)(rest.into_iter());
}
