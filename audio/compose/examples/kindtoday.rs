//! Scratch: two songs whose bass turns into another kind, at once or over a scene.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let songs = [(
        "glass",
        include_str!("../songs/hand/glass-apartment.vau"),
        "long-808",
        "driven-to-a-square",
        "(low808 long-808 (level 5))",
        "(low808 changing (level 5))",
        "  (section 8 full 0.9 (over way)\n",
    )];
    for (name, page, row, kind, line, own, scene) in songs {
        assert!(
            page.matches(line).count() == 1 && page.matches(scene).count() == 1,
            "{name}"
        );
        for what in ["goes"] {
            let page = if what == "today" {
                page.to_owned()
            } else {
                page.replace(line, own)
                    .replace(scene, &format!("  (rewrite changing ({kind} 8))\n{scene}"))
                    .replace(
                        "  (section 8 quiet 0.45 (over far-way)\n",
                        "  (rewrite changing as-written)\n  (section 8 quiet 0.45 (over far-way)\n",
                    )
                    .replacen("(song ", &format!("(phrase changing ({row}))\n(song "), 1)
            };
            let song = compose::vau::song(name, &page, compose::vau::shelf)
                .unwrap_or_else(|e| panic!("{name} {what}: {e}"));
            for v in &song.versions {
                println!(
                    "KINDS {name} {what} bar {:.0}: {} -> {}",
                    v.from + 1.0,
                    v.said,
                    v.text.replace('\n', " ")
                );
            }
            let (score, _) = compose::vau::play::score(&song).unwrap();
            let audio = measure::render(&score, 5.0).unwrap();
            let bpm = score.chart.bpm.get();
            for s in &score.chart.sections {
                let bars = (s.span.from().to_f64(), s.span.to().to_f64());
                println!(
                    "KINDS {name} {what} {} from {:.1} s, {:.2} LUFS",
                    s.name,
                    bars.0 * 240.0 / f64::from(bpm),
                    measure::loudness(&audio, RATE as f32, bpm, bars)
                );
            }
            println!(
                "KINDS {name} {what} whole {:.2} LUFS",
                dsp::measure::loudness(&audio, RATE as f32)
            );
            synth::play::wav::write(std::path::Path::new(&format!("{name}-{what}.wav")), &audio)
                .unwrap();
        }
    }
}
