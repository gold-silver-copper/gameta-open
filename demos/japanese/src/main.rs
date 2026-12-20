use japanese::{Kintsugi, Kumiko, Ukiyo};
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        Some("kumiko") => engine::run_args::<Kumiko>(args.skip(1)),
        Some("ukiyo") => engine::run_args::<Ukiyo>(args.skip(1)),
        Some("kintsugi") => engine::run_args::<Kintsugi>(args.skip(1)),
        _ => engine::run_args::<Kintsugi>(args),
    }
}
