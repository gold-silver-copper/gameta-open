//! Scratch: rows played alone, each to its own file: a tune, soft then hard.

use compose::{pattern::measure, vau};

fn main() {
    for who in std::env::args().skip(1) {
        let mut words = who.split('+');
        let name = words.next().unwrap_or(&who).to_owned();
        let turned: String = words
            .map(|w| format!(" ({})", w.replace(':', " ")))
            .collect();
        let chords = name.starts_with("pipe");
        let (line, hands) = if chords {
            ("(chords (1 1) (6 1) (4 1) (5 1))", " (hands four)")
        } else {
            (
                "(tune (1 1) (3 1/2) (5 1/2) (4 1) (2 1/2) (7 1/2) (^1 2) (5 1) (3 1))",
                "",
            )
        };
        let page = format!(
            "(phrase way {line})
             (song t (bpm 80) (key d minor) (seed 7) (press 0 0) (players (v {name}{hands}{turned}))
               (section 2 full 0.35 (v (loop way))) (section 2 full 0.9 (v (loop way)))
               (section 2 full 0.6 (v (high (loop way)))))"
        );
        let made = vau::score("t", &page, vau::shelf).map_err(|e| e.to_string());
        let made = made.and_then(|(s, _)| measure::render(&s, 2.0).map_err(|e| e.0.to_string()));
        match made {
            Ok(audio) => {
                let rate = compose::pattern::lower::RATE as f32;
                println!(
                    "HEAR {who} {:.2} LUFS",
                    dsp::measure::loudness(&audio, rate)
                );
                let out = format!("{}.wav", who.replace(['+', ':'], "-"));
                let wrote = synth::play::wav::Writer::create_new(std::path::Path::new(&out))
                    .and_then(|mut w| w.push(&audio).and_then(|()| w.finish()));
                if let Err(e) = wrote {
                    println!("HEAR {who} REFUSED {e}");
                }
            }
            Err(e) => println!("HEAR {who} REFUSED {}", e.replace('\n', " ")),
        }
    }
}
