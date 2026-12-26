//! Scratch: `slide NAME..` renders a long slide over an octave on each 808.
use compose::pattern::measure;
use compose::vau;
use std::path::Path;

fn one(name: &str) -> Result<(), String> {
    let text = format!(
        "(song t (bpm 60) (key d minor) (players (v {name})) (section 6 full (v (low (low (tune (1 4 hard) (8 4 joined) (5 4 joined) (1 4 joined) (1 4 hard) (-3 4 joined)))))))"
    );
    let song = vau::song("t", &text, |_| None).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    let audio = measure::render(&score, 3.0).map_err(|e| e.0)?;
    let rate = compose::pattern::lower::RATE as f32;
    println!(
        "slide-{name}: {:.2} LUFS {said:?}",
        dsp::measure::loudness(&audio, rate)
    );
    let mut w = synth::play::wav::Writer::create_new(Path::new(&format!("slide-{name}.wav")))
        .map_err(|e| e.to_string())?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

fn main() {
    for name in std::env::args().skip(1) {
        if let Err(e) = one(&name) {
            println!("{name}: {e}");
        }
    }
}
