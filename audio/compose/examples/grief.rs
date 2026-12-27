//! Scratch: depressive's palmed guitars with the hand on: the squeal, and what is left
//! of a long note at its end.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};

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

const PALMED: [&str; 4] = ["thall", "eight-string", "baritone", "djent"];

/// Its page with this said of the sound of every palmed guitar, and only `who` heard.
fn said(page: &str, more: &str, who: Option<&str>) -> (String, Vec<String>) {
    let mut page = page.to_owned();
    let mut told = Vec::new();
    for w in ["guitars", "wall", "mate"] {
        let head = format!("(phrase sound-of-{w}");
        let Some(at) = page.find(&head).map(|k| k + head.len()) else {
            continue;
        };
        let open = at + page[at..].find('(').unwrap() + 1;
        let end = open
            + page[open..]
                .find(|c: char| c.is_whitespace() || c == ')')
                .unwrap();
        let amp = page[open..end].to_owned();
        told.push(format!("{w}={amp}"));
        if PALMED.contains(&&*amp) && !more.is_empty() {
            // (What the page says of it goes, and this stands in its place.)
            let mut deep = 1;
            let close = end
                + page[end..]
                    .char_indices()
                    .find(|(_, c)| {
                        deep += i32::from(*c == '(') - i32::from(*c == ')');
                        deep == 0
                    })
                    .unwrap()
                    .0;
            let mut own = page[end..close].to_owned();
            for word in ["(mic ", "(pick-hardness ", "(palm "] {
                if more.contains(word)
                    && let Some(k) = own.find(word)
                {
                    let e = k + own[k..].find(')').unwrap();
                    own.replace_range(k..=e, "");
                }
            }
            page.replace_range(end..close, &format!("{own} {more}"));
        }
    }
    if let Some(who) = who {
        let from = page.find("(players").unwrap();
        for w in [
            "drums", "guitars", "wall", "mate", "bass", "bow", "upper", "held",
        ] {
            if w == who {
                continue;
            }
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
    (page, told)
}

fn main() -> Result<(), String> {
    const FROST: &str = "(palm 0.5) (mic 0.6) (pick-hardness 0.7)";
    for (n, who, name) in [
        (16, "mate", "full 3"),
        (0, "guitars", "full 2"),
        (19, "wall", "full 3"),
    ] {
        let p = vau::styled("black metal", "depressive", n)?;
        let bar = 240.0 / f64::from(p.score.chart.bpm.get());
        let s = p
            .score
            .chart
            .sections
            .iter()
            .find(|s| s.name == name)
            .ok_or("no such scene")?;
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        let song = vau::song("page", &p.page, vau::shelf).map_err(|e| e.to_string())?;
        // (Its strokes in that scene: when, how long in seconds, how high.)
        let mut all: Vec<(f64, f64, f32)> = (song.music.events.iter())
            .filter(|e| {
                e.part.as_deref() == Some(who) && e.at.to_f64() >= a - 1e-6 && e.at.to_f64() < b
            })
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => {
                    Some((e.at.to_f64() * bar, e.len.to_f64() * bar, pitch))
                }
                _ => None,
            })
            .collect();
        all.sort_by(|x, y| x.0.total_cmp(&y.0));
        all.dedup_by(|x, y| (x.0 - y.0).abs() < 0.01);
        let long = all.iter().filter(|x| x.1 >= 0.2).count();
        println!(
            "@G {n} {who} {:?} {:.0} bpm, {name}: {} strokes, {long} over 0.2 s; first {}",
            said(&p.page, "", None).1,
            p.score.chart.bpm.get(),
            all.len(),
            all.iter()
                .take(12)
                .map(|x| format!("{:.2}s/{:.0}", x.1, x.2))
                .collect::<Vec<_>>()
                .join(" ")
        );
        for v in p.versions.iter().filter(|v| v.phrase == "wrist") {
            println!(
                "@V {n} bar {:.0} {}",
                v.from + 1.0,
                v.text.replace('\n', " ")
            );
        }
        for (way, more) in [
            ("as it is", ""),
            ("hand", "(palm 0.5)"),
            ("hand and frost", FROST),
        ] {
            let (score, _) = vau::score("page", &said(&p.page, more, Some(who)).0, vau::shelf)?;
            let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
            let bin = f64::from(RATE) / N as f64;
            let mut lines: Vec<(f64, f64)> = windows(&audio, a * bar, b * bar)
                .iter()
                .map(|p| {
                    let k = ((1400.0 / bin) as usize..(3200.0 / bin) as usize)
                        .max_by(|x, y| p[*x].total_cmp(&p[*y]))
                        .unwrap();
                    (db(p[k]) - db(band(p, 150.0, 1200.0)), k as f64 * bin)
                })
                .collect();
            lines.sort_by(|x, y| x.0.total_cmp(&y.0));
            // (Of a long note: its last tenth of a second but the end, against its first.)
            let level = |t: f64| {
                let k = 2 * (t * f64::from(RATE)) as usize;
                let x = &audio[k..k + 2 * (0.05 * f64::from(RATE)) as usize];
                db(x.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / x.len() as f64)
            };
            let mut falls: Vec<f64> = all
                .iter()
                .filter(|x| x.1 >= 0.25)
                .map(|x| level(x.0 + x.1 - 0.07) - level(x.0 + 0.04))
                .collect();
            falls.sort_by(f64::total_cmp);
            let (m, w) = (lines[lines.len() / 2], lines[lines.len() * 9 / 10]);
            println!(
                "@H {n} {who} | {way} | squeal worst {:.1} at {:.0} Hz, middle {:.1} | a long note falls {:.1} dB, of {}",
                w.0,
                w.1,
                m.0,
                falls.get(falls.len() / 2).copied().unwrap_or(0.0),
                falls.len()
            );
            if n == 16 {
                let (score, _) = vau::score("page", &said(&p.page, more, None).0, vau::shelf)?;
                let audio = measure::render(&score, 2.0).map_err(|e| e.0)?;
                let r = f64::from(RATE);
                let cut = &audio
                    [2 * (a * bar * r) as usize..(2 * (b * bar * r) as usize).min(audio.len())];
                let mut f = synth::play::wav::Writer::create_new(std::path::Path::new(&format!(
                    "{}.wav",
                    way.replace(' ', "-")
                )))
                .map_err(|e| e.to_string())?;
                f.push(cut)
                    .and_then(|()| f.finish())
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}
