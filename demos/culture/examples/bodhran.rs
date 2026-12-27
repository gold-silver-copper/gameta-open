//! Bench only (never merged): two demos where their bodhran plays most, and it alone.
use culture::celtic::scene::Study;
use engine::music::Score as _;
use synth::play::SR;
use synth::score::{Song, seq::Seq};
fn heard(song: &Song, beat: f64, seconds: f32) -> Vec<f32> {
    let mut s = Seq::of(song);
    s.seek(beat);
    let mut x = vec![0.0f32; (seconds * SR) as usize * 2];
    for c in x.chunks_mut(1024) {
        s.render(c);
    }
    x
}
fn db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).max(1e-12).log10()
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    for (name, song) in [("celtic", Study::Knotwork.song()), ("rushnyk", culture::rushnyk::music::song())] {
        let id = song.tracks.iter().find(|t| t.instrument.name() == "bodhran").unwrap().id;
        let notes = song.track(id).unwrap().all_notes();
        let ticks = f64::from(engine::music::T);
        let span = 21.0 * f64::from(song.bpm) / 60.0;
        let bars = song.bars() as usize;
        let from = (0..bars.saturating_sub(12)).map(|b| b as f64 * 4.0)
            .max_by_key(|b| notes.iter().filter(|n| { let t = f64::from(n.at) / ticks; t >= *b && t < b + span }).count()).unwrap();
        let whole = heard(&song, from, 21.0);
        synth::play::wav::write(std::path::Path::new(&format!("bodhran-{name}-{tag}.wav")), &whole).unwrap();
        let mut alone = song.clone();
        alone.tracks.retain(|t| t.id == id);
        let solo = heard(&alone, from, 21.0);
        synth::play::wav::write(std::path::Path::new(&format!("bodhran-{name}-{tag}-alone.wav")), &solo).unwrap();
        println!("PAIR {tag} {name} from beat {from} strokes {} whole {:.1} dB alone {:.1} dB", notes.len(), db(&whole), db(&solo));
    }
}
