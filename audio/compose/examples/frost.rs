//! Scratch: raw's palmed guitars with the hand on and some frost, against three songs a
//! listener calls raw: the squeal of that guitar alone, and how the whole band is spread.
use compose::pattern::{lower::RATE, measure};
use compose::vau;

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

const N: usize = 32_768;
const SUNG: &str = "(phrase sung (pulse wrist (free theme)))";

fn power(x: &[f64]) -> Vec<f64> {
    let mut re: Vec<f64> = (0..N)
        .map(|k| x[k] * (0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / N as f64).cos()))
        .collect();
    let mut im = vec![0.0; N];
    fft(&mut re, &mut im);
    (0..N / 2)
        .map(|k| (re[k] * re[k] + im[k] * im[k]) / (N * N) as f64)
        .collect()
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-14).log10()
}

fn band(p: &[f64], a: f64, b: f64) -> f64 {
    let bin = f64::from(RATE) / N as f64;
    p[(a / bin) as usize..(b / bin) as usize].iter().sum()
}

/// A song's scene, all of it or one player: the audio, from when to when.
fn scene(page: &str, name: &str, alone: bool) -> Result<(Vec<f32>, f64, f64), String> {
    let mut page = page.to_owned();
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
    let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
    let bar = 240.0 / f64::from(score.chart.bpm.get());
    let s = score
        .chart
        .sections
        .iter()
        .find(|s| s.name == name)
        .ok_or("no such scene")?;
    Ok((
        audio,
        s.span.from().to_f64() * bar,
        s.span.to().to_f64() * bar,
    ))
}

fn windows(audio: &[f32], a: f64, b: f64) -> Vec<Vec<f64>> {
    let mono: Vec<f64> = audio
        .chunks(2)
        .map(|f| 0.5 * f64::from(f[0] + f[1]))
        .collect();
    let mut out = Vec::new();
    let mut t = a;
    while t + 0.75 < b {
        let k = (t * f64::from(RATE)) as usize;
        if let Some(x) = mono.get(k..k + N) {
            out.push(power(x));
        }
        t += 0.25;
    }
    out
}

fn main() -> Result<(), String> {
    let hand = |x: &str, more: &str, end: &str| {
        format!("(phrase sung {more}(shaped palm (shape {x}) (pulse wrist (free theme))){end})")
    };
    let ways: Vec<(&str, String)> = vec![
        ("hand 0.5", hand("0.5", "", "")),
        (
            "mic pick",
            hand(
                "0.5",
                "(shaped mic (shape 0.6) (shaped pick-hardness (shape 0.7) ",
                "))",
            ),
        ),
        (
            "mic box",
            hand(
                "0.5",
                "(shaped mic (shape 0.6) (shaped cab (shape 0.3) ",
                "))",
            ),
        ),
        (
            "mic pick box",
            hand(
                "0.5",
                "(shaped mic (shape 0.6) (shaped pick-hardness (shape 0.7) (shaped cab (shape 0.3) ",
                ")))",
            ),
        ),
    ];
    for (n, name, ways) in [
        (20, "quiet 1", &ways),
        (39, "full 4", &ways),
        (40, "quiet 1", &ways),
    ] {
        let p = vau::styled("black metal", "raw", n)?;
        assert!(p.page.contains(SUNG), "{n}");
        if n == 20 {
            for l in p
                .page
                .split("(phrase sound-of-guitars")
                .nth(1)
                .unwrap_or("")
                .lines()
                .take(3)
            {
                println!("@P {l}");
            }
        }
        for (way, sung) in ways {
            let page = p.page.replace(SUNG, sung);
            let (audio, a, b) = scene(&page, name, true)?;
            // (Its strongest line from 1.4 to 3.2 kHz under its body.)
            let mut lines: Vec<(f64, f64)> = windows(&audio, a, b)
                .iter()
                .map(|p| {
                    let bin = f64::from(RATE) / N as f64;
                    let k = ((1400.0 / bin) as usize..(3200.0 / bin) as usize)
                        .max_by(|x, y| p[*x].total_cmp(&p[*y]))
                        .unwrap();
                    (db(p[k]) - db(band(p, 150.0, 1200.0)), k as f64 * bin)
                })
                .collect();
            lines.sort_by(|x, y| x.0.total_cmp(&y.0));
            let (m, w) = (lines[lines.len() / 2], lines[lines.len() * 9 / 10]);
            let mut all = String::new();
            if n == 20 {
                let (audio, a, b) = scene(&page, name, false)?;
                let mut sum = vec![0.0; N / 2];
                for p in windows(&audio, a, b) {
                    sum.iter_mut().zip(p).for_each(|(s, x)| *s += x);
                }
                let whole = band(&sum, 40.0, 16_000.0);
                all = [
                    (40.0, 550.0),
                    (550.0, 1400.0),
                    (1400.0, 3500.0),
                    (3500.0, 6500.0),
                    (6500.0, 11_500.0),
                ]
                .iter()
                .map(|(x, y)| format!("{:.1}", db(band(&sum, *x, *y)) - db(whole)))
                .collect::<Vec<_>>()
                .join(" ");
                if n == 20 {
                    let cut = &audio
                        [2 * (a * f64::from(RATE)) as usize..2 * (b * f64::from(RATE)) as usize];
                    let mut f = synth::play::wav::Writer::create_new(std::path::Path::new(
                        &format!("{}.wav", way.replace(' ', "-")),
                    ))
                    .map_err(|e| e.to_string())?;
                    f.push(cut)
                        .and_then(|()| f.finish())
                        .map_err(|e| e.to_string())?;
                }
            }
            println!(
                "@F {n} {name} | {way} | squeal worst {:.1} at {:.0} Hz, middle {:.1} | band by 40-550-1400-3500-6500-11500: {all}",
                w.0, w.1, m.0
            );
        }
    }
    Ok(())
}
