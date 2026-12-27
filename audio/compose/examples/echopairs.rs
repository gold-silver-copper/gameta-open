//! Scratch: the opening of three songs, with the echo they have and with one of its own.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let songs = [
        (
            "glass",
            include_str!("../songs/hand/glass-apartment.vau"),
            "(section 8 open 0.3 ",
            "(echoes 1/3 0.7)",
        ),
        (
            "horizon",
            include_str!("../songs/hand/event-horizon.vau"),
            "(section 8 open 0.3 ",
            "(echoes 3/2 0.75)",
        ),
        (
            "torn",
            include_str!("../songs/hand/torn-open.vau"),
            "(section 8 still 0.3 ",
            "(echoes 1 0.75)",
        ),
    ];
    for (name, page, scene, echoes) in songs {
        assert!(page.contains(scene), "{name}");
        // (Only the first scene: the phrase of it, or it itself.)
        let other = page.replacen(scene, &format!("{scene}{echoes} "), 1);
        for (what, text) in [("own", page.to_owned()), ("new", other)] {
            let (score, _) = compose::vau::score(name, &text, compose::vau::shelf).unwrap();
            let bpm = score.chart.bpm.get();
            let end = measure::frame(8.0, bpm, RATE as f32) + 6 * RATE as usize;
            let audio = measure::first(&score, end).unwrap();
            println!(
                "PAIR {name} {what}: {:.1} s, {:.2} LUFS",
                end as f32 / RATE as f32,
                dsp::measure::loudness(&audio, RATE as f32)
            );
            synth::play::wav::write(std::path::Path::new(&format!("{name}-{what}.wav")), &audio)
                .unwrap();
        }
    }
}
