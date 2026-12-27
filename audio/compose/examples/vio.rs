//! Bench only (never merged): songs for blind pairs, one bow against the live
//! ones: the three a new bow lost in, and for the viola, the bass and the bowed
//! low the song (of forty a genre, not yet heard) that size holds longest in.
use compose::{pattern::measure, vau};
use dsp::cello::player::EXACT;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};
const HEARD: [(&str, u64); 11] = [("black metal", 3), ("black metal", 36), ("black metal", 29), ("black metal", 41), ("baroque", 9), ("baroque", 4), ("baroque", 20), ("dungeon synth", 19), ("dungeon synth", 31), ("dubstep", 4), ("gaze", 24)];
fn page(g: &str, n: u64) -> Option<String> {
    if g == "gaze" { vau::page_as("breakcore", "gaze", n).ok() } else { vau::page(g, n).ok() }
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let all: Vec<(&str, u64)> = vau::GENRES.iter().copied().chain(["gaze"]).flat_map(|g| (1..41).map(move |n| (g, n))).filter(|s| !HEARD.contains(s)).collect();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::<(&str, f64, &str, u64)>::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || {
        while let Some(&(g, n)) = all.get(next.fetch_add(1, Relaxed)) {
            EXACT.with_borrow_mut(Vec::clear);
            let Some(text) = page(g, n) else { continue };
            let Ok((score, _)) = vau::score("song", &text, vau::shelf) else { continue };
            if compose::pattern::lower::lower(&score).is_err() { continue; }
            let parts = EXACT.with_borrow_mut(std::mem::take);
            for size in ["violin", "viola", "cello", "bass", "low"] {
                let held: f64 = parts.iter().filter(|p| p.0.name == size).flat_map(|p| &p.2).map(|a| a.len).filter(|l| *l >= 0.6).sum();
                if held > 0.0 { found.lock().unwrap().push((size, held, g, n)); }
            }
        }
    }).unwrap(); });
    let mut found = found.into_inner().unwrap();
    found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.cmp(b.2)).then(a.3.cmp(&b.3)));
    let mut takes: Vec<(&str, u64)> = vec![("black metal", 3), ("black metal", 36), ("baroque", 9)];
    for size in ["viola", "bass", "low"] {
        for f in found.iter().filter(|f| f.0 == size).take(5) { println!("HOLDS {size} {} {}: {:.0} s", f.2, f.3, f.1); }
        if let Some(f) = found.iter().find(|f| f.0 == size && !takes.contains(&(f.2, f.3))) { takes.push((f.2, f.3)); println!("TAKES {size} {} {}", f.2, f.3); }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..3 { let (tag, next, takes) = (&tag, &next, &takes); std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        while let Some(&(g, n)) = takes.get(next.fetch_add(1, Relaxed)) {
            let (score, _) = vau::score("song", &page(g, n).unwrap(), vau::shelf).unwrap();
            synth::play::wav::write(std::path::Path::new(&format!("{tag}-{}-{n}.wav", g.replace(' ', "-"))), &measure::render(&score, 2.0).unwrap()).unwrap();
        }
    }).unwrap(); });
}
