//! Scratch: what a row costs to play, as a share of the time it plays for.
//! `trumpet+mute:1` is a trumpet with `(mute 1)`. Each alone and in fours.

use compose::{pattern::measure, vau};

fn cost(who: &str, line: &str, hands: &str) -> Result<(usize, f64), String> {
    let mut words = who.split('+');
    let name = words.next().unwrap_or(who);
    let turned: String = words
        .map(|w| format!(" ({})", w.replace(':', " ")))
        .collect();
    let page = format!(
        "(phrase way {line})
         (song t (bpm 100) (key d minor) (seed 7) (players (v {name}{hands}{turned}))
           (section 8 full (v (loop way))))"
    );
    let (score, _) = vau::score("t", &page, vau::shelf)?;
    let t = std::time::Instant::now();
    let out = measure::render(&score, 1.0).map_err(|e| e.0)?;
    let took = t.elapsed().as_secs_f64();
    let rate = f64::from(compose::pattern::lower::RATE);
    let loud = out.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    if loud < 1e-4 {
        return Err("silent".into());
    }
    Ok((
        score.parts().len(),
        100.0 * took * 2.0 * rate / out.len() as f64,
    ))
}

fn main() {
    let who: Vec<String> = std::env::args().skip(1).collect();
    for round in 0..3 {
        for who in &who {
            for (how, line, hands) in [
                ("one", "(tune (1 4) (6 4) (4 4) (5 4))", ""),
                ("four", "(chords (1 1) (6 1) (4 1) (5 1))", " (hands four)"),
            ] {
                match cost(who, line, hands) {
                    Ok((parts, cost)) => {
                        println!("DEAR {round} {who} {how} parts {parts} percent {cost:.3}");
                    }
                    Err(e) => println!("DEAR {round} {who} {how} REFUSED {}", e.replace('\n', " ")),
                }
            }
        }
    }
}
