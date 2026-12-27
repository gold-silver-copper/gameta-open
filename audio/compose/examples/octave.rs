//! Scratch: the riff guitar's tune an octave down and where it was: to hear, and measured.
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

const LOW: &str = "(phrase sung (pulse wrist (low (free theme))))";
const HIGH: &str = "(phrase sung (pulse wrist (free theme)))";
const WITH_THE_BOW: &str = "(guitars (loud -3 (loop sung)))";
const OVER_THE_BOW: &str = "(guitars (loud -3 (high (loop sung))))";

fn render(page: &str) -> Result<(compose::pattern::score::Score, Vec<f32>), String> {
    let (score, _) = vau::score("page", page, vau::shelf)?;
    let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
    Ok((score, audio))
}

fn written(name: &str, audio: &[f32]) -> Result<(), String> {
    let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(name))
        .map_err(|e| e.to_string())?;
    w.push(audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let measured = std::env::args().nth(1).as_deref() == Some("measured");
    let (mut storms, mut bows) = (0, 0);
    for (style, most) in [
        ("atmospheric", if measured { 3 } else { 2 }),
        ("depressive", if measured { 6 } else { 4 }),
    ] {
        for n in 20..120 {
            if storms + bows >= most {
                break;
            }
            let p = vau::styled("black metal", style, n)?;
            let bowed =
                p.page.contains(WITH_THE_BOW) && p.page.contains("(phrase sound-of-bow (cello");
            // (Two cellos with the guitar under them; else only the octave.)
            let (kind, was) = match (style, bowed && !measured) {
                ("depressive", true) if bows < 1 || storms > 2 => {
                    ("bow", p.page.replace(WITH_THE_BOW, OVER_THE_BOW))
                }
                _ if p.page.contains(LOW) && storms < if measured { 6 } else { 3 } => {
                    ("octave", p.page.replace(LOW, HIGH))
                }
                _ => continue,
            };
            if kind == "bow" {
                bows += 1;
            } else {
                storms += 1;
            }
            let who: Vec<&str> = p
                .page
                .lines()
                .filter(|l| l.contains("(phrase sound-of-"))
                .collect();
            println!("@@ {style} {n} {kind} {who:?}");
            for (side, page) in [("low", &p.page), ("high", &was)] {
                let mut page = page.clone();
                if measured {
                    let from = page.find("(players").unwrap();
                    for w in ["drums", "wall", "mate", "bass", "bow", "upper", "held"] {
                        let Some(at) = page[from..].find(&format!("({w} ")).map(|k| from + k)
                        else {
                            continue;
                        };
                        let Some(l) = page[at..].find("(level ").map(|k| at + k) else {
                            continue;
                        };
                        let e = l + page[l..].find(')').unwrap();
                        page.replace_range(l..=e, "(level -60)");
                    }
                }
                let (score, audio) = render(&page)?;
                let bar = 240.0 / f64::from(score.chart.bpm.get());
                if !measured {
                    written(&format!("{style}-{n}-{kind}-{side}.wav"), &audio)?;
                    let last = score
                        .chart
                        .sections
                        .iter()
                        .rfind(|s| s.name.starts_with("full"))
                        .unwrap();
                    println!(
                        "@T {style} {n} {kind} {side} last storm {:.2} {:.2}",
                        last.span.from().to_f64() * bar,
                        last.span.to().to_f64() * bar
                    );
                    continue;
                }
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
                    seen.sort_by(|x, y| x.0.total_cmp(&y.0));
                    if let Some(m) = seen.get(seen.len() / 2) {
                        println!(
                            "@M {style} {n} {side} {} line {:+.1} at {:.0} Hz, body {:.0}",
                            s.name,
                            m.2 - m.3,
                            m.1,
                            m.3
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
