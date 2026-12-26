//! Bench only (never merged): where songs put the violin and the viola, and
//! whether those notes hold in their phrases.
use dsp::cello::{Ask, Cellist, Size, player::HEARD};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

const RATE: f32 = 96_000.0;

/// Of each note: its string, how far up, how long, whether it slips to its
/// octave (1), chokes (2) or holds (0) over its second half; 9: too short.
fn play(size: &Size, seed: u32, asks: &[Ask]) -> Vec<(u8, i32, f64, u8)> {
    let mut p = Cellist::of(size, RATE, seed, asks);
    let lies = p.lies().to_vec();
    let mut out = Vec::new();
    let mut frame = 0u64;
    for (k, a) in asks.iter().enumerate() {
        let (s, up) = (usize::from(lies[k].string), (a.pitch - size.midi(usize::from(lies[k].string))).round() as i32);
        let period = RATE / dsp::hz(a.pitch);
        let next = asks.get(k + 1).map_or(f64::MAX, |b| b.at);
        let to = ((a.at + a.len).min(next) - 0.02) * f64::from(RATE);
        let from = (a.at + 0.5 * a.len) * f64::from(RATE);
        // (A long rest is skipped over, the string left to itself.)
        while (frame as f64) < from {
            p.run();
            frame += 1;
        }
        let (mut goes, mut was, mut held, start) = (0u32, false, 0.0f32, frame);
        while (frame as f64) < to {
            p.run();
            frame += 1;
            let slides = p.cello().felt(s).1 != 0.0;
            if slides && !was && held > 0.05 * period {
                goes += 1;
            }
            held = if slides { 0.0 } else { held + 1.0 };
            was = slides;
        }
        let periods = (frame - start) as f32 / period;
        let often = goes as f32 / periods.max(1e-3);
        let how = if periods < 8.0 { 9 } else if often > 1.35 { 1 } else if often < 0.7 { 2 } else { 0 };
        out.push((s as u8, up, a.len, how));
    }
    out
}

fn main() {
    let per: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(32);
    let songs: Vec<(&str, u64)> = compose::vau::GENRES.iter().flat_map(|g| (1..=per).map(move |n| (*g, n))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((genre, n)) = songs.get(next.fetch_add(1, SeqCst)) {
                    let label = format!("{}#{n}", genre.replace(' ', "-"));
                    let name = label.clone();
                    let got = std::thread::Builder::new()
                        .name(label.clone())
                        .stack_size(64 << 20)
                        .spawn_scoped(scope, move || {
                            compose::vau::page(genre, *n).and_then(|t| compose::vau::score("song", &t, compose::vau::shelf)).err()
                        })
                        .unwrap()
                        .join();
                    println!("SCORE {name} {}", got.ok().flatten().unwrap_or_else(|| "ok".into()));
                    // (Only what each player was given last.)
                    let mut parts: BTreeMap<(String, u32), (&'static Size, Vec<Ask>)> = BTreeMap::new();
                    HEARD.lock().unwrap().retain(|(l, who, seed, size, asks)| {
                        if *l == name {
                            parts.insert((who.clone(), *seed), (*size, asks.clone()));
                        }
                        *l != name
                    });
                    for ((who, seed), (size, asks)) in parts {
                        if asks.is_empty() || !(size.name == "violin" || size.name == "viola") {
                            continue;
                        }
                        let notes = play(size, seed, &asks);
                        let mut at: BTreeMap<(u8, i32), [u32; 4]> = BTreeMap::new();
                        for (s, up, _, how) in &notes {
                            let c = at.entry((*s, *up)).or_default();
                            c[0] += 1;
                            c[1] += u32::from(*how == 1);
                            c[2] += u32::from(*how == 2);
                            c[3] += u32::from(*how == 9);
                        }
                        let row: Vec<String> = at.iter().map(|(k, c)| format!("{}+{}:{}/{}/{}/{}", k.0, k.1, c[0], c[1], c[2], c[3])).collect();
                        println!("PART {name} {} {} {}", who.replace(' ', "-"), notes.len(), row.join(" "));
                    }
                }
            });
        }
    });
}
