//! Scratch: every song's score as a hash, and which free tunes have no octave.
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    use compose::vau;
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    for g in vau::GENRES {
        for n in 0..count {
            let Ok(page) = vau::page(g, n) else { println!("REFUSED {g} {n}"); continue };
            match vau::score("page", &page, vau::shelf) {
                Ok((score, said)) => {
                    let mut h = DefaultHasher::new();
                    format!("{score:?}").replace(", open: Line { points: [] }, struck: []", "").hash(&mut h);
                    println!("SEAT {g}/{} {n} {:016x}", vau::style(g, n).unwrap_or_default(), h.finish());
                    for s in said.iter().filter(|s| s.contains("has no octave")) { println!("WIDE {g} {n} {s}"); }
                }
                Err(e) => println!("REFUSED {g} {n} {e}"),
            }
        }
    }
}
