//! Scratch: how long songs take, and their fingerprints (but for where on a page a note was written).
//!   same COUNT
use compose::vau;
use std::time::Instant;

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
/// The same work on every branch: how quick this machine is just now.
fn machine() -> f64 {
    let began = Instant::now();
    let mut all = std::collections::BTreeMap::new();
    for k in 0..200_000u64 {
        let word = format!("{:x}", hash(&k.to_string()) % 5_000);
        *all.entry(word).or_insert(0u64) += k;
    }
    std::hint::black_box(&all);
    began.elapsed().as_secs_f64() * 1e3
}
fn main() {
    let count: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut quick = vec![machine()];
    for style in ["tearout", "colorbass", "deep", "brostep", "riddim"] {
        let mut t: Vec<f64> = Vec::new();
        for n in 93_040..93_060 {
            let one = || {
                let began = Instant::now();
                std::hint::black_box(vau::styled("dubstep", style, n).unwrap());
                began.elapsed().as_secs_f64() * 1e3
            };
            t.push((0..5).map(|_| one()).fold(f64::MAX, f64::min));
        }
        t.sort_by(f64::total_cmp);
        println!("STYLE|{style}|{:.0} ms|worst {:.0}", t[10], t[19]);
        quick.push(machine());
    }
    for genre in vau::GENRES {
        let mut t: Vec<f64> = Vec::new();
        for n in 58_000..58_000 + count {
            let began = Instant::now();
            let p = match vau::piece(genre, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("SONG|{genre}|{n}|refused {e}");
                    continue;
                }
            };
            t.push(began.elapsed().as_secs_f64() * 1e3);
            let mut s = vau::song("page", &p.page, vau::shelf).unwrap();
            let by = s.players[0].at.clone();
            for e in &mut s.music.events {
                e.by = by.clone();
            }
            let all = format!("{:?} {:?}", s.music.events, s.music.len);
            println!(
                "SONG|{genre}|{n}|{:016x} {:016x}",
                hash(&p.page),
                hash(&all)
            );
        }
        t.sort_by(f64::total_cmp);
        println!(
            "GENRE|{genre}|{:.0} ms|worst {:.0}",
            t[t.len() / 2],
            t[t.len() - 1]
        );
        quick.push(machine());
    }
    quick.sort_by(f64::total_cmp);
    println!("MACHINE|{:.1} ms", quick[quick.len() / 2]);
}
