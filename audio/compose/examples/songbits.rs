//! Scratch: the sound of whole songs, a number each: `songbits GENRE FROM TO ...`.
use compose::pattern::measure;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<(String, u64)> = a.chunks(3).flat_map(|c| (c[1].parse::<u64>().unwrap()..c[2].parse().unwrap()).map(move |n| (c[0].replace('_', " "), n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some((g, n)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let p = compose::vau::piece(g, *n).unwrap();
                let x = measure::render(&p.score, 1.0).unwrap();
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                for v in &x { h = (h ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3); }
                let who = |w: &str| p.page.matches(w).count();
                println!("SB {}-{n} {h:016x} samples {} loudest {:.3} 808s {} bass-words {}", g.replace(' ', "-"), x.len(), x.iter().fold(0.0f32, |m, v| m.max(v.abs())), who("808"), who("-bass"));
            });
        }
    });
}
