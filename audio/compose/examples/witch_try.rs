//! Scratch: one witch house tune by each who asks for a place in it.
use compose::pattern::measure;
use compose::vau;
fn main() -> Result<(), String> {
    let rate = compose::pattern::lower::RATE as f32;
    let all = [
        (
            "1 violin, muted and veiled",
            "violin (mute 1) (bright -0.6)",
        ),
        ("2 viola, muted and veiled", "viola (mute 1) (bright -0.5)"),
    ];
    for (name, who) in all {
        let page = format!(
            "(use \"forms\") (use \"witching\")
(phrase way (chords (1 4) (4 4) (1 4) (2 4)))
(phrase theme (seq (tune (3 1) (2 1) (1 2)) (tune (4 2) (5 1) (4 1)) (tune (5 3/2) (4 1/2) (2 2)) (tune (4 1) (2 1) (1 2))))
(song try (bpm 110) (key g phrygian) (hall 6.8 2 0.85) (press 0 0.1)
(players (held dark-pads (level -5) (cut 260) (room -4)) (low808 808-screw (level 2))
  (lead {who} (level 1) (pump 0.3 0.3) (cut 160) (room -4) (echo -15)))
(section 4 still 0.4 (over way) (held (loop (low way))) (low808 (loop (roots (low (low (low way)))))) (lead (loop (low (free theme))))))"
        );
        let song = match vau::song("page", &page, vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                println!("REFUSED {name}: {e}");
                continue;
            }
        };
        let (score, said) = match vau::play::score(&song) {
            Ok(s) => s,
            Err(e) => {
                println!("REFUSED {name}: {}", e.0);
                continue;
            }
        };
        let mut cut = measure::render(&score, 3.0).map_err(|e| e.0)?;
        let gain = 10f32.powf((-18.0 - dsp::measure::loudness(&cut, rate)) / 20.0);
        for s in &mut cut {
            *s *= gain;
        }
        println!(
            "CUT {name}: {:.1} s, {said:?}",
            cut.len() as f32 / 2.0 / rate
        );
        let path = format!("{}.wav", name.replace(' ', "_").replace(',', ""));
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
        w.push(&cut)
            .and_then(|()| w.finish())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
