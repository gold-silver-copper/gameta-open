//! Scratch: songs written with and without keeping what a page's words come to.
//!   memo COUNT GENRE:STYLE...
use compose::vau::{self, books::OLD, eval::KEEPS};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let count: usize = a[0].parse().unwrap();
    for spec in &a[1..] {
        let (genre, style) = spec.split_once(':').unwrap();
        let own = |n: &u64| genre != "living" || vau::style(genre, *n).as_deref() == Some(style);
        let numbers: Vec<u64> = (93_040..).filter(own).take(count).collect();
        // (Old books and new; not kept and kept.)
        let mut t: [Vec<f64>; 4] = Default::default();
        let mut other = Vec::new();
        for n in &numbers {
            let mut best = [f64::MAX; 4];
            for _ in 0..4 {
                for (k, b) in best.iter_mut().enumerate() {
                    OLD.store(k < 2, Relaxed);
                    KEEPS.store(k % 2 == 1, Relaxed);
                    let began = Instant::now();
                    std::hint::black_box(vau::styled(genre, style, *n).unwrap());
                    *b = b.min(began.elapsed().as_secs_f64() * 1e3);
                }
            }
            for (v, b) in t.iter_mut().zip(best) {
                v.push(b);
            }
            OLD.store(false, Relaxed);
            let print = |keeps: bool| {
                KEEPS.store(keeps, Relaxed);
                let page = vau::page_as(genre, style, *n).unwrap();
                (vau::fingerprint(&page).unwrap(), page)
            };
            if print(false) != print(true) {
                other.push(*n);
            }
        }
        let said: Vec<String> = (t.iter_mut())
            .map(|v| {
                v.sort_by(f64::total_cmp);
                format!("{:.0} ({:.0})", v[v.len() / 2], v[v.len() - 1])
            })
            .collect();
        println!(
            "MEMO|{style}|before r7 {}, kept {}|now {}, kept {}|different {other:?}",
            said[0], said[1], said[2], said[3]
        );
    }
}
