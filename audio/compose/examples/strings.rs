//! Scratch: storms where the riff guitar has the tune high: `strings hear` writes the
//! songs, `strings alone` measures that guitar by itself.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, Sound};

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

/// The raw song whose riff guitar goes highest in a storm, of the first sixty.
fn highest() -> Result<u64, String> {
    let mut most = (0.0f32, 0);
    for n in 0..60 {
        let p = vau::styled("black metal", "raw", n)?;
        for s in p
            .score
            .chart
            .sections
            .iter()
            .filter(|s| s.name.starts_with("full"))
        {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            // (How high it is in the middle of the storm's notes: a tune, not one note.)
            let mut all: Vec<f32> = (p.beats.iter())
                .filter(|x| x.who == "guitars" && x.at >= a && x.at < b)
                .filter_map(|x| match x.what {
                    Sound::Note(m) => Some(m),
                    _ => None,
                })
                .collect();
            all.sort_by(f32::total_cmp);
            if let Some(m) = all.get(all.len() / 2).filter(|m| **m > most.0) {
                most = (*m, n);
            }
        }
    }
    println!("@@ raw's highest riff: song {} at {}", most.1, most.0);
    Ok(most.1)
}

fn main() -> Result<(), String> {
    let alone = std::env::args().nth(1).as_deref() == Some("alone");
    for (style, n) in [
        ("raw", highest()?),
        ("depressive", 14),
        ("atmospheric", 17),
        ("atmospheric", 21),
    ] {
        let p = vau::styled("black metal", style, n)?;
        let mut page = p.page.clone();
        if alone {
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
        }
        let (score, _) = vau::score("page", &page, vau::shelf)?;
        let audio = measure::render(&score, 2.0).map_err(|e| e.0)?;
        let bar = 240.0 / f64::from(score.chart.bpm.get());
        let mono: Vec<f64> = audio
            .chunks(2)
            .map(|f| 0.5 * f64::from(f[0] + f[1]))
            .collect();
        for s in score
            .chart
            .sections
            .iter()
            .filter(|s| s.name.starts_with("full"))
        {
            let (a, b) = (s.span.from().to_f64() * bar, s.span.to().to_f64() * bar);
            let mut seen = Vec::new();
            let mut t = a;
            while t + 0.75 < b {
                let k = (t * f64::from(RATE)) as usize;
                if let Some(x) = mono.get(k..k + 32_768) {
                    seen.push(high(x));
                }
                t += 0.75;
            }
            // (The worst tenth, not the middle: a squeal is a moment.)
            seen.sort_by(|x, y| (x.2 - x.3).total_cmp(&(y.2 - y.3)));
            let worst = seen
                .get(seen.len() * 9 / 10)
                .copied()
                .unwrap_or((0.0, 0.0, 0.0, 0.0));
            let middle = seen
                .get(seen.len() / 2)
                .copied()
                .unwrap_or((0.0, 0.0, 0.0, 0.0));
            println!(
                "@M {style} {n} | {} {a:.2} {b:.2} | line {:+.1}, worst tenth {:+.1} at {:.0} Hz | body {:.1}",
                s.name,
                middle.2 - middle.3,
                worst.2 - worst.3,
                worst.1,
                middle.3
            );
        }
        if !alone {
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
                "{style}-{n}.wav"
            )))
            .map_err(|e| e.to_string())?;
            w.push(&audio)
                .and_then(|()| w.finish())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
