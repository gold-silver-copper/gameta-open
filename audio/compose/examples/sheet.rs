//! Scratch: how far each world's first four bars lie under its first full scene; and two metals whole.
use compose::pattern::{lower::RATE, measure};
use std::sync::atomic::{AtomicUsize, Ordering};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let songs: Vec<(&str, u64)> = a[0]
        .split(',')
        .filter(|w| *w != "-")
        .flat_map(|w| (93_040..93_080).map(move |n| (w, n)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                while let Some((w, n)) = songs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let p = compose::vau::styled("breakcore", w, *n).unwrap();
                    let bar = if p.page.contains("(meter 7/8)") {
                        0.875
                    } else if p.page.contains("(meter 3/4)") {
                        0.75
                    } else {
                        1.0
                    };
                    let (chart, rate) = (&p.score.chart, RATE as f32);
                    let Some(full) = chart.sections.iter().find(|s| s.name.starts_with("full"))
                    else {
                        println!("OPEN {w} {n} none");
                        continue;
                    };
                    let (from, bpm) = (full.span.from().to_f64(), chart.bpm.get());
                    let to = (from + 8.0 * bar).min(full.span.to().to_f64());
                    let heard = measure::first(&p.score, measure::frame(to, bpm, rate)).unwrap();
                    let loud = |b| measure::loudness(&heard, rate, bpm, b);
                    let (x, y) = (loud((0.0, 4.0 * bar)), loud((from, to)));
                    let mut who: Vec<&str> = p
                        .beats
                        .iter()
                        .filter(|b| b.at < 4.0 * bar - 1e-6)
                        .map(|b| b.who.as_str())
                        .collect();
                    who.sort_unstable();
                    who.dedup();
                    println!(
                        "OPEN {w} {n} {:.1} {x:.1} {y:.1} {} {}",
                        y - x,
                        chart.sections[0].name.replace(' ', "-"),
                        who.join("+")
                    );
                }
            });
        }
    });
    for n in a[1..].iter().map(|n| n.parse::<u64>().unwrap()) {
        let p = compose::vau::piece("breakcore", n).unwrap();
        let audio = measure::render(&p.score, 5.0).unwrap();
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
            "breakcore-{n}.wav"
        )))
        .unwrap();
        w.push(&audio).and_then(|()| w.finish()).unwrap();
    }
}
