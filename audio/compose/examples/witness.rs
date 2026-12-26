//! Scratch: the tunes of melodic 98600 to 98631, by the old dice and the new.
use compose::vau::{self, chance};
fn main() {
    for old in [true, false] {
        chance::OLD.store(old, std::sync::atomic::Ordering::Relaxed);
        let mut outlines: Vec<(u64, String, String)> = Vec::new();
        for n in 98_600..98_632u64 {
            let p = match vau::styled("breakcore", "melodic", n) { Ok(p) => p, Err(e) => { println!("WIT refused {n} {}", &e[..e.len().min(120)]); continue } };
            let at = p.page.find("(phrase motif").unwrap_or(0);
            let mut deep = 0; let mut end = at;
            for (i, c) in p.page[at..].char_indices() { match c { '(' => deep += 1, ')' => { deep -= 1; if deep == 0 { end = at + i + 1; break } } _ => {} } }
            let tune = p.page[at..end].split_whitespace().collect::<Vec<_>>().join(" ");
            let ds: Vec<i64> = tune.split('(').filter_map(|x| x.split(' ').next()?.parse().ok()).collect();
            let outline = ds.windows(2).map(|w| match (w[1] - w[0]).signum() { 1 => 'u', -1 => 'd', _ => '=' }).collect::<String>();
            if n < 98_606 { println!("WIT {} {n} {outline} {tune}", if old { "OLD" } else { "NEW" }); }
            outlines.push((n, outline, tune));
        }
        for d in 1..=9 {
            let of: Vec<_> = outlines.iter().flat_map(|a| outlines.iter().filter(move |b| b.0 == a.0 + d).map(move |b| (a, b))).collect();
            println!("WIT {} {d} apart: same outline {} of {}", if old { "OLD" } else { "NEW" }, of.iter().filter(|(a, b)| a.1 == b.1).count(), of.len());
        }
    }
}
