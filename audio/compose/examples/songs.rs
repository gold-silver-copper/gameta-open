//! Bench only (never merged): where depressive black metal leans on the bow, and
//! the two songs that do most, whole.
use compose::{pattern::measure, vau};
use dsp::cello::player::EXACT;
fn at(line: &[(f64, f32)], t: f64) -> f64 {
    let k = line.partition_point(|p| p.0 <= t);
    match (k.checked_sub(1).and_then(|k| line.get(k)), line.get(k)) {
        (Some(a), Some(b)) => f64::from(a.1) + f64::from(b.1 - a.1) * (t - a.0) / (b.0 - a.0).max(1e-9),
        (Some(p), None) | (None, Some(p)) => f64::from(p.1),
        (None, None) => 1.0,
    }
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let next = std::sync::atomic::AtomicU64::new(1);
    let all = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || loop {
        let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n > 80 { break; }
        for (from, page) in [("book", vau::page_as("black metal", "depressive", n)), ("song", vau::page("black metal", n))] {
            let Ok(text) = page else { println!("LEAN {from} {n} no page"); continue };
            if !text.contains("(style depressive)") { continue; }
            let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
            EXACT.with_borrow_mut(Vec::clear);
            compose::pattern::lower::lower(&score).unwrap();
            let (mut lean, mut over, mut most, mut who, mut spans) = (0.0f64, 0.0f64, 1.0f64, String::new(), Vec::<(f64, f64)>::new());
            for (size, _, asks, turns) in EXACT.with_borrow_mut(std::mem::take) {
                who += &format!(" {}", size.name);
                for a in &asks {
                    let k = (a.len / 0.05).ceil().max(1.0) as usize;
                    for j in 0..k {
                        let t = a.at + a.len * (j as f64 + 0.5) / k as f64;
                        let w = at(&turns.force, t);
                        if w > 1.001 { let dt = a.len / k as f64; over += dt; lean += dt * (w - 1.0); most = most.max(w);
                            match spans.last_mut() { Some(s) if t - s.1 < 3.0 => s.1 = t, _ => spans.push((t, t)) } }
                    }
                }
            }
            println!("LEAN {from} {n} lean {lean:.1} over {over:.1} s most {most:.2} by{who} spans {}", spans.iter().map(|s| format!("{:.0}-{:.0}", s.0, s.1)).collect::<Vec<_>>().join(" "));
            if from == "book" { all.lock().unwrap().push((lean, n, text.len())); }
        }
    }).unwrap(); });
    let mut all = all.into_inner().unwrap();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    std::thread::scope(|s| for (lean, n, long) in all.into_iter().take(2) { let tag = tag.clone(); std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        println!("MOST {n} lean {lean:.1} page {long}");
        let text = vau::page_as("black metal", "depressive", n).unwrap();
        std::fs::write(format!("{tag}-depressive-{n}.vau.txt"), &text).unwrap();
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-depressive-{n}.wav")), &measure::render(&score, 2.0).unwrap()).unwrap();
    }).unwrap(); });
}
