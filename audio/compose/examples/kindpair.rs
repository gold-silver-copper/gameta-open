//! Scratch: two songs whose bass turns into another kind, at once or over a scene.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let songs = [
        (
            "under-water",
            include_str!("../songs/hand/debt-collector.vau"),
            "wobble",
            "under-water",
            "(wub wobble (level 4)",
            "(wub changing (level 4)",
            "  (section 16 full 1 (over way)\n    (drums (loop (seq (take 3 beat) fill)))",
        ),
        (
            "talking",
            include_str!("../songs/hand/debt-collector.vau"),
            "wobble",
            "talking",
            "(wub wobble (level 4)",
            "(wub changing (level 4)",
            "  (section 16 full 1 (over way)\n    (drums (loop (seq (take 3 beat) fill)))",
        ),
    ];
    for (name, page, row, kind, line, own, scene) in songs {
        assert!(
            page.matches(line).count() == 1 && page.matches(scene).count() == 1,
            "{name}"
        );
        for (what, over) in [("jumps", String::new()), ("goes", format!("({kind} 8)"))] {
            let edit = if over.is_empty() {
                kind.to_owned()
            } else {
                over
            };
            let page = page
                .replace(line, own)
                .replace(scene, &format!("  (rewrite changing {edit})\n{scene}"))
                .replacen("(song ", &format!("(phrase changing ({row}))\n(song "), 1);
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
