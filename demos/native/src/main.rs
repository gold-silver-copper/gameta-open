fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("wampum") => engine::run_args::<native::Wampum>(args.skip(1)),
        Some("formline") => engine::run_args::<native::Formline>(args.skip(1)),
        Some("petroglyph") => engine::run_args::<native::Petroglyph>(args.skip(1)),
        _ => engine::run_args::<native::Petroglyph>(args),
    }
}
