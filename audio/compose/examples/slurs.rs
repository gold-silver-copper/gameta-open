//! Bench only (never merged): slurs over different notes that want more than
//! one bow: where they are, and how much softer they are for being on one.
use dsp::cello::{Ask, Cellist, Size, player::{HEARD, MANY, SPENT}};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

const RATE: f32 = 96_000.0;

/// The stroke alone: how many bows it wants, and how loud it is (dB).
fn wants(size: &Size, seed: u32, asks: &[Ask], many: bool) -> (f32, Cellist) {
    MANY.with(|m| m.set(many));
    SPENT.with(|s| s.borrow_mut().clear());
    let p = Cellist::of(size, RATE, seed, asks);
    (SPENT.with(|s| s.borrow().first().copied().unwrap_or(0.0)), p)
}

fn level(mut p: Cellist, long: f64) -> f32 {
    let n = ((0.1 + long) * f64::from(RATE)) as usize;
    let mut sum = 0.0f64;
    for _ in 0..n {
        sum += f64::from(p.run()[0]).powi(2);
    }
    10.0 * (sum / n as f64 + 1e-20).log10() as f32
}

fn main() {
    let per: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(32);
    let songs: Vec<(&str, u64)> = compose::vau::GENRES.iter().flat_map(|g| (1..=if *g == "black metal" { 4 * per } else { per }).map(move |n| (*g, n))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((genre, n)) = songs.get(next.fetch_add(1, SeqCst)) {
                    let style = compose::vau::style(genre, *n).unwrap_or_else(|| "-".into()).replace(' ', "-");
                    let name = format!("{}#{n}", genre.replace(' ', "-"));
                    let label = name.clone();
                    let got = std::thread::Builder::new()
                        .name(label)
                        .stack_size(64 << 20)
                        .spawn_scoped(scope, move || {
                            compose::vau::page(genre, *n).and_then(|t| compose::vau::score("song", &t, compose::vau::shelf)).err()
                        })
                        .unwrap()
                        .join();
                    println!("SCORE {name} {style} {}", got.ok().flatten().unwrap_or_else(|| "ok".into()));
                    let mut parts: BTreeMap<(String, u32), (&'static Size, Vec<Ask>)> = BTreeMap::new();
                    HEARD.lock().unwrap().retain(|(l, who, seed, size, asks)| {
                        if *l == name {
                            parts.insert((who.clone(), *seed), (*size, asks.clone()));
                        }
                        *l != name
                    });
                    for ((who, seed), (size, asks)) in parts {
                        let (mut slurs, mut wide) = (0, BTreeMap::<String, (u32, Vec<Ask>)>::new());
                        let mut i = 0;
                        while i < asks.len() {
                            let mut j = i + 1;
                            while asks.get(j).is_some_and(|a| a.slur) {
                                j += 1;
                            }
                            if j - i > 1 {
                                slurs += 1;
                                let from = asks[i].at;
                                let one: Vec<Ask> = asks[i..j].iter().map(|a| Ask { at: a.at - from + 0.1, ..*a }).collect();
                                let key = format!("{:?}", one.iter().map(|a| (a.pitch as i32, (a.len * 50.0) as i32, a.loud as i32)).collect::<Vec<_>>());
                                wide.entry(key).or_insert((0, one)).0 += 1;
                            }
                            i = j;
                        }
                        let who = who.replace(' ', "-");
                        println!("PART {name} {style} {who} notes {} slurs {slurs}", asks.len());
                        for (times, one) in wide.values() {
                            let (bows, p) = wants(size, seed, one, false);
                            if bows <= 1.0 {
                                continue;
                            }
                            let last = one.last().unwrap();
                            let long = last.at + last.len - 0.1;
                            let soft = level(p, long);
                            let full = level(wants(size, seed, one, true).1, long);
                            println!("SLUR {name} {style} {who} times {times} notes {} secs {long:.1} bows {bows:.2} db {:.2}", one.len(), soft - full);
                        }
                    }
                }
            });
        }
    });
}
