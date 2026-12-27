//! Scratch: a quiet scene in which tune and keys share an echo, and in which the tune
//! has one of its own.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let songs = [
        (
            "horizon",
            include_str!("../songs/hand/event-horizon.vau"),
            "(lead lead-guitar (level 2) (room -7) (echo -13))",
            24.0,
        ),
        (
            "debt",
            include_str!("../songs/hand/debt-collector.vau"),
            "(lead cello (level 3) (room -8) (echo -13))",
            32.0,
        ),
    ];
    for (name, page, lead, from) in songs {
        assert!(page.contains(lead), "{name}");
        let own = page.replacen(
            lead,
            &format!("{} (echoes 1 0.7))", &lead[..lead.len() - 1]),
            1,
        );
        for (what, text) in [("shared", page.to_owned()), ("own", own)] {
            let (score, _) = compose::vau::score(name, &text, compose::vau::shelf).unwrap();
            let bpm = score.chart.bpm.get();
            let scene = score
                .chart
                .sections
                .iter()
                .find(|s| s.span.from().to_f64() == from)
                .unwrap();
            let (a, b) = (
                measure::frame(from, bpm, RATE as f32),
                measure::frame(scene.span.to().to_f64(), bpm, RATE as f32),
            );
            let audio = measure::first(&score, b).unwrap();
            let cut = &audio[2 * a..];
            println!(
                "PAIR {name} {what}: {} at {bpm}, {:.1} s, {:.2} LUFS, {} own",
                scene.name,
                (b - a) as f32 / RATE as f32,
                dsp::measure::loudness(cut, RATE as f32),
                score.chart.desk.echoes.len()
            );
            synth::play::wav::write(std::path::Path::new(&format!("{name}-{what}.wav")), cut)
                .unwrap();
        }
    }
}
