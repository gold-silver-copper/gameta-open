//! Scratch: a print of every song's score, page and lights, and its time.
use std::hash::{DefaultHasher, Hash, Hasher};
/// Without the number a score was given as it was made, and what carries it.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut left = s;
    while let Some(at) = [" id: ", " score: "]
        .iter()
        .filter_map(|w| left.find(w).map(|k| k + w.len()))
        .min()
    {
        out.push_str(&left[..at]);
        left = left[at..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out + left
}

fn main() {
    let count: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(10);
    for g in compose::vau::GENRES {
        let (mut all, mut took) = (DefaultHasher::new(), Vec::new());
        for n in 0..count {
            let t = std::time::Instant::now();
            let p = match compose::vau::piece(g, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {g} {n} {e}");
                    continue;
                }
            };
            took.push(t.elapsed().as_secs_f64() * 1e3);
            let mut h = DefaultHasher::new();
            let h_text = format!(
                "{:?} {:?} {} {:?} {:?}",
                p.score, p.beats, p.page, p.lit, p.steps
            );
            plain(&h_text).hash(&mut h);
            let h = h.finish();
            h.hash(&mut all);
            println!(
                "PRINT {g} {n} {} {h:016x}",
                compose::vau::style(g, n).unwrap_or_default()
            );
            let mut s = DefaultHasher::new();
            plain(&format!("{:?} {:?}", p.score, p.beats)).hash(&mut s);
            println!(
                "NOTES {g} {n} {} {:016x} {}",
                compose::vau::style(g, n).unwrap_or_default(),
                s.finish(),
                if p.page.contains("(meter 3/4)") {
                    "3/4"
                } else if p.page.contains("(meter 7/8)") {
                    "7/8"
                } else {
                    "4/4"
                }
            );
        }
        took.sort_by(f64::total_cmp);
        println!("ALL {g} {:016x}", all.finish());
        println!(
            "TIME {g} median {:.1} ms, most {:.1}",
            took[took.len() / 2],
            took[took.len() - 1]
        );
    }
}
