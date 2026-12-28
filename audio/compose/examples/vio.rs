//! Bench only (never merged): songs for blind pairs: six he knows, and of those
//! he does not the viola's that is held longest, the violin's with the most notes
//! a second and the violin's that lies highest (a violin of 30 s at least).
use compose::{pattern::measure, vau};
use dsp::cello::player::EXACT;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
fn page(g: &str, n: u64) -> Option<String> {
    if g == "gaze" { vau::page_as("breakcore", "gaze", n).ok() } else { vau::page(g, n).ok() }
}
fn main() {
    let tag = std::env::args().nth(1).unwrap();
    let takes: Vec<(&str, u64)> = vec![("living", 9), ("living", 94)];
    for &(g, n) in &takes {
        let (score, _) = vau::score("song", &page(g, n).unwrap(), vau::shelf).unwrap();
        EXACT.with_borrow_mut(Vec::clear);
        compose::pattern::lower::lower(&score).unwrap();
        for (k, p) in EXACT.with_borrow_mut(std::mem::take).iter().enumerate() { println!("PART {g} {n} {k} {} body {:?}", p.0.name, p.3.body); for a in &p.2 { println!("ASK {g} {n} {k} {} {:.2} {:.2} {:.0} {:.1}", p.0.name, a.at, a.len, a.pitch, a.loud); } }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..3 { let (tag, next, takes) = (&tag, &next, &takes); std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        while let Some(&(g, n)) = takes.get(next.fetch_add(1, Relaxed)) {
            let (score, _) = vau::score("song", &page(g, n).unwrap(), vau::shelf).unwrap();
            synth::play::wav::write(std::path::Path::new(&format!("{tag}-{}-{n}.wav", g.replace(' ', "-"))), &measure::render(&score, 2.0).unwrap()).unwrap();
        }
    }).unwrap(); });
}
