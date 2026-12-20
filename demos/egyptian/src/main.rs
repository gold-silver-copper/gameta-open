use egyptian::{Cartouche, Duat, Karnak};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("karnak") => engine::run_args::<Karnak>(args.skip(1)),
        Some("duat") => engine::run_args::<Duat>(args.skip(1)),
        Some("cartouche") => engine::run_args::<Cartouche>(args.skip(1)),
        _ => engine::run_args::<Cartouche>(args),
    }
}
