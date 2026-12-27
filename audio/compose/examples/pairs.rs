//! `pairs GENRE/STYLE N..`: these songs, each to a file.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (genre, style) = args[0].split_once('/').ok_or("GENRE/STYLE N..")?;
    for n in &args[1..] {
        let p = vau::styled(genre, style, n.parse().map_err(|_| "a number")?)?;
        let audio = measure::render(&p.score, 5.0).map_err(|e| e.0)?;
        let loud = dsp::measure::loudness(&audio, RATE as f32);
        let bar = 240.0 / p.score.chart.bpm.get();
        println!("@@ {n} {loud:.2} LUFS, a bar of four {bar:.4} s");
        let mut w = synth::play::wav::Writer::create_new(Path::new(&format!("{style}-{n}.wav")))
            .map_err(|e| e.to_string())?;
        w.push(&audio)
            .and_then(|()| w.finish())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
