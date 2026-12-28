//! Scratch: how far each gaze's first four bars lie under its first full scene, as it
//! is and with whoever sings in the opening 5 dB softer; and where that is under 8,
//! how loud each player is in both. `FROM COUNT`
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::sync::atomic::Ordering;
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
    for n in std::env::args().skip(1).map(|n| n.parse::<u64>().unwrap()) {
        let page = vau::styled("breakcore", "gaze", n).unwrap().page;
        for floor in [13, 18, 60] {
            vau::play::SCRATCH.store(floor, Ordering::Relaxed);
            println!("SONG {n} floor {floor}");
            let (x, y, who) = heard(&page, None).unwrap();
            println!(
                "REAL {n} floor {floor} {:.1} ({x:.1} under {y:.1}) {}",
                y - x,
                who.join("+")
            );
        }
    }
}
