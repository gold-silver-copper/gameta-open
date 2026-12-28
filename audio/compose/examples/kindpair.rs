//! Scratch: three songs in which one player's sound turns into another kind, at once or over a scene.
use compose::pattern::{lower::RATE, measure};
const DEBT: &str = include_str!("../songs/hand/debt-collector.vau");
const DROP: &str = "  (section 16 full 1 (over way)\n    (drums (loop (seq (take 3 beat) fill)))";
fn main() {
    let songs = [
        (
            "growl",
            DEBT,
            "(smooth-growl (voice 1) (bright 0.2))",
            "torn",
            "(growl tearout-bass (level 7)",
            "(growl changing (level 8)",
            DROP,
        ),
        (
            "guitar",
            include_str!("../songs/hand/event-horizon.vau"),
            "(thall)",
            "small-and-dark",
            "(guitars thall ",
            "(guitars changing ",
            "  (section 8 full 0.9 (over way)\n",
        ),
        (
            "kit",
            DEBT,
            "(tight-kit)",
            "heavy-sub-thump",
            "(drums tight-kit ",
            "(drums changing ",
            DROP,
        ),
    ];
    for (name, page, row, kind, line, own, scene) in songs {
        assert!(
            page.matches(line).count() == 1 && page.matches(scene).count() == 1,
            "{name}"
        );
        for (what, edit) in [("jumps", kind.to_owned()), ("goes", format!("({kind} 8)"))] {
            let page = page
                .replace(line, own)
                .replace(scene, &format!("  (rewrite changing {edit})\n{scene}"))
                .replacen("(song ", &format!("(phrase changing {row})\n(song "), 1);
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
            println!(
                "KINDS {name} {what} whole {:.2} LUFS",
                dsp::measure::loudness(&audio, RATE as f32)
            );
            synth::play::wav::write(std::path::Path::new(&format!("{name}-{what}.wav")), &audio)
                .unwrap();
        }
    }
}
