//! Scratch: who plays in these songs, on what, how high.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    for (style, n) in [("depressive", 14), ("atmospheric", 17)] {
        let p = vau::styled("black metal", style, n)?;
        println!("@@ ==== {style} {n}");
        let from = p.page.find("(players").unwrap_or(0);
        for l in p.page[from..].lines().take(16) {
            println!("@@ {l}");
        }
        let mut on = false;
        for l in p.page.lines() {
            on = l.contains("(phrase sound-of-") || on && l.starts_with("  ");
            if on {
                println!("@@ {l}");
            }
        }
        let bar = 240.0 / f64::from(p.score.chart.bpm.get());
        for s in &p.score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            let mut who: BTreeMap<&str, (f32, f32, usize)> = BTreeMap::new();
            for x in p
                .beats
                .iter()
                .filter(|x| x.at >= a - 0.01 && x.at < b - 0.01)
            {
                if let Sound::Note(m) = x.what {
                    let w = who.entry(&x.who).or_insert((m, m, 0));
                    *w = (w.0.min(m), w.1.max(m), w.2 + 1);
                }
            }
            println!("@@ {} {:.0}..{:.0} s {who:?}", s.name, a * bar, b * bar);
        }
    }
    Ok(())
}
