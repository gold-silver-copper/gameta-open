//! Scratch: every song's score as a hash, and which free tunes have no octave.
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    use compose::vau;
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    for g in vau::GENRES {
        for n in 0..count {
            let Ok(page) = vau::page(g, n) else { println!("REFUSED {g} {n}"); continue };
            let but: Vec<String> = page.lines().map(|l| match l.split_once("(lead ").and_then(|(a, b)| Some((a, b.split_once("(level ")?))) {
                Some((a, (b, c))) => format!("{a}(lead {b}{}", c.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')),
                None => l.to_owned(),
            }).collect();
            let mut h = DefaultHasher::new();
            but.hash(&mut h);
            println!("TEXT {g}/{} {n} {:016x}", vau::style(g, n).unwrap_or_default(), h.finish());
            match vau::score("page", &page, vau::shelf) {
                Ok((score, said)) => {
                    let mut h = DefaultHasher::new();
                    plain(&format!("{score:?}").replace(", turned: []", "").replace(", turns: Turns { force: [], place: [], vibrato: [] }", "")).hash(&mut h);
                    println!("SEAT {g}/{} {n} {:016x}", vau::style(g, n).unwrap_or_default(), h.finish());
                    for s in said.iter().filter(|s| s.contains("has no octave")) { println!("WIDE {g} {n} {s}"); }
                }
                Err(e) => println!("REFUSED {g} {n} {e}"),
            }
        }
    }
}

/// Without the serial numbers, which count the scores made before it.
fn plain(s: &str) -> String {
    // (A cellist knows how long a bar is, and did not.)
    let s: String = s.split(", bar: ").enumerate().map(|(k, x)| match k {
        0 => x,
        _ => x.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | 'e' | '-')),
    }).collect();
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(i) = [", id: ", " score: "].iter().filter_map(|w| rest.find(w).map(|i| i + w.len())).min() {
        out.push_str(&rest[..i]);
        rest = rest[i..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out.push_str(rest);
    out
}
