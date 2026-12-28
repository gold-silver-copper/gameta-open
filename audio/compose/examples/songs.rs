//! Bench only (never merged): every bowed part of many songs, as the pages
//! hand it to its player: how each held note goes.
use compose::vau;
use dsp::cello::{Cellist, player::{EXACT, Given}};


fn main() {
    let songs: Vec<(usize, u64)> = (0..vau::GENRES.len()).flat_map(|g| (1..13).map(move |n| (g, n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parts = std::sync::Mutex::new(Vec::<(String, Given)>::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (next, songs, parts) = (&next, &songs, &parts);
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(scope, move || {
                while let Some(&(g, n)) = songs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    EXACT.with_borrow_mut(Vec::clear);
                    let Ok(text) = vau::page(vau::GENRES[g], n) else { continue };
                    let Ok((score, _)) = vau::score("song", &text, vau::shelf) else { continue };
                    if compose::pattern::lower::lower(&score).is_err() { continue; }
                    let mut seen: Vec<String> = Vec::new();
                    for given in EXACT.with_borrow_mut(std::mem::take) {
                        let what = format!("{given:?}");
                        if !given.2.is_empty() && !seen.contains(&what) {
                            seen.push(what);
                            parts.lock().unwrap().push((format!("{}-{n}", vau::GENRES[g].replace(' ', "-")), given));
                        }
                    }
                }
            }).unwrap();
        }
    });
    let mut parts = parts.into_inner().unwrap();
    parts.sort_by(|a, b| (&a.0, a.1.0.name, a.1.1).cmp(&(&b.0, b.1.0.name, b.1.1)));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((k, (song, (size, seed, asks, turns)))) = { let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); parts.get(k).map(|p| (k, p)) } {
                    let rate = 44_100.0 * size.over as f32;
                    let mut p = Cellist::rehearsed_turned(size, rate, *seed, asks, 0, turns).0;
                    let from = asks[0].at.max(0.0);
                    let (skip, frames) = ((from * f64::from(rate)) as usize, (p.ends().min(from + 60.0) * f64::from(rate)) as usize);
                    let mut heard = Vec::with_capacity(2 * frames);
                    for f in (0..frames).step_by(2) { for x in p.run_pair() { if f >= skip { heard.extend(x); } } }
                    let len = asks.iter().map(|a| a.len).sum::<f64>() / asks.len() as f64;
                    println!("PLV {song} {k} {} {} notes len {len:.2} : {:.2}", size.name.replace(' ', "-"), asks.len(), dsp::measure::loudness(&heard, rate));
                }
            });
        }
    });
}
