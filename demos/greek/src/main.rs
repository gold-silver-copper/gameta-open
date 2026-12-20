use greek::{Antikythera, Meander, Parthenon};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("antikythera") => engine::run_args::<Antikythera>(args.skip(1)),
        Some("parthenon") => engine::run_args::<Parthenon>(args.skip(1)),
        Some("meander") => engine::run_args::<Meander>(args.skip(1)),
        _ => engine::run_args::<Meander>(args),
    }
}
