//! Bench only (never merged): the listener's notes, dry, as the songs ask them.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
const RATE: f32 = 88_200.0;
fn main() {
    let songs: [(&str, Option<&str>, u64); 3] = [("black metal", None, 3), ("black metal", None, 36), ("breakcore", Some("gaze"), 93_041)];
    std::thread::scope(|s| for (genre, style, n) in songs { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        let text = style.map_or_else(|| vau::page(genre, n), |w| vau::page_as(genre, w, n)).unwrap();
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        EXACT.with_borrow_mut(Vec::clear);
        compose::pattern::lower::lower(&score).unwrap();
        for (k, (size, seed, asks, turns)) in EXACT.with_borrow_mut(std::mem::take).into_iter().enumerate() {
            println!("PART {n} {k} {} {} notes body {:?}", size.name, asks.len(), turns.body);
            let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &turns);
            let lies: Vec<usize> = p.lies().iter().map(|l| usize::from(l.string)).collect();
            let frames = (p.ends() * f64::from(RATE)) as usize;
            let (mut i, mut heard, mut goes, mut slides, mut held, mut m) = (0usize, Vec::new(), Vec::new(), false, 1.0f32, 0u32);
            for f in (0..frames).step_by(2) {
                let t = f as f64 / f64::from(RATE);
                if asks.get(i + 1).is_some_and(|a| a.at <= t) { i += 1; heard.clear(); goes.clear(); m = 0; }
                let x = p.run_pair(); let a = &asks[i]; let hz = dsp::hz(a.pitch);
                let now = p.cello().felt(lies[i]).1 != 0.0;
                if now && !slides && held > 0.05 { m += 1; }
                held = if now { 0.0 } else { held + 2.0 * hz / RATE }; slides = now;
                if a.len < 0.5 { continue; }
                heard.extend(x.map(|x| x[0] + x[1]));
                if heard.len() >= (0.1 * RATE) as usize {
                    let part = |k: f32| [0.985f32, 0.993, 1.0, 1.007, 1.015].map(|c| { let w = std::f32::consts::TAU * hz * k * c / RATE; let (mut a, mut b) = (0.0f32, 0.0f32); for (j, v) in heard.iter().enumerate() { let h = v * (std::f32::consts::PI * j as f32 / heard.len() as f32).sin().powi(2); a += h * (w * j as f32).cos(); b += h * (w * j as f32).sin(); } a * a + b * b }).into_iter().fold(1e-20f32, f32::max);
                    let p: Vec<f32> = (1..10).map(|k| 10.0 * part(k as f32).log10()).collect();
                    let low = p[..3].iter().copied().fold(f32::MIN, f32::max);
                    let (hi, top) = p[3..].iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    println!("SLICE {n} {k} {} t {t:.2} pitch {:.0} string {} goes {:.2} high {:+.1} by {} fifth over first {:+.1}", size.name, a.pitch, lies[i], m as f32 / 0.1 / hz, top - low, hi + 4, p[4] - p[0]);
                    heard.clear(); m = 0;
                }
                let _ = &goes; goes.push(0u8); goes.clear();
            }
        }
    }).unwrap(); });
}
