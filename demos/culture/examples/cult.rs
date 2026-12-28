//! Bench only (never merged): two demos' music, whole.
use engine::music::Score as _;
use synth::play::{Render as _, SR};
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let all = [("rushnyk", culture::rushnyk::music::Music.song()), ("futhark", culture::futhark::music::Music.song())];
    for (name, song) in all {
        let mut seq = synth::score::seq::Seq::of(&song);
        seq.warm();
        let mut buf = vec![0.0f32; (180.0 * f64::from(SR as f32)) as usize * 2];
        for part in buf.chunks_mut(4096) { seq.render(part); }
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-{name}.wav")), &buf).unwrap();
    }
}
