//! Scratch: every song's page, as a number, and who of the new strings is on it.
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    for g in compose::vau::GENRES {
        for n in 0..count {
            let p = match compose::vau::piece(g, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {g} {n} {e}");
                    continue;
                }
            };
            let mut h = DefaultHasher::new();
            p.page.hash(&mut h);
            let style = compose::vau::style(g, n).unwrap_or_default();
            println!("PAGE {g} {n} {style} {:016x}", h.finish());
            for l in p.page.lines() {
                let words = |c: char| !(c.is_alphanumeric() || c == '-');
                if l.split(words).any(|w| ["kora", "koto", "sitar", "tanpura", "tumbao-bass"].contains(&w)) {
                    println!("WHO {g} {n} {style} | {}", l.trim().chars().take(150).collect::<String>());
                }
            }
        }
    }
}
