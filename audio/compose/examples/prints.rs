//! Scratch: of every song what is written, and who plays when: to the hair, and
//! by the sixteenth it is nearest (a swing moves nobody as far as the next).
use compose::pattern::score::{Part, Voice as _};
use std::hash::{DefaultHasher, Hash, Hasher};
fn h(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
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
            let g = g.replace(' ', "_");
            let swing = p.page.split("(swing ").nth(1).and_then(|t| t.split(')').next()).unwrap_or("50").to_owned();
            println!(
                "SONG {g} {n} {} swing {swing} page {:016x} written {:016x}",
                compose::vau::style(&g.replace('_', " "), n).unwrap_or_default(),
                h(&p.page),
                h(&format!("{:?}", p.beats))
            );
            for (name, part) in p.score.parts() {
                let at: Vec<f64> = match part {
                    Part::Voiced { voice, .. } => voice.placed().iter().map(|n| n.0.to_f64()).collect(),
                    Part::Guitars(x) => x.notes.iter().map(|n| n.at.to_f64()).collect(),
                    Part::Wobble(x) => x.notes.iter().map(|n| n.at.to_f64()).collect(),
                    Part::Pads(x) => x.notes.iter().map(|n| n.at.to_f64()).collect(),
                    Part::Kit(x) => x.notes.iter().map(|n| n.at.to_f64()).collect(),
                    Part::Tape { tape, .. } => vec![h(&format!("{:?}", tape.phrases)) as f64],
                };
                let mut near: Vec<i64> = at.iter().map(|t| (t * 16.0).round() as i64).collect();
                near.sort_unstable();
                println!(
                    "PART {g} {n} {} {} {:016x} {:016x}",
                    name.replace(' ', "_"),
                    at.len(),
                    h(&format!("{at:?}")),
                    h(&format!("{near:?}"))
                );
            }
        }
    }
}
