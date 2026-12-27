//! Bench only (never merged): the songs of three genres in which the bowed
//! levelling gives the most back, whole, for blind pairs.
use compose::{pattern::measure, vau};
use dsp::cello::player::EXACT;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};
fn page(g: &str, n: u64) -> Option<String> {
    if g == "gaze" { vau::page_as("breakcore", "gaze", n).ok() } else { vau::page(g, n).ok() }
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let all: Vec<(&str, u64)> = vau::GENRES.iter().copied().chain(["gaze"]).flat_map(|g| (1..41).map(move |n| (g, n))).collect();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::<(f64, &str, u64)>::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || {
        while let Some(&(g, n)) = all.get(next.fetch_add(1, Relaxed)) {
            EXACT.with_borrow_mut(Vec::clear);
            let Some(text) = page(g, n) else { continue };
            let Ok((score, _)) = vau::score("song", &text, vau::shelf) else { continue };
            if compose::pattern::lower::lower(&score).is_err() { continue; }
            let parts = EXACT.with_borrow_mut(std::mem::take);
            // (How much is given back, as the player reckons it, dB, times how long it is played.)
            let still = |l: &[(f64, f32)]| l.first().filter(|a| l.iter().all(|b| b.1 == a.1)).map_or(0.0, |a| f64::from(a.1));
            let mut held: f64 = 0.0;
            for p in &parts { held += 6.02 * (0.5 * still(&p.3.place) + 0.23 * still(&p.3.age).max(0.0)).abs() * p.2.iter().map(|a| a.len).sum::<f64>(); }
            if held <= 0.0 { continue; }
            found.lock().unwrap().push((held, g, n));
        }
    }).unwrap(); });
    let mut found = found.into_inner().unwrap();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)).then(a.2.cmp(&b.2)));
    for f in &found { println!("VIO {} {} given back {:.0} dB s", f.1, f.2, f.0); }
    let mut takes: Vec<(&str, u64)> = Vec::new();
    for f in &found { if takes.len() < 3 && !takes.iter().any(|t| t.0 == f.1) { takes.push((f.1, f.2)); } }
    std::thread::scope(|s| for (g, n) in takes { let tag = tag.clone(); std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        let (score, _) = vau::score("song", &page(g, n).unwrap(), vau::shelf).unwrap();
        println!("TAKES {g} {n}");
        synth::play::wav::write(std::path::Path::new(&format!("{tag}-{}-{n}.wav", g.replace(' ', "-"))), &measure::render(&score, 2.0).unwrap()).unwrap();
    }).unwrap(); });
}
