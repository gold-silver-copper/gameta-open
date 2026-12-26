//! Scratch: what every song in a short metre sings, for the count of what moves.
use compose::vau::{self, Sound};
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(100);
    for g in vau::GENRES {
        for n in 0..count {
            let Ok(p) = vau::piece(g, n) else { println!("SUNG {g} {n} refused"); continue };
            let meter = p.page.split("(meter ").nth(1).and_then(|t| t.split(')').next()).unwrap_or("1").to_owned();
            if meter == "1" { continue; }
            let mut by: std::collections::BTreeMap<String, Vec<(i64, i64)>> = Default::default();
            for b in &p.beats {
                let what = match b.what { Sound::Note(x) => (x * 100.0) as i64, Sound::Kick => -1, Sound::Snare => -2, _ => -3 };
                by.entry(b.who.to_string()).or_default().push(((b.at * 4096.0).round() as i64, what));
            }
            let mut h = DefaultHasher::new();
            format!("{by:?}").hash(&mut h);
            let mut pitches: Vec<i64> = by.values().flatten().map(|x| x.1).collect();
            pitches.sort_unstable();
            let mut q = DefaultHasher::new();
            pitches.hash(&mut q);
            println!("SUNG {g}/{} {n} meter {meter} notes {} {:016x} same-notes {:016x}", vau::style(g, n).unwrap_or_default(), p.beats.len(), h.finish(), q.finish());
        }
    }
}
