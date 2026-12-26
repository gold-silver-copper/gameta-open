//! Scratch: `lab NAME..` renders each instrument alone on one phrase.
use compose::pattern::measure;
use compose::vau;
use std::path::Path;

fn one(name: &str) -> Result<(), String> {
    let (name, low) = name.split_once(':').unwrap_or((name, "2"));
    let mut line = "(seq (tune (1 8)) (tune (1 1) (1 1) (5 1) (1 1)) (tune (1 2) (5 2 joined) (3 2 joined) (1 2 joined)) (tune (1 4 (bend -5))) (tune (1 1/2 short) (1 1/2 short) (4 1 soft) (1 2 hard)))".to_owned();
    for _ in 0..low.parse::<u32>().unwrap_or(2) {
        line = format!("(low {line})");
    }
    let text =
        format!("(song t (bpm 70) (key d minor) (players (v {name})) (section 7 full (v {line})))");
    let song = vau::song("t", &text, |_| None).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    let audio = measure::render(&score, 3.0).map_err(|e| e.0)?;
    let rate = compose::pattern::lower::RATE as f32;
    let hold = measure::loudness(&audio, rate, 70.0, (0.0, 2.0));
    println!(
        "{name}: {:.2} LUFS, hold {hold:.2}, {:.1} dBTP {said:?}",
        dsp::measure::loudness(&audio, rate),
        20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10()
    );
    let mut w = synth::play::wav::Writer::create_new(Path::new(&format!("{name}.wav")))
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
