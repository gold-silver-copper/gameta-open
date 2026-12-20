use latin::{Lapidaria, Oculus, Tessera};

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("tessera") => engine::run_args::<Tessera>(args.skip(1)),
        Some("oculus") => engine::run_args::<Oculus>(args.skip(1)),
        Some("lapidaria") => engine::run_args::<Lapidaria>(args.skip(1)),
        _ => engine::run_args::<Lapidaria>(args),
    }
}
