//! Bench only (never merged): the whole soundtrack, as the film plays it.
use engine::app::Demo;
fn main() {
    let score = <demos::weather::Weather as Demo>::SCORE;
    let x = engine::music::render_slice(score, 0.0, engine::music::length(score));
    let tag = std::env::args().nth(1).unwrap_or_default();
    synth::play::wav::write(std::path::Path::new(&format!("weather-{tag}.wav")), &x).unwrap();
    println!("weather {tag}: {} s", x.len() / 88_200);
}
