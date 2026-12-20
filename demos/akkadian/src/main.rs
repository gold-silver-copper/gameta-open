use akkadian::{Ishtar, MulApin, Stele};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("ishtar") => engine::run_args::<Ishtar>(args.skip(1)),
        Some("mulapin") => engine::run_args::<MulApin>(args.skip(1)),
        Some("stele") => engine::run_args::<Stele>(args.skip(1)),
        _ => engine::run_args::<Stele>(args),
    }
}
