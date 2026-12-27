//! Scratch: whole trap songs pressed by so many dB more: loudness, and what the drums keep over the low end in the drops.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
fn band(x: &[f32], lo: f64, hi: f64) -> Vec<f64> {
    let k = |f: f64| 1.0 - (-2.0 * std::f64::consts::PI * f / RATE as f64).exp();
    let (h, l) = (k(lo), k(hi)); let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
    x.chunks(2).map(|f| { let v = f64::from(f[0] + f[1]) / 2.0; let z = if lo > 0.0 { a += h * (v - a); let y = v - a; b += h * (y - b); y - b } else { v }; c += l * (z - c); d += l * (c - d); d }).collect()
}
fn db(x: f64) -> f64 { 10.0 * x.max(1e-12).log10() }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let steps: Vec<f64> = a[0].split(',').map(|x| x.parse().unwrap()).collect();
    let mut jobs = Vec::new();
    for st in ["pluggnb", "ukdrill"] { for n in [93_064u64, 93_084, 93_075, 93_085, 93_041, 93_043, 93_046, 93_049] { for s in &steps { jobs.push((st, n, *s)); } } }
    let (next, out) = (AtomicUsize::new(0), Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(&(st, n, more)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
        let page = vau::styled("trap", st, n).unwrap().page;
        let i = page.find("(press ").unwrap() + 7; let e = i + page[i..].find(' ').unwrap();
        let said = &page[i..e]; let now: f64 = said.split_once('/').map_or_else(|| said.parse().unwrap(), |(a, b)| a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap());
        let text = format!("{}{:.2}{}", &page[..i], now + more, &page[e..]);
        let (score, _) = vau::score("page", &text, vau::shelf).unwrap();
        let audio = measure::render(&score, 2.0).unwrap();
        let bpm = score.chart.bpm.get();
        let whole = dsp::measure::loudness(&audio, RATE as f32);
        let mut x: Vec<f32> = Vec::new();
        for s in score.chart.sections.iter().filter(|s| s.name.starts_with("full")) { let (f, t) = (measure::frame(s.span.from().to_f64(), bpm, RATE as f32), measure::frame(s.span.to().to_f64(), bpm, RATE as f32)); x.extend(&audio[2 * f..(2 * t).min(audio.len())]); }
        let sub = band(&x, 0.0, 90.0); let sub = db(sub.iter().map(|v| v * v).sum::<f64>() / sub.len() as f64);
        // The hits: the loudest hundredth of its five-millisecond windows.
        let hits = |lo: f64, hi: f64| { let b = band(&x, lo, hi); let mut w: Vec<f64> = b.chunks(RATE as usize / 200).map(|c| c.iter().map(|v| v * v).sum::<f64>() / c.len() as f64).collect(); w.sort_by(f64::total_cmp); db(w[w.len() * 99 / 100]) };
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs())); let rms = x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len() as f64;
        let _g = out.lock().unwrap();
        println!("PRESS {st} {n} {more:+} whole {whole:.2} drop {:.2} snare-over-sub {:.2} hats-over-sub {:.2} crest {:.2}", dsp::measure::loudness(&x, RATE as f32), hits(800.0, 4000.0) - sub, hits(6000.0, 16000.0) - sub, 20.0 * f64::from(peak).log10() - db(rms));
    }); });
}
