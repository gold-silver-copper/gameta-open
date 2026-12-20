use celtic::{Knotwork, Newgrange, Ogham};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("ogham") => engine::run_args::<Ogham>(args.skip(1)),
        Some("newgrange") => engine::run_args::<Newgrange>(args.skip(1)),
        Some("knotwork") => engine::run_args::<Knotwork>(args.skip(1)),
        _ => engine::run_args::<Knotwork>(args),
    }
}
