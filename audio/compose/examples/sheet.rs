//! Scratch: what a hand costs to play: each song of deep that has one, whole, with and
//! without it, in turn on one core. `sheet FIRST COUNT`
use compose::pattern::measure;
use compose::vau;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let pages: Vec<(u64, String)> = (args[0]..args[0] + args[1])
        .map(|n| (n, vau::styled("dubstep", "deep", n).unwrap().page))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..2 {
            all.spawn(|| {
                while let Some((n, page)) = pages.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let song = vau::song("page", page, vau::shelf).unwrap();
                    let has = song.players.iter().any(|p| p.name.as_ref() == "skin");
                    let took = [true, false].map(|hand| {
                        let mut some = song.clone();
                        (some.music.events).retain(|e| hand || e.part.as_deref() != Some("skin"));
                        some.players.retain(|p| hand || p.name.as_ref() != "skin");
                        let score = vau::play::score(&some).unwrap().0;
                        let t = Instant::now();
                        let long = measure::render(&score, 1.0).unwrap().len() as f64 / 88_200.0;
                        1e3 * t.elapsed().as_secs_f64() / long
                    });
                    println!(
                        "COST {n} {has} with {:.1} without {:.1} ms a second",
                        took[0], took[1]
                    );
                }
            });
        }
    });
}
