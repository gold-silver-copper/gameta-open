//! Bench only (never merged): one long note leaned on twice, then in a phrase.
use compose::pattern::measure;
use compose::vau;

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_default();
    for (who, oct) in [("cello", "low"), ("viola", "seq")] {
        let text = format!(
            "(song lament (bpm 60) (key d minor) (hall 0.8 0.5) (press 0 0)
  (players (v {who} (level 0) (room -14)))
  (section 6 open 0.5 (v ({oct} (free (tune (4 4) (4 2 joined soft) (4 2 joined) (- 2)
    (4 2) (4 2 joined soft) (4 2 joined) (3 2 joined) (2 4) (- 2)))))))"
        );
        let (score, said) = vau::score("lament", &text, |_| None).unwrap();
        let audio = measure::render(&score, 3.0).unwrap();
        println!("{who} {tag}: {said:?} {:.1} LUFS", dsp::measure::loudness(&audio, 48_000.0));
        synth::play::wav::write(std::path::Path::new(&format!("{who}-{tag}.wav")), &audio).unwrap();
    }
}
