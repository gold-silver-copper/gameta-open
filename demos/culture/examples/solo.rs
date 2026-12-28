//! Bench only (never merged): rushnyk's fiddle and viola, each alone.
use engine::music::Score as _;
use synth::play::{Render as _, SR};
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    for (name, id) in [("viola", 3u64), ("fiddle", 5)] {
        culture::rushnyk::music::ONLY.store(id, std::sync::atomic::Ordering::Relaxed);
        let song = culture::rushnyk::music::Music.song();
        let mut seq = synth::score::seq::Seq::of(&song);
        seq.warm();
        let mut buf = vec![0.0f32; (74.0 * f64::from(SR as f32)) as usize * 2];
        for part in buf.chunks_mut(4096) { seq.render(part); }
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-{name}.wav")), &buf).unwrap();
    }
}
