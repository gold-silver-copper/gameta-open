//! Scratch (never merged): one phrase on each named instrument, its loudness.
use compose::pattern::measure;
use compose::vau;
use std::path::Path;

fn main() {
    let tag = std::env::args().nth(1).unwrap();
    for name in std::env::args().skip(2) {
        let text = format!(
            "(phrase way (chords (1 4) (6 4) (4 4) (5 4)))
(phrase hook (tune (1 2) (3 1) (2 1) (5 3) (4 1) (3 2) (2 1) (1 1) (-2 4)))
(song t (bpm 96) (key d minor) (hall 2.0 0.8)
  (players (keys {name} (level 0) (room -16)))
  (section 4 full 0.8 (over way) (keys way))
  (section 4 full 0.9 (over way) (keys (arp 1/2 way)))
  (section 4 full 1 (over way) (keys (loop hook)))
  (section 4 quiet 0.4 (over way) (keys (low way)))
  (section 4 full 0.5 (over way) (keys (loop hook)))
  (section 4 full 0.5 (over way) (keys way)))"
        );
        let song = match vau::song("t", &text, vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                println!("{name}: {e}");
                continue;
            }
        };
        let (score, said) = vau::play::score(&song).unwrap();
        for s in said {
            println!("  {s}");
        }
        let at = std::time::Instant::now();
        let mut audio = measure::render(&score, 4.0).unwrap();
        let took = at.elapsed().as_secs_f64();
        let rate = compose::pattern::lower::RATE as f32;
        let bpm = score.chart.bpm.get();
        let loud = dsp::measure::loudness(&audio, rate);
        let parts: Vec<String> = [(0.0, 4.0), (4.0, 8.0), (8.0, 12.0), (12.0, 16.0), (16.0, 20.0), (20.0, 24.0)]
            .iter()
            .map(|s| format!("{:.1}", measure::loudness(&audio, rate, bpm, *s)))
            .collect();
        let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
        println!(
            "{tag} {name}: {loud:.1} LUFS ({}), {peak:.1} dBTP, {:.1} % of real time",
            parts.join(" "),
            100.0 * took / (audio.len() as f64 / 2.0 / f64::from(rate))
        );
        // Every file equally loud.
        let by = 10f32.powf((-18.0 - loud) / 20.0);
        audio.iter_mut().for_each(|s| *s *= by);
        let mut w =
            synth::play::wav::Writer::create_new(Path::new(&format!("{name}-{tag}.wav"))).unwrap();
        w.push(&audio).and_then(|()| w.finish()).unwrap();
    }
}
