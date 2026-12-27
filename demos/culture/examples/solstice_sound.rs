//! Bench only (never merged): the whole soundtrack, as the film plays it.
use engine::app::Demo;
fn main() {
    let score = <culture::solstice::Solstice as Demo>::SCORE;
    let x = engine::music::render_slice(score, 0.0, engine::music::length(score));
    let tag = std::env::args().nth(1).unwrap_or_default();
    synth::play::wav::write(std::path::Path::new(&format!("solstice-{tag}.wav")), &x).unwrap();
    println!("solstice {tag}: {} s", x.len() / 88_200);
}
