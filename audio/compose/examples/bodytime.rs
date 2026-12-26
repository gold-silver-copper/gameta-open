//! Bench only (never merged): where a bowed player's time goes, and what its
//! idle strings give the ear.
use dsp::cello::{Ask, Cellist, STRINGS, Size};

const RATE: f32 = 96_000.0;

fn part(size: &Size) -> Vec<Ask> {
    let ups = [2.0, 4.0, 5.0, 7.0, 9.0, 7.0, 5.0, 4.0, 14.0, 12.0, 9.0, 2.0];
    (0..12)
        .map(|k| Ask {
            slur: k % 3 != 0,
            vibrato: 0.6,
            ..Ask::new(0.1 + 0.6 * f64::from(k as u32), 0.6, size.midi(1) + ups[k])
        })
        .collect()
}

fn play(size: &Size, seconds: f32) -> (Vec<f32>, f64) {
    let mut p = Cellist::of(size, RATE, 1, &part(size));
    let n = (seconds * RATE / 2.0) as usize;
    let mut out = Vec::with_capacity(n);
    let from = std::time::Instant::now();
    for _ in 0..n {
        let [a, b] = p.run_pair();
        out.push(0.5 * (a[0] + b[0]));
    }
    // (Microseconds a block of 256 at 48 kHz.)
    (out, from.elapsed().as_secs_f64() * 1e6 / (n as f64 / 256.0))
}

fn main() {
    let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    println!("MACHINE {}", info.lines().find(|l| l.starts_with("model name")).unwrap_or("?"));
    let tag = std::env::args().nth(1).unwrap_or_default();
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let best = (0..15).map(|_| play(&size, 4.0).1).fold(f64::MAX, f64::min);
        // (The same player on eight modes: what this change does not touch.)
        let mut small = size;
        small.body.to = small.body.from + 1.0;
        let rest = (0..15).map(|_| play(&small, 4.0).1).fold(f64::MAX, f64::min);
        println!("TIME {tag} {} whole {best:.0} without the drawn body {rest:.0} body {:.2} of the rest", size.name, (best - rest) / rest);
        let _ = STRINGS;
    }
    // The body alone, struck: old and new sample by sample.
    let mut body = dsp::cello::body::Body::of(&Size::CELLO.body, 96_000.0, [1.44, 1.0, 0.67, 0.56], 1);
    let sum: Vec<f32> = (0..48_000)
        .map(|k| body.run([if k == 0 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]).1[0])
        .collect();
    for k in [10usize, 100, 1000, 3000, 10_000, 30_000] {
        println!("STRUCK {tag} {k} {:.9e}", sum[k]);
    }
}
