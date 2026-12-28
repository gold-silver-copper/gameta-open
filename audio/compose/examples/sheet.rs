//! Scratch: how far each gaze's first four bars lie under its first full scene, as it
//! is and with whoever sings in the opening 5 dB softer; and where that is under 8,
//! how loud each player is in both. `FROM COUNT`
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::sync::atomic::{AtomicUsize, Ordering};
/// The opening, the full scene (LUFS), and who plays in the opening.
fn heard(page: &str, only: Option<&str>) -> Option<(f32, f32, Vec<String>)> {
    let mut song = vau::song("page", page, vau::shelf).unwrap();
    let bar = song.meter.to_f64();
    let mut who: Vec<String> = (song.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. } | What::Read(_)))
        .filter(|e| e.at.to_f64() < 4.0 * bar - 1e-6)
        .filter_map(|e| e.part.as_deref().map(String::from))
        .collect();
    who.sort();
    who.dedup();
    if let Some(p) = only {
        song.music
            .events
            .retain(|e| e.part.as_deref().is_none_or(|x| x == p));
        song.press = (0.0, 0.0);
    }
    let score = vau::play::score(&song).unwrap().0;
    let (chart, rate) = (&score.chart, RATE as f32);
    let full = chart.sections.iter().find(|s| s.name.starts_with("full"))?;
    let (from, bpm) = (full.span.from().to_f64(), chart.bpm.get());
    let to = from + 8.0 * bar;
    let out = measure::first(&score, measure::frame(to, bpm, rate)).unwrap();
    let loud = |b| measure::loudness(&out, rate, bpm, b);
    Some((loud((0.0, 4.0 * bar)), loud((from, to)), who))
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
                    let Some((x, y, who)) = heard(&page, None) else {
                        println!("OPEN gaze {n} none");
                        continue;
                    };
                    let far = "(given (lead (far (loop";
                    let soft = match (page.find(far), page.find("\n      (wall (loud")) {
                        (Some(f), Some(w)) if f < w => format!(
                            "{}(given (lead (loud -5 (far (loop{}){}",
                            &page[..f],
                            &page[f + far.len()..w],
                            &page[w..]
                        ),
                        _ => page.clone(),
                    };
                    let after = if soft != page && vau::song("p", &soft, vau::shelf).is_ok() {
                        heard(&soft, None).map(|(a, b, _)| b - a)
                    } else {
                        None
                    };
                    let mut said = format!(
                        "OPEN gaze {n} {:.1} soft {after:.1?} {}",
                        y - x,
                        who.join("+")
                    );
                    if y - x < 8.0 {
                        for p in &who {
                            let (a, b, _) = heard(&page, Some(p)).unwrap();
                            said += &format!(" | {p} {a:.1} full {b:.1}");
                        }
                    }
                    println!("{said}");
                }
            });
        }
    });
}
