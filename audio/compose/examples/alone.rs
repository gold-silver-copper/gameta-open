//! Scratch: a bow alone in the hall at the end: how far a held note moves by itself.
use compose::pattern::{lower::RATE, measure};
use compose::vau;

const DRY: &str = "(op nearly-dry ('m) here (eval m (under here (loud (- (the loud here) 4)) (room -40) (echo -40) (dark 0.35))))\n";

fn main() -> Result<(), String> {
    let mut done = 0;
    for n in [29, 39, 41] {
        let p = vau::styled("black metal", "depressive", n)?;
        if !p.page.contains("(far-off-alone") {
            continue;
        }
        let bow: String = (p
            .page
            .split("(phrase sound-of-bow")
            .nth(1)
            .unwrap_or("?")
            .trim()
            .chars())
        .take(24)
        .collect();
        let mut dry = p.page.replace("(far-off-alone", "(nearly-dry");
        let first = dry.find("(phrase ").unwrap();
        dry.insert_str(first, DRY);
        let nearer = |room: i32, echo: i32| {
            let op = format!(
                "(op nearly-dry ('m) here (eval m (under here (loud (- (the loud here) 4)) (room (+ (the room here) {room})) (echo (+ (the echo here) {echo})) (dark 0.35))))\n"
            );
            dry.replace(DRY, &op)
        };
        let (three, six) = (nearer(-3, -8), nearer(-6, -10));
        let was = p
            .page
            .replace("(far-off-alone", "(far")
            .replace("(louder 6)", "");
        assert_ne!(
            was,
            p.page.replace("(far-off-alone", "(far"),
            "it is not louder"
        );
        let mut steady = Vec::new();
        for (name, page) in [
            ("dry", &dry),
            ("was", &was),
            ("three", &three),
            ("six", &six),
            ("twelve", &p.page),
        ] {
            let (score, _) = vau::score("page", page, vau::shelf)?;
            let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
            let s = score.chart.sections.last().unwrap();
            let bar = 240.0 / f64::from(score.chart.bpm.get());
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            let mut notes: Vec<(f64, f32)> = (p.beats.iter())
                .filter(|x| x.who == "bow" && x.at >= a - 0.01)
                .filter_map(|x| match x.what {
                    vau::Sound::Note(m) => Some((x.at, m)),
                    _ => None,
                })
                .collect();
            notes.sort_by(|x, y| x.0.total_cmp(&y.0));
            let rate = f64::from(RATE);
            let db = |t: f64| -> f64 {
                let k = 2 * (t * rate) as usize;
                let w = audio.get(k..k + 2 * (0.1 * rate) as usize).unwrap_or(&[]);
                let e = w.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
                10.0 * (e / w.len().max(1) as f64).max(1e-12).log10()
            };
            let mut said = Vec::new();
            for (k, (t, m)) in notes.iter().enumerate() {
                let (from, to) = (t * bar, notes.get(k + 1).map_or(b * bar, |x| x.0 * bar));
                if to - from < 1.6 {
                    continue;
                }
                let mut lv = Vec::new();
                let mut t = from + 0.4;
                while t < (to - 0.35).min(from + 5.0) {
                    lv.push(db(t));
                    t += 0.05;
                }
                let moves = lv.iter().copied().fold(f64::MIN, f64::max)
                    - lv.iter().copied().fold(f64::MAX, f64::min);
                if name == "dry" && moves < 2.0 {
                    steady.push(k);
                }
                if steady.contains(&k) {
                    said.push(format!("{m:.0}:{moves:.1}"));
                }
            }
            let (x, y) = (2 * (a * bar * rate) as usize, 2 * (b * bar * rate) as usize);
            let close = dsp::measure::loudness(&audio[x..y.min(audio.len())], RATE as f32);
            println!(
                "@@ {n} {bow} | {name} close from {:.1} s {close:.1} LUFS | {}",
                a * bar,
                said.join(" ")
            );
            if name != "dry" {
                let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
                    "alone-{n}-{name}.wav"
                )))
                .map_err(|e| e.to_string())?;
                w.push(&audio[x.saturating_sub(12 * RATE as usize)..])
                    .and_then(|()| w.finish())
                    .map_err(|e| e.to_string())?;
            }
        }
        done += 1;
        if done == 4 {
            break;
        }
    }
    println!("@@ done {done}");
    Ok(())
}
