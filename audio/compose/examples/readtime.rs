//! Scratch: what the first reading of the book costs, each time in a new process.
use std::time::Instant;
fn main() {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    if std::env::args().nth(1).as_deref() == Some("one") {
        let t = Instant::now();
        let n = synth::instruments::node::sounds::all().count();
        let book = ms(t);
        let t = Instant::now();
        let k = compose::vau::play::instruments().len();
        let words = ms(t);
        let t = Instant::now();
        let first = compose::vau::piece("trap", 1).unwrap().page.len();
        let song = ms(t);
        let t = Instant::now();
        let _ = compose::vau::piece("trap", 1).unwrap().page.len();
        let again = ms(t);
        // (The same work for either side: how fast this machine is just now.)
        let t = Instant::now();
        let mut x = std::hint::black_box(7u64);
        let mut v = vec![0u64; 1 << 16];
        for i in 0..20_000_000usize {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            v[(x >> 48) as usize] ^= x ^ i as u64;
        }
        std::hint::black_box(&v);
        println!("TIME {book:.3} {words:.3} {song:.3} {again:.3} {:.3} | {n} {k} {first}", ms(t));
        return;
    }
    for _ in 0..20 {
        let out = std::process::Command::new(std::env::current_exe().unwrap()).arg("one").output().unwrap();
        print!("{}", String::from_utf8_lossy(&out.stdout));
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
    }
}
