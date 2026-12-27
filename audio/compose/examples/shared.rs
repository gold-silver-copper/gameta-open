//! Scratch: lone open strokes of palmed guitars, as they are and with the hand kept on.
use compose::pattern::tower::genre::Sound;
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What, play::Instrument};
use std::sync::atomic::Ordering;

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

const CHUGS: [&str; 4] = ["thall", "eight string", "baritone", "djent"];

fn main() -> Result<(), String> {
    for (genre, style) in [
        ("black metal", "depressive"),
        ("breakcore", "metal"),
        ("living", "iron"),
    ] {
        // (How many each palmed player has from B3 up: the worst three songs.)
        let mut worst: Vec<(usize, u64, String, String)> = Vec::new();
        let mut songs = 0;
        for n in 0..120u64 {
            if songs == 25 {
                break;
            }
            let page = if genre == "living" {
                match vau::style(genre, n) {
                    Some(s) if s == style => vau::page(genre, n)?,
                    _ => continue,
                }
            } else {
                vau::page_as(genre, style, n)?
            };
            songs += 1;
            let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
            let bar = 240.0 / f64::from(song.bpm);
            let mut most = (0, String::new(), String::new());
            for p in &song.players {
                let Instrument::Sound(Sound::Guitar(g)) = p.instrument else {
                    continue;
                };
                if !CHUGS.contains(&g.name) {
                    continue;
                }
                let mut all: Vec<(f64, f64, f32)> = Vec::new();
                for e in song
                    .music
                    .events
                    .iter()
                    .filter(|e| e.part.as_deref() == Some(&*p.name))
                {
                    if let What::Note { pitch, .. } = e.what {
                        all.push((e.at.to_f64() * bar, e.len.to_f64() * bar, pitch));
                    }
                }
                all.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.total_cmp(&a.2)));
                all.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01);
                let lone = all
                    .windows(3)
                    .filter(|w| {
                        w[1].1 >= 0.2
                            && w[1].1 < 0.8
                            && w[0].1 < 0.2
                            && w[2].1 < 0.2
                            && w[1].2 >= 59.0
                    })
                    .count();
                if lone > most.0 {
                    most = (lone, p.name.to_string(), g.name.to_owned());
                }
            }
            worst.push((most.0, n, most.1, most.2));
        }
        worst.sort_by(|a, b| b.0.cmp(&a.0));
        for (lone, n, who, amp) in worst.into_iter().take(3).filter(|w| w.0 > 0) {
            let mut page = if genre == "living" {
                vau::page(genre, n)?
            } else {
                vau::page_as(genre, style, n)?
            };
            let from = page.find("(players").unwrap();
            for w in [
                "drums", "guitars", "wall", "mate", "twin", "bass", "bow", "upper", "held", "lead",
                "second", "sub", "break", "deck",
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
            for hand in [false, true] {
                vau::play::HAND.store(hand, Ordering::Relaxed);
                let (score, _) = vau::score("page", &page, vau::shelf)?;
                let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
                let bar = 240.0 / f64::from(score.chart.bpm.get());
                let mut said = Vec::new();
                for s in &score.chart.sections {
                    let bin = f64::from(RATE) / N as f64;
                    let mut lines: Vec<(f64, f64)> = windows(
                        &audio,
                        s.span.from().to_f64() * bar,
                        s.span.to().to_f64() * bar,
                    )
                    .iter()
                    .filter(|p| db(band(p, 150.0, 1200.0)) > -45.0)
                    .map(|p| {
                        let k = ((1400.0 / bin) as usize..(3200.0 / bin) as usize)
                            .max_by(|x, y| p[*x].total_cmp(&p[*y]))
                            .unwrap();
                        (db(p[k]) - db(band(p, 150.0, 1200.0)), k as f64 * bin)
                    })
                    .collect();
                    if lines.len() < 8 {
                        continue;
                    }
                    lines.sort_by(|x, y| x.0.total_cmp(&y.0));
                    let w = lines[lines.len() * 9 / 10];
                    said.push((
                        w.0,
                        lines[lines.len() / 2].0,
                        w.1,
                        format!("{} {:.0} s", s.name, s.span.from().to_f64() * bar),
                    ));
                }
                said.sort_by(|a, b| b.0.total_cmp(&a.0));
                let two: Vec<String> = said
                    .iter()
                    .take(2)
                    .map(|w| format!("{:.1} ({:.0} Hz, middle {:.1}, {})", w.0, w.2, w.1, w.3))
                    .collect();
                println!(
                    "@H {style} {n} {who} {amp}, {lone} lone | {} | {}",
                    if hand { "hand on" } else { "as it is" },
                    two.join("; ")
                );
            }
        }
    }
    Ok(())
}
