//! Scratch: how breakcores begin, what of them changed, and how far a hot beginning is under the drop.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
fn main() {
    let mut jobs: Vec<(&str, u64)> = (0..200).map(|n| ("any", n)).collect();
    for w in ["mashcore", "raggacore"] { jobs.extend((93_000..93_060).chain(93_300..93_310).map(|n| (w, n))); }
    let (next, out) = (AtomicUsize::new(0), Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(&(w, n)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
        let p = if w == "any" { vau::piece("breakcore", n) } else { vau::styled("breakcore", w, n) }.unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let style = p.page.split("(style ").nth(1).unwrap().split(')').next().unwrap().to_owned();
        let secs: Vec<(f64, f64, String, f64)> = s.music.events.iter().filter_map(|e| match &e.what { What::Section { role, heat } => Some((e.at.to_f64(), e.len.to_f64(), role.to_string(), f64::from(*heat))), _ => None }).collect();
        let hash = |x: &str| { let mut h = DefaultHasher::new(); x.hash(&mut h); h.finish() };
        let end = secs[0].1;
        let rest: String = p.beats.iter().filter(|b| b.at >= end - 1e-6).map(|b| format!("{b:?}")).collect();
        let hot = secs[0].3 >= 0.62;
        let by = if hot {
            let chart = &p.score.chart;
            let from = chart.sections.iter().find(|x| x.name.starts_with("full")).unwrap().span.from().to_f64();
            let (bpm, bar) = (chart.bpm.get(), s.meter.to_f64());
            let heard = measure::first(&p.score, measure::frame(from + 8.0 * bar, bpm, RATE as f32)).unwrap();
            let l = |b| measure::loudness(&heard, RATE as f32, bpm, b);
            let (o, r) = ((0.0, secs[0].1), (secs[1].0, secs[1].0 + secs[1].1));
            let low = |b: (f64, f64)| { let (i, j) = (measure::frame(b.0, bpm, RATE as f32), measure::frame(b.1, bpm, RATE as f32)); let k = 1.0 - (-2.0 * std::f64::consts::PI * 80.0 / RATE as f64).exp(); let (mut a, mut c, mut e) = (0.0f64, 0.0f64, 0.0f64); for f in heard[2 * i..(2 * j).min(heard.len())].chunks(2) { let x = f64::from(f[0] + f[1]) / 2.0; a += k * (x - a); c += k * (a - c); e += c * c; } 10.0 * (e / (j - i) as f64).max(1e-12).log10() };
            format!("{:.1} next {} {:.1} low {:.1}", l((from, from + 8.0 * bar)) - l((0.0, 4.0 * bar)), secs[1].2, l(r) - l(o), low(r) - low(o))
        } else { "-".into() };
        let _g = out.lock().unwrap();
        println!("BEGINS {w} {n} {style} {:.2} page {:x} rest {:x} under {by}", secs[0].3, hash(&p.page), hash(&rest));
    }); });
}
