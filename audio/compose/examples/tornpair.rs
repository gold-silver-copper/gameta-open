//! Scratch: torn-open whole, as the page is today and with an echo of its own in its quiet scenes.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let new = include_str!("../songs/hand/torn-open.vau");
    let word = " (echoes 1 0.75)";
    assert_eq!(new.matches(word).count(), 1);
    for (what, page) in [
        ("new", new.to_owned()),
        ("today", new.replacen(word, "", 1)),
    ] {
        let song = compose::vau::song("torn-open", &page, compose::vau::shelf).unwrap();
        let (score, _) = compose::vau::play::score(&song).unwrap();
        let audio = measure::render(&score, 4.0).unwrap();
        let bpm = score.chart.bpm.get();
        for s in &score.chart.sections {
            let bars = (s.span.from().to_f64(), s.span.to().to_f64());
            println!(
                "TORN {what} {} {}..{} from {:.1} s, {:.2} LUFS",
                s.name,
                bars.0,
                bars.1,
                bars.0 * 240.0 / f64::from(bpm),
                measure::loudness(&audio, RATE as f32, bpm, bars)
            );
        }
        println!(
            "TORN {what} whole {:.1} s, {:.2} LUFS",
            audio.len() as f32 / 2.0 / RATE as f32,
            dsp::measure::loudness(&audio, RATE as f32)
        );
        synth::play::wav::write(std::path::Path::new(&format!("torn-{what}.wav")), &audio).unwrap();
    }
}
