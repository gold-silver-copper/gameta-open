//! Bench only (never merged): every bowed part of many songs, as the pages
//! hand it to its player: how each held note goes.
use compose::vau;
use dsp::cello::{Cellist, player::{EXACT, Given, KNOBS}};

const RATE: f32 = 88_200.0;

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
                        if given.2.iter().filter(|a| a.len >= 0.6).count() >= 3 && !seen.contains(&what) {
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
    // (Those with the cello's open A held in them.)
    parts.retain(|(_, g)| g.0.name == "cello" && g.2.iter().any(|a| a.len >= 0.6 && (a.pitch - 57.0).abs() < 0.01));
    for way in std::env::args().skip(1) {
    let v: Vec<f32> = way.split(',').map(|x| x.parse().unwrap()).collect();
    *KNOBS.write().unwrap() = [v[0], v[1], v[2]];
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((song, (size, seed, asks, turns))) = parts.get(k) else { break };
                    let (mut p, _) = Cellist::rehearsed_turned(size, RATE, *seed, asks, 0, turns);
                    let lies: Vec<(usize, u8)> = p.lies().iter().map(|l| (usize::from(l.string), l.finger)).collect();
                    let frames = (p.ends().min(150.0) * f64::from(RATE)) as usize;
                    let mut i = 0;
                    let (mut slides, mut held, mut n) = (false, 1.0f32, 0u32);
                    let (mut heard, mut goes, mut since) = (Vec::new(), Vec::new(), 0usize);
                    let mut bow = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for f in (0..frames).step_by(2) {
                        let t = f as f64 / f64::from(RATE);
                        if asks.get(i + 1).is_some_and(|a| a.at <= t) {
                            i += 1;
                            (heard, goes, since, n, bow) = (Vec::new(), Vec::new(), 0, 0, (0.0, 0.0, 0.0, 0.0));
                        }
                        let x = p.run_pair();
                        let a = &asks[i];
                        let hz = dsp::hz(a.pitch);
                        let now = p.cello().felt(lies[i].0).1 != 0.0;
                        if now && !slides && held > 0.05 { n += 1; }
                        held = if now { 0.0 } else { held + 2.0 * hz / RATE };
                        slides = now;
                        if a.len < 0.6 || t < a.at + 0.25 || t > a.at + a.len - 0.1 { n = 0; since = 0; continue; }
                        heard.extend(x.map(|x| x[0] + x[1]));
                        let b = p.bow();
                        bow = (bow.0 + b.speed.abs(), bow.1 + b.force, bow.2 + b.place, bow.3 + 1.0);
                        since += 2;
                        if since as f32 >= 8.0 * RATE / hz {
                            goes.push(n as f32 * RATE / hz / since as f32);
                            (n, since) = (0, 0);
                        }
                        if t + 2.0 / f64::from(RATE) > a.at + a.len - 0.1 && !goes.is_empty() {
                            let wrong = goes.iter().filter(|g| **g > 1.4 || **g < 0.7).count() as f32 / goes.len() as f32;
                            // (In slices of twelve periods or a tenth of a second: how far the
                            // strongest of partials 4 to 10 stands over the strongest of the
                            // first three, and which it is; the middle slice of them all.)
                            let part = |x: &[f32], k: f32| {
                                [0.993f32, 1.0, 1.007].map(|c| {
                                    let w = std::f32::consts::TAU * hz * k * c / RATE;
                                    let (mut a, mut b) = (0.0f32, 0.0f32);
                                    for (i, v) in x.iter().enumerate() {
                                        let h = v * (std::f32::consts::PI * i as f32 / x.len() as f32).sin().powi(2);
                                        a += h * (w * i as f32).cos();
                                        b += h * (w * i as f32).sin();
                                    }
                                    a * a + b * b
                                }).into_iter().fold(1e-20f32, f32::max)
                            };
                            let slice = ((0.1 * RATE) as usize).max((12.0 * RATE / hz) as usize);
                            let mut high: Vec<(f32, usize)> = heard.chunks_exact(slice).map(|x| {
                                let p: Vec<f32> = (1..11).map(|k| part(x, k as f32)).collect();
                                let low = p[..3].iter().copied().fold(0.0, f32::max);
                                let (k, top) = p[3..].iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                                (10.0 * (top / low).log10(), k + 4)
                            }).collect();
                            high.sort_by(|a, b| a.0.total_cmp(&b.0));
                            let (leads, which) = high.get(high.len() / 2).copied().unwrap_or((-99.0, 0));
                            let mut levels: Vec<f32> = heard.chunks_exact((0.08 * RATE) as usize).map(|c| 20.0 * dsp::measure::rms(c).log10()).collect();
                            levels.sort_by(f32::total_cmp);
                            let (low, mid) = (levels.first().copied().unwrap_or(0.0), levels.get(levels.len() / 2).copied().unwrap_or(0.0));
                            if lies[i] == (3, 0) { println!("NOTE way {way} {song} {k} {} at {:.2} len {:.2} pitch {:.1} string {} finger {} slur {} loud {:.1} wrong {wrong:.2} dip {:.1} level {mid:.1} v {:.3} F {:.3} place {:.4} most {:.2} high {leads:.1} by {which}",
                                size.name.replace(' ', "-"), a.at, a.len, a.pitch, lies[i].0, lies[i].1, a.slur, a.loud, mid - low, bow.0 / bow.3, bow.1 / bow.3, bow.2 / bow.3, goes.iter().copied().fold(0.0, f32::max)); }
                            goes.clear();
                        }
                    }
                }
            });
        }
    });
    }
}
