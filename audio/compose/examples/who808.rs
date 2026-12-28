//! Scratch: which of the long 808s each song's page hires, and as whom.
use compose::vau::{self, GENRES};
fn main() {
    let six = ["long-808", "808-spinz", "808-glide", "808-zay", "808-blown", "808-screw"];
    for g in GENRES {
        for n in 1..101 {
            let Ok(p) = vau::piece(g, n) else { continue };
            let mut on: Vec<String> = Vec::new();
            for l in p.page.lines() {
                for w in six {
                    let hit = l.match_indices(w).any(|(k, _)| l[k + w.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-')));
                    if hit { on.push(format!("{w}: {}", l.trim().chars().take(110).collect::<String>())); }
                }
            }
            if !on.is_empty() { println!("HIRES {}-{n} | {}", g.replace(' ', "-"), on.join(" | ")); }
        }
    }
}
