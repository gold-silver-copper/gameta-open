//! Bench only (never merged): each bowed instrument alone on one tune, low,
//! high, soft and in chords, with its loudness, its peak and what it costs.
use compose::pattern::measure;
use compose::vau;

const PAGE: &str = r#"
(phrase way (chords (1 2) (7 2) (4 2) (1 1) (5 1)))
(phrase theme
  (tune (1 1.5) (2 0.5) (3 2) (5 3) 3 (2 1.5) (4 0.5) (7 2) (4 4)
        (6 1.5) (5 0.5) (4 2) (8 3) 6 (5 2) (3 2) (2 4)))
(phrase far-way (chords (3 2) (7 2) (6 2) (5 2)))
(phrase far-theme
  (tune (5 2) (3 2) (7 4) (4 2) (2 2) (7 4) 6 5 (3 2) (1 4) (2 2) (5 2) (- 4)))
(song bench (bpm 84) (key g dorian) (seed 67) (hall 0.8 0.5) (press 0 0)
  (players (v WHO (level 0) (room -20)))
  (section 8 open 0.5 (over way) (v (OCT (free theme))))
  (section 8 full 0.8 (over far-way) (v (OCT (high (free far-theme)))))
  (section 8 quiet 0.2 (over way) (v (OCT (far (free theme)))))
  (section 8 rise 0.9 (over way) (v (OCT (arp 1/2 way))))
  (section 8 still 0.15 (over far-way) (v (OCT (far (high (high (free far-theme)))))))
  (section 4 close 0.6 (over way) (v (LOW (chords (1 1) (6 1) (4 1) (5 1))))))
"#;

/// No note over D6, the old viola's highest: both versions play it as written.
const FAIR: &str = r#"
(phrase way (chords (1 2) (4 2) (5 2) (1 2)))
(phrase line
  (tune (1 1.5) (2 0.5) (3 2) (5 3) 4 (3 1.5) (2 0.5) (4 2) (5 4)
        (5 1.5) (4 0.5) (3 2) (2 3) 3 (4 2) (2 2) (1 4)))
(song fair (bpm 84) (key g dorian) (seed 67) (hall 0.8 0.5) (press 0 0)
  (players (v WHO (level 0) (room -20)))
  (section 8 soft 0.15 (over way) (v (HIGH (far (free line)))))
  (section 8 plain 0.5 (over way) (v (LOW (free line))))
  (section 8 loud 0.85 (over way) (v (HIGH (free line)))))
"#;

const LAWPAGE: &str = "(song t (bpm 110) (key d minor) (players (v WHO (level 0))) (section 4 full (v (low (chords (1 4) (6 4) (4 4) (5 4))))))";

fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 1e-9
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tag = args.first().cloned().unwrap_or_default();
    for (who, oct, low) in [
        ("viola", "s", "s"),
        ("violin", "s", "s"),
        ("cello", "low", "low"),
        ("double-bass", "low", "low"),
        ("bowed-low", "low", "low"),
    ] {
        let oct = if oct == "s" { "seq" } else { oct };
        let low = if low == "s" { "seq" } else { low };
        let text = PAGE.replace("WHO", who).replace("OCT", oct).replace("LOW", low);
        let (score, said) = match vau::score(who, &text, |_| None) {
            Ok(s) => s,
            Err(e) => {
                println!("{who}: {e}");
                continue;
            }
        };
        let before = cpu();
        let audio = measure::render(&score, 3.0).unwrap();
        let took = cpu() - before;
        let rate = compose::pattern::lower::RATE as f32;
        let bpm = score.chart.bpm.get();
        let secs = f64::from(audio.len() as f32 / 2.0 / rate);
        let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
        print!("{who:12} {:6.1} LUFS {peak:5.1} dBTP cost {:.3} s/s |", dsp::measure::loudness(&audio, rate), took / secs);
        for s in &score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            print!(" {} {:.1}", s.name, measure::loudness(&audio, rate, bpm, (a, b)));
        }
        println!("{}", if said.is_empty() { String::new() } else { format!(" ({} things said)", said.len()) });
        for s in said.iter().take(3) {
            println!("    {s}");
        }
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-{who}.wav")), &audio).unwrap();
    }
    for (who, high, low) in [
        ("viola", "high", "low"),
        ("violin", "high", "seq"),
        ("cello", "seq", "low"),
        ("double-bass", "low", "low"),
    ] {
        let text = FAIR.replace("WHO", who).replace("HIGH", high).replace("LOW", low);
        let (score, said) = vau::score(who, &text, |_| None).unwrap();
        println!("fair {who}: {said:?}");
        let audio = measure::render(&score, 3.0).unwrap();
        let rate = compose::pattern::lower::RATE as f32;
        for s in &score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            print!(" {} {:.1}", s.name, measure::loudness(&audio, rate, score.chart.bpm.get(), (a, b)));
        }
        println!();
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-fair-{who}.wav")), &audio).unwrap();
    }
    for who in ["bowed-low", "dark-pads"] {
        let (score, _) = vau::score(who, &LAWPAGE.replace("WHO", who), |_| None).unwrap();
        let audio = measure::render(&score, 3.0).unwrap();
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-law-{who}.wav")), &audio).unwrap();
    }
}
