//! Scratch: a print of every song's score, page and lights, and its time.
use std::hash::{DefaultHasher, Hash, Hasher};
/// All a score holds, without its running number: that counts the scores this
/// program has made, and says nothing of the song.
fn held(s: &compose::pattern::score::Score) -> String {
    let all = format!("{s:?}");
    let end = all.rfind(", id: ").expect("a score has a number");
    // (A number that the bow's model has now and had not before: of no song.)
    all[..end]
        .replace("dips: 0.5, ", "")
        .replace("dips: 0.6, ", "")
        .replace("own_echo: None, ", "")
        .replace("pan: None, wide: None, ", "")
        .replace(", echoes: []", "")
        .replace(
            "echo_time: Line { points: [] }, echo_back: Line { points: [] }, ",
            "",
        )
}

fn main() {
    kinds();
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
            format!(
                "{} {:?} {} {:?} {:?}",
                held(&p.score),
                p.beats,
                p.page,
                p.lit,
                p.steps
            )
            .hash(&mut h);
            let h = h.finish();
            h.hash(&mut all);
            println!(
                "PRINT {g} {n} {} {h:016x}",
                compose::vau::style(g, n).unwrap_or_default()
            );
            let mut s = DefaultHasher::new();
            format!("{} {:?}", held(&p.score), p.beats).hash(&mut s);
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

fn kinds() {
    use synth::instruments::node::sounds::{Draw, all};
    let word = |s: &str| s.replace(',', "").replace(' ', "-");
    for (row, draws) in all() {
        for (k, d) in draws.iter().enumerate() {
            match d {
                Draw::Word(w, a, b) => println!(
                    "KIND {} {k} - {w} {:08x} {:08x}",
                    word(row),
                    a.to_bits(),
                    b.to_bits()
                ),
                Draw::Of(all) => {
                    for (n, (kind, line)) in all.iter().enumerate() {
                        for (i, (w, a, b)) in line.iter().enumerate() {
                            println!(
                                "KIND {} {k} {n}/{} {} {i} {w} {:08x} {:08x}",
                                word(row),
                                all.len(),
                                word(kind),
                                a.to_bits(),
                                b.to_bits()
                            );
                        }
                    }
                }
            }
        }
    }
}
