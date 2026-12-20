use sumerian::{Cuneiform, UrukSeal, Ziggurat};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("ziggurat") => engine::run_args::<Ziggurat>(args.skip(1)),
        Some("uruk-seal") => engine::run_args::<UrukSeal>(args.skip(1)),
        Some("cuneiform") => engine::run_args::<Cuneiform>(args.skip(1)),
        _ => engine::run_args::<Cuneiform>(args),
    }
}
