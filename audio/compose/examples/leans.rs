//! Scratch: which way each instrument leans by itself, high and low.
use compose::pattern::{lower::RATE, measure};
fn main() {
    for name in compose::vau::play::instruments() {
        let mut all = Vec::new();
        for line in [
            "(low (tune (1 1) (5 1) (8 2)))",
            "(tune (1 1) (5 1) (8 2))",
            "(high (tune (1 1) (5 1) (8 2)))",
        ] {
            let line = if name.contains("kit")
                || name.starts_with("tr")
                || name.contains("clap")
                || name.contains("hat")
            {
                "(grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\"))"
            } else {
                line
            };
            let page = format!(
                "(song t (bpm 100) (key d minor) (players (x {name} (room -60))) (section 2 full (x (loop {line}))))"
            );
            let Ok((score, _)) = compose::vau::score("t", &page, compose::vau::shelf) else {
                continue;
            };
            let Ok(audio) = measure::render(&score, 0.0) else {
                continue;
            };
            let _ = RATE;
            let db = |k: usize| {
                10.0 * (audio
                    .iter()
                    .skip(k)
                    .step_by(2)
                    .map(|x| f64::from(*x).powi(2))
                    .sum::<f64>()
                    + 1e-12)
                    .log10()
            };
            all.push(db(1) - db(0));
        }
        if all.iter().any(|x| x.abs() > 1.0) {
            println!(
                "LEAN {name}: {}",
                all.iter()
                    .map(|x| format!("{x:+.1}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
    println!("LEAN done");
}
