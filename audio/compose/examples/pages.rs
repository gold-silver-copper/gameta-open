//! Scratch: the pages as they would be, and event-horizon as it is.
use compose::pattern::lower::RATE;
fn main() {
    for (name, title, page) in [
        (
            "glass",
            "glass-apartment",
            include_str!("../songs/hand/glass-apartment.vau"),
        ),
        (
            "event-today",
            "event-horizon",
            include_str!("../songs/hand/event-horizon.vau"),
        ),
        (
            "event-dark",
            "event-horizon",
            include_str!("event-horizon-dark.vau"),
        ),
    ] {
        let song = compose::vau::song(title, page, compose::vau::shelf)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for v in &song.versions {
            println!(
                "PAGES {name} bar {:.0}: {} -> {}",
                v.from + 1.0,
                v.said,
                v.text.replace('\n', " ")
            );
        }
        let (score, _) = compose::vau::play::score(&song).unwrap();
        let audio = compose::pattern::measure::render(&score, 5.0).unwrap();
        println!(
            "PAGES {name} whole {:.2} LUFS",
            dsp::measure::loudness(&audio, RATE as f32)
        );
        synth::play::wav::write(std::path::Path::new(&format!("{name}.wav")), &audio).unwrap();
    }
}
