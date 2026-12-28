//! Scratch: how far each gaze's first four bars lie under its first full scene, as
//! written and with its sung opening so many dB louder; and who sings. `FROM COUNT`
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::sync::atomic::{AtomicUsize, Ordering};
const SAID: &str = "(louder -5)";
fn under(page: &str) -> (f32, f32, Vec<String>) {
    let song = vau::song("page", page, vau::shelf).unwrap();
    let bar = song.meter.to_f64();
    let mut who: Vec<String> = (song.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. } | What::Read(_)))
        .filter(|e| e.at.to_f64() < 4.0 * bar - 1e-6)
        .filter_map(|e| e.part.as_deref().map(String::from))
        .collect();
    who.sort();
    who.dedup();
    let score = vau::play::score(&song).unwrap().0;
    let (chart, rate) = (&score.chart, RATE as f32);
    let full = chart
        .sections
        .iter()
        .find(|s| s.name.starts_with("full"))
        .unwrap();
    let (from, bpm) = (full.span.from().to_f64(), chart.bpm.get());
    let to = from + 8.0 * bar;
    let out = measure::first(&score, measure::frame(to, bpm, rate)).unwrap();
    let loud = |b| measure::loudness(&out, rate, bpm, b);
    let (open, full) = (loud((0.0, 4.0 * bar)), loud((from, to)));
    (full - open, open, who)
}
/// In each scene she sings in, how far she stands over everybody else together (dB); the
/// scenes in which that is most first.
fn over(page: &str) -> Vec<(f32, String)> {
    let song = vau::song("page", page, vau::shelf).unwrap();
    let [her, rest] = [true, false].map(|hers| {
        let mut some = song.clone();
        some.press = (0.0, 0.0);
        (some.music.events).retain(|e| e.part.as_deref().is_none_or(|p| (p == "lead") == hers));
        let score = vau::play::score(&some).unwrap().0;
        (measure::render(&score, 1.0).unwrap(), score)
    });
    let (rate, chart) = (RATE as f32, &rest.1.chart);
    let sung = |a: f64, b: f64| {
        (song.music.events.iter()).any(|e| {
            let at = e.at.to_f64();
            e.part.as_deref() == Some("lead")
                && matches!(e.what, What::Note { .. })
                && at >= a
                && at < b
        })
    };
    let mut by: Vec<(f32, String)> = (chart.sections.iter())
        .map(|s| {
            (
                s.span.from().to_f64(),
                s.span.to().to_f64(),
                s.name.to_string(),
            )
        })
        .filter(|(a, b, _)| sung(*a, *b))
        .map(|(a, b, name)| {
            let loud = |x: &[f32]| measure::loudness(x, rate, chart.bpm.get(), (a, b));
            (loud(&her.0) - loud(&rest.0), name.replace(' ', "-"))
        })
        .collect();
    by.sort_by(|a, b| b.0.total_cmp(&a.0));
    by
}
fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|n| n.parse().unwrap())
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed) as u64;
                    if k >= a[1] {
                        break;
                    }
                    let n = a[0] + k;
                    let page = vau::styled("breakcore", "gaze", n).unwrap().page;
                    let (sung, (by, open, who)) = (page.contains(SAID), under(&page));
                    let mut said = format!(
                        "OPEN {n} sung {sung} {by:.1} at {open:.1} {}",
                        who.join("+")
                    );
                    if sung {
                        let song = vau::song("page", &page, vau::shelf).unwrap();
                        let singer = song
                            .players
                            .iter()
                            .find(|p| p.name.as_ref() == "lead")
                            .unwrap();
                        said += &format!(" {}", singer.row.word);
                        for db in [0] {
                            let (by, ..) = under(&page.replace(SAID, &format!("(louder {db})")));
                            said += &format!(" | {db}: {by:.1}");
                        }
                    }
                    println!("{said}");
                    let over: Vec<String> = over(&page)
                        .iter()
                        .map(|(by, s)| format!("{s}:{by:.1}"))
                        .collect();
                    println!("OVER {n} {}", over.join(" "));
                }
            });
        }
    });
}
