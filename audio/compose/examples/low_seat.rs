//! Scratch: every page of living and dark, as a digest; tide's and dark's low players.
use std::hash::{Hash, Hasher};
fn main() {
    for (book, kind, many) in [("living", "", 400u64), ("breakcore", "dark", 60)] {
        for n in 93000..93000 + many {
            match compose::vau::page_as(book, kind, n) {
                Ok(p) => {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    p.hash(&mut h);
                    let style = p.split("(style ").nth(1).and_then(|s| s.split(')').next());
                    println!(
                        "PG {book} {n} {} {:016x}",
                        style.unwrap_or("dark"),
                        h.finish()
                    );
                }
                Err(e) => println!("PG {book} {n} ERR {e}"),
            }
        }
    }
}
