//! Bench only (never merged): how loud each bowed kind is against its row, on
//! one riff in four keys (the law's own riffs).
use compose::vau;
use synth::instruments::node::sounds::{Draw, all};

fn loud(word: &str, low: bool, key: &str, set: &str) -> f64 {
    let line = match word {
        "bowed-low" => "(low (chords (1 2) (5 2)))",
        _ if low => "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
        _ => "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
    };
    let text = format!("(song t (bpm 120) (key {key} minor) (players (v {word}{set})) (section 1 full (v {line})))");
    let (score, _) = vau::score("song", &text, vau::shelf).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let out = compose::pattern::measure::render(&score, 0.5).unwrap();
    f64::from(dsp::measure::loudness(&out, compose::pattern::lower::RATE as f32))
}

fn main() {
    let mut jobs = Vec::new();
    for (row, draws) in all().filter(|r| ["violin", "viola", "cello", "double bass", "bowed low"].contains(&r.0)) {
        for draw in *draws {
            if let Draw::Of(kinds) = draw {
                for (kind, line) in *kinds {
                    let set: String = line.iter().map(|(w, a, b)| format!(" ({w} {})", 0.5 * (a + b))).collect();
                    jobs.push((row.replace(' ', "-"), *row == "double bass", *kind, set));
                }
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            let (next, jobs) = (&next, &jobs);
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
                while let Some((word, low, kind, set)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let each = ["d", "f", "g#", "b"].map(|k| loud(word, *low, k, set) - loud(word, *low, k, ""));
                    println!("LEVEL {word} {} mean {:+.1} each {each:+.1?}", kind.replace(' ', "-"), each.iter().sum::<f64>() / 4.0);
                }
            }).unwrap();
        }
    });
}
