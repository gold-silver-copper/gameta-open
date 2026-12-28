//! Scratch: which word of a guitar keeps it ringing, and what a kit does on its way, each alone.
use compose::pattern::{lower::RATE, measure};
fn main() {
    let guitar = |edit: &str| {
        format!(
            "(phrase changing (thall)) (phrase riff (pulse \"X--X--X-XX--X--X\" (low (low (chords (1 4 open))))))
             (song t (bpm 96) (key c# phrygian) (players (guitars changing (level 5)) (keys clean (level -20)))
             (section 1 full 1 (guitars (loop riff))) {edit} (section 4 full 1 (guitars (loop riff)) (breath 2))
             (section 4 quiet 0.4 (keys (hold 1))))"
        )
    };
    let kit = |edit: &str| {
        format!(
            "(phrase changing (tight-kit)) (phrase beat (grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
             (song t (bpm 140) (key d minor) (players (drums changing (level 12)))
             (section 2 full 1 (drums (loop beat))) {edit} (section 10 full 1 (drums (loop beat))))"
        )
    };
    let mut pages = vec![
        ("guitar-stays".to_owned(), guitar("")),
        (
            "guitar-jumps".to_owned(),
            guitar("(rewrite changing small-and-dark)"),
        ),
        (
            "guitar-goes".to_owned(),
            guitar("(rewrite changing (small-and-dark 4))"),
        ),
        ("kit-stays".to_owned(), kit("")),
        (
            "kit-jumps".to_owned(),
            kit("(rewrite changing heavy-sub-thump)"),
        ),
        (
            "kit-goes".to_owned(),
            kit("(rewrite changing (heavy-sub-thump 8))"),
        ),
        (
            "kit-hats".to_owned(),
            kit("(rewrite changing (set hats-level (ramp 8 0 -30)))"),
        ),
    ];
    for (word, to) in [
        ("cab", 0.85),
        ("mic", -0.87),
        ("pickup", -0.11),
        ("age", 0.58),
        ("hollow", 0.52),
        ("firm", -0.37),
    ] {
        pages.push((
            format!("guitar-{word}"),
            guitar(&format!("(rewrite changing (set {word} (ramp 4 0 {to})))")),
        ));
    }
    for (name, page) in pages {
        let song = compose::vau::song("t", &page, compose::vau::shelf)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let (score, _) = compose::vau::play::score(&song).unwrap();
        let audio = measure::render(&score, 5.0).unwrap();
        let bpm = score.chart.bpm.get();
        let bars: Vec<String> = (0..12)
            .map(|b| {
                format!(
                    "{:.1}",
                    measure::loudness(&audio, RATE as f32, bpm, (f64::from(b), f64::from(b) + 1.0))
                )
            })
            .collect();
        println!("SOLO {name} bar by bar {}", bars.join(" "));
        for k in 0..score.parts().len() {
            for t in score
                .turned(k)
                .iter()
                .filter(|t| ["hats-level", "kick-level", "age"].contains(&t.word))
            {
                println!("SOLO {name} {} {:?}", t.word, t);
            }
        }
        if name.starts_with("kit") {
            synth::play::wav::write(std::path::Path::new(&format!("{name}.wav")), &audio).unwrap();
        }
    }
}
