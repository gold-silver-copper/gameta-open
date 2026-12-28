//! Scratch: a print of every song's score, page and lights, and its time.
use std::hash::{DefaultHasher, Hash, Hasher};
/// All a score holds.
fn held(s: &compose::pattern::score::Score) -> String {
    format!("{s:?}")
}

fn main() {
    by_hand();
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

fn print(x: &str) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}
fn by_hand() {
    let songs = [
        (
            "debt-collector",
            include_str!("../songs/hand/debt-collector.vau"),
        ),
        (
            "event-horizon",
            include_str!("../songs/hand/event-horizon.vau"),
        ),
        (
            "glass-apartment",
            include_str!("../songs/hand/glass-apartment.vau"),
        ),
        (
            "glass-engine",
            include_str!("../songs/hand/glass-engine.vau"),
        ),
        ("iron-tide", include_str!("../songs/hand/iron-tide.vau")),
        (
            "kept-stumble",
            include_str!("../songs/hand/kept-stumble.vau"),
        ),
        ("lamp-river", include_str!("../songs/hand/lamp-river.vau")),
        (
            "nine-winters",
            include_str!("../songs/hand/nine-winters.vau"),
        ),
        ("paper-lungs", include_str!("../songs/hand/paper-lungs.vau")),
        ("razor-psalm", include_str!("../songs/hand/razor-psalm.vau")),
        (
            "the-toll-road",
            include_str!("../songs/hand/the-toll-road.vau"),
        ),
        ("torn-open", include_str!("../songs/hand/torn-open.vau")),
    ];
    for (name, page) in songs {
        let song = compose::vau::song(name, page, compose::vau::shelf)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let (score, _) = compose::vau::play::score(&song).unwrap();
        println!("HAND {name} all {:016x}", print(&format!("{score:?}")));
        println!(
            "HAND {name} chart {:016x}",
            print(&format!("{:?}", score.chart))
        );
        for (k, (part, what)) in score.parts().iter().enumerate() {
            println!(
                "HAND {name} {part} notes {:016x}",
                print(&format!("{what:?}"))
            );
            for t in score.turned(k) {
                println!(
                    "HAND {name} {part} {} {:016x}",
                    t.word,
                    print(&format!("{t:?}"))
                );
            }
        }
    }
}
