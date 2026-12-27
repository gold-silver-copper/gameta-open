//! Bench only (never merged): whole songs, for a pair.
use compose::{pattern::measure, vau};
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let songs: [(&str, Option<&str>, u64); 4] = [("black metal", None, 3), ("black metal", None, 36), ("breakcore", Some("gaze"), 93_041), ("baroque", None, 9)];
    std::thread::scope(|s| for (genre, style, n) in songs { let tag = tag.clone(); std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        let text = style.map_or_else(|| vau::page(genre, n), |w| vau::page_as(genre, w, n)).unwrap();
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-{}-{n}.wav", genre.replace(' ', "-"))), &measure::render(&score, 2.0).unwrap()).unwrap();
    }).unwrap(); });
}
