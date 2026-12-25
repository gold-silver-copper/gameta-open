//! Plain faults in songs as they are played: `faults FROM TO`.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (from, to) = (args.first().copied().unwrap_or(41_000), args.get(1).copied().unwrap_or(41_060));
    let mut sums: BTreeMap<(String, &str), (usize, Vec<String>)> = BTreeMap::new();
    let mut songs: BTreeMap<String, (usize, f64, f64)> = BTreeMap::new();
    for genre in vau::GENRES {
        for n in from..to {
            let p = match vau::piece(genre, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {genre} {n}: {e}");
                    continue;
                }
            };
            let style = format!("{genre}/{}", vau::style(genre, n).unwrap_or_default());
            let secs = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
            let s = songs.entry(style.clone()).or_insert((0, f64::MAX, 0.0));
            *s = (s.0 + 1, s.1.min(secs), s.2.max(secs));
            let mut say = |what: &'static str, at: f64, of: String| {
                let e = sums.entry((style.clone(), what)).or_default();
                e.0 += 1;
                if e.1.len() < 4 {
                    e.1.push(format!("{n}:{:.0} {of}", at + 1.0));
                }
            };
            let end = p.score.chart.end.to_f64();
            let bars = end.floor() as usize;
            let mut heard = vec![0usize; bars + 1];
            let mut low = vec![0usize; bars + 1];
            for b in &p.beats {
                let k = b.at as usize;
                if let Some(h) = heard.get_mut(k) {
                    *h += 1;
                }
                if matches!(b.what, Sound::Note(x) if x < 45.0) || b.what == Sound::Kick {
                    if let Some(h) = low.get_mut(k) {
                        *h += 1;
                    }
                }
            }
            // (A held note is heard after its bar: three struck bars empty.)
            for w in 0..bars.saturating_sub(4) {
                if heard[w..w + 4].iter().all(|x| *x == 0) && (w == 0 || heard[w - 1] > 0) {
                    say("nothing struck for 4 bars", w as f64, String::new());
                }
            }
            for s in &p.score.chart.sections {
                let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                if b - a < 8.0 {
                    continue;
                }
                let role = s.name;
                let mut who: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
                for x in p.beats.iter().filter(|x| x.at >= a - 1e-6 && x.at < b - 1e-6) {
                    let q = (((x.at - a) / (b - a) * 4.0) as usize).min(3);
                    who.entry(&x.who).or_default()[q] += 1;
                }
                for (w, q) in &who {
                    // (Struck a good deal, and then not at all for half of it.)
                    if q[0] + q[1] >= 8 && q[2] + q[3] == 0 && !role.starts_with("close") {
                        say("falls silent halfway", a, format!("{role} {w} {q:?}"));
                    }
                }
                if role.starts_with("full") && !genre.starts_with("dungeon") && !genre.starts_with("baroque") {
                    let (x, y) = (a.ceil() as usize, (b.floor() as usize).min(bars));
                    let none = low[x..y].iter().filter(|v| **v == 0).count();
                    if none * 2 > y - x {
                        say("a drop with no low end", a, format!("{role} {none} of {} bars", y - x));
                    }
                }
            }
        }
    }
    for (s, (n, a, b)) in songs {
        println!("SONGS {s} {n}, {a:.0}..{b:.0} s");
    }
    for ((s, what), (n, ex)) in sums {
        println!("FAULT {s}: {what} x{n} {ex:?}");
    }
}
