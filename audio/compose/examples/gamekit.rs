//! Bench only (never merged): Fjell's black metal as the game plays it, a crash struck in it; and its drums alone.
use compose::door::{BLACK_METAL, Band, DUNGEON_SYNTH, Music, Param, When, chair};
fn play(band: &Band, tag: &str, what: &str) {
    let out = synth::play::Out::manual();
    let mut music = Music::start(&out, band, 7);
    music.settle();
    music.set(Param::Intensity, 0.95);
    let mut x = Vec::new();
    for k in 0..46 * 60 {
        music.frame(1.0 / 60.0);
        if k == 36 * 60 || k == 41 * 60 {
            music.hit_drum(chair::DRUMS, &["crash", "war drum", "kettle drum"], 0.9, When::Now);
        }
        let y = music.advance(1.0 / 60.0);
        if k >= 25 * 60 {
            x.extend(y);
        }
    }
    let rms = 10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).max(1e-12).log10();
    println!("GAME {tag} {what} rms {rms:.1} loudness {:.1} peak {:.2}", dsp::measure::loudness(&x, synth::play::SR), x.iter().fold(0.0f32, |a, b| a.max(b.abs())));
    synth::play::wav::write(std::path::Path::new(&format!("blackmetal-{what}-{tag}.wav")), &x).unwrap();
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let band = Band::of(&BLACK_METAL).borrow(&DUNGEON_SYNTH, &[chair::PAD]);
    play(&band, &tag, "band");
    let never = 2.0;
    let drums = [chair::BASS, chair::RIFF, chair::PAD, chair::LEAD].into_iter().fold(band, |b, c| b.joining(c, never));
    play(&drums, &tag, "drums");
    play(&band.joining(chair::DRUMS, never), &tag, "rest");
}
