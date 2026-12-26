//! Bench only (never merged): one falling sigh, its finger landing and sliding.
use compose::pattern::measure;
use compose::vau;

fn main() {
    for (who, oct) in [("cello", "low"), ("viola", "seq")] {
        for (tag, slide) in [("1-before", "0"), ("2-after", "0.7")] {
            let text = format!(
                "(song sigh (bpm 66) (key d minor) (hall 0.8 0.5) (press 0 0)
  (players (v {who} (level 0) (room -14) (slide {slide})))
  (section 4 open 0.5 (v ({oct} (free (tune (5 2) (8 4) (5 6 joined) (- 4)))))))"
            );
            let (score, said) = vau::score("sigh", &text, |_| None).unwrap();
            let audio = measure::render(&score, 3.0).unwrap();
            println!("{who} {tag}: {said:?} {:.1} LUFS", dsp::measure::loudness(&audio, 48_000.0));
            synth::play::wav::write(std::path::Path::new(&format!("{who}-{tag}.wav")), &audio).unwrap();
        }
    }
}
