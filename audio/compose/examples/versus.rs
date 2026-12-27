//! Scratch: dubstep's songs before release 7 and now, on one machine, turn about.
use compose::vau;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn main() {
    let count: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    for style in ["tearout", "colorbass", "deep", "brostep", "riddim"] {
        // (All of it, and of that the page.)
        let mut t = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for n in 93_040..93_040 + count {
            let mut best = [f64::MAX; 4];
            for _ in 0..5 {
                for (k, old) in [true, false].into_iter().enumerate() {
                    vau::books::OLD.store(old, Relaxed);
                    let began = Instant::now();
                    std::hint::black_box(vau::styled("dubstep", style, n).unwrap());
                    best[k] = best[k].min(began.elapsed().as_secs_f64() * 1e3);
                    let began = Instant::now();
                    std::hint::black_box(vau::page_as("dubstep", style, n).unwrap());
                    best[k + 2] = best[k + 2].min(began.elapsed().as_secs_f64() * 1e3);
                }
            }
            for (v, b) in t.iter_mut().zip(best) {
                v.push(b);
            }
        }
        let [old, new, old_page, new_page] = t.each_mut().map(|v| {
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[v.len() - 1])
        });
        println!(
            "VERSUS|{style}|before {:.0} ms, worst {:.0}|now {:.0}, worst {:.0}|page {:.0}, now {:.0}",
            old.0, old.1, new.0, new.1, old_page.0, new_page.0
        );
    }
}
