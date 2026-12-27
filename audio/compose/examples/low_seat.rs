//! Scratch: every page of living and dark, as a digest; tide's and dark's low players.
use std::hash::{Hash, Hasher};
fn main() {
    for (book, kind, many) in [("living", "", 400u64), ("breakcore", "dark", 60)] {
        for n in 93000..93000 + many {
            let made = if kind.is_empty() {
                compose::vau::page(book, n)
            } else {
                compose::vau::page_as(book, kind, n)
            };
            match made {
                Ok(p) => {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    p.hash(&mut h);
                    let style = p.split("(style ").nth(1).and_then(|s| s.split(')').next());
                    println!(
                        "PG {book} {n} {} {:016x}",
                        style.unwrap_or("dark"),
                        h.finish()
                    );
                    // (Who sits low, and how loud.)
                    let one = p.split_whitespace().collect::<Vec<_>>().join(" ");
                    for seat in ["(contra ", "(sub ", "(bass "] {
                        let from = one.find("(players").unwrap_or(0);
                        if let Some(i) = one[from..].find(seat) {
                            println!(
                                "LOW {book} {n} {} {}",
                                style.unwrap_or("dark"),
                                one[from + i..].chars().take(60).collect::<String>()
                            );
                        }
                    }
                }
                Err(e) => println!("PG {book} {n} ERR {e}"),
            }
        }
    }
}
