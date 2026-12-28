//! Bench only (never merged): who bows in thall, how many at once, and what a
//! player costs over the instrument played.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
use std::{hint::black_box, time::Instant};
fn main() {
    for n in [84u64, 4, 3, 1, 2, 5, 6, 7, 8, 9, 10, 11, 12] {
        let text = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            let text = vau::page("thall", n).unwrap();
            EXACT.with_borrow_mut(Vec::clear);
            let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
            compose::pattern::lower::lower(&score).unwrap();
            let parts = EXACT.with_borrow_mut(std::mem::take);
            for l in text.lines().filter(|l| ["cello", "viola", "violin", "double-bass", "bowed-low", "(style"].iter().any(|w| l.contains(w))) { println!("WHO {n} page {}", l.trim()); }
            let end = parts.iter().flat_map(|p| p.2.iter().map(|a| a.at + a.len)).fold(0.0, f64::max);
            for (k, (size, _, asks, _)) in parts.iter().enumerate() {
                println!("WHO {n} part {k} {} over {} notes {} from {:.0} to {:.0}, bowing {:.0} s, pitch {:.0} to {:.0}", size.name, size.over, asks.len(), asks.first().map_or(0.0, |a| a.at), asks.last().map_or(0.0, |a| a.at + a.len), asks.iter().map(|a| a.len).sum::<f64>(), asks.iter().map(|a| a.pitch).fold(200.0, f32::min), asks.iter().map(|a| a.pitch).fold(0.0, f32::max));
            }
            let at = |t: f64| parts.iter().filter(|p| p.2.iter().any(|a| a.at <= t && t < a.at + a.len + 0.5)).map(|p| p.0.name).collect::<Vec<_>>();
            let mut runs: Vec<(f64, f64, String)> = Vec::new();
            for i in 0..end as usize { let who = at(i as f64 + 0.5).join("+"); match runs.last_mut() { Some(r) if r.2 == who => r.1 += 1.0, _ => runs.push((i as f64, i as f64 + 1.0, who)) } }
            for r in runs.iter().filter(|r| r.1 - r.0 >= 4.0) { println!("WHO {n} at {:.0} to {:.0}: {}", r.0, r.1, r.2); }
            parts
        }).unwrap().join().unwrap();
        if n != 84 && n != 4 { continue; }
        for (k, (size, seed, asks, turns)) in text.into_iter().enumerate() {
            let rate = 44_100.0 * size.over as f32;
            let from = asks[0].at;
            let (mut made, _) = Cellist::rehearsed_turned(&size, rate, seed, &asks, 0, &turns);
            made.take_up(from);
            let pairs = (8.0 * rate) as usize / 2;
            let best = |f: &mut dyn FnMut()| (0..5).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() }).fold(f64::INFINITY, f64::min) / 8.0 * 1e3;
            let whole = best(&mut || { let mut p = made.clone(); for _ in 0..pairs { black_box(p.run_pair()); } });
            // The same bow and hand, already reckoned.
            let mut p = made.clone();
            let mut did = Vec::with_capacity(pairs);
            for _ in 0..pairs { did.push(p.both()); }
            let bare = best(&mut || { let mut c = made.cello().clone(); for (b, h) in &did { black_box(c.run(b, h)); black_box(c.run(b, h)); } });
            println!("COST thall {n} part {k} {}: player {whole:.2} ms a second, the instrument alone {bare:.2}", size.name);
        }
    }
}
