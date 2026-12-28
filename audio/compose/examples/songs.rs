//! Bench only (never merged): every bowed part of many songs, as the pages
//! hand it to its player: how each held note goes.
use compose::vau;
use dsp::cello::{Cellist, Ear, player::{EXACT, Given}};

const BASS_EAR: Ear = Ear {
    off: [
        [
            11.0, 13.0, 13.0, 18.0, 19.0, 19.0, 25.0, 26.0, 28.0, 26.0, 26.0, 26.0, 26.0, 26.0,
            29.0, 29.0, 34.0, 34.0, 34.0, 34.0, 34.0, 34.0, 34.0, 34.0, 34.0,
        ],
        [
            9.0, 13.0, 13.0, 14.0, 14.0, 14.0, 14.0, 14.0, 17.0, 19.0, 17.0, 17.0, 19.0, 19.0,
            22.0, 22.0, 23.0, 22.0, 22.0, 22.0, 22.0, 22.0, 22.0, 22.0, 22.0,
        ],
        [
            9.0, 11.0, 11.0, 12.0, 13.0, 13.0, 12.0, 10.0, 10.0, 10.0, 11.0, 11.0, 12.0, 13.0,
            13.0, 13.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0,
        ],
        [
            8.0, 8.0, 8.0, 8.0, 9.0, 10.0, 10.0, 11.0, 12.0, 12.0, 12.0, 12.0, 11.0, 11.0, 11.0,
            11.0, 11.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0,
        ],
    ],
};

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
                        if given.0.name == "bass" && !seen.contains(&what) {
                            seen.push(what);
                            parts.lock().unwrap().push((format!("{}-{n}", vau::GENRES[g].replace(' ', "-")), given));
                        }
                    }
                }
            }).unwrap();
        }
    });
    let mut parts = parts.into_inner().unwrap();
    parts.sort_by(|a, b| (&a.0, a.1.1).cmp(&(&b.0, b.1.1)));
    println!("PARTS {}", parts.len());
    let jobs: Vec<(usize, u32, bool)> = (0..parts.len()).flat_map(|k| (0..4u32).flat_map(move |s| [(k, s, false), (k, s, true)])).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(&(k, extra, double)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let (song, (size, seed, asks, turns)) = &parts[k];
                    let rate = if double { 88_200.0f32 } else { 44_100.0 };
                    let mut p = Cellist::planned(size, rate, seed.wrapping_add(1000 * extra), asks, if double { &BASS_EAR } else { size.ear }, turns);
                    let frames = (p.ends().min(80.0) * f64::from(rate)) as usize;
                    // The sound's power in tenths of the time of each note.
                    let mut tenths = vec![[(0.0f64, 0u32); 10]; asks.len()];
                    let mut i = 0;
                    for f in (0..frames).step_by(2) {
                        let t = f as f64 / f64::from(rate);
                        while asks.get(i + 1).is_some_and(|a| a.at <= t) { i += 1; }
                        let x = p.run_pair();
                        let a = &asks[i];
                        if t < a.at || t >= a.at + a.len { continue; }
                        let e = &mut tenths[i][((t - a.at) / a.len * 10.0).min(9.0) as usize];
                        e.0 += f64::from(x.iter().map(|v| (v[0] + v[1]).powi(2)).sum::<f32>()); e.1 += 2;
                    }
                    for (n, (a, e)) in asks.iter().zip(&tenths).enumerate() {
                        if e.iter().any(|e| e.1 == 0) { continue; }
                        let db: Vec<String> = e.iter().map(|e| format!("{:.1}", 10.0 * (e.0 / f64::from(e.1) + 1e-20).log10())).collect();
                        println!("SAG {song} {k} {n} {extra} {} len {:.2} pitch {:.0} loud {:.1} slur {} | {}", if double { "double" } else { "normal" }, a.len, a.pitch, a.loud, a.slur, db.join(" "));
                    }
                }
            });
        }
    });
}
