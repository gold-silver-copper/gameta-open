//! Bench only (never merged): every bowed player of a few songs, dry and
//! alone, whole, to be weighed over its whole spectrum.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
fn main() {
    let songs: [(&str, Option<&str>, u64); 4] = [("black metal", None, 3), ("black metal", None, 36), ("breakcore", Some("gaze"), 93_041), ("baroque", None, 9)];
    std::thread::scope(|s| for (genre, style, n) in songs { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        let text = style.map_or_else(|| vau::page(genre, n), |w| vau::page_as(genre, w, n)).unwrap();
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        EXACT.with_borrow_mut(Vec::clear);
        compose::pattern::lower::lower(&score).unwrap();
        let parts = EXACT.with_borrow_mut(std::mem::take);
        // (The same part again, each note a ten-thousandth of a dB louder: what chance alone does.)
        for hair in 0..4usize { for (k, (size, seed, asks, turns)) in parts.iter().cloned().enumerate() {
            let asks: Vec<_> = asks.into_iter().map(|a| dsp::cello::Ask { loud: a.loud + 1e-4 * hair as f32, ..a }).collect();
            let k = 10 * hair + k;
            let over = size.over > 1;
            let rate = if over { 88_200.0f32 } else { 44_100.0 };
            let (mut p, _) = Cellist::rehearsed_turned(&size, rate, seed, &asks, 0, &turns);
            let lies: Vec<usize> = p.lies().iter().map(|l| usize::from(l.string)).collect();
            let frames = (p.ends() * f64::from(rate)) as usize;
            let mut out: Vec<f32> = Vec::new();
            for _ in (0..frames).step_by(2) {
                let [a, b] = p.run_pair();
                if over { out.extend([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]); } else { out.extend(a); out.extend(b); }
            }
            let peak = out.iter().fold(1e-9f32, |m, x| m.max(x.abs()));
            for x in &mut out { *x *= 0.9 / peak; }
            println!("DRY {n} {k} {} peak {peak:.6}", size.name);
            for (a, l) in asks.iter().zip(&lies) { println!("ASK {n} {k} {:.3} {:.3} {:.2} {l}", a.at, a.len, a.pitch); }
            synth::play::wav::write(std::path::Path::new(&format!("dry-{n}-{k}-{}.wav", size.name)), &out).unwrap();
        } }
    }).unwrap(); });
}
