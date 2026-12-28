//! Scratch: debt-collector whole, as it is and with its pads swelling to each kick.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let page = include_str!("../songs/hand/debt-collector.vau");
    let line = "(held dark-pads (level -4) ";
    assert_eq!(page.matches(line).count(), 1);
    let swells = page.replacen(
        line,
        "(held dark-pads (level (+ -4 (swell-to kick 0 14 3/2))) ",
        1,
    );
    for (what, page) in [("bold", swells)] {
        let song = compose::vau::song("debt-collector", &page, compose::vau::shelf).unwrap();
        let (score, _) = compose::vau::play::score(&song).unwrap();
        let audio = measure::render(&score, 5.0).unwrap();
        let bpm = score.chart.bpm.get();
        for s in &score.chart.sections {
            let bars = (s.span.from().to_f64(), s.span.to().to_f64());
            println!(
                "SWELL {what} {} {}..{} from {:.1} s, {:.2} LUFS",
                s.name,
                bars.0,
                bars.1,
                bars.0 * 240.0 / f64::from(bpm),
                measure::loudness(&audio, RATE as f32, bpm, bars)
            );
        }
        println!(
            "SWELL {what} whole {:.1} s, {:.2} LUFS",
            audio.len() as f32 / 2.0 / RATE as f32,
            dsp::measure::loudness(&audio, RATE as f32)
        );
        synth::play::wav::write(std::path::Path::new(&format!("swell-{what}.wav")), &audio)
            .unwrap();
    }
}
