//! Scratch: storms where the riff guitar has the tune high: `strings hear` writes the
//! songs, `strings alone` measures that guitar by itself.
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
    let of = |k: usize| {
        std::env::args()
            .nth(k)
            .and_then(|x| x.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let _ = of(1);
    for n in [20, 39, 40] {
        let p = vau::styled("black metal", "raw", n)?;
        for v in p.versions.iter().filter(|v| v.phrase == "wrist") {
            println!(
                "@V {n} from {:.0} s {}",
                v.from * 240.0 / f64::from(p.score.chart.bpm.get()),
                v.text.replace('\n', " ")
            );
        }
        for l in p
            .page
            .lines()
            .filter(|l| l.contains("(phrase wrist") || l.contains("(phrase sung"))
        {
            println!("@P {n} {l}");
        }
        // (As it is; the same with the hand on every note of the tune, as it lies on
        // the short ones; and an octave down.)
        const SUNG: &str = "(phrase sung (pulse wrist (free theme)))";
        assert!(p.page.contains(SUNG), "{n}");
        for (side, sung) in [
            ("as it is", SUNG),
            (
                "the hand stays on",
                "(phrase sung (shaped palm (shape 0.5) (pulse wrist (free theme))))",
            ),
            (
                "an octave down",
                "(phrase sung (pulse wrist (low (free theme))))",
            ),
        ] {
            let mut page = p.page.replace(SUNG, sung);
            let from = page.find("(players").unwrap();
            for w in ["drums", "wall", "mate", "bass", "bow", "upper", "held"] {
                let Some(at) = page[from..].find(&format!("({w} ")).map(|k| from + k) else {
                    continue;
                };
                let Some(l) = page[at..].find("(level ").map(|k| at + k) else {
                    continue;
                };
                let e = l + page[l..].find(')').unwrap();
                page.replace_range(l..=e, "(level -60)");
            }
            let amp: String = p
                .page
                .split("(phrase sound-of-guitars")
                .nth(1)
                .unwrap_or("")
                .trim_start()
                .trim_start_matches('(')
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != ')')
                .collect();
            let (score, _) = vau::score("page", &page, vau::shelf)?;
            // (The hottest scene in which it has the tune, and no more of the song: from there on.)
            let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
            let bar = 240.0 / f64::from(score.chart.bpm.get());
            let mono: Vec<f64> = audio
                .chunks(2)
                .map(|f| 0.5 * f64::from(f[0] + f[1]))
                .collect();
            let mut said = Vec::new();
            for s in &score.chart.sections {
                let (a, b) = (s.span.from().to_f64() * bar, s.span.to().to_f64() * bar);
                let mut seen = Vec::new();
                let mut t = a;
                while t + 0.75 < b {
                    let k = (t * f64::from(RATE)) as usize;
                    if let Some(x) = mono.get(k..k + 32_768) {
                        let h = high(x);
                        if h.3 > -45.0 {
                            seen.push(h);
                        }
                    }
                    t += 0.75;
                }
                if seen.len() < 4 {
                    continue;
                }
                seen.sort_by(|x, y| (x.2 - x.3).total_cmp(&(y.2 - y.3)));
                let (m, w) = (seen[seen.len() / 2], seen[seen.len() * 9 / 10]);
                said.push((w.2 - w.3, m.2 - m.3, w.1, format!("{} {a:.0} s", s.name)));
            }
            said.sort_by(|x, y| y.0.total_cmp(&x.0));
            for w in said.iter().take(3) {
                println!(
                    "@R {n} {amp} {side}: worst tenth {:+.1} middle {:+.1} at {:.0} Hz in {}",
                    w.0, w.1, w.2, w.3
                );
            }
        }
    }
    // (Song 20 in the full band, for the ear: the hand on it, and an octave down.)
    let p = vau::styled("black metal", "raw", 20)?;
    for (side, sung) in [
        (
            "hand",
            "(phrase sung (shaped palm (shape 0.5) (pulse wrist (free theme))))",
        ),
        ("down", "(phrase sung (pulse wrist (low (free theme))))"),
    ] {
        let page = p
            .page
            .replace("(phrase sung (pulse wrist (free theme)))", sung);
        assert_ne!(page, p.page);
        let (score, _) = vau::score("page", &page, vau::shelf)?;
        let audio = measure::render(&score, 2.0).map_err(|e| e.0)?;
        let bar = 240.0 / f64::from(score.chart.bpm.get());
        let s = score
            .chart
            .sections
            .iter()
            .find(|s| s.name == "quiet 1")
            .ok_or("no such scene")?;
        println!(
            "@T 20 {side} {:.2} {:.2}",
            s.span.from().to_f64() * bar,
            s.span.to().to_f64() * bar
        );
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
            "raw-20-{side}.wav"
        )))
        .map_err(|e| e.to_string())?;
        w.push(&audio)
            .and_then(|()| w.finish())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
