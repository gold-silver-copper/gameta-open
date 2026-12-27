//! Scratch: two storms by 065c7810's own ruler (his `tame.rs`), the tune where it is and an octave down; and the clips.
use compose::pattern::{lower::RATE, measure};
use compose::vau;

/// dB from 2.2 to 3.2 kHz, and its strongest line there (Hz, dB), in each second.
fn high(x: &[f64]) -> (f64, f64, f64, f64) {
    let n = x.len();
    let mut re: Vec<f64> = (0..n)
        .map(|k| x[k] * (0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / n as f64).cos()))
        .collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let bin = f64::from(RATE) / n as f64;
    let (mut all, mut top, mut at) = (0.0, 0.0, 0.0);
    for k in (2200.0 / bin) as usize..(3200.0 / bin) as usize {
        let e = (re[k] * re[k] + im[k] * im[k]) / (n * n) as f64;
        all += e;
        if e > top {
            (top, at) = (e, k as f64 * bin);
        }
    }
    let db = |e: f64| 10.0 * e.max(1e-14).log10();
    let body: f64 = ((150.0 / bin) as usize..(1200.0 / bin) as usize)
        .map(|k| (re[k] * re[k] + im[k] * im[k]) / (n * n) as f64)
        .sum();
    (db(all), at, db(top), db(body))
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -std::f64::consts::TAU / len as f64;
        for i in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((a * k as f64).cos(), (a * k as f64).sin());
                let (p, q) = (i + k, i + k + len / 2);
                let (x, y) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c);
                (re[q], im[q]) = (re[p] - x, im[p] - y);
                re[p] += x;
                im[p] += y;
            }
        }
        len <<= 1;
    }
}

fn main() -> Result<(), String> {
    for (style, n) in [("depressive", 14), ("atmospheric", 17)] {
        let p = vau::styled("black metal", style, n)?;
        let from = p.page.find("(players").unwrap();
        let who = [
            "drums", "guitars", "wall", "mate", "bass", "bow", "upper", "held",
        ];
        let there: Vec<&str> = (who.into_iter())
            .filter(|w| p.page[from..].contains(&format!("({w} sound-of-{w} ")))
            .collect();
        // (The riff guitar alone, in its own sound and in others.)
        let own = p.page.find("(phrase sound-of-guitars").unwrap();
        assert!(own < from, "the sounds stand before the players");
        let mut deep = 0;
        let end = own
            + p.page[own..]
                .char_indices()
                .find(|(_, c)| {
                    deep += i32::from(*c == '(') - i32::from(*c == ')');
                    deep == 0
                })
                .unwrap()
                .0;
        let sound = p.page[own..=end]
            .trim_start_matches("(phrase sound-of-guitars")
            .trim();
        let sound = &sound[..sound.len() - 1];
        let ways: Vec<(&str, String)> = vec![("its own", sound.to_owned()), ("an octave down", sound.to_owned())];
        for (solo, sound) in ways {
            if sound.contains("then") {
                continue;
            }
            let low = |page: String| {
                if solo != "an octave down" {
                    return page;
                }
                let was = "(phrase sung (pulse wrist (free theme)))";
                assert!(page.contains(was), "the tune is picked otherwise");
                page.replace(was, "(phrase sung (pulse wrist (low (free theme))))")
            };
            let keep = |what: &str, audio: &[f32]| -> Result<(), String> {
                let name = format!("{style}-{n}-{}-{what}.wav", solo.replace(' ', "-"));
                let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name)).map_err(|e| e.to_string())?;
                w.push(audio).and_then(|()| w.finish()).map_err(|e| e.to_string())
            };
            let (whole, _) = vau::score("page", &low(p.page.clone()), vau::shelf)?;
            keep("band", &measure::render(&whole, 3.0).map_err(|e| e.0)?)?;
            let mut page = p.page.clone();
            for w in &there {
                if *w != "guitars" {
                    let at = from + page[from..].find(&format!("({w} sound-of-{w} ")).unwrap();
                    let l = at + page[at..].find("(level ").unwrap();
                    let e = l + page[l..].find(')').unwrap();
                    page.replace_range(l..=e, "(level -60)");
                }
            }
            page.replace_range(own..=end, &format!("(phrase sound-of-guitars {sound})"));
            page = low(page);
            let (score, _) = vau::score("page", &page, vau::shelf)?;
            let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
            keep("guitar", &audio)?;
            let mono: Vec<f64> = audio
                .chunks(2)
                .map(|f| 0.5 * f64::from(f[0] + f[1]))
                .collect();
            let bar = 240.0 / f64::from(p.score.chart.bpm.get());
            for s in &p.score.chart.sections {
                let (a, b) = (s.span.from().to_f64() * bar, s.span.to().to_f64() * bar);
                let mut seen: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut t = a;
                while t + 0.75 < b {
                    let k = (t * f64::from(RATE)) as usize;
                    if let Some(x) = mono.get(k..k + 32_768) {
                        seen.push(high(x));
                    }
                    t += 0.75;
                }
                seen.sort_by(|x, y| x.0.total_cmp(&y.0));
                if let Some(m) = seen.get(seen.len() / 2).filter(|m| m.3 > -60.0) {
                    println!(
                        "@@ {style} {n} | {solo} | {} {a:.0}..{b:.0} | body {:.1} band {:+.1} line {:+.1} at {:.0} Hz",
                        s.name,
                        m.3,
                        m.0 - m.3,
                        m.2 - m.3,
                        m.1
                    );
                }
            }
        }
    }
    Ok(())
}
