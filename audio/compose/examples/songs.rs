//! Bench only (never merged): every bowed part of many songs, as the pages
//! hand it to its player: how each held note goes.
use compose::vau;
use dsp::cello::{Cellist, player::{EXACT, Given, STEP}};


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
                        if ["bass", "cello", "viola"].contains(&given.0.name) && !seen.contains(&what) {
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
    const HANDS: u32 = 6;
    // For every note, by step and by hand: how loud its beginning (60 to 300 ms) and all of it.
    type Take = Vec<(f32, f32)>;
    let mut all: Vec<Vec<Vec<Take>>> = Vec::new();
    for step in [2u64, 16] {
        STEP.store(step, std::sync::atomic::Ordering::Relaxed);
        let jobs: Vec<(usize, u32)> = (0..parts.len()).flat_map(|k| (0..HANDS).map(move |h| (k, h))).collect();
        let out = std::sync::Mutex::new(vec![vec![Take::new(); HANDS as usize]; parts.len()]);
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| for _ in 0..threads { scope.spawn(|| while let Some(&(k, h)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let (_, (size, seed, asks, turns)) = &parts[k];
            let rate = 44_100.0 * size.over as f32;
            let mut p = Cellist::planned(size, rate, seed.wrapping_add(1000 * h), asks, size.ear, turns);
            let from = asks[0].at; p.take_up(from);
            let mut e = vec![[0.0f64; 4]; asks.len()];
            let mut i = 0;
            let first = ((from * f64::from(rate)) as usize) / 16 * 16;
            for f in (first..((p.ends().min(from + 60.0)) * f64::from(rate)) as usize).step_by(2) {
                let t = f as f64 / f64::from(rate);
                while asks.get(i + 1).is_some_and(|a| a.at <= t) { i += 1; }
                let x = p.run_pair(); let a = &asks[i];
                if t < a.at || t >= a.at + a.len { continue; }
                let w = f64::from(x.iter().map(|v| (v[0] + v[1]).powi(2)).sum::<f32>());
                e[i][2] += w; e[i][3] += 2.0;
                if (0.06..0.3).contains(&(t - a.at)) { e[i][0] += w; e[i][1] += 2.0; }
            }
            let db = |a: f64, n: f64| if n > 0.0 { (10.0 * (a / n + 1e-20).log10()) as f32 } else { f32::NAN };
            out.lock().unwrap()[k][h as usize] = e.iter().map(|e| (db(e[0], e[1]), db(e[2], e[3]))).collect();
        }); });
        all.push(out.into_inner().unwrap());
    }
    for name in ["cello", "bass", "viola"] { for (what, low, high) in [("fast, under 0.35 s", 0.0f64, 0.35f64), ("0.35 to 1 s", 0.35, 1.0), ("over 1 s", 1.0, 99.0)] {
        let mut tally = [[0u32; 5]; 2];
        for (k, (_, (size, _, asks, _))) in parts.iter().enumerate() { if size.name != name { continue; } for (n, a) in asks.iter().enumerate() {
            if a.len < low || a.len >= high { continue; }
            let of = |w: usize| { let mut v: Vec<f32> = all.iter().flat_map(|s| s[k].iter()).filter_map(|t| t.get(n)).map(|x| if w == 0 { x.0 } else { x.1 }).filter(|x| x.is_finite() && *x > -150.0).collect(); v.sort_by(f32::total_cmp); (v.len() == 2 * HANDS as usize).then(|| v[v.len() / 2]) };
            let (Some(begin), Some(whole)) = (of(0), of(1)) else { continue };
            for (s, t) in tally.iter_mut().enumerate() { for h in 0..HANDS as usize { let x = all[s][k][h][n]; t[0] += 1; t[1] += u32::from(x.0 < begin - 3.0); t[2] += u32::from(x.0 < begin - 6.0); t[3] += u32::from(x.1 < whole - 3.0); t[4] += u32::from(x.1 < whole - 6.0); } }
        } }
        for (s, t) in ["2nd", "16th"].iter().zip(tally) { let p = |x: u32| 100.0 * x as f32 / t[0].max(1) as f32; println!("BEGIN {name} {what}, every {s}: {} takes; begins weak by 3 dB {:.2} %, by 6 {:.2} %; weak altogether by 3 {:.2} %, by 6 {:.2} %", t[0], p(t[1]), p(t[2]), p(t[3]), p(t[4])); }
    } }
}
