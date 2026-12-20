use chinese::{Dougong, Oracle, ShanShui};

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("oracle") => engine::run_args::<Oracle>(args.skip(1)),
        Some("dougong") => engine::run_args::<Dougong>(args.skip(1)),
        Some("shanshui") => engine::run_args::<ShanShui>(args.skip(1)),
        Some(name) if !name.starts_with('-') => {
            eprintln!("unknown demo {name}; choose shanshui, oracle or dougong");
            std::process::exit(2);
        }
        _ => engine::run_args::<ShanShui>(args),
    }
}
