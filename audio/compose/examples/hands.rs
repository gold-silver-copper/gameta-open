//! Scratch: how alike the choices of two songs are, by how far apart their
//! numbers are, against independent dice.
use compose::vau::{self, chance};
use std::collections::HashMap;
type Song = (String, HashMap<(String, usize), (usize, usize)>);
fn main() {
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(400);
    for (way, far) in [("as it is", 0u64), ("own order", 1), ("own order, neighbours 3 apart", 4)] {
        chance::FAR.store(far, std::sync::atomic::Ordering::Relaxed);
        for g in vau::GENRES {
            let mut lost = 0;
            let songs: Vec<Option<Song>> = (0..count).map(|n| {
                chance::DRAWN.with(|d| d.borrow_mut().clear());
                let page = vau::page(g, n);
                if page.is_err() { lost += 1; return None; }
                let mut nth: HashMap<String, usize> = HashMap::new();
                let drawn = chance::DRAWN.with(|d| d.borrow().clone());
                let of = drawn.into_iter().filter(|d| d.2 > 1).map(|(c, k, m)| {
                    let i = nth.entry(c.clone()).or_default(); *i += 1;
                    ((c, *i), (k, m))
                }).collect();
                Some((vau::style(g, n).unwrap_or_default(), of))
            }).collect();
            for (what, same) in [("any two", false), ("one style", true)] {
                let mut row = Vec::new();
                let (mut twins, mut pairs, mut most) = (0, 0, (0.0f64, 0, 0));
                for d in 1..=15usize {
                    let (mut agree, mut fair) = (0.0, 0.0);
                    for n in 0..songs.len() - d {
                        let (Some(a), Some(b)) = (&songs[n], &songs[n + d]) else { continue };
                        if same && a.0 != b.0 { continue }
                        let (mut yes, mut all, mut by) = (0.0, 0.0, 0.0);
                        for (key, (k, m)) in &a.1 {
                            if let Some((l, o)) = b.1.get(key) && m == o { all += 1.0; by += 1.0 / *m as f64; if k == l { yes += 1.0; } }
                        }
                        agree += yes; fair += by;
                        if d <= 10 && all >= 10.0 { pairs += 1; let x = yes / all; if x >= 0.5 { twins += 1; } if x > most.0 { most = (x, n, n + d); } }
                    }
                    row.push(if fair > 0.0 { format!("{:.2}", agree / fair) } else { "-".into() });
                }
                println!("HANDS {way} | {g} | {what} | {} | half alike {twins} of {pairs}, most {:.2} ({} and {}) | refused {lost}", row.join(" "), most.0, most.1, most.2);
            }
        }
    }
}
