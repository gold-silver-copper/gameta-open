//! Scratch: each scene's turn, with the hall in the sum and without. `GENRE:FROM:COUNT`,
//! or `open:FROM:COUNT`: gaze's openings under their first burst, as rendered.
use compose::pattern::{lower::RATE, measure, score::Role};
use compose::vau;
use std::sync::atomic::Ordering;
fn main() {
    for a in std::env::args().skip(1) {
        let a: Vec<&str> = a.split(':').collect();
        let (from, count): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
        for n in from..from + count {
            let genre = a[0].replace('_', " ");
            let gaze = genre == "gaze" || genre == "open";
            let page = if gaze {
                vau::styled("breakcore", "gaze", n).unwrap().page
            } else {
                vau::page(&genre, n).unwrap()
            };
            let song = vau::song("page", &page, vau::shelf).unwrap();
            if genre == "open" {
                let score = vau::play::score(&song).unwrap().0;
                let (bar, bpm, rate) = (song.meter.to_f64(), score.chart.bpm.get(), RATE as f32);
                let Some(full) = score.chart.sections.iter().find(|s| s.role == Role::Hard) else {
                    continue;
                };
                let from = full.span.from().to_f64();
                let to = from + 8.0 * bar;
                let out = measure::first(&score, measure::frame(to, bpm, rate)).unwrap();
                let loud = |b| measure::loudness(&out, rate, bpm, b);
                println!("UNDER {n} {:.1}", loud((from, to)) - loud((0.0, 4.0 * bar)));
                continue;
            }
            let style = vau::style(&genre, n).unwrap_or_default().replace(' ', "-");
            for on in [false, true] {
                vau::play::SCRATCH.store(on, Ordering::Relaxed);
                println!("SONG {} {style} {n} hall {on}", a[0]);
                let _ = vau::play::score(&song).unwrap();
                println!("END");
            }
        }
    }
}
