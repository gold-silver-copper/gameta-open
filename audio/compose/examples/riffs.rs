//! Scratch: each brass kind's riff, in the middle of what is drawn of it.
use compose::{pattern::measure, vau};
fn main() {
    let rows: [(&str, &str, &[(&str, &str)]); 4] = [
        (
            "tuba",
            "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
            &[
                ("round", "(bright -0.575) (away 0.45)"),
                ("edged", "(bright 0.55)"),
                ("muted", "(mute 1) (bright 0.025)"),
                ("harmon-mute", "(harmon 1) (bright 0.2)"),
            ],
        ),
        (
            "horn",
            "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
            &[
                ("open", "(away 0.15) (hand -0.15) (bright -0.075)"),
                ("muted", "(mute 1) (away 0.15) (bright -0.025)"),
                ("stopped", "(hand 0.555) (bright 0.075)"),
            ],
        ),
        (
            "trumpet",
            "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
            &[
                ("open", "(away 0.15) (bright 0)"),
                ("straight", "(mute 1) (bright -0.14)"),
                ("cup", "(cup 1) (bright -0.7)"),
                ("harmon", "(harmon 1) (bright -0.2)"),
                ("plunger", "(hand 0.39) (bright 0.05)"),
            ],
        ),
        (
            "trombone",
            "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))",
            &[
                ("edged", "(bright 0.45) (away 0.1)"),
                ("straight", "(mute 1) (bright 0)"),
                ("harmon", "(harmon 1) (bright 0)"),
                ("plunger", "(hand 0.475) (bright 0)"),
            ],
        ),
    ];
    for (name, line, kinds) in rows {
        for (kind, set) in kinds {
            let page = format!(
                "(song t (bpm 120) (key d minor) (seed 7) (press 0 0) (players (v {name} {set})) (section 2 full (v (loop {line}))))"
            );
            let made = vau::score("t", &page, vau::shelf)
                .and_then(|(s, _)| measure::render(&s, 0.5).map_err(|e| e.0.to_string()));
            match made {
                Ok(x) => {
                    let path = format!("{name}-{kind}.wav");
                    let wrote = synth::play::wav::Writer::create_new(std::path::Path::new(&path))
                        .and_then(|mut w| w.push(&x).and_then(|()| w.finish()));
                    println!("RIFF {name} {kind} {} {wrote:?}", x.len());
                }
                Err(e) => println!("RIFF {name} {kind} REFUSED {e}"),
            }
        }
    }
}
