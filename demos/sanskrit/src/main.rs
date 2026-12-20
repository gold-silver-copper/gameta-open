use engine::run_args;
use sanskrit::{Akshara, Nakshatra, SriYantra};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("akshara") => run_args::<Akshara>(args.skip(1)),
        Some("nakshatra") => run_args::<Nakshatra>(args.skip(1)),
        Some("sri-yantra") => run_args::<SriYantra>(args.skip(1)),
        Some(x) if !x.starts_with('-') => {
            eprintln!("Unknown demo {x}: choose sri-yantra, akshara or nakshatra");
            std::process::exit(2);
        }
        _ => run_args::<SriYantra>(args),
    }
}
