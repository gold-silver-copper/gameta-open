//! Scratch: how loud each lead is off static's tape, and by itself.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    for who in [
        "saw-lead",
        "square-lead",
        "tonewheels",
        "pipes",
        "cello",
        "horn",
        "dark-pads",
        "viola",
        "epiano",
        "lead-guitar",
    ] {
        let loud = |line: &str| -> String {
            let page = format!(
                "(use \"forms\") (use \"witching\")
(phrase theme (seq (tune (3 1) (2 1) (1 2)) (tune (4 2) (5 1) (4 1)) (tune (3 1) (2 1) (1 2)) (tune (4 1) (2 1) (1 2))))
(song tape (bpm 118) (key g phrygian) (players (lead {who}) (deck tape-deck))
(section 4 still 0.4 {line}))"
            );
            let song = match vau::song("page", &page, vau::shelf) {
                Ok(s) => s,
                Err(e) => return format!("{e}"),
            };
            match vau::play::score(&song).and_then(|s| measure::render(&s.0, 1.0)) {
                Ok(a) => format!("{:.1}", dsp::measure::loudness(&a, rate)),
                Err(e) => e.0,
            }
        };
        println!(
            "TAPE {who}: tape {} live {}",
            loud("(deck (loop (crush 10 2 (reel 118 0.7 (lead (low (free theme)))))))"),
            loud("(lead (loop (low (free theme))))")
        );
    }
}
