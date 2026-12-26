//! Scratch: each drum of a kit alone, its loudness, peak and share by band.
use compose::pattern::measure;
use compose::vau;

fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    for kit in ["tr808", "low-clap"] {
        for line in [
            "(kick \"X-------X-------\")",
            "(kick \"x---x---x---x---\")",
            "(tom1 \"X---X---X---X---\")",
            "(tom3 \"X---X---X---X---\")",
            "(snare \"X---X---X---X---\")",
        ] {
            let text = format!(
                "(phrase p (grid {line})) (song t (bpm 120) (key d minor) (press 1 0) (players (d {kit} (room -80))) (section 4 full (d (loop p))))"
            );
            let score = vau::song("t", &text, |_| None)
                .map_err(|e| e.to_string())
                .and_then(|s| vau::play::score(&s).map_err(|e| e.0))
                .map(|s| s.0);
            let score = match score {
                Ok(s) => s,
                Err(e) => {
                    println!("{kit} {line}: {e}");
                    continue;
                }
            };
            let audio = measure::render(&score, 0.5).unwrap_or_else(|e| panic!("{}", e.0));
            let mono: Vec<f32> = audio
                .chunks(2)
                .map(|c| c.iter().sum::<f32>() * 0.5)
                .collect();
            let bands = [
                (20.0, 60.0),
                (60.0, 120.0),
                (120.0, 400.0),
                (400.0, 2e3),
                (2e3, 1.6e4),
            ];
            let p = dsp::measure::band_power(&mono, rate, 8192, 2048, &bands);
            let db: Vec<String> = p
                .iter()
                .map(|p| format!("{:.1}", dsp::measure::db(*p)))
                .collect();
            println!(
                "{kit} {line}: {:.2} LUFS, {:.1} dBTP, bands {}",
                dsp::measure::loudness(&audio, rate),
                20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10(),
                db.join(" ")
            );
        }
    }
}
