//! Scratch: how each of 200 breakcores begins: who, how long, who first, how loud and how dark.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::collections::BTreeSet;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
fn main() {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let n = next.fetch_add(1, Ordering::Relaxed) as u64;
        if n >= 200 { break }
        let p = vau::piece("breakcore", n).unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let style = p.page.split("(style ").nth(1).unwrap().split(')').next().unwrap().to_owned();
        let mut secs: Vec<(f64, f64, f64)> = s.music.events.iter().filter_map(|e| match &e.what { What::Section { heat, .. } => Some((e.at.to_f64(), e.len.to_f64(), f64::from(*heat))), _ => None }).collect();
        secs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (len, heat) = (secs[0].1, secs[0].2);
        let bpm = p.score.chart.bpm.get();
        let band = &p.page[p.page.find("(players").unwrap()..];
        let who_is = |chair: &str| -> String {
            let Some(at) = band.find(&format!("({chair} ")) else { return "?".into() };
            let w = band[at + chair.len() + 2..].split_whitespace().next().unwrap().trim_matches(['(', ')']).to_owned();
            if !w.starts_with("sound-of-") { return w }
            p.page.find(&format!("(phrase {w}")).and_then(|i| p.page[i..].split_whitespace().nth(2)).unwrap_or("?").trim_matches(['(', ')']).to_owned()
        };
        let there: Vec<(f64, String)> = p.beats.iter().filter(|b| b.at < len - 1e-6).map(|b| (b.at, b.who.clone())).collect();
        let who: BTreeSet<String> = there.iter().map(|x| x.1.clone()).collect();
        let early: BTreeSet<String> = there.iter().filter(|x| x.0 < 0.5).map(|x| x.1.clone()).collect();
        let at_first: Vec<String> = early.iter().map(|c| who_is(c)).collect();
        let heard = measure::first(&p.score, measure::frame(len, bpm, RATE as f32)).unwrap();
        let k = 1.0 - (-2.0 * std::f64::consts::PI * 2000.0 / RATE as f64).exp();
        let (mut a, mut c, mut low, mut all) = (0.0f64, 0.0f64, 0.0f64, 1e-12f64);
        for f in heard.chunks(2) { let x = f64::from(f[0] + f[1]) / 2.0; a += k * (x - a); c += k * (a - c); low += (x - c) * (x - c); all += x * x; }
        let _g = out.lock().unwrap();
        println!("OPENS {n} {style} heat {heat:.2} bars {:.0} secs {:.1} who {} first {} lufs {:.1} bright {:.1}", len / s.meter.to_f64(), len * 240.0 / bpm, who.into_iter().collect::<Vec<_>>().join("+"), at_first.join("+"), measure::loudness(&heard, RATE as f32, bpm, (0.0, len)), 10.0 * (low / all).max(1e-9).log10());
    }); });
}
